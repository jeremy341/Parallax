//! A window of one colour for the checks, run from copies under different file names, so that each is a "program" of
//! its own to the recorder.
//!
//! `window RRGGBB X Y W H [class=NAME] [title=TEXT] [type=notification] [no-wm] [no-background] [no-ping] [compositor] [wait]`
//!
//! It prints its window id once it is shown. Lines on its input: `map`, `unmap`, `flash` (maps and unmaps in a loop),
//! `resize W H`, `move X Y`.

#[cfg(not(target_os = "linux"))]
fn main() {}

#[cfg(target_os = "linux")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use std::io::BufRead as _;
    use std::sync::mpsc;
    use std::time::Duration;
    use x11rb::connection::Connection as _;
    use x11rb::protocol::xproto::*;
    use x11rb::protocol::Event;
    use x11rb::wrapper::ConnectionExt as _;

    let args: Vec<String> = std::env::args().skip(1).collect();
    let number = |i: usize| args[i].parse::<i32>().unwrap();
    let colour = u32::from_str_radix(&args[0], 16)?;
    let has = |flag: &str| args.iter().any(|a| a == flag);
    let value = |key: &str| {
        let start = format!("{key}=");
        args.iter().find_map(|a| a.strip_prefix(&start))
    };

    let (conn, screen) = x11rb::connect(None)?;
    let root = conn.setup().roots[screen].root;
    let atom = |name: &str| -> Result<u32, Box<dyn std::error::Error>> {
        Ok(conn.intern_atom(false, name.as_bytes())?.reply()?.atom)
    };
    let window = conn.generate_id()?;
    let mut values = CreateWindowAux::new().event_mask(EventMask::STRUCTURE_NOTIFY);
    if !has("no-background") {
        values = values.background_pixel(colour);
    }
    if has("no-wm") {
        values = values.override_redirect(1);
    }
    conn.create_window(
        x11rb::COPY_DEPTH_FROM_PARENT,
        window,
        root,
        number(1) as i16,
        number(2) as i16,
        number(3) as u16,
        number(4) as u16,
        0,
        WindowClass::INPUT_OUTPUT,
        x11rb::COPY_FROM_PARENT,
        &values,
    )?;
    // Where it was asked to be, whatever the window manager likes.
    let hints = x11rb::properties::WmSizeHints {
        position: Some((
            x11rb::properties::WmSizeHintsSpecification::UserSpecified,
            number(1),
            number(2),
        )),
        ..Default::default()
    };
    hints.set_normal_hints(&conn, window)?;
    let text = |property: u32, kind: u32, value: &[u8]| {
        conn.change_property8(PropMode::REPLACE, window, property, kind, value)
    };
    if let Some(class) = value("class") {
        let both = format!("{class}\0{class}\0");
        text(AtomEnum::WM_CLASS.into(), AtomEnum::STRING.into(), both.as_bytes())?;
    }
    let title = value("title").unwrap_or("Check window");
    text(atom("_NET_WM_NAME")?, atom("UTF8_STRING")?, title.as_bytes())?;
    if value("type") == Some("notification") {
        let kind = atom("_NET_WM_WINDOW_TYPE_NOTIFICATION")?;
        conn.change_property32(
            PropMode::REPLACE,
            window,
            atom("_NET_WM_WINDOW_TYPE")?,
            AtomEnum::ATOM,
            &[kind],
        )?;
    }
    let (protocols, ping) = (atom("WM_PROTOCOLS")?, atom("_NET_WM_PING")?);
    if !has("no-ping") {
        conn.change_property32(PropMode::REPLACE, window, protocols, AtomEnum::ATOM, &[ping])?;
    }
    // Claims to be the compositing manager, without compositing anything.
    if has("compositor") {
        let selection = atom(&format!("_NET_WM_CM_S{screen}"))?;
        conn.set_selection_owner(window, selection, x11rb::CURRENT_TIME)?;
    }
    if !has("wait") {
        conn.map_window(window)?;
    }
    conn.flush()?;
    println!("{window}");

    let (send, lines) = mpsc::channel();
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            if send.send(line).is_err() {
                return;
            }
        }
        std::process::exit(0);
    });
    let mut flashing = false;
    let mut shown = false;
    loop {
        while let Some(event) = conn.poll_for_event()? {
            if let Event::ClientMessage(mut asked) = event {
                if asked.type_ == protocols && asked.data.as_data32()[0] == ping {
                    asked.window = root;
                    let mask = EventMask::SUBSTRUCTURE_NOTIFY | EventMask::SUBSTRUCTURE_REDIRECT;
                    conn.send_event(false, root, mask, asked)?;
                }
            }
        }
        while let Ok(line) = lines.try_recv() {
            let mut words = line.split_whitespace();
            let verb = words.next().unwrap_or_default();
            let numbers: Vec<i32> = words.filter_map(|word| word.parse().ok()).collect();
            match verb {
                "map" => drop(conn.map_window(window)?),
                "unmap" => drop(conn.unmap_window(window)?),
                "flash" => flashing = true,
                "resize" => {
                    let size = ConfigureWindowAux::new()
                        .width(numbers[0] as u32)
                        .height(numbers[1] as u32);
                    conn.configure_window(window, &size)?;
                }
                "move" => {
                    let place = ConfigureWindowAux::new().x(numbers[0]).y(numbers[1]);
                    conn.configure_window(window, &place)?;
                }
                _ => {}
            }
        }
        if flashing {
            shown = !shown;
            if shown {
                conn.map_window(window)?;
            } else {
                conn.unmap_window(window)?;
            }
        }
        conn.flush()?;
        // Not in step with the recorder's own waits.
        std::thread::sleep(Duration::from_millis(if flashing { 137 } else { 5 }));
    }
}

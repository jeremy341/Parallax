use crate::diag::diag;

pub fn url(url: &str) {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return diag!("parallaxd: not opening {url:?}, only http(s) links are opened");
    }
    launch(url);
}

#[cfg(windows)]
fn launch(url: &str) {
    use std::os::windows::ffi::OsStrExt;
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    let wide = |s: &str| std::ffi::OsStr::new(s).encode_wide().chain(Some(0)).collect::<Vec<u16>>();
    let (verb, target) = (wide("open"), wide(url));
    // SAFETY: both strings are NUL-terminated and outlive the call.
    let result = unsafe { ShellExecuteW(null_mut(), verb.as_ptr(), target.as_ptr(), null(), null(), SW_SHOWNORMAL) };
    // Values up to 32 are error codes.
    if (result as usize) <= 32 {
        diag!("parallaxd: could not open the browser (ShellExecute returned {})", result as usize);
    }
}

// A link may carry the pairing code, so it is kept off the command line.
#[cfg(not(windows))]
fn launch(url: &str) {
    let program = if cfg!(target_os = "macos") { "osascript" } else { "xdg-open" };
    match parallax_core::open_link::open(url) {
        // Waiting keeps the finished opener from lingering as a zombie.
        Ok(mut child) => {
            std::thread::spawn(move || match child.wait() {
                Ok(s) if !s.success() => diag!("parallaxd: {program} exited with {s}"),
                Ok(_) => {}
                Err(e) => diag!("parallaxd: waiting for {program}: {e}"),
            });
        }
        Err(e) => diag!("parallaxd: could not run {program}: {e}"),
    }
}

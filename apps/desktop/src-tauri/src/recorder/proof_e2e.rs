//! Sends the pictures of a made-up recording for real: this code, a tracker's local API, a server and its picture
//! files. Run by `apps/desktop/tests/e2e-proof.mjs`, which sets all of that up and says where it is.

use std::path::PathBuf;

use image::{Rgb, RgbImage};

use super::super::edit::Change;
use super::super::platform::encode::{self, Pixels};
use super::super::footage::{Clock, Surface, SurfaceKind};
use super::super::replay::{Grab, Seen, LIMIT_BYTES};
use super::super::seal;
use super::*;

const WIDTH: u32 = 1280;
const HEIGHT: u32 = 720;
const STEP: i64 = 10_000;
/// Painted on every picture, and covered before sending.
const SECRET: [u8; 3] = [255, 0, 255];

fn env(name: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| panic!("{name} is not set"))
}

/// The colour that says which picture it is.
fn colour(n: u32) -> [u8; 3] {
    [(n * 20) as u8, (250 - n * 18) as u8, 40]
}

/// A made-up picture through the recorder's own encoder. The fourth is mostly noise, so that one is large.
fn picture(n: u32) -> Vec<u8> {
    let mut pixels = vec![0_u8; (WIDTH * HEIGHT * 4) as usize];
    for (i, pixel) in pixels.chunks_exact_mut(4).enumerate() {
        let (x, y) = (i as u32 % WIDTH, i as u32 / WIDTH);
        let [r, g, b] = if x < 160 && y < 96 {
            SECRET
        } else if n == 4 && y >= 200 {
            let v = (i as u32).wrapping_mul(2_654_435_761).to_be_bytes();
            [v[0], v[1], v[2]]
        } else {
            colour(n)
        };
        pixel.copy_from_slice(&[b, g, r, 0]);
    }
    let pixels = Pixels {
        bytes: &pixels,
        stride: WIDTH as usize * 4,
        width: WIDTH,
        height: HEIGHT,
    };
    encode::smallest(pixels.bgr(WIDTH, HEIGHT), WIDTH, HEIGHT, false).unwrap()
}

/// Twelve pictures ten seconds apart, the third taken at `asked_ms`, kept as a clip.
fn record(root: PathBuf, asked_ms: i64) -> (Recorder, String, i64) {
    let mut now = Clock {
        total_ms: 5_000_000,
        awake_ms: 5_000_000,
    };
    let start = asked_ms - 2 * STEP;
    let mut recorder = Recorder::new(root, seal::OS, LIMIT_BYTES, 30 * 60_000);
    let surface = Surface {
        kind: SurfaceKind::Window,
        name: "Coloured squares".to_string(),
        app: None,
    };
    recorder.start(surface, "window:e2e", now, start).unwrap();
    for n in 1..=12 {
        let wall = start + i64::from(n - 1) * STEP;
        now.total_ms = 5_000_000 + u64::from(n - 1) * STEP as u64;
        now.awake_ms = now.total_ms;
        let tick = recorder.begin_tick(now, wall).unwrap();
        let grab = Grab::Frame {
            file: picture(n),
            width: WIDTH,
            height: HEIGHT,
            seen: Seen::default(),
        };
        let saved = tick.save(&grab);
        recorder.end_tick(tick, grab, saved);
        recorder.disk().run_pending();
    }
    let clip = recorder.save(30 * 60_000, now, start + 11 * STEP).unwrap();
    recorder.disk().run_pending();
    (recorder, clip[0].clone(), start)
}

/// What the proxy between the tracker and the server, and the server's database and folder, have to say.
fn ask(what: &str) -> Value {
    let url = format!("{}/__{what}", env("PARALLAX_E2E_PROXY"));
    let answer = reqwest::blocking::get(url).unwrap().text().unwrap();
    serde_json::from_str(&answer).unwrap()
}

fn on_server(id: i64) -> (bool, Vec<i64>, Vec<i64>) {
    let found = ask(&format!("server?id={id}"));
    let numbers = |value: &Value| {
        let list = value.as_array().unwrap().iter();
        list.map(|n| n.as_i64().unwrap()).collect::<Vec<_>>()
    };
    (
        found["sent"].as_bool().unwrap(),
        numbers(&found["rows"]),
        numbers(&found["files"]),
    )
}

#[test]
#[ignore = "run by apps/desktop/tests/e2e-proof.mjs"]
fn pictures_reach_the_server_and_come_back_out() {
    let dir = PathBuf::from(env("PARALLAX_E2E_DIR"));
    let port: u16 = env("PARALLAX_E2E_PORT").parse().unwrap();
    let call: Box<Call> =
        Box::new(move |post, path, body| bridge::proof_call_at(&dir, port, post, path, body));
    let list = || -> Checks {
        let body = answer(call(false, "/v1/proof", None)).ok().expect("list");
        serde_json::from_value(body).unwrap()
    };

    let switch = Some(("application/json", br#"{"on":true}"#.as_slice()));
    assert_eq!(call(true, "/v1/proof", switch).unwrap().0, 200);
    let checks = list();
    assert!(checks.on && checks.state == "ok");
    let request = checks.requests[0].clone();
    let id = request.id;
    assert_eq!((request.status.as_str(), request.pictures), ("open", 0));
    println!("request {id} is open, and checks are on");

    let root = std::env::temp_dir().join(format!("parallax-e2e-{}", std::process::id()));
    let (mut recorder, clip, start) = record(root.clone(), request.start_ms);
    let at = |n: i64| start + (n - 1) * STEP;
    // Pictures 6 and 7 are cut, and the corner with the secret is covered everywhere.
    let cut = Range {
        start_ms: at(6) - 1_000,
        end_ms: at(7) + 1_000,
    };
    recorder.edit(&clip, Change::Cut { range: cut }).unwrap();
    let cover = Change::Cover {
        range: Range {
            start_ms: at(1),
            end_ms: at(12) + 1,
        },
        at_ms: at(3),
        x: 0,
        y: 0,
        width: 160,
        height: 96,
    };
    recorder.edit(&clip, cover).unwrap();
    recorder.disk().run_pending();

    let plan = recorder.requested(request.start_ms, request.end_ms);
    let chosen: Vec<i64> = plan.pictures.iter().map(|p| p.at_ms).collect();
    assert_eq!(chosen, [3, 4, 5, 8, 9, 10, 11, 12].map(at));
    let bytes = |recorder: &Recorder, chosen: &Chosen| {
        let picture = recorder.review_picture(&chosen.recording, chosen.source_ms)?;
        as_jpeg(picture.open()?)
    };
    let send = |recorder: &Recorder, uploaded: &mut Uploaded| {
        let plan = || recorder.requested(request.start_ms, request.end_ms);
        let version = plan().version;
        let picture = |chosen: &Chosen| bytes(recorder, chosen);
        deliver(
            &*call,
            id,
            &version,
            uploaded,
            &plan,
            &picture,
            &|_, _| {},
            &|_| {},
        )
    };

    // The connection to the server drops after three pictures.
    let mut uploaded = Uploaded::default();
    ask("break?after=3");
    let stopped = send(&recorder, &mut uploaded).unwrap_err();
    assert_eq!(stopped, "The server cannot be reached.");
    ask("heal");
    let first_three = chosen[..3].to_vec();
    assert_eq!(on_server(id), (false, first_three.clone(), first_three));
    assert_eq!(list().requests[0].status, "open");
    println!("broke after 3: the server holds 3, nothing is handed over");

    send(&recorder, &mut uploaded).unwrap();
    let puts = ask("puts")["puts"].as_array().unwrap().len();
    assert_eq!(puts, 5, "the three that arrived are not sent again");
    assert_eq!(on_server(id), (true, chosen.clone(), chosen.clone()));
    let sent = list().requests[0].clone();
    assert_eq!((sent.status.as_str(), sent.pictures), ("sent", 8));
    println!("second send: 8 pictures, sent on the server and on this computer");

    let folder = PathBuf::from(env("PARALLAX_PROOF_DIR")).join(id.to_string());
    let near = |a: &Rgb<u8>, b: [u8; 3]| a.0.iter().zip(b).all(|(a, b)| a.abs_diff(b) < 14);
    let mut sizes = Vec::new();
    for (chosen, n) in plan.pictures.iter().zip([3, 4, 5, 8, 9, 10, 11, 12]) {
        let file = std::fs::read(folder.join(chosen.at_ms.to_string())).unwrap();
        assert_eq!(file, bytes(&recorder, chosen).unwrap(), "the very bytes");
        assert!(file.starts_with(&[0xff, 0xd8, 0xff]));
        sizes.push(file.len());
        let read: RgbImage = image::load_from_memory(&file).unwrap().to_rgb8();
        assert_eq!(read.dimensions(), (WIDTH, HEIGHT));
        assert!(near(read.get_pixel(640, 100), colour(n)), "picture {n}");
        assert!(near(read.get_pixel(80, 48), [0, 0, 0]), "covered");
        assert!(!read.pixels().any(|p| n != 4 && near(p, SECRET)));
    }
    println!("files decode, sizes {sizes:?}; cut, covered and outside pictures are not in them");

    let withdraw = format!("/v1/proof/{id}/withdraw");
    assert_eq!(call(true, &withdraw, None).unwrap().0, 200);
    assert_eq!(on_server(id), (false, vec![], vec![]));
    assert!(!folder.exists());
    let back = list().requests[0].clone();
    assert_eq!((back.status.as_str(), back.pictures), ("open", 0));
    println!("taken back: no rows, no files, open again");

    // A cut after a send that stopped: what is there goes before the rest is sent.
    let mut uploaded = Uploaded::default();
    ask("break?after=3");
    send(&recorder, &mut uploaded).unwrap_err();
    ask("heal");
    let cut = Range {
        start_ms: at(3) - 1_000,
        end_ms: at(3) + 1_000,
    };
    recorder.edit(&clip, Change::Cut { range: cut }).unwrap();
    recorder.disk().run_pending();
    send(&recorder, &mut uploaded).unwrap();
    let left = chosen[1..].to_vec();
    assert_eq!(on_server(id), (true, left.clone(), left));
    assert_eq!(call(true, &withdraw, None).unwrap().0, 200);
    println!("cut between two tries: the cut picture is gone from the server");
    let _ = std::fs::remove_dir_all(root);
}

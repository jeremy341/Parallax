//! The review desk that answered at `/review` is gone. Old links get a short page that says where things went.

use axum::response::Html;
use axum::routing::any;
use axum::Router;

use crate::St;

const MOVED: &str = "<!doctype html><html lang=\"en\"><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width\">\
<title>Parallax Review has moved</title><h1>Parallax Review is gone</h1>\
<p>Programs now review in their own tools. Parallax gives them the evidence you allow, and they tell you their answer.</p>\
<ul><li>Sending a project: it happens on your program's own site.</li>\
<li>What each program can read, and removing it: <a href=\"/app/settings/#apps\">Settings, Connected apps</a>.</li>\
<li>Running a program: keys and settings are under <a href=\"/app/programs/\">Programs</a>. \
The API is described for <a href=\"/docs/programs/\">programs</a>.</li></ul></html>";

pub fn routes() -> Router<St> {
    let moved = || any(|| async { Html(MOVED) });
    Router::new().route("/review", moved()).route("/review/", moved()).route("/review/{*rest}", moved())
}

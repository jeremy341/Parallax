//! The files of `src-tauri/src/recorder` that need no app, under the same names as there. Not Windows: that half is
//! tested in the app's own crate.
#![allow(dead_code, unused_imports)]
#![cfg(not(windows))]

use std::sync::{Mutex, MutexGuard, PoisonError};

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[derive(Debug, Clone)]
pub struct Source {
    pub id: String,
    pub kind: footage::SurfaceKind,
    pub name: String,
    pub app: Option<String>,
    pub width: u32,
    pub height: u32,
    pub primary: bool,
    pub minimized: bool,
    pub excluded: bool,
}

#[path = "../../../src-tauri/src/recorder/edit.rs"]
mod edit;
#[path = "../../../src-tauri/src/recorder/edit_picture.rs"]
mod edit_picture;
#[path = "../../../src-tauri/src/recorder/edit_review.rs"]
mod edit_review;
#[path = "../../../src-tauri/src/recorder/encode.rs"]
mod encode;
#[path = "../../../src-tauri/src/recorder/footage.rs"]
mod footage;
#[path = "../../../src-tauri/src/recorder/grabber.rs"]
mod grabber;
#[path = "../../../src-tauri/src/recorder/identity.rs"]
mod identity;
#[path = "../../../src-tauri/src/recorder/kept.rs"]
mod kept;
#[path = "../../../src-tauri/src/recorder/names.rs"]
mod names;
#[path = "../../../src-tauri/src/recorder/old.rs"]
mod old;
#[path = "../../../src-tauri/src/recorder/private.rs"]
mod private;
#[path = "../../../src-tauri/src/recorder/replay.rs"]
mod replay;
#[path = "../../../src-tauri/src/recorder/seal.rs"]
mod seal;
#[path = "../../../src-tauri/src/recorder/settings.rs"]
mod settings;
#[path = "../../../src-tauri/src/recorder/writer.rs"]
mod writer;
#[cfg_attr(target_os = "linux", path = "../../../src-tauri/src/recorder/linux.rs")]
#[cfg_attr(target_os = "macos", path = "../../../src-tauri/src/recorder/macos.rs")]
mod platform;

#[cfg(target_os = "linux")]
pub mod checks;

//! A time-lapse of a kept recording: an MP4 of what a reviewer would get of it, so with cuts left out and covered areas
//! painted over, played many times faster. It is made only when asked, on Windows with the encoder that comes with it,
//! and stays in the app's local data folder. Unlike the recording it is an ordinary file, not encrypted.
//!
//! It must never outlive what it shows: it goes with its recording, and when an edit changes what the recording shows.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use super::edit_review::{Range, Review};
use super::{lock, Shared};

const FOLDER: &str = "timelapses";
const FPS: u32 = 15;
pub const SPEEDS: [u32; 4] = [15, 30, 60, 120];
/// One at a time: an encoder takes what memory and time it can get.
static MAKING: AtomicBool = AtomicBool::new(false);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Timelapse {
    /// The recording it was made of.
    pub id: String,
    pub speed: u32,
    pub seconds: f64,
    pub bytes: u64,
    /// The file, for the page to name.
    pub path: String,
    /// What the recording showed when it was made.
    shows: String,
}

/// A recording's id names files, so it is only ever letters, digits and dashes.
fn valid(id: &str) -> Result<&str, String> {
    let ok = !id.is_empty()
        && id.len() <= 80
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
    ok.then_some(id)
        .ok_or_else(|| "That recording does not exist.".to_string())
}

/// A short mark of what a review holds: any cut, cover or erased picture changes it.
fn mark(review: &Review) -> String {
    let bytes = serde_json::to_vec(review).unwrap_or_default();
    let hash = bytes.iter().fold(0xcbf2_9ce4_8422_2325_u64, |h, &b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    });
    format!("{hash:016x}")
}

fn folder(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(crate::prefs::folder(app)?.join(FOLDER))
}

fn video(dir: &Path, id: &str) -> PathBuf {
    dir.join(format!("{id}.mp4"))
}

fn about(dir: &Path, id: &str) -> PathBuf {
    dir.join(format!("{id}.json"))
}

fn remove(dir: &Path, id: &str) {
    let _ = fs::remove_file(video(dir, id));
    let _ = fs::remove_file(about(dir, id));
}

/// Which picture each frame of the video shows. The video runs over the captured time that is left, `speed` times
/// faster, so what is cut takes no time in it.
fn frames(pictures: &[i64], covered: &[Range], speed: u32, fps: u32) -> Vec<usize> {
    let covered_ms: i64 = covered.iter().map(|r| r.end_ms - r.start_ms).sum();
    if pictures.is_empty() || covered_ms <= 0 {
        return Vec::new();
    }
    let step = i64::from(speed) * 1000;
    let fps = i64::from(fps);
    // Rounded up, so the last moment has its frame.
    let count = (covered_ms * fps + step - 1) / step;
    (0..count)
        .map(|frame| {
            let mut left = frame * step / fps;
            let mut at = covered[0].start_ms;
            for range in covered {
                let length = range.end_ms - range.start_ms;
                at = range.start_ms + left.min(length);
                if left < length {
                    break;
                }
                left -= length;
            }
            pictures.partition_point(|&p| p <= at).saturating_sub(1)
        })
        .collect()
}

/// The size of the video: the largest picture's, in even numbers as H.264 wants them.
fn canvas_size(sizes: impl Iterator<Item = (u32, u32)>) -> (u32, u32) {
    let (w, h) = sizes.fold((2, 2), |(w, h), (a, b)| (w.max(a), h.max(b)));
    (w & !1, h & !1)
}

/// A picture file in the middle of a black canvas, as rows of blue, green, red and an unused byte.
fn draw(file: &[u8], (width, height): (u32, u32), canvas: &mut [u8]) -> Result<(), String> {
    let picture = image::load_from_memory(file)
        .map_err(|_| "A picture could not be read.".to_string())?
        .into_rgb8();
    canvas.fill(0);
    let (w, h) = (picture.width().min(width), picture.height().min(height));
    let (left, top) = ((width - w) / 2, (height - h) / 2);
    for y in 0..h {
        let row = ((top + y) * width + left) as usize * 4;
        for x in 0..w {
            let [r, g, b] = picture.get_pixel(x, y).0;
            canvas[row + x as usize * 4..][..3].copy_from_slice(&[b, g, r]);
        }
    }
    Ok(())
}

#[cfg(windows)]
mod mp4 {
    use std::path::Path;

    use windows::core::{Result, HSTRING};
    use windows::Win32::Media::MediaFoundation::{
        IMFMediaType, IMFSinkWriter, MFCreateMediaType, MFCreateMemoryBuffer, MFCreateSample,
        MFCreateSinkWriterFromURL, MFMediaType_Video, MFStartup, MFVideoFormat_H264,
        MFVideoFormat_RGB32, MFVideoInterlace_Progressive, MFSTARTUP_FULL, MF_MT_AVG_BITRATE,
        MF_MT_DEFAULT_STRIDE, MF_MT_FRAME_RATE, MF_MT_FRAME_SIZE, MF_MT_INTERLACE_MODE,
        MF_MT_MAJOR_TYPE, MF_MT_PIXEL_ASPECT_RATIO, MF_MT_SUBTYPE, MF_VERSION,
    };

    /// H.264 in an MP4 file, written frame by frame. Times are in units of 100 nanoseconds.
    pub struct Writer {
        sink: IMFSinkWriter,
        stream: u32,
        frame: i64,
        length: i64,
    }

    fn pair(a: u32, b: u32) -> u64 {
        u64::from(a) << 32 | u64::from(b)
    }

    fn video(width: u32, height: u32, fps: u32) -> Result<IMFMediaType> {
        // SAFETY: plain calls on a media type made here.
        unsafe {
            let media = MFCreateMediaType()?;
            media.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
            media.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?;
            media.SetUINT64(&MF_MT_FRAME_SIZE, pair(width, height))?;
            media.SetUINT64(&MF_MT_FRAME_RATE, pair(fps, 1))?;
            media.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, pair(1, 1))?;
            Ok(media)
        }
    }

    impl Writer {
        pub fn new(file: &Path, width: u32, height: u32, fps: u32) -> Result<Self> {
            super::super::encode::use_com()?;
            let bitrate = (u64::from(width) * u64::from(height) * u64::from(fps) / 8)
                .clamp(1_000_000, 8_000_000) as u32;
            // SAFETY: the types are complete before they are handed over, and the writer keeps its own counts.
            unsafe {
                // Never shut down: it is cheap to hold and the next time-lapse uses it.
                MFStartup(MF_VERSION, MFSTARTUP_FULL)?;
                let sink = MFCreateSinkWriterFromURL(&HSTRING::from(file.as_os_str()), None, None)?;
                let out = video(width, height, fps)?;
                out.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_H264)?;
                out.SetUINT32(&MF_MT_AVG_BITRATE, bitrate)?;
                let stream = sink.AddStream(&out)?;
                let input = video(width, height, fps)?;
                input.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32)?;
                // A positive stride: the first row is the top one.
                input.SetUINT32(&MF_MT_DEFAULT_STRIDE, width * 4)?;
                sink.SetInputMediaType(stream, &input, None)?;
                sink.BeginWriting()?;
                Ok(Self {
                    sink,
                    stream,
                    frame: 0,
                    length: 10_000_000 / i64::from(fps),
                })
            }
        }

        pub fn add(&mut self, pixels: &[u8]) -> Result<()> {
            let size = pixels.len() as u32;
            // SAFETY: the buffer is made as long as what is copied into it, and unlocked before it is used.
            unsafe {
                let buffer = MFCreateMemoryBuffer(size)?;
                let mut to = std::ptr::null_mut();
                buffer.Lock(&mut to, None, None)?;
                std::ptr::copy_nonoverlapping(pixels.as_ptr(), to, pixels.len());
                buffer.Unlock()?;
                buffer.SetCurrentLength(size)?;
                let sample = MFCreateSample()?;
                sample.AddBuffer(&buffer)?;
                sample.SetSampleTime(self.frame * self.length)?;
                sample.SetSampleDuration(self.length)?;
                self.sink.WriteSample(self.stream, &sample)?;
            }
            self.frame += 1;
            Ok(())
        }

        pub fn finish(self) -> Result<()> {
            // SAFETY: nothing is written after this; the writer is dropped with `self`.
            unsafe { self.sink.Finalize() }
        }
    }
}

/// Writes the frames to `file`. `picture` gives the picture files, by number.
#[cfg(windows)]
fn encode(
    file: &Path,
    size: (u32, u32),
    frames: &[usize],
    mut picture: impl FnMut(usize) -> Result<Vec<u8>, String>,
) -> Result<(), String> {
    let failed = |error: windows::core::Error| format!("Windows could not make the video: {error}");
    let mut writer = mp4::Writer::new(file, size.0, size.1, FPS).map_err(failed)?;
    let mut canvas = vec![0; size.0 as usize * size.1 as usize * 4];
    let mut drawn = None;
    for &n in frames {
        if drawn != Some(n) {
            draw(&picture(n)?, size, &mut canvas)?;
            drawn = Some(n);
        }
        writer.add(&canvas).map_err(failed)?;
    }
    writer.finish().map_err(failed)
}

#[cfg(not(windows))]
fn encode(
    _: &Path,
    _: (u32, u32),
    _: &[usize],
    _: impl FnMut(usize) -> Result<Vec<u8>, String>,
) -> Result<(), String> {
    Err("Time-lapses are made on Windows only.".to_string())
}

fn make(app: &AppHandle, id: &str, speed: u32) -> Result<Timelapse, String> {
    let dir = folder(app)?;
    let review = lock(&app.state::<Shared>().inner)
        .recorder
        .edited(id)?
        .review;
    let times: Vec<i64> = review.pictures.iter().map(|p| p.at_ms).collect();
    let frames = frames(&times, &review.covered, speed, FPS);
    if frames.len() < FPS as usize {
        return Err("That would be shorter than a second. Pick a lower speed.".to_string());
    }
    let size = canvas_size(review.pictures.iter().map(|p| (p.width, p.height)));
    fs::create_dir_all(&dir).map_err(|_| "Could not save the time-lapse.".to_string())?;
    remove(&dir, id);
    let part = dir.join(format!("{id}.part.mp4"));
    let made = encode(&part, size, &frames, |n| {
        // Read through the review, so a cut made meanwhile stops it and covers are painted.
        let picture = lock(&app.state::<Shared>().inner)
            .recorder
            .review_picture(id, times[n])?;
        picture.open()
    });
    // An edit made while it was written may have hidden something that is already in it.
    let unchanged = made.and_then(|()| {
        let now = lock(&app.state::<Shared>().inner).recorder.edited(id)?;
        (mark(&now.review) == mark(&review))
            .then_some(())
            .ok_or_else(|| "The recording was edited meanwhile. Make it again.".to_string())
    });
    let file = video(&dir, id);
    let kept = unchanged.and_then(|()| {
        fs::rename(&part, &file).map_err(|_| "Could not save the time-lapse.".to_string())
    });
    if let Err(error) = kept {
        let _ = fs::remove_file(&part);
        return Err(error);
    }
    let timelapse = Timelapse {
        id: id.to_string(),
        speed,
        seconds: frames.len() as f64 / f64::from(FPS),
        bytes: fs::metadata(&file).map(|m| m.len()).unwrap_or(0),
        path: file.display().to_string(),
        shows: mark(&review),
    };
    if let Err(error) = crate::prefs::write_json(&about(&dir, id), &timelapse) {
        remove(&dir, id);
        return Err(error);
    }
    Ok(timelapse)
}

/// Deletes the time-lapses whose recording is gone or shows something else now, and what an encoder left unfinished.
pub(crate) fn sweep(app: &AppHandle) {
    let Ok(dir) = folder(app) else {
        return;
    };
    let Ok(entries) = fs::read_dir(&dir) else {
        return;
    };
    for entry in entries.flatten() {
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        if name.ends_with(".part.mp4") {
            if !MAKING.load(Ordering::Acquire) {
                let _ = fs::remove_file(entry.path());
            }
            continue;
        }
        let Some(id) = name.strip_suffix(".json") else {
            continue;
        };
        let held: Timelapse = crate::prefs::read_json(&entry.path());
        let shared = app.state::<Shared>();
        let inner = lock(&shared.inner);
        // Before the recordings are open, nothing can be said about them.
        if !inner.loaded {
            return;
        }
        let stale = match inner.recorder.edited(id) {
            Ok(edited) => mark(&edited.review) != held.shows,
            // Gone, not merely unreadable for the moment.
            Err(_) => !inner
                .recorder
                .list(super::platform::clock())
                .iter()
                .any(|r| r.id == id),
        };
        drop(inner);
        if stale {
            remove(&dir, id);
        }
    }
}

#[tauri::command(async)]
pub fn recording_timelapse_get(app: AppHandle, id: String) -> Result<Option<Timelapse>, String> {
    let id = valid(&id)?;
    sweep(&app);
    let dir = folder(&app)?;
    let held: Timelapse = crate::prefs::read_json(&about(&dir, id));
    Ok((held.id == id && video(&dir, id).is_file()).then_some(held))
}

#[tauri::command(async)]
pub fn recording_timelapse_make(
    app: AppHandle,
    id: String,
    speed: u32,
) -> Result<Timelapse, String> {
    let id = valid(&id)?;
    if !SPEEDS.contains(&speed) {
        return Err("Pick one of the offered speeds.".to_string());
    }
    if MAKING.swap(true, Ordering::AcqRel) {
        return Err("A time-lapse is being made already.".to_string());
    }
    let made = make(&app, id, speed);
    MAKING.store(false, Ordering::Release);
    made
}

#[tauri::command(async)]
pub fn recording_timelapse_delete(app: AppHandle, id: String) -> Result<(), String> {
    let id = valid(&id)?;
    remove(&folder(&app)?, id);
    Ok(())
}

#[tauri::command(async)]
pub fn recording_timelapse_open_folder(app: AppHandle) -> Result<(), String> {
    let failed = |_| "Could not open the folder.".to_string();
    let dir = folder(&app)?;
    fs::create_dir_all(&dir).map_err(failed)?;
    open::that(dir).map_err(failed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn range(start_ms: i64, end_ms: i64) -> Range {
        Range { start_ms, end_ms }
    }

    #[test]
    fn frames_follow_captured_time_and_skip_what_is_cut() {
        let pictures = [0, 10_000, 20_000, 60_000, 70_000];
        // Twenty seconds kept, a cut, then twenty more: forty seconds at 10 times, 2 frames a second.
        let covered = [range(0, 20_000), range(50_000, 70_000)];
        assert_eq!(frames(&pictures, &covered, 10, 2), [0, 0, 1, 1, 2, 2, 3, 3]);
        assert_eq!(frames(&pictures, &covered, 60, 1).len(), 1);
        assert!(frames(&[], &covered, 10, 2).is_empty());
        assert!(frames(&pictures, &[], 10, 2).is_empty());
    }

    #[test]
    fn the_video_is_the_size_of_the_largest_picture_in_even_numbers() {
        assert_eq!(
            canvas_size([(801, 601), (640, 721)].into_iter()),
            (800, 720)
        );
    }

    /// Encodes a real video with Windows' own encoder and reads its head back.
    #[cfg(windows)]
    #[test]
    fn windows_writes_an_mp4_that_can_be_read() {
        use image::{ImageFormat, Rgb, RgbImage};

        let file =
            std::env::temp_dir().join(format!("parallax-timelapse-{}.mp4", std::process::id()));
        let _ = fs::remove_file(&file);
        let pictures: Vec<Vec<u8>> = [[200, 40, 40], [40, 200, 40], [40, 40, 200]]
            .into_iter()
            .map(|colour| {
                // A white corner at the top left, to show which way up the video is.
                let picture = RgbImage::from_fn(320, 240, |x, y| {
                    Rgb(if x < 80 && y < 60 { [255; 3] } else { colour })
                });
                let mut out = std::io::Cursor::new(Vec::new());
                picture.write_to(&mut out, ImageFormat::Png).unwrap();
                out.into_inner()
            })
            .collect();
        let frames: Vec<usize> = (0..45).map(|i| i / 15).collect();
        encode(&file, (320, 240), &frames, |n| Ok(pictures[n].clone())).unwrap();
        let bytes = fs::read(&file).unwrap();
        assert!(bytes.len() > 1000, "{}", bytes.len());
        assert_eq!(&bytes[4..8], b"ftyp");
        let has = |tag: &[u8]| bytes.windows(4).any(|w| w == tag);
        assert!(has(b"moov") && has(b"avc1"), "not a finished H.264 file");
        println!("wrote {} bytes to {}", bytes.len(), file.display());
        if std::env::var_os("PARALLAX_KEEP_VIDEO").is_none() {
            let _ = fs::remove_file(&file);
        }
    }
}

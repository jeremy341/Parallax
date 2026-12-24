//! What happens to the pixels once they are read: a picture of one colour is refused, a large one is scaled down, and
//! the rest becomes a JPEG file. The encoder is the one that comes with Windows, which uses the processor's vector
//! instructions. It keeps the colour of every pixel (4:4:4), so that an area covered later leaves no trace around it.

use std::sync::OnceLock;

use windows::core::{Result, PWSTR};
use windows::Win32::Foundation::E_FAIL;
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_ContainerFormatJpeg, GUID_WICPixelFormat24bppBGR,
    IWICImagingFactory, WICBitmapEncoderNoCache, WICJpegYCrCbSubsampling444,
};
use windows::Win32::System::Com::StructuredStorage::{CreateStreamOnHGlobal, PROPBAG2};
use windows::Win32::System::Com::{
    CoCreateInstance, CoIncrementMTAUsage, CLSCTX_INPROC_SERVER, STREAM_SEEK_END, STREAM_SEEK_SET,
};
use windows::Win32::System::Variant::VARIANT;

/// Frames are scaled down to fit this, so a 4K screen does not fill the space four times as fast.
pub const MAX_EDGE: u32 = 1920;
const JPEG_QUALITY: f32 = 0.8;

/// Rows of blue, green, red and an unused byte, as GDI draws them. `bytes` starts at the first pixel that shows.
pub struct Pixels<'a> {
    pub bytes: &'a [u8],
    /// From the start of one row to the start of the next
    pub stride: usize,
    pub width: u32,
    pub height: u32,
}

impl Pixels<'_> {
    fn rows(&self) -> impl Iterator<Item = &[u8]> {
        let length = self.width as usize * 4;
        let rows = self.bytes.chunks(self.stride).take(self.height as usize);
        rows.map(move |row| &row[..length])
    }

    /// Every pixel has the same colour.
    pub fn is_blank(&self) -> bool {
        let colour = |pixel: &[u8]| [pixel[0], pixel[1], pixel[2]];
        let first = colour(&self.bytes[..4]);
        self.rows()
            .all(|row| row.chunks_exact(4).all(|pixel| colour(pixel) == first))
    }

    /// The size it is kept at: as it is, or fitted into a square of `MAX_EDGE`.
    pub fn kept_size(&self) -> (u32, u32) {
        let longest = self.width.max(self.height);
        if longest <= MAX_EDGE {
            return (self.width, self.height);
        }
        let ratio = f64::from(MAX_EDGE) / f64::from(longest);
        let fit = |side: u32| ((f64::from(side) * ratio).round() as u32).max(1);
        (fit(self.width), fit(self.height))
    }

    /// Blue, green and red of a picture of this size, which must not be larger than this one. Every new pixel is the
    /// average of the area it covers.
    pub fn bgr(&self, width: u32, height: u32) -> Vec<u8> {
        let mut out = vec![0; width as usize * height as usize * 3];
        let lines = out.chunks_exact_mut(width as usize * 3);
        if (width, height) == (self.width, self.height) {
            for (to, from) in lines.zip(self.rows()) {
                for (to, from) in to.chunks_exact_mut(3).zip(from.chunks_exact(4)) {
                    to.copy_from_slice(&from[..3]);
                }
            }
            return out;
        }
        let across = spans(self.width, width);
        let row = |y: usize| &self.bytes[y * self.stride..][..self.width as usize * 4];
        // One source row narrowed to the new width, in 1/256. It often counts for two new rows.
        let mut narrow = vec![0_u32; width as usize * 3];
        let mut narrowed = usize::MAX;
        let mut sum = vec![0_u32; width as usize * 3];
        for (to, down) in lines.zip(spans(self.height, height)) {
            sum.fill(0);
            for (y, weight) in (down.first..).zip(&down.weights) {
                if y != narrowed {
                    narrow_row(row(y), &across, &mut narrow);
                    narrowed = y;
                }
                for (sum, part) in sum.iter_mut().zip(&narrow) {
                    *sum += part * weight;
                }
            }
            for (to, sum) in to.iter_mut().zip(&sum) {
                *to = ((sum + (1 << 15)) >> 16) as u8;
            }
        }
        out
    }
}

/// The source pixels one new pixel covers along one side, and how much of it each of them is, in 1/256.
struct Span {
    first: usize,
    weights: Vec<u32>,
}

/// For every one of `to` new pixels made from `from` old ones. The weights of each add up to 256.
fn spans(from: u32, to: u32) -> Vec<Span> {
    let (from, to) = (u64::from(from), u64::from(to));
    (0..to)
        .map(|i| {
            // In units of 1/`to` of an old pixel.
            let (start, end) = (i * from, (i + 1) * from);
            let first = start / to;
            let mut done = 0;
            let weights = (first..end.div_ceil(to))
                .map(|k| {
                    let upto = (end.min((k + 1) * to) - start) * 256 / from;
                    let weight = upto - done;
                    done = upto;
                    weight as u32
                })
                .collect();
            Span {
                first: first as usize,
                weights,
            }
        })
        .collect()
}

fn narrow_row(row: &[u8], across: &[Span], out: &mut [u32]) {
    for (out, span) in out.chunks_exact_mut(3).zip(across) {
        let (mut blue, mut green, mut red) = (0, 0, 0);
        let pixels = row[span.first * 4..].chunks_exact(4);
        for (pixel, weight) in pixels.zip(&span.weights) {
            blue += u32::from(pixel[0]) * weight;
            green += u32::from(pixel[1]) * weight;
            red += u32::from(pixel[2]) * weight;
        }
        out.copy_from_slice(&[blue, green, red]);
    }
}

/// Lets every thread of this process use COM from now on, without setting itself up for it.
fn use_com() -> Result<()> {
    static JOINED: OnceLock<bool> = OnceLock::new();
    // SAFETY: the count is never given back, so there is nothing to keep.
    let joined = JOINED.get_or_init(|| unsafe { CoIncrementMTAUsage() }.is_ok());
    joined.then_some(()).ok_or_else(|| E_FAIL.into())
}

/// A JPEG file of `width` × `height` pixels of blue, green and red, with nothing else in it.
pub fn jpeg(bgr: &[u8], width: u32, height: u32) -> Result<Vec<u8>> {
    if bgr.len() != width as usize * height as usize * 3 {
        return Err(E_FAIL.into());
    }
    use_com()?;
    // SAFETY: the calls of the Windows Imaging Component in the order it asks for. What is passed outlives its call,
    // and the file is read back into a buffer of its size.
    unsafe {
        let factory: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let stream = CreateStreamOnHGlobal(Default::default(), true)?;
        let encoder = factory.CreateEncoder(&GUID_ContainerFormatJpeg, std::ptr::null())?;
        encoder.Initialize(&stream, WICBitmapEncoderNoCache)?;
        let (mut frame, mut options) = (None, None);
        encoder.CreateNewFrame(&mut frame, &mut options)?;
        let (frame, options) = frame.zip(options).ok_or(E_FAIL)?;
        for (name, value) in [
            ("ImageQuality", VARIANT::from(JPEG_QUALITY)),
            (
                "JpegYCrCbSubsampling",
                VARIANT::from(WICJpegYCrCbSubsampling444.0 as u8),
            ),
        ] {
            let mut name: Vec<u16> = name.encode_utf16().chain([0]).collect();
            let option = PROPBAG2 {
                pstrName: PWSTR(name.as_mut_ptr()),
                ..Default::default()
            };
            options.Write(1, &option, &value)?;
        }
        frame.Initialize(&options)?;
        frame.SetSize(width, height)?;
        let mut format = GUID_WICPixelFormat24bppBGR;
        frame.SetPixelFormat(&mut format)?;
        if format != GUID_WICPixelFormat24bppBGR {
            return Err(E_FAIL.into());
        }
        frame.WritePixels(height, width * 3, bgr)?;
        frame.Commit()?;
        encoder.Commit()?;
        let mut length = 0;
        stream.Seek(0, STREAM_SEEK_END, Some(&mut length))?;
        stream.Seek(0, STREAM_SEEK_SET, None)?;
        let mut file = vec![0; usize::try_from(length).map_err(|_| E_FAIL)?];
        let mut read = 0;
        let asked = u32::try_from(file.len()).map_err(|_| E_FAIL)?;
        stream
            .Read(file.as_mut_ptr().cast(), asked, Some(&mut read))
            .ok()?;
        if read != asked {
            return Err(E_FAIL.into());
        }
        Ok(file)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pixels(bytes: &[u8], width: u32, height: u32) -> Pixels<'_> {
        Pixels {
            bytes,
            stride: width as usize * 4,
            width,
            height,
        }
    }

    #[test]
    fn large_pictures_fit_the_square_and_keep_their_shape() {
        let size = |width, height| pixels(&[], width, height).kept_size();
        assert_eq!(size(1920, 1080), (1920, 1080));
        assert_eq!(size(3840, 2160), (1920, 1080));
        assert_eq!(size(2560, 1440), (1920, 1080));
        assert_eq!(size(1440, 2560), (1080, 1920));
        assert_eq!(size(3440, 1440), (1920, 804));
        assert_eq!(size(7680, 2), (1920, 1));
    }

    #[test]
    fn every_old_pixel_counts_as_much_as_it_covers() {
        for (from, to) in [(3840, 1920), (2560, 1920), (3441, 1920), (5, 5), (7, 2)] {
            let spans = spans(from, to);
            assert_eq!(spans.len(), to as usize);
            let mut counted = vec![0; from as usize];
            for span in &spans {
                assert_eq!(span.weights.iter().sum::<u32>(), 256);
                for (i, weight) in (span.first..).zip(&span.weights) {
                    counted[i] += weight;
                }
            }
            let share = 256 * to / from;
            assert!(
                counted.iter().all(|c| c.abs_diff(share) <= 2),
                "{from} {to}"
            );
        }
    }

    #[test]
    fn averaging_keeps_colours_and_mixes_neighbours() {
        let even: Vec<u8> = [10, 200, 30, 0].repeat(35);
        let narrowed = pixels(&even, 7, 5).bgr(3, 2);
        assert_eq!(narrowed, [10, 200, 30].repeat(6));

        // Two black and two white pixels become one grey one. A row of padding follows each row.
        let mut chequer = vec![0; 2 * 12];
        chequer[4..7].fill(255);
        chequer[12..15].fill(255);
        let source = Pixels {
            bytes: &chequer,
            stride: 12,
            width: 2,
            height: 2,
        };
        assert_eq!(source.bgr(1, 1), [128, 128, 128]);
        assert_eq!(
            source.bgr(2, 2),
            [0, 0, 0, 255, 255, 255, 255, 255, 255, 0, 0, 0]
        );
        assert!(!source.is_blank());
    }

    #[test]
    fn the_file_holds_the_picture_and_nothing_about_this_computer() {
        let bgr: Vec<u8> = (0..64 * 32)
            .flat_map(|i| [(i % 64 * 4) as u8, 0, 255])
            .collect();
        let file = jpeg(&bgr, 64, 32).unwrap();
        let read = image::load_from_memory(&file).unwrap().to_rgb8();
        assert_eq!(read.dimensions(), (64, 32));
        let pixel = read.get_pixel(32, 16).0;
        assert!(
            pixel[0] > 240 && pixel[1] < 15 && pixel[2].abs_diff(128) < 15,
            "{pixel:?}"
        );
        // Three colour parts, each with as many samples as the picture has pixels (4:4:4).
        let header = file
            .windows(2)
            .position(|part| part == [0xFF, 0xC0])
            .unwrap();
        let parts = &file[header + 9..][..10];
        assert_eq!(
            [parts[0], parts[2], parts[5], parts[8]],
            [3, 0x11, 0x11, 0x11]
        );
        // No EXIF, XMP or colour profile parts.
        for marker in [0xE1, 0xE2, 0xED] {
            assert!(!file.windows(2).any(|part| part == [0xFF, marker]));
        }
        assert!(jpeg(&bgr, 64, 31).is_err());
    }
}

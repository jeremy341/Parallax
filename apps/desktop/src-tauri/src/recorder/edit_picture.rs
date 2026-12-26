//! Painting over areas of a picture. The result is a new picture made from what is left of the pixels, so nothing of
//! the old file comes along.

use super::edit_review::Mask;

/// JPEG stores blocks of up to this many pixels each way, and a block carries traces of everything in it. Areas grow
/// to whole blocks, so that no block outside one was ever stored together with what it hides. PNG has no blocks, and
/// the same areas serve both.
pub const BLOCK: u32 = 16;
#[cfg(windows)]
const JPEG_QUALITY: u8 = 90;

/// `at` and `length` along one side of a picture that is `whole` long, grown to whole blocks.
pub fn to_blocks(at: u32, length: u32, whole: u32) -> (u32, u32) {
    let from = at.min(whole) / BLOCK * BLOCK;
    let to = at
        .saturating_add(length)
        .div_ceil(BLOCK)
        .saturating_mul(BLOCK);
    (from, to.min(whole).saturating_sub(from))
}

/// `size` is what the log says. A picture of another size means that the areas are not where they should be. A PNG
/// comes back as a PNG and a JPEG as a JPEG.
#[cfg(windows)]
pub fn paint_over(file: &[u8], size: (u32, u32), masks: &[Mask]) -> Option<Vec<u8>> {
    use image::codecs::jpeg::JpegEncoder;
    use image::codecs::png::PngEncoder;
    use image::{ImageFormat, Rgb};

    let format = image::guess_format(file).ok()?;
    if !matches!(format, ImageFormat::Jpeg | ImageFormat::Png) {
        return None;
    }
    let read = image::load_from_memory_with_format(file, format).ok()?;
    let mut picture = read.into_rgb8();
    if picture.dimensions() != size {
        return None;
    }
    for mask in masks {
        for y in mask.y..mask.y.saturating_add(mask.height).min(size.1) {
            for x in mask.x..mask.x.saturating_add(mask.width).min(size.0) {
                picture.put_pixel(x, y, Rgb([0, 0, 0]));
            }
        }
    }
    let mut out = Vec::new();
    let written = if format == ImageFormat::Png {
        picture.write_with_encoder(PngEncoder::new(&mut out))
    } else {
        picture.write_with_encoder(JpegEncoder::new_with_quality(&mut out, JPEG_QUALITY))
    };
    written.ok()?;
    Some(out)
}

/// There is nothing to paint over: only Windows can capture.
#[cfg(not(windows))]
pub fn paint_over(_: &[u8], _: (u32, u32), _: &[Mask]) -> Option<Vec<u8>> {
    None
}

#[cfg(all(test, windows))]
mod tests {
    use image::codecs::jpeg::JpegEncoder;
    use image::codecs::png::PngEncoder;
    use image::{ImageFormat, Rgb, RgbImage};

    use super::super::edit_review::Range;
    use super::*;

    fn jpeg(picture: &RgbImage) -> Vec<u8> {
        let mut out = Vec::new();
        picture
            .write_with_encoder(JpegEncoder::new_with_quality(&mut out, 80))
            .unwrap();
        out
    }

    fn png(picture: &RgbImage) -> Vec<u8> {
        let mut out = Vec::new();
        picture
            .write_with_encoder(PngEncoder::new(&mut out))
            .unwrap();
        out
    }

    type Writer = fn(&RgbImage) -> Vec<u8>;
    const WRITERS: [(ImageFormat, Writer); 2] =
        [(ImageFormat::Jpeg, jpeg), (ImageFormat::Png, png)];

    fn mask(x: u32, y: u32, width: u32, height: u32) -> Mask {
        Mask {
            range: Range::new(0, 1).unwrap(),
            x,
            y,
            width,
            height,
            of_width: 100,
            of_height: 70,
        }
    }

    #[test]
    fn areas_grow_to_whole_blocks_and_stay_inside_the_picture() {
        assert_eq!(to_blocks(0, 1, 100), (0, 16));
        assert_eq!(to_blocks(17, 15, 100), (16, 16));
        assert_eq!(to_blocks(17, 16, 100), (16, 32));
        assert_eq!(to_blocks(90, 10, 100), (80, 20));
        assert_eq!(to_blocks(500, 10, 100), (96, 4));
        assert_eq!(to_blocks(10, u32::MAX, 100), (0, 100));
    }

    /// Two pictures that differ only under the area come out the same to the last byte, so nothing of it is left.
    #[test]
    fn what_was_under_an_area_cannot_be_told_from_the_result() {
        let base = |x: u32, y: u32| Rgb([(x * 2) as u8, (y * 3) as u8, 90]);
        let secret = |x: u32, y: u32| (20..45).contains(&x) && (20..40).contains(&y);
        let with = RgbImage::from_fn(100, 70, |x, y| {
            if secret(x, y) && (x + y) % 2 == 0 {
                Rgb([255, 0, 0])
            } else {
                base(x, y)
            }
        });
        let without = RgbImage::from_fn(100, 70, base);
        let ((x, width), (y, height)) = (to_blocks(20, 25, 100), to_blocks(20, 20, 70));
        let masks = [mask(x, y, width, height)];
        for (format, write) in WRITERS {
            let painted = paint_over(&write(&with), (100, 70), &masks).unwrap();
            assert_ne!(write(&with), write(&without));
            assert_eq!(
                Some(&painted),
                paint_over(&write(&without), (100, 70), &masks).as_ref()
            );

            assert_eq!(image::guess_format(&painted).unwrap(), format);
            let read = image::load_from_memory(&painted).unwrap().to_rgb8();
            assert_eq!(read.dimensions(), (100, 70));
            let dark = |x, y| read.get_pixel(x, y).0.iter().all(|&c| c < 12);
            assert!((x..x + width).all(|x| (y..y + height).all(|y| dark(x, y))));
            assert!(!dark(80, 60));
        }
    }

    /// Nothing but the picture: no notes, no camera data, no small copy of it.
    #[test]
    fn the_result_carries_no_data_besides_the_picture() {
        let picture = RgbImage::from_fn(100, 70, |x, y| Rgb([x as u8, y as u8, 7]));
        let mut original = jpeg(&picture);
        // An EXIF part, as another program could have written it.
        let note = b"\xFF\xE1\x00\x10Exif\0\0SECRET!!";
        original.splice(2..2, note.iter().copied());
        let painted = paint_over(&original, (100, 70), &[mask(0, 0, 16, 16)]).unwrap();
        assert!(!painted.windows(6).any(|part| part == b"SECRET"));
        assert!(!painted.windows(2).any(|part| part == b"\xFF\xE1"));

        // A text part of a PNG, after its first part. The sum is that of the name and the text.
        let mut original = png(&picture);
        let note = b"\0\0\0\x08tEXtk\0SECRET\x6c\x13\xaf\x01";
        original.splice(33..33, note.iter().copied());
        let painted = paint_over(&original, (100, 70), &[mask(0, 0, 16, 16)]).unwrap();
        assert!(!painted.windows(6).any(|part| part == b"SECRET"));
        assert!(!painted.windows(4).any(|part| part == b"tEXt"));
    }

    #[test]
    fn a_picture_of_another_size_or_a_broken_one_is_refused() {
        for (_, write) in WRITERS {
            let picture = write(&RgbImage::new(100, 70));
            assert!(paint_over(&picture, (70, 100), &[mask(0, 0, 16, 16)]).is_none());
            assert!(paint_over(&picture[..60], (100, 70), &[]).is_none());
        }
        assert!(paint_over(b"", (100, 70), &[]).is_none());
        // Only the two kinds the recorder writes are read.
        assert!(paint_over(b"GIF89a", (100, 70), &[]).is_none());
    }
}

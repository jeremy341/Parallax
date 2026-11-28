use parallax_core::brand::{IconRect, ICON_RECTS, ICON_SIZE};

#[cfg(any(test, not(target_os = "macos")))]
use parallax_core::brand::{ICON_BACKGROUND, ICON_CORNER_RADIUS};

/// macOS tints its menu bar template automatically; a paused mark is fainter.
const PAUSED_FADE: u32 = 45;

pub struct Image {
    pub size: u32,
    pub rgba: Vec<u8>,
}

fn coord(n: u32, size: u32) -> f32 {
    (n as f32 + 0.5) * ICON_SIZE as f32 / size as f32
}

fn ink_at(x: f32, y: f32) -> Option<&'static IconRect> {
    ICON_RECTS.iter().find(|r| {
        (r.x as f32..(r.x + r.width) as f32).contains(&x)
            && (r.y as f32..(r.y + r.height) as f32).contains(&y)
    })
}

fn raster(size: u32, sample: impl Fn(f32, f32) -> [u8; 4]) -> Image {
    let mut rgba = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            rgba.extend(sample(coord(x, size), coord(y, size)));
        }
    }
    Image { size, rgba }
}

#[cfg(any(test, not(target_os = "macos")))]
fn blend(from: u8, to: u8, alpha: u32) -> u8 {
    ((from as u32 * (255 - alpha) + to as u32 * alpha + 127) / 255) as u8
}

#[cfg(any(test, not(target_os = "macos")))]
pub fn on_field(paused: bool, size: u32) -> Image {
    let radius = ICON_CORNER_RADIUS as f32;
    raster(size, |x, y| {
        let nearest = |v: f32| v.clamp(radius, ICON_SIZE as f32 - radius);
        let dx = x - nearest(x);
        let dy = y - nearest(y);
        if dx * dx + dy * dy > radius * radius {
            return [0; 4];
        }
        let mut pixel = [
            ICON_BACKGROUND[0],
            ICON_BACKGROUND[1],
            ICON_BACKGROUND[2],
            255,
        ];
        if let Some(mark) = ink_at(x, y) {
            let alpha = mark.alpha as u32 * if paused { PAUSED_FADE } else { 100 } / 100;
            for (channel, color) in pixel.iter_mut().zip(mark.rgb) {
                *channel = blend(*channel, color, alpha);
            }
        }
        pixel
    })
}

#[cfg(any(test, target_os = "macos"))]
pub fn template(paused: bool, size: u32) -> Image {
    raster(size, |x, y| {
        let alpha = ink_at(x, y).map_or(0, |mark| mark.alpha as u32);
        let alpha = alpha * if paused { PAUSED_FADE } else { 100 } / 100;
        [0, 0, 0, alpha as u8]
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn px(img: &Image, x: u32, y: u32) -> [u8; 4] {
        let i = ((y * img.size + x) * 4) as usize;
        [
            img.rgba[i],
            img.rgba[i + 1],
            img.rgba[i + 2],
            img.rgba[i + 3],
        ]
    }

    #[test]
    fn field_icon_uses_the_current_parallax_mark() {
        let img = on_field(false, 64);
        assert_eq!(px(&img, 0, 0), [0, 0, 0, 0]);
        assert_eq!(px(&img, 30, 9), [0x09, 0x09, 0x0b, 255]);
        assert_eq!(px(&img, 10, 22), [0xf4, 0xf4, 0xf5, 255]);
        assert_eq!(px(&img, 30, 22), [0x3e, 0xcb, 0xf5, 255]);
        assert_eq!(px(&img, 30, 41), [0xff, 0x4f, 0x9f, 255]);
        assert_eq!(px(&img, 50, 41), [103, 103, 105, 255]);
        assert_eq!(px(&img, 30, 31), [0x09, 0x09, 0x0b, 255]);
    }

    #[test]
    fn paused_field_is_dimmed() {
        let active = px(&on_field(false, 32), 15, 11);
        let paused = px(&on_field(true, 32), 15, 11);
        assert!(paused[1] < active[1]);
        assert_eq!(paused[3], 255);
    }

    #[test]
    fn template_has_the_same_geometry_with_alpha_only() {
        let img = template(false, 64);
        assert!(img.rgba.chunks(4).all(|p| p[..3] == [0, 0, 0]));
        assert_eq!(px(&img, 0, 0)[3], 0);
        assert_eq!(px(&img, 30, 22)[3], 255);
        assert_eq!(px(&img, 30, 41)[3], 255);
        assert_eq!(px(&img, 50, 41)[3], 102);
        assert_eq!(px(&img, 30, 31)[3], 0);
        assert_eq!(px(&template(true, 64), 30, 22)[3], 114);
    }

    #[test]
    fn buffers_match_their_size() {
        for size in [0, 1, 2, 9, 15, 16, 32, 64] {
            assert_eq!(on_field(false, size).rgba.len(), (size * size * 4) as usize);
            assert_eq!(template(true, size).rgba.len(), (size * size * 4) as usize);
        }
    }
}

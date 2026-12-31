use parallax_core::brand::{IconSquare, ICON_SIZE, ICON_SQUARES, ICON_SQUARE_RADIUS};

#[cfg(any(test, not(target_os = "macos")))]
use parallax_core::brand::{ICON_BACKGROUND, ICON_CORNER_RADIUS, ICON_OVERLAP};

/// macOS tints its menu bar template automatically; a paused mark is fainter.
const PAUSED_FADE: u32 = 45;

pub struct Image {
    pub size: u32,
    pub rgba: Vec<u8>,
}

fn coord(n: u32, size: u32) -> f32 {
    (n as f32 + 0.5) * ICON_SIZE as f32 / size as f32
}

/// Whether a point is on a square with rounded corners.
fn rounded(x: f32, y: f32, left: u32, top: u32, side: u32, radius: u32) -> bool {
    let (left, top, side, radius) = (left as f32, top as f32, side as f32, radius as f32);
    if x < left || x >= left + side || y < top || y >= top + side {
        return false;
    }
    let dx = x - x.clamp(left + radius, left + side - radius);
    let dy = y - y.clamp(top + radius, top + side - radius);
    dx * dx + dy * dy <= radius * radius
}

/// Which of the back and front squares a point is on.
fn ink_at(x: f32, y: f32) -> (bool, bool) {
    let on = |s: &IconSquare| rounded(x, y, s.x, s.y, s.side, ICON_SQUARE_RADIUS);
    (on(&ICON_SQUARES[0]), on(&ICON_SQUARES[1]))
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
    let alpha = 255 * if paused { PAUSED_FADE } else { 100 } / 100;
    raster(size, |x, y| {
        if !rounded(x, y, 0, 0, ICON_SIZE, ICON_CORNER_RADIUS) {
            return [0; 4];
        }
        let mut pixel = [
            ICON_BACKGROUND[0],
            ICON_BACKGROUND[1],
            ICON_BACKGROUND[2],
            255,
        ];
        let mark = match ink_at(x, y) {
            (true, true) => Some(ICON_OVERLAP),
            (_, true) => Some(ICON_SQUARES[1].rgb),
            (true, _) => Some(ICON_SQUARES[0].rgb),
            _ => None,
        };
        if let Some(rgb) = mark {
            for (channel, color) in pixel.iter_mut().zip(rgb) {
                *channel = blend(*channel, color, alpha);
            }
        }
        pixel
    })
}

/// One colour, so the shared part is cut out, as in the single colour mark.
#[cfg(any(test, target_os = "macos"))]
pub fn template(paused: bool, size: u32) -> Image {
    raster(size, |x, y| {
        let (back, front) = ink_at(x, y);
        let alpha = if back != front { 255 } else { 0 };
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
        assert_eq!(px(&img, 50, 9), [0x17, 0x19, 0x1d, 255]);
        assert_eq!(px(&img, 16, 16), [0xee, 0xf0, 0xf4, 255]);
        assert_eq!(px(&img, 48, 48), [0xef, 0x8d, 0x4e, 255]);
        assert_eq!(px(&img, 32, 32), [0xf8, 0xcb, 0xa9, 255]);
        // The squares' corners are rounded.
        assert_eq!(px(&img, 10, 10), [0x17, 0x19, 0x1d, 255]);
    }

    #[test]
    fn paused_field_is_dimmed() {
        let active = px(&on_field(false, 32), 8, 8);
        let paused = px(&on_field(true, 32), 8, 8);
        assert!(paused[1] < active[1]);
        assert_eq!(paused[3], 255);
    }

    #[test]
    fn template_has_the_same_geometry_with_alpha_only() {
        let img = template(false, 64);
        assert!(img.rgba.chunks(4).all(|p| p[..3] == [0, 0, 0]));
        assert_eq!(px(&img, 0, 0)[3], 0);
        assert_eq!(px(&img, 16, 16)[3], 255);
        assert_eq!(px(&img, 48, 48)[3], 255);
        assert_eq!(px(&img, 32, 32)[3], 0);
        assert_eq!(px(&template(true, 64), 16, 16)[3], 114);
    }

    #[test]
    fn buffers_match_their_size() {
        for size in [0, 1, 2, 9, 15, 16, 32, 64] {
            assert_eq!(on_field(false, size).rgba.len(), (size * size * 4) as usize);
            assert_eq!(template(true, size).rgba.len(), (size * size * 4) as usize);
        }
    }
}

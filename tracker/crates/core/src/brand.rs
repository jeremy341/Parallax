/// Geometry of the current Parallax icon, on the same 64-unit canvas as the website mark.
pub struct IconRect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    pub rgb: [u8; 3],
    pub alpha: u8,
}

pub const ICON_SIZE: u32 = 64;
pub const ICON_BACKGROUND: [u8; 3] = [0x09, 0x09, 0x0b];
pub const ICON_CORNER_RADIUS: u32 = 14;
pub const ICON_RECTS: [IconRect; 4] = [
    IconRect {
        x: 6,
        y: 16,
        width: 12,
        height: 13,
        rgb: [0xf4, 0xf4, 0xf5],
        alpha: 255,
    },
    IconRect {
        x: 20,
        y: 16,
        width: 24,
        height: 13,
        rgb: [0x3e, 0xcb, 0xf5],
        alpha: 255,
    },
    IconRect {
        x: 20,
        y: 35,
        width: 24,
        height: 13,
        rgb: [0xff, 0x4f, 0x9f],
        alpha: 255,
    },
    IconRect {
        x: 46,
        y: 35,
        width: 12,
        height: 13,
        rgb: [0xf4, 0xf4, 0xf5],
        alpha: 102,
    },
];

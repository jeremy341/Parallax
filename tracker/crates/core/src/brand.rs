/// Geometry of the Parallax icon, on the same 64-unit canvas as the website mark: two rounded squares on a diagonal,
/// and a third colour where they overlap.
pub struct IconSquare {
    pub x: u32,
    pub y: u32,
    pub side: u32,
    pub rgb: [u8; 3],
}

pub const ICON_SIZE: u32 = 64;
pub const ICON_BACKGROUND: [u8; 3] = [0x17, 0x19, 0x1d];
pub const ICON_CORNER_RADIUS: u32 = 14;
pub const ICON_SQUARE_RADIUS: u32 = 8;
/// The back square, then the one in front.
pub const ICON_SQUARES: [IconSquare; 2] = [
    IconSquare {
        x: 10,
        y: 10,
        side: 32,
        rgb: [0xee, 0xf0, 0xf4],
    },
    IconSquare {
        x: 22,
        y: 22,
        side: 32,
        rgb: [0xef, 0x8d, 0x4e],
    },
];
pub const ICON_OVERLAP: [u8; 3] = [0xf8, 0xcb, 0xa9];

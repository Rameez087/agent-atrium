use crate::{model::Status, skins::Skin};
use font8x8::{UnicodeFonts, BASIC_FONTS, LATIN_FONTS};
use std::io::Write;

pub const WIDTH: usize = 640;
pub const HEIGHT: usize = 400;
pub const BG: u32 = 0x171822;
pub const PANEL: u32 = 0x232533;
pub const LINE: u32 = 0x393b4c;
pub const INK: u32 = 0xf6ecdf;
pub const MUTED: u32 = 0xb2afc1;
pub const PINK: u32 = 0xf4b9ca;

#[derive(Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum Theme {
    Dojo,
    Office,
    Woodland,
    Reef,
    Aviary,
    Hearth,
    Rain,
    Orbit,
    Forge,
    Snow,
    Ember,
}

impl Theme {
    pub const ALL: [Self; 11] = [
        Self::Dojo,
        Self::Office,
        Self::Woodland,
        Self::Reef,
        Self::Aviary,
        Self::Hearth,
        Self::Rain,
        Self::Orbit,
        Self::Forge,
        Self::Snow,
        Self::Ember,
    ];

    pub fn index(self) -> usize {
        Self::ALL.iter().position(|&room| room == self).unwrap()
    }

    pub fn label(self) -> &'static str {
        [
            "Sakura Dojo",
            "Corner Office",
            "Woodland",
            "Axolotl Lagoon",
            "Canopy Aviary",
            "Hearth Library",
            "Rain Cafe",
            "Orbital Lab",
            "Desert Forge",
            "Snow Station",
            "Ember Keep",
        ][self.index()]
    }

    pub fn sound(self) -> &'static str {
        crate::atmosphere::Preset::Room.resolve(self).label()
    }

    pub fn zones(self) -> [&'static str; Status::COUNT] {
        let (work, input) = [
            ("Study Desks", "Tea: Input"),
            ("Work Desks", "Cafe Input"),
            ("Log Circle", "Input"),
            ("Rock Shelves", "Input"),
            ("Main Perches", "Input"),
            ("Reading", "Tea: Input"),
            ("Booths", "Cafe Input"),
            ("Lab Benches", "Input"),
            ("Workbenches", "Input"),
            ("Field Desks", "Input"),
            ("Map Tables", "Input"),
        ][self.index()];
        [
            work, input, "Idle", "Done", "Approval", "Failed", "Stopped", "Closed",
        ]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}
pub const fn rect(x: i32, y: i32, w: i32, h: i32) -> Rect {
    Rect { x, y, w, h }
}
impl Rect {
    pub fn overlaps(self, other: Self) -> bool {
        self.x < other.x + other.w
            && other.x < self.x + self.w
            && self.y < other.y + other.h
            && other.y < self.y + self.h
    }
    pub fn hit(self, x: i32, y: i32) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }
}

pub struct Frame {
    pub scale: usize,
    pub pixels: Vec<u32>,
}

impl Frame {
    pub fn new() -> Self {
        Self::scaled(1)
    }
    pub fn scaled(scale: usize) -> Self {
        Self {
            scale,
            pixels: vec![BG; WIDTH * HEIGHT * scale * scale],
        }
    }
    pub fn fill(&mut self, r: Rect, color: u32) {
        let left = r.x.clamp(0, WIDTH as i32) as usize;
        let right = (r.x + r.w).clamp(0, WIDTH as i32) as usize;
        let top = r.y.clamp(0, HEIGHT as i32) as usize;
        let bottom = (r.y + r.h).clamp(0, HEIGHT as i32) as usize;
        if left >= right {
            return;
        }
        let s = self.scale;
        for row in top * s..bottom * s {
            self.pixels[(row * WIDTH + left) * s..(row * WIDTH + right) * s].fill(color);
        }
    }

    pub fn box_fill(&mut self, r: Rect, border: u32, fill: u32) {
        self.fill(r, border);
        self.fill(rect(r.x + 1, r.y + 1, r.w - 2, r.h - 2), fill);
    }

    pub fn text(&mut self, mut x: i32, y: i32, text: &str, color: u32, scale: i32) {
        for ch in text.chars() {
            let glyph = BASIC_FONTS
                .get(ch)
                .or_else(|| LATIN_FONTS.get(ch))
                .unwrap_or([0, 60, 66, 12, 16, 0, 16, 0]);
            for (dy, row) in glyph.into_iter().enumerate() {
                for dx in 0..8 {
                    if row & (1 << dx) != 0 {
                        self.fill(
                            rect(x + dx * scale, y + dy as i32 * scale, scale, scale),
                            color,
                        );
                    }
                }
            }
            x += 8 * scale;
        }
    }

    pub fn png(&self, writer: impl Write) -> Result<(), png::EncodingError> {
        let mut encoder = png::Encoder::new(
            writer,
            (WIDTH * self.scale) as u32,
            (HEIGHT * self.scale) as u32,
        );
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        let bytes: Vec<u8> = self
            .pixels
            .iter()
            .flat_map(|p| [(*p >> 16) as u8, (*p >> 8) as u8, *p as u8])
            .collect();
        encoder.write_header()?.write_image_data(&bytes)
    }

    pub fn disc(&mut self, x: i32, y: i32, radius: i32, color: u32) {
        for dy in -radius..=radius {
            let dx = ((radius * radius - dy * dy) as f32).sqrt() as i32;
            self.fill(rect(x - dx, y + dy, 2 * dx + 1, 1), color);
        }
    }
}

pub const ZONES: [Rect; Status::COUNT] = [
    rect(126, 139, 151, 135),
    rect(292, 115, 103, 64),
    rect(23, 223, 91, 122),
    rect(292, 245, 103, 50),
    rect(292, 181, 103, 61),
    rect(292, 295, 103, 50),
    rect(23, 115, 91, 52),
    rect(23, 169, 91, 52),
];

fn tree(f: &mut Frame, x: i32, y: i32) {
    f.fill(rect(x - 4, y + 3, 8, 22), 0x4c3642);
    f.fill(rect(x - 1, y + 6, 2, 17), 0x986268);
    for (dx, dy, r, c) in [
        (-9, 0, 14, 0x7c506b),
        (11, 1, 15, 0x875274),
        (0, -10, 17, 0xc77b91),
        (-11, -5, 11, 0xd2869c),
        (10, -7, 12, 0xe49baa),
        (-2, -15, 10, 0xf5b8c1),
    ] {
        f.disc(x + dx, y + dy, r, c);
    }
    for (dx, dy) in [
        (-17, -5),
        (-9, -16),
        (0, -22),
        (11, -8),
        (18, 0),
        (-2, -2),
        (6, -15),
        (-6, 5),
    ] {
        f.fill(rect(x + dx, y + dy, 4, 2), 0xffd2cf);
    }
}

fn plant(f: &mut Frame, x: i32, y: i32) {
    f.fill(rect(x - 5, y + 3, 10, 7), 0xa47664);
    f.fill(rect(x - 6, y + 1, 12, 3), 0xc58d70);
    f.disc(x - 3, y - 3, 4, 0x4f887b);
    f.disc(x + 3, y - 5, 4, 0x629d83);
    f.disc(x, y - 9, 3, 0x88b995);
}

fn lantern(f: &mut Frame, x: i32, y: i32) {
    f.fill(rect(x - 1, y - 6, 2, 19), 0x553c47);
    f.fill(rect(x - 4, y - 1, 9, 9), 0xc25e61);
    f.fill(rect(x - 2, y, 5, 7), 0xf2ac7d);
    f.fill(rect(x - 3, y + 8, 7, 2), 0x6c4651);
}

pub fn room_background(f: &mut Frame, theme: Theme) {
    if theme.index() >= 5 {
        crate::rooms::draw(f, theme);
        return;
    }
    if !matches!(theme, Theme::Dojo | Theme::Office) {
        crate::habitat::landscape(f, theme);
        return;
    }
    let dojo = theme == Theme::Dojo;
    f.box_fill(
        rect(14, 69, 390, 305),
        LINE,
        if dojo { 0x362c38 } else { 0x233139 },
    );
    f.fill(
        rect(20, 76, 378, 36),
        if dojo { 0x594456 } else { 0x354c58 },
    );
    if dojo {
        for i in 0..15 {
            let x = 23 + i * 25;
            f.fill(rect(x, 77, 20, 29), 0x403242);
            f.fill(rect(x + 2, 80, 16, 24), 0xb87f88);
            f.fill(rect(x + 4, 82, 12, 19), 0xd5a59d);
            f.fill(rect(x + 9, 81, 1, 22), 0x9b6f7c);
            f.fill(rect(x + 2, 91, 16, 1), 0x9b6f7c);
        }
        f.fill(rect(20, 75, 378, 4), 0x724f62);
        f.fill(rect(20, 105, 378, 4), 0x332637);
        for x in [39, 165, 253, 382] {
            lantern(f, x, 94);
        }
    } else {
        for i in 0..9 {
            let x = 24 + i * 41;
            f.fill(rect(x, 78, 35, 27), 0x6e93a2);
            f.fill(rect(x + 2, 80, 31, 22), 0x416176);
            for j in 0..4 {
                let h = 4 + (i * 11 + j * 7) % 13;
                f.fill(rect(x + 3 + j * 8, 102 - h, 6, h), 0x334b62);
                f.fill(rect(x + 5 + j * 8, 104 - h, 2, 2), 0xd9a97d);
            }
            f.fill(rect(x + 16, 78, 2, 27), 0x8cabb0);
        }
    }

    let floor = if dojo { 0x86645c } else { 0x536369 };
    f.fill(rect(20, 111, 378, 234), floor);
    for y in (117..345).step_by(8) {
        f.fill(rect(20, y, 378, 1), floor - 0x10100e);
        for x in (22 + (y % 3) * 11..397).step_by(36) {
            f.fill(rect(x, y - 6, 1, 6), floor - 0x090909);
        }
    }

    let mats = if dojo {
        [
            0xa8826c, 0x93676d, 0x557261, 0x997568, 0x80714b, 0x8f6461, 0x766288, 0x5a666a,
        ]
    } else {
        [
            0x6d8788, 0x8b7365, 0x697187, 0x6b7776, 0x80714b, 0x8f6461, 0x766288, 0x5a666a,
        ]
    };
    for (zone, r) in ZONES.into_iter().enumerate() {
        let y = r.y + 17;
        let height = if zone == 0 { 35 } else { r.h - 18 };
        let rug = |f: &mut Frame, y, h| {
            f.fill(rect(r.x, y, r.w, h), mats[zone] - 0x191919);
            f.fill(rect(r.x + 2, y + 2, r.w - 4, h - 4), mats[zone]);
            for stripe in (y + 6..y + h - 2).step_by(6) {
                f.fill(rect(r.x + 4, stripe, r.w - 8, 1), mats[zone] - 0x080808);
            }
        };
        rug(f, y, height);
        if zone == 0 {
            rug(f, 225, height);
        }
    }

    // Desk banks sit on either side of a clear north-south aisle.
    for y in [167, 236] {
        for x in [128, 214] {
            desk(
                f,
                x,
                y,
                61,
                if dojo { 0xd7ad87 } else { 0xaf8c77 },
                0x51444c,
            );
            for dx in [6, 25, 44] {
                if dojo {
                    f.fill(rect(x + dx, y + 2, 9, 5), 0xf0d7a7);
                    f.fill(rect(x + dx + 1, y + 4, 6, 1), 0xa57663);
                } else {
                    f.box_fill(rect(x + dx, y - 3, 10, 7), 0x27353d, 0x9fd8c1);
                    f.fill(rect(x + dx + 2, y + 4, 6, 2), 0xe3b8a4);
                }
            }
        }
    }

    desk(
        f,
        300,
        136,
        91,
        if dojo { 0xd2a579 } else { 0xb49a7e },
        0x4d3e49,
    );
    if dojo {
        f.disc(314, 137, 5, 0x514648);
        f.disc(314, 136, 3, 0x9faf7e);
    } else {
        f.box_fill(rect(306, 129, 15, 13), 0x392f39, 0x617883);
        f.fill(rect(308, 132, 6, 4), 0xb4d8bf);
        f.fill(rect(314, 137, 6, 4), 0xf4d4ae);
    }
    for x in [330, 341, 352, 366, 378] {
        f.fill(rect(x, 138, 5, 3), 0xf1cda0);
    }

    if dojo {
        for (x, y) in [(48, 152), (86, 179), (47, 209)] {
            tree(f, x, y);
        }
        for x in (45..110).step_by(15) {
            f.fill(rect(x, 335, 8, 4), 0x9e9b80);
        }
        lantern(f, 145, 316);
        lantern(f, 263, 316);
    } else {
        for (x, y) in [(44, 134), (87, 181), (142, 323), (265, 323)] {
            plant(f, x, y);
        }
        desk(f, 31, 162, 56, 0x957f73, 0x434552);
        f.box_fill(rect(28, 235, 75, 9), 0x343848, 0x986783);
        f.fill(rect(34, 237, 64, 2), 0xc192a4);
    }
    desk(
        f,
        304,
        261,
        83,
        if dojo { 0xc49b7b } else { 0x9b8074 },
        0x544651,
    );
    for x in [313, 338, 364] {
        f.fill(rect(x, 264, 9, 4), 0xe9c6aa);
    }

    // The entrance opens directly onto the center aisle.
    f.fill(
        rect(186, 322, 37, 22),
        if dojo { 0x705861 } else { 0x46565f },
    );
    f.fill(
        rect(189, 327, 31, 2),
        if dojo { 0xbf9480 } else { 0x869e9d },
    );
    f.fill(
        rect(186, 344, 37, 2),
        if dojo { 0xcc9a79 } else { 0x9ca4a2 },
    );
}

fn desk(f: &mut Frame, x: i32, y: i32, w: i32, top: u32, side: u32) {
    f.fill(rect(x, y, w, 10), side);
    f.fill(rect(x + 1, y + 1, w - 2, 6), top);
    f.fill(rect(x + 4, y + 8, 2, 4), side);
    f.fill(rect(x + w - 6, y + 8, 2, 4), side);
}

pub fn sprite(
    f: &mut Frame,
    theme: Theme,
    x: i32,
    y: i32,
    seed: usize,
    status: Status,
    selected: bool,
    step: i32,
    seated: bool,
    skin: Skin,
) {
    const COATS: [u32; 8] = [
        0x79afab, 0xd588a2, 0xc99475, 0x8c9dca, 0xb1a17d, 0x9b82ba, 0x77a882, 0xd1a373,
    ];
    let coat = COATS[seed % COATS.len()];
    let complexion = [0xf5c79e, 0xd9a27e, 0xae7964][(seed / 3) % 3];
    let dark = 0x29242f;
    if selected {
        f.box_fill(rect(x - 9, y - 11, 19, 24), 0xffefd1, 0x4f4a56);
    }
    if matches!(theme, Theme::Dojo | Theme::Office) {
        f.fill(rect(x - 7, y + 10, 14, 2), 0x3d3544);
        f.fill(rect(x - 5, y + 1, 11, 8), dark);
        f.fill(rect(x - 4, y + 1, 9, 6), coat);
        f.fill(rect(x - 6, y + 2, 2, 5), coat);
        f.fill(rect(x + 5, y + 2, 2, 5), coat);
        if seated {
            f.fill(rect(x - 7, y + 6, 15, 4), 0x493843);
            f.fill(rect(x - 4, y + 8, 10, 2), coat);
            f.fill(rect(x - 4, y + 10, 3, 2), dark);
            f.fill(rect(x + 2, y + 10, 3, 2), dark);
        } else {
            f.fill(rect(x - 4, y + 8 - step, 3, 3), dark);
            f.fill(rect(x + 2, y + 8 + step, 3, 3), dark);
        }
        f.fill(rect(x - 4, y - 7, 9, 9), dark);
        f.fill(rect(x - 3, y - 5, 7, 6), complexion);
        f.fill(rect(x - 2, y - 3, 1, 1), dark);
        f.fill(rect(x + 2, y - 3, 1, 1), dark);
        if theme == Theme::Dojo {
            f.fill(rect(x - 5, y - 8, 11, 3), 0xa47760);
            f.fill(rect(x - 3, y - 10, 7, 2), 0xd8a77f);
            f.fill(rect(x - 7, y - 6, 15, 1), 0xe5b38b);
            f.fill(rect(x - 4, y + 5, 9, 1), 0x554451);
        } else {
            f.fill(
                rect(x - 4, y - 7, 8, 2),
                [0x5b4352, 0xa37058, 0x342e40][seed % 3],
            );
            f.fill(rect(x - 1, y + 1, 3, 2), 0xf3ddce);
            f.fill(rect(x, y + 2, 1, 4), 0x4b4b65);
        }
    } else {
        if theme.index() >= 5 {
            crate::rooms::avatar(f, theme, x, y, seed, step, seated);
        } else {
            crate::habitat::creature(f, theme, x, y, seed, step, seated);
        }
    }
    skin.draw(f, x, y);
    skin.backdrop(f, x, y);
    if status.needs_attention() || status == Status::Done {
        let c = status.color();
        f.box_fill(rect(x + 2, y - 15, 9, 8), dark, c);
        let symbol = match status {
            Status::Waiting => ["###", "..#", ".#.", "...", ".#."],
            Status::Approval => [".#.", "#.#", "###", "###", ".#."],
            Status::Done => ["..#", "..#", "#.#", ".#.", "..."],
            _ => [".#.", ".#.", ".#.", "...", ".#."],
        };
        for (row, pixels) in symbol.into_iter().enumerate() {
            for (column, pixel) in pixels.bytes().enumerate() {
                if pixel == b'#' {
                    f.fill(rect(x + 5 + column as i32, y - 14 + row as i32, 1, 1), dark);
                }
            }
        }
    }
}

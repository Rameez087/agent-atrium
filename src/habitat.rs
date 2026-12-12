use crate::art::{rect, Frame, Theme, LINE};

pub fn landscape(f: &mut Frame, theme: Theme) {
    let (upper, lower, trail, ledge, shade): (u32, u32, u32, u32, u32) = match theme {
        Theme::Woodland => (0x253b37, 0x4e7650, 0x9b8963, 0xb68b60, 0x684d44),
        Theme::Reef => (0x174564, 0x276c7a, 0x3f91a0, 0xc9b88f, 0x816c77),
        _ => (0x695679, 0x526b78, 0x6c8b91, 0xbb8867, 0x5a4855),
    };
    f.box_fill(rect(14, 69, 390, 305), LINE, upper);
    for y in 76..346 {
        let level = (y - 76) as u32;
        let blend = |shift: u32| -> u32 {
            let top = (upper >> shift) & 255_u32;
            let base = (lower >> shift) & 255_u32;
            (top * (269 - level) + base * level) / 269_u32
        };
        let color = (blend(16) << 16) | (blend(8) << 8) | blend(0);
        f.fill(rect(20, y, 378, 1), color);
    }
    match theme {
        Theme::Woodland => forest(f),
        Theme::Reef => reef(f),
        _ => canopy(f),
    }

    // The three side paths meet the common aisle and the two central work banks.
    f.fill(rect(115, 211, 175, 5), trail);
    for x in [115, 200, 284] {
        f.fill(rect(x, 151, 5, 183), trail);
    }
    for (x, y) in [(128, 171), (214, 171), (128, 240), (214, 240)] {
        f.fill(rect(x, y + 4, 60, 6), shade);
        f.fill(rect(x + 2, y, 56, 6), ledge);
        for dx in [7, 26, 45] {
            let color = if theme == Theme::Reef {
                0xe9cee0
            } else {
                0xe9c895
            };
            f.fill(rect(x + dx, y + 1, 7, 3), color);
        }
    }
}

fn pine(f: &mut Frame, x: i32, y: i32, color: u32) {
    f.fill(rect(x - 3, y - 3, 6, 15), 0x604940);
    for (dy, w) in [(-32, 5), (-26, 11), (-20, 19), (-14, 27), (-8, 35)] {
        f.fill(rect(x - w / 2, y + dy, w, 8), color);
        f.fill(rect(x - w / 2, y + dy + 6, w, 2), color - 0x101209);
    }
}

fn forest(f: &mut Frame) {
    f.disc(88, 117, 21, 0xf0bd87);
    f.fill(rect(20, 123, 378, 9), 0x426649);
    for (i, x) in (41..380).step_by(23).enumerate() {
        pine(
            f,
            x,
            124 + (i % 3) as i32 * 7,
            if i % 2 == 0 { 0x4a855d } else { 0x38634e },
        );
    }
    for (x, y) in [(43, 185), (80, 187), (56, 211), (157, 325), (254, 338)] {
        pine(f, x, y, 0x608a59);
    }
    f.fill(rect(29, 236, 72, 95), 0x3d694d);
    f.fill(rect(299, 263, 93, 71), 0x3e7276);
    f.fill(rect(303, 268, 85, 59), 0x50868a);
    for i in 0..24 {
        let (x, y) = (26 + (i * 109) % 365, 153 + (i * 71) % 179);
        f.fill(
            rect(x, y, 2, 3),
            if i % 2 == 0 { 0xe1ba71 } else { 0x97ad73 },
        );
    }
    for x in [304, 330, 366, 380] {
        f.disc(x, 140, 7, 0x87a565);
        f.fill(rect(x - 3, 139, 2, 2), 0xf1a0a0);
        f.fill(rect(x + 2, 141, 2, 2), 0xe28691);
    }
}

fn coral(f: &mut Frame, x: i32, y: i32, color: u32) {
    f.fill(rect(x - 2, y - 23, 5, 24), color);
    for (dx, dy) in [(-12, -8), (-8, -14), (5, -10), (9, -17)] {
        f.fill(rect(x + dx, y + dy, 4, 8), color);
        let left = if dx < 0 { x + dx } else { x };
        f.fill(rect(left, y + dy + 6, dx.abs() + 4, 3), color);
    }
    f.fill(rect(x - 9, y, 19, 2), 0xcaac91);
}

fn reef(f: &mut Frame) {
    for y in (79..119).step_by(5) {
        let gap = y % 17;
        f.fill(rect(23 + gap, y, 104, 2), 0x448396);
        f.fill(rect(167 - gap, y, 85, 1), 0x38778f);
        f.fill(rect(289 + gap, y, 69, 2), 0x448396);
    }
    for &(x, y, color) in &[
        (37, 186, 0xd38480),
        (80, 197, 0xb581a4),
        (52, 156, 0xe7a285),
        (134, 334, 0xb480a3),
        (259, 334, 0xcc8e83),
        (384, 340, 0xd09a86),
    ] {
        coral(f, x, y, color);
    }
    for x in [31, 98, 307, 338, 376] {
        let bottom = if x < 100 { 336 } else { 143 };
        for n in 0..4 {
            f.fill(
                rect(x + n * 3, bottom - 17 + n * 4, 3, 18 - n * 4),
                0x7ba493,
            );
        }
    }
    for i in 0..24 {
        let (x, y) = (27 + i * 53 % 365, 124 + i * 37 % 207);
        f.box_fill(rect(x, y, 4, 4), 0x79b3bf, 0x397788);
    }
    f.fill(rect(297, 263, 96, 3), 0xc5a7a0);
    for x in [309, 346, 379] {
        f.disc(x, 264, 4, 0xe4bc9e);
    }
}

fn canopy(f: &mut Frame) {
    f.disc(295, 107, 27, 0xecba91);
    for y in 103..153 {
        let width = y - 91;
        for x in [45, 124, 266, 358] {
            f.fill(
                rect(
                    (x - width).max(20),
                    y,
                    (x + width).min(398) - (x - width).max(20),
                    1,
                ),
                if x < 140 { 0x697787 } else { 0x65717f },
            );
        }
    }
    for (x, y, width) in [
        (27, 176, 60),
        (42, 204, 56),
        (30, 237, 72),
        (297, 138, 93),
        (299, 263, 92),
        (140, 329, 41),
        (229, 329, 41),
    ] {
        f.fill(rect(x, y, width, 7), 0x64515f);
        f.fill(rect(x + 1, y, width - 2, 2), 0xac806e);
        for dx in [3, width - 7] {
            f.fill(rect(x + dx, y - 4, 10, 4), 0x89a383);
        }
    }
    for (x, y) in [(43, 240), (81, 240), (319, 140), (365, 140)] {
        f.disc(x, y, 7, 0x9d795e);
        f.fill(rect(x - 4, y - 2, 9, 3), 0x654f58);
        f.fill(rect(x, y - 2, 2, 2), 0xdcc59c);
    }
    for (x, y) in [(83, 93), (208, 105), (248, 117), (365, 90)] {
        f.fill(rect(x, y, 12, 2), 0xd4b3a9);
        f.fill(rect(x + 4, y - 3, 15, 3), 0xd4b3a9);
    }
}

pub fn creature(
    f: &mut Frame,
    theme: Theme,
    x: i32,
    y: i32,
    seed: usize,
    step: i32,
    settled: bool,
) {
    let kind = (seed ^ (seed >> 5)) % 6;
    let dark = 0x312d3a;
    let ink = 0xffe4c4;
    let mut pixel = |dx, dy, w, h, color| f.fill(rect(x + dx, y + dy, w, h), color);
    match theme {
        Theme::Woodland => {
            let color = [0xdb905f, 0xccc2ba, 0x91ad86, 0xab826b, 0xb99b7c, 0x9899a9][kind];
            pixel(-8, 9, 17, 2, 0x394b41);
            pixel(-6, 0, 13, 8, color);
            pixel(-5, -5, 11, 9, color);
            match kind {
                0 => {
                    pixel(-6, -8, 3, 6, color);
                    pixel(4, -8, 3, 6, color);
                    pixel(-4, 0, 9, 3, ink);
                    pixel(6, 3, 5, 4, color);
                }
                1 => {
                    pixel(-5, -11, 3, 9, color);
                    pixel(3, -11, 3, 9, color);
                    pixel(-4, -10, 1, 5, 0xea9faf);
                    pixel(4, -10, 1, 5, 0xea9faf);
                }
                2 => {
                    pixel(-6, -7, 4, 6, color);
                    pixel(3, -7, 4, 6, color);
                    pixel(-6, 1, 12, 2, 0xc4ca93);
                }
                3 => {
                    pixel(-7, -7, 4, 4, color);
                    pixel(4, -7, 4, 4, color);
                    pixel(-2, 0, 5, 4, 0xe6b895);
                }
                4 => {
                    pixel(-6, -10, 2, 8, ink);
                    pixel(5, -10, 2, 8, ink);
                    pixel(-8, -8, 3, 2, ink);
                    pixel(6, -8, 3, 2, ink);
                }
                _ => {
                    pixel(-6, -7, 3, 4, color);
                    pixel(4, -7, 3, 4, color);
                    pixel(-5, -2, 11, 3, dark);
                    pixel(5, 3, 7, 3, color);
                    pixel(8, 3, 2, 3, dark);
                }
            }
            pixel(-3, -2, 1, 1, dark);
            pixel(3, -2, 1, 1, dark);
            pixel(-4, 7 - step, 3, 3, dark);
            pixel(3, 7 + step, 3, 3, dark);
        }
        Theme::Reef => {
            let color = [0xf6a6b4, 0xe0b48e, 0x80c9b5, 0xa4aee4, 0xf4c872, 0xb5aedf][kind];
            let gill = if kind == 0 { 0xf0809e } else { 0xaa746c };
            match kind {
                0 | 1 => {
                    // Pink and golden axolotls have external gills and a paddle tail.
                    pixel(-5, -4, 11, 9, color);
                    pixel(-4, 3, 9, 4, color);
                    pixel(5, 5, 5, 2, color);
                    for side in [-1, 1] {
                        for n in 0..3 {
                            pixel(side * (6 + n / 2) - 1, -7 + n * 3, 3, 2, gill);
                        }
                    }
                    pixel(-4, 6 + step, 2, 2, color);
                    pixel(3, 6 - step, 2, 2, color);
                    pixel(-3, -1, 1, 1, dark);
                    pixel(3, -1, 1, 1, dark);
                    pixel(-1, 2, 3, 1, 0xa7607c);
                }
                2 => {
                    pixel(-6, -3, 12, 8, 0x5e8e7f);
                    pixel(-4, -2, 8, 6, color);
                    pixel(5, -1, 4, 4, color);
                    pixel(7, 0, 1, 1, dark);
                    for dx in [-5, 3] {
                        pixel(dx, -5 + step, 3, 3, color);
                        pixel(dx, 4 - step, 3, 3, color);
                    }
                }
                3 => {
                    pixel(-5, -6, 11, 10, color);
                    pixel(-4, -7, 9, 2, color);
                    for dx in [-5, -2, 1, 4] {
                        pixel(dx, 3, 2, 4 + step, color);
                    }
                    pixel(-2, -2, 1, 1, dark);
                    pixel(2, -2, 1, 1, dark);
                }
                4 => {
                    pixel(-6, -4, 12, 9, color);
                    pixel(5, -2 + step, 5, 5, 0xd99371);
                    pixel(8, -4 + step, 2, 8, 0xd99371);
                    pixel(-2, -4, 3, 9, ink);
                    pixel(-4, -1, 1, 1, dark);
                }
                _ => {
                    pixel(-3, -7, 7, 5, color);
                    pixel(-5, -4, 4, 3, color);
                    pixel(0, -2, 5, 7, color);
                    pixel(3, 4, 4, 3, color);
                    pixel(5, 6, 2, 3, color);
                    pixel(3, 8, 3, 1, color);
                    pixel(-1, -5, 1, 1, dark);
                }
            }
        }
        _ => {
            let color = [0xc19a72, 0x89bb81, 0xeab074, 0xd6ccad, 0x7b9cab, 0x92b7d2][kind];
            let flap = if settled { 0 } else { step * 3 };
            let face = if matches!(kind, 0 | 4) { ink } else { color };
            pixel(-5, -5, 10, 11, color);
            pixel(-4, -8, 9, 7, face);
            pixel(-3, 1, 6, 5, ink);
            pixel(-8, -1 + flap, 4, 5, color);
            pixel(4, -1 + flap, 4, 5, color);
            if kind == 0 {
                pixel(-5, -10, 2, 4, color);
                pixel(3, -10, 2, 4, color);
            }
            if kind == 1 || kind == 5 {
                pixel(0, -10, 4, 2, color);
                pixel(3, -9, 2, 2, color);
            }
            pixel(-3, -5, 1, 1, dark);
            pixel(2, -5, 1, 1, dark);
            pixel(-1, -3, if kind == 3 { 5 } else { 3 }, 2, 0xf0aa69);
            pixel(-3, 6, 2, 2, 0xd6a778);
            pixel(2, 6, 2, 2, 0xd6a778);
        }
    }
}

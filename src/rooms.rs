// Original landmarks, furnishings and characters for the new room collection.
use crate::art::{rect, Frame, Theme, LINE, ZONES};

pub fn parse_theme(query: &str) -> Option<Theme> {
    use clap::ValueEnum;
    query
        .split('&')
        .find_map(|part| part.strip_prefix("theme="))
        .and_then(|value| Theme::from_str(value, false).ok())
}

struct Palette {
    sky: u32,
    floor: u32,
    plank: u32,
    mat: u32,
    shadow: u32,
    wood: u32,
    ink: u32,
    light: u32,
}

const PALETTES: [Palette; 6] = [
    Palette {
        sky: 0x382330,
        floor: 0x59403b,
        plank: 0x674841,
        mat: 0x795044,
        shadow: 0x2e2330,
        wood: 0xa57352,
        ink: 0xcf9a6b,
        light: 0xffc273,
    },
    Palette {
        sky: 0x18283f,
        floor: 0x344555,
        plank: 0x3d5060,
        mat: 0x536273,
        shadow: 0x212638,
        wood: 0xa67d71,
        ink: 0xd4a297,
        light: 0xf8bc8b,
    },
    Palette {
        sky: 0x131c35,
        floor: 0x2b384e,
        plank: 0x344660,
        mat: 0x3c525e,
        shadow: 0x142336,
        wood: 0x627e96,
        ink: 0xa5b9ce,
        light: 0x81e5d1,
    },
    Palette {
        sky: 0x653b45,
        floor: 0x614334,
        plank: 0x71503e,
        mat: 0x89593c,
        shadow: 0x3a2630,
        wood: 0x997059,
        ink: 0xd9a16d,
        light: 0xff9f61,
    },
    Palette {
        sky: 0x354e6b,
        floor: 0x38455b,
        plank: 0x45576b,
        mat: 0x526985,
        shadow: 0x253347,
        wood: 0x8d97ad,
        ink: 0xc6d5df,
        light: 0xe8b489,
    },
    Palette {
        sky: 0x21212e,
        floor: 0x39363e,
        plank: 0x49424a,
        mat: 0x514653,
        shadow: 0x251e28,
        wood: 0x746170,
        ink: 0xab8e8c,
        light: 0xffb371,
    },
];

fn ramp(a: u32, b: u32, weight: u32, total: u32) -> u32 {
    [0, 8, 16].into_iter().fold(0, |color, shift| {
        let left = (a >> shift) & 255;
        let right = (b >> shift) & 255;
        color | (((left * (total - weight) + right * weight) / total) << shift)
    })
}

pub fn draw(f: &mut Frame, theme: Theme) {
    let p = &PALETTES[theme.index() - 5];
    f.box_fill(rect(14, 69, 390, 305), LINE, p.shadow);
    for y in 75..113 {
        f.fill(
            rect(20, y, 378, 1),
            ramp(p.sky, p.plank, (y - 75) as u32, 38),
        );
    }
    f.fill(rect(20, 112, 378, 233), p.floor);
    for y in (117..345).step_by(9) {
        f.fill(rect(20, y, 378, 1), p.plank);
        for x in (25 + (y % 4) * 6..392).step_by(36) {
            f.fill(rect(x, y - 4, 1, 4), p.plank);
        }
    }
    for (zone, area) in ZONES.into_iter().enumerate() {
        if zone == 0 {
            continue;
        }
        f.box_fill(
            rect(area.x, area.y + 16, area.w, area.h - 16),
            p.shadow,
            p.mat,
        );
        for x in (area.x + 4..area.x + area.w - 3).step_by(7) {
            f.fill(rect(x, area.y + area.h - 4, 2, 1), p.wood);
        }
    }
    for (x, y) in [(128, 168), (214, 168), (128, 237), (214, 237)] {
        f.fill(rect(x + 1, y + 4, 62, 9), p.shadow);
        f.box_fill(rect(x, y, 61, 8), p.shadow, p.wood);
        f.fill(rect(x + 2, y + 1, 56, 1), p.ink);
        for start in [x + 8, x + 27, x + 46] {
            match theme {
                Theme::Hearth => {
                    f.box_fill(rect(start, y - 2, 8, 6), p.shadow, 0xffdeaa);
                    f.fill(rect(start + 4, y - 1, 1, 4), p.wood);
                }
                Theme::Rain => {
                    f.box_fill(rect(start, y - 3, 7, 7), p.shadow, 0xd6a191);
                    f.fill(rect(start + 6, y - 1, 3, 2), p.light);
                }
                Theme::Orbit => {
                    f.box_fill(rect(start, y - 5, 10, 8), p.shadow, 0x487c85);
                    f.fill(rect(start + 2, y - 3, 5, 1), p.light);
                }
                Theme::Forge => {
                    f.fill(rect(start, y + 1, 11, 3), 0xa7a1a3);
                    f.fill(rect(start + 3, y + 4, 5, 2), p.shadow);
                }
                _ => {
                    f.box_fill(rect(start, y - 2, 8, 6), p.shadow, 0x93aac1);
                    f.fill(rect(start + 2, y + 1, 4, 1), p.light);
                }
            }
        }
    }
    match theme {
        Theme::Hearth => hearth(f, p),
        Theme::Rain => rain(f, p),
        Theme::Orbit => orbit(f, p),
        Theme::Forge => forge(f, p),
        Theme::Ember => keep(f, p),
        _ => snow(f, p),
    }
    f.box_fill(rect(185, 346, 35, 6), p.shadow, p.wood);
}

fn shelves(f: &mut Frame, x: i32, width: i32, p: &Palette) {
    f.box_fill(rect(x, 78, width, 31), p.shadow, p.wood);
    for y in [81, 94] {
        for i in 0..(width / 6 - 1) {
            let height = 5 + (i * 3 + y) % 6;
            let color = [0xce855e, 0x8a9d79, 0xc6ad79, 0x91687d][i as usize % 4];
            f.fill(rect(x + 3 + i * 6, y + 10 - height, 4, height), color);
        }
        f.fill(rect(x + 2, y + 10, width - 4, 2), p.shadow);
    }
}

fn fire(f: &mut Frame, x: i32, y: i32, p: &Palette) {
    f.box_fill(rect(x - 21, y - 21, 43, 29), p.ink, p.shadow);
    f.fill(rect(x - 24, y + 7, 49, 3), p.wood);
    f.fill(rect(x - 12, y + 3, 25, 2), 0x995547);
    for (dx, h, c) in [
        (-11, 10, 0xd55a42),
        (-7, 16, 0xf27d50),
        (-2, 22, 0xffba65),
        (4, 13, 0xe96747),
        (9, 8, 0xffa75b),
    ] {
        f.fill(rect(x + dx, y + 3 - h, 5, h), c);
    }
    f.fill(rect(x - 4, y - 3, 8, 6), 0xffde9b);
}

fn hearth(f: &mut Frame, p: &Palette) {
    shelves(f, 24, 141, p);
    shelves(f, 251, 141, p);
    fire(f, 207, 102, p);
    f.fill(rect(179, 79, 56, 3), p.ink);
    f.fill(rect(169, 114, 76, 3), p.wood);
}

fn rain(f: &mut Frame, p: &Palette) {
    for i in 0..6 {
        let x = 24 + i * 61;
        f.box_fill(rect(x, 77, 56, 31), p.wood, 0x283b55);
        for j in 0..11 {
            let left = x + 3 + (j * 19 + i * 7) % 48;
            let top = 79 + (j * 11 + i * 3) % 20;
            f.fill(rect(left, top, 1, 4), 0x7698b1);
            f.fill(rect(left - 1, top + 4, 1, 2), 0x4c6c8a);
        }
        f.fill(rect(x + 26, 78, 2, 29), p.shadow);
        f.fill(rect(x + 4, 103, 14, 2), p.light);
    }
    for x in [71, 196, 318] {
        f.fill(rect(x, 75, 2, 12), p.shadow);
        f.fill(rect(x - 5, 85, 12, 3), p.light);
    }
}

fn orbit(f: &mut Frame, p: &Palette) {
    f.box_fill(rect(25, 77, 366, 32), p.wood, 0x10182d);
    for i in 0..58 {
        let x = 28 + i * 79 % 359;
        let y = 79 + i * 13 % 27;
        f.fill(
            rect(x, y, if i % 6 == 0 { 2 } else { 1 }, 1),
            [0x8496c4, 0xe8c6b1, 0xe9f3f3][i as usize % 3],
        );
    }
    for y in 79..107 {
        let side = (29 * 29 - (y - 112_i32).pow(2)).max(0);
        let span = (side as f32).sqrt() as i32;
        if span > 0 {
            f.fill(
                rect(282 - span, y, span * 2, 1),
                if y % 4 == 0 { 0x7d9eb4 } else { 0x4a7395 },
            );
        }
    }
    f.fill(rect(25, 107, 366, 2), p.ink);
    for x in [60, 166, 344] {
        f.fill(rect(x, 78, 3, 29), p.wood);
    }
}

fn forge(f: &mut Frame, p: &Palette) {
    f.disc(209, 97, 16, 0xf2a465);
    for i in 0..13 {
        let x = 24 + i * 28;
        let h = 5 + i * 13 % 15;
        f.fill(
            rect(x, 110 - h, 28, h),
            if i % 3 == 0 { 0xbe714d } else { 0x934b40 },
        );
    }
    for x in [52, 348] {
        fire(f, x, 101, p);
        f.fill(rect(x - 25, 78, 51, 3), p.ink);
    }
}

fn snow(f: &mut Frame, p: &Palette) {
    for y in 77..111 {
        let span = (y - 76) * 2;
        for (x, shade) in [
            (68, 0xb8c9dc),
            (168, 0x819eb8),
            (289, 0xd1dce8),
            (356, 0x9ab1cc),
        ] {
            let left = (x - span).max(21);
            let right = (x + span).min(397);
            f.fill(
                rect(left, y, right - left, 1),
                if y < 90 { 0xe2eaf1 } else { shade },
            );
        }
    }
    for x in [24, 116, 208, 300, 392] {
        f.fill(rect(x, 76, 4, 35), p.shadow);
    }
    f.fill(rect(22, 108, 375, 3), p.ink);
}

fn keep(f: &mut Frame, p: &Palette) {
    for y in (78..129).step_by(7) {
        for x in (22 + y % 14..395).step_by(21) {
            f.fill(
                rect(x, y, 17, 5),
                [0x524550, 0x4c414e, 0x443a46][((x + y) % 3) as usize],
            );
        }
    }
    // Three stone arches open onto a foggy mountain skyline.
    for x in [62, 205, 348] {
        for y in 77..112 {
            let half = (y - 75).min(21);
            f.fill(rect(x - half - 3, y, half * 2 + 6, 1), p.ink);
            f.fill(rect(x - half, y, half * 2, 1), 0x252638);
            if y > 91 {
                let ridge = ((y - 88) * 2).min(half);
                f.fill(
                    rect(x - ridge, y, ridge * 2, 1),
                    if y % 3 == 0 { 0x696174 } else { 0x504a5c },
                );
            }
        }
        f.fill(rect(x - 25, 111, 50, 3), 0x6e5a66);
    }
    for x in [118, 290] {
        f.fill(rect(x - 4, 82, 8, 26), 0x61515f);
        f.fill(rect(x - 2, 84, 5, 21), 0x803f46);
        f.fill(rect(x - 1, 88, 3, 8), 0xb4775a);
    }
    // The fire pit occupies the spare lower alcove, clear of labels and seats.
    for (width, y, color) in [
        (83, 286, 0x594650),
        (67, 292, 0x705054),
        (49, 300, 0x8b574e),
    ] {
        f.fill(rect(204 - width / 2, y, width, 18), color);
    }
    for (x, y) in [
        (184, 316),
        (189, 320),
        (198, 323),
        (209, 323),
        (218, 319),
        (223, 315),
    ] {
        f.box_fill(rect(x - 3, y, 8, 5), 0x4a3740, 0x9c7670);
    }
    f.fill(rect(189, 315, 31, 4), 0x362832);
    f.fill(rect(193, 313, 21, 4), 0xac583e);
    for (x, h, color) in [
        (192, 7, 0xd66343),
        (196, 13, 0xf17a46),
        (201, 22, 0xfca052),
        (205, 16, 0xffce74),
        (210, 12, 0xe97942),
        (214, 7, 0xcea44e),
    ] {
        f.fill(rect(x, 315 - h, 4, h), color);
    }
    f.fill(rect(202, 306, 5, 7), 0xffe0a4);
}

pub fn avatar(f: &mut Frame, theme: Theme, x: i32, y: i32, seed: usize, step: i32, seated: bool) {
    let y = y - i32::from(seated) + step;
    let dark = 0x242332;
    let accent = [0xe3a5a1, 0xb7c3ed, 0x7fd1b4, 0xf3c380][seed % 4];
    f.fill(rect(x - 6, y + 5, 13, 2), dark);
    for side in [-1, 1] {
        f.fill(rect(x + side * 3 - 1, y + 3 - step * side, 3, 3), dark);
    }
    match theme {
        Theme::Hearth => {
            f.fill(rect(x - 6, y - 10, 4, 7), 0xaa7360);
            f.fill(rect(x + 3, y - 10, 4, 7), 0xaa7360);
            f.box_fill(rect(x - 6, y - 7, 13, 10), dark, 0xf3cdab);
            f.fill(rect(x - 5, y + 1, 11, 3), accent);
        }
        Theme::Rain => {
            f.box_fill(rect(x - 7, y - 9, 15, 13), dark, accent);
            f.fill(rect(x - 10, y - 6, 21, 2), 0xddd0ab);
            f.fill(rect(x - 4, y - 3, 9, 5), 0xe5bf9d);
        }
        Theme::Orbit => {
            f.box_fill(rect(x - 7, y - 9, 15, 13), 0x324355, 0xe1e9ee);
            f.box_fill(rect(x - 5, y - 6, 11, 6), 0x1b3044, 0x76d2ca);
            f.fill(rect(x - 5, y + 3, 11, 1), accent);
        }
        Theme::Forge => {
            f.box_fill(rect(x - 6, y - 8, 13, 13), dark, 0x9d746a);
            f.fill(rect(x - 6, y - 8, 13, 2), 0xecb17b);
            f.fill(rect(x - 6, y - 5, 13, 4), 0x4b444a);
            f.fill(rect(x - 3, y + 1, 7, 3), accent);
        }
        Theme::Ember => {
            let cloak = [0x66424b, 0x555d72, 0x65566f, 0x6f584e][seed % 4];
            f.fill(rect(x - 7, y - 4, 15, 9), cloak);
            f.box_fill(rect(x - 5, y - 9, 11, 10), dark, 0xa198a7);
            f.fill(rect(x - 5, y - 4, 11, 3), 0x383545);
            f.fill(rect(x - 7, y + 2, 15, 1), accent);
        }
        _ => {
            f.box_fill(rect(x - 6, y - 9, 13, 14), dark, accent);
            f.fill(rect(x - 4, y - 6, 9, 6), 0xe9edf3);
            f.fill(rect(x - 5, y + 1, 11, 2), 0xf3cc9b);
        }
    }
    let eyes = if theme == Theme::Orbit || theme == Theme::Forge {
        0xd2f4ea
    } else {
        dark
    };
    for dx in [-3, 2] {
        f.fill(rect(x + dx, y - 3, 1, 2), eyes);
    }
}

pub fn landmarks(f: &mut Frame, theme: Theme) {
    // These props sit below the last workbench, leaving the middle aisle open.
    for (index, x) in [132, 218].into_iter().enumerate() {
        let y = 292;
        match theme {
            Theme::Dojo => {
                f.box_fill(rect(x, y + 9, 57, 30), 0x5d4748, 0x9c8175);
                for offset in [7, 22, 38] {
                    f.box_fill(rect(x + offset, y + 17, 11, 12), 0x635252, 0xb69d8a);
                    f.fill(rect(x + offset + 2, y + 19, 5, 2), 0xeacbac);
                }
            }
            Theme::Office => {
                f.box_fill(rect(x, y + 5, 57, 35), 0x364654, 0x758591);
                f.fill(rect(x + 5, y + 9, 47, 5), 0xa1adac);
                f.fill(rect(x + 5, y + 29, 47, 7), 0x4f6472);
                for offset in [8, 23, 38] {
                    f.box_fill(rect(x + offset, y + 17, 11, 10), 0x4f6170, 0xb09688);
                }
            }
            Theme::Woodland => {
                for (dx, dy, size, color) in [
                    (8, 19, 8, 0xa66f5d),
                    (28, 27, 11, 0xc98b69),
                    (47, 20, 6, 0xddad77),
                ] {
                    f.fill(rect(x + dx - 1, y + dy, 3, 11), 0xd3ab86);
                    f.disc(x + dx, y + dy, size, color);
                    f.fill(rect(x + dx - 2, y + dy - 3, 2, 2), 0xf1d3a1);
                }
            }
            Theme::Reef => {
                for i in 0..5 {
                    let left = x + i * 10;
                    let height = 9 + i * 17 % 24;
                    f.fill(rect(left, y + 42 - height, 3, height), 0x6caa9e);
                    f.fill(rect(left + 3, y + 38 - height, 4, 7), 0x98d1ad);
                }
                f.disc(x + 28, y + 31, 6, 0xc79aa9);
            }
            Theme::Aviary => {
                f.fill(rect(x, y + 25, 58, 5), 0x765966);
                f.fill(rect(x + 5, y + 24, 48, 3), 0xca9a7a);
                f.disc(x + 15, y + 23, 8, 0x9d8c8a);
                f.disc(x + 16, y + 22, 6, 0x5e586b);
                f.fill(rect(x + 12, y + 19, 5, 3), 0xf2cfad);
            }
            Theme::Hearth => {
                f.box_fill(rect(x, y + 8, 57, 31), 0x382532, 0x94605a);
                f.fill(rect(x + 5, y + 29, 47, 7), 0x754f55);
                f.box_fill(rect(x + 3, y + 9, 22, 18), 0x714b4f, 0xc98977);
                f.box_fill(rect(x + 31, y + 9, 22, 18), 0x714b4f, 0xc98977);
                f.fill(rect(x + 43, y + 13, 6, 6), 0xeeb88b);
                for dx in [6, 48] {
                    f.fill(rect(x + dx, y + 38, 4, 3), 0x261f2c);
                }
            }
            Theme::Rain => {
                for dx in [7, 38] {
                    f.disc(x + dx + 6, y + 25, 8, 0x293746);
                    f.disc(x + dx + 6, y + 22, 8, 0x966d70);
                }
                f.disc(x + 28, y + 16, 13, 0x493b49);
                f.disc(x + 28, y + 14, 12, 0xd6a394);
                f.fill(rect(x + 24, y + 8, 6, 5), 0xf9cfaf);
                f.fill(rect(x + 26, y + 26, 4, 12), 0x665463);
            }
            Theme::Orbit => {
                f.box_fill(rect(x, y + 12, 57, 24), 0x182b3e, 0x465f76);
                f.box_fill(rect(x + 5, y + 15, 43, 9), 0x1c3747, 0x427780);
                for i in 0..7 {
                    let height = 1 + (i * 5 + index) % 5;
                    f.fill(
                        rect(
                            x + 8 + i as i32 * 5,
                            y + 22 - height as i32,
                            3,
                            height as i32,
                        ),
                        0x92ebd4,
                    );
                }
                f.fill(rect(x + 50, y + 17, 4, 3), 0xf7bc8b);
            }
            Theme::Forge => {
                f.fill(rect(x + 7, y + 14, 44, 6), 0x99929a);
                f.fill(rect(x + 14, y + 20, 30, 5), 0x5e5260);
                f.fill(rect(x + 19, y + 25, 19, 12), 0x594451);
                f.fill(rect(x + 12, y + 37, 34, 3), 0x8c6260);
                f.fill(rect(x + 19, y + 14, 15, 2), 0xf9ac6d);
                for (dx, dy) in [(17, 8), (30, 5), (39, 10)] {
                    f.fill(rect(x + dx, y + dy, 2, 2), 0xf4a766);
                }
            }
            Theme::Ember => {
                let side = if index == 0 { 0 } else { 19 };
                f.box_fill(rect(x + side, y + 24, 35, 9), 0x332832, 0x564954);
                f.fill(rect(x + side + 4, y + 18, 27, 6), 0x6d5660);
                f.fill(rect(x + side + 9, y + 15, 16, 4), 0x958070);
            }
            Theme::Snow => {
                f.box_fill(rect(x + 3, y + 13, 51, 24), 0x263b52, 0x758a9f);
                f.fill(rect(x + 5, y + 13, 47, 3), 0xc5d5e5);
                f.fill(rect(x + 6, y + 25, 45, 2), 0xb4c6d8);
                for dx in [12, 41] {
                    f.fill(rect(x + dx, y + 16, 4, 19), 0xbfa58f);
                }
                f.fill(rect(x + 26, y + 28, 5, 4), 0x334e66);
            }
        }
    }
}

pub fn air(f: &mut Frame, theme: Theme, millis: u128) {
    let phase = (millis / 180 % 127) as i32;
    if theme == Theme::Ember {
        for index in 0..5 {
            let rise = (phase + index * 7) % 25;
            let x = 194 + (index * 11 + rise / 3) % 21;
            f.fill(
                rect(x, 304 - rise, 1, 2),
                [0xed8d54, 0xfec37f][index as usize % 2],
            );
        }
        return;
    }
    let color = [
        0xe3aeae, 0x91aeb3, 0xc5a778, 0x8abac0, 0xd7b8a2, 0xf2ab77, 0x8ea9ba, 0xaab6dc, 0xf6a477,
        0xcbddea,
    ][theme.index()];
    for i in 0..7 {
        let x = 25 + (i * 53 + phase) % 365;
        let y = 78 + (i * 13 + phase / 2) % 27;
        let height = if theme == Theme::Rain { 3 } else { 1 };
        f.fill(
            rect(x, y, if theme == Theme::Snow { 1 } else { 2 }, height),
            color,
        );
    }
}

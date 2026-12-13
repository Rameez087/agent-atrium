use crate::art::{rect, Frame, Rect, HEIGHT, WIDTH};
use std::sync::OnceLock;

const FONT: &[u8] = include_bytes!("../assets/ui/type.bin");
const GLYPHS: usize = 224;
fn glyph(ch: char, size: usize) -> &'static [u8] {
    static OFFSETS: OnceLock<[usize; GLYPHS * 3]> = OnceLock::new();
    let offsets = OFFSETS.get_or_init(|| {
        let mut offset = 0;
        std::array::from_fn(|_| {
            let start = offset;
            offset += 5 + FONT[start + 1] as usize * FONT[start + 2] as usize;
            start
        })
    });
    let code = match ch as usize {
        n @ 32..=255 => n,
        _ => 63,
    };
    &FONT[offsets[size * GLYPHS + code - 32]..]
}

impl Frame {
    pub fn label(&mut self, x: i32, y: i32, width: i32, text: &str, color: u32) {
        self.typeset(rect(x, y, width, 12), text, color, false);
    }
    pub fn typeset(&mut self, area: Rect, text: &str, color: u32, large: bool) {
        let s = self.scale as i32;
        let size = if large { self.scale } else { self.scale - 1 };
        let mut pen = area.x * s;
        let baseline = area.y * s
            + if large {
                if s == 1 {
                    17
                } else {
                    32
                }
            } else {
                9 * s
            };
        let right = (area.x + area.w) * s;
        let stride = WIDTH * self.scale;
        for ch in text.chars() {
            let g = glyph(ch, size);
            let advance = g[0] as i32;
            if pen + advance > right {
                break;
            }
            let w = g[1] as usize;
            let h = g[2] as usize;
            let left = pen + g[3] as i32 - 64;
            let top = baseline + g[4] as i32 - 64;
            for dy in 0..h {
                let py = top + dy as i32;
                if !(0..HEIGHT as i32 * s).contains(&py) {
                    continue;
                }
                for dx in 0..w {
                    let alpha = g[5 + dy * w + dx] as u32;
                    let px = left + dx as i32;
                    if alpha == 0 || px < 0 || px >= right.min(stride as i32) {
                        continue;
                    }
                    let dest = &mut self.pixels[py as usize * stride + px as usize];
                    let blend = |shift: u32| {
                        ((((color >> shift) & 255) * alpha
                            + ((*dest >> shift) & 255) * (255 - alpha)
                            + 127)
                            / 255)
                            << shift
                    };
                    *dest = blend(16) | blend(8) | blend(0);
                }
            }
            pen += advance;
        }
    }

    pub fn rounded(&mut self, r: Rect, radius: i32, color: u32) {
        let radius = radius.min(r.h / 2).min(r.w / 2);
        for y in 0..r.h {
            let dy = (radius - y.min(r.h - 1 - y) - 1).max(0);
            let inset = radius - ((radius * radius - dy * dy) as f32).sqrt() as i32;
            self.fill(rect(r.x + inset, r.y + y, r.w - 2 * inset, 1), color);
        }
    }
}

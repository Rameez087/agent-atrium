// The room spans 390 × 277 logical units. Only the active backdrop is decoded.
use crate::{
    art::{rect, Frame, Theme, BG, WIDTH},
    model::{Agent, Status},
};

const H: usize = 554;
const SIDE: usize = 96;

pub fn background(theme: Theme) -> Option<&'static [u8]> {
    Some(match theme {
        Theme::Dojo => include_bytes!("../assets/paint/dojo.png"),
        Theme::Ember => include_bytes!("../assets/paint/ember.png"),
        Theme::Reef => include_bytes!("../assets/paint/reef.png"),
        _ => return None,
    })
}

fn decode(bytes: &[u8], output: &mut [u8]) {
    // All inputs are fixed build assets, validated by the asset test.
    let mut reader = png::Decoder::new(bytes).read_info().expect("embedded PNG");
    assert_eq!(reader.output_buffer_size(), output.len());
    reader.next_frame(output).expect("embedded artwork");
}

#[derive(Default)]
pub struct Gallery {
    current: Option<Theme>,
    backdrop: Vec<u8>,
    characters: Vec<Vec<u8>>,
}

impl Gallery {
    pub fn draw(&mut self, f: &mut Frame, theme: Theme, bytes: &[u8]) {
        let scale = f.scale;
        let stride = WIDTH * scale;
        let width = 390 * scale;
        let size = width * 277 * scale * 3;
        if self.current != Some(theme) || self.backdrop.len() != size {
            self.backdrop.resize(size, 0);
            if scale == 2 {
                decode(bytes, &mut self.backdrop);
            } else {
                // Downsample while decoding so compact mode never allocates the large surface.
                let mut reader = png::Decoder::new(bytes).read_info().expect("embedded room");
                for y in 0..H {
                    let row = reader.next_row().unwrap().unwrap();
                    if y % 2 == 0 {
                        let start = y / 2 * width * 3;
                        for (dest, pair) in self.backdrop[start..start + width * 3]
                            .chunks_exact_mut(3)
                            .zip(row.data().chunks_exact(6))
                        {
                            dest.copy_from_slice(&pair[..3]);
                        }
                    }
                }
            }
            self.current = Some(theme);
        }
        for (y, src) in self.backdrop.chunks_exact(width * 3).enumerate() {
            let offset = (69 * scale + y) * stride + 14 * scale;
            for (pixel, rgb) in f.pixels[offset..offset + width]
                .iter_mut()
                .zip(src.chunks_exact(3))
            {
                *pixel = u32::from_be_bytes([0, rgb[0], rgb[1], rgb[2]]);
            }
        }
    }

    fn character(&mut self, index: usize) -> &[u8] {
        const ART: [&[u8]; 6] = [
            include_bytes!("../assets/paint/agent-0.png"),
            include_bytes!("../assets/paint/agent-1.png"),
            include_bytes!("../assets/paint/agent-2.png"),
            include_bytes!("../assets/paint/agent-3.png"),
            include_bytes!("../assets/paint/agent-4.png"),
            include_bytes!("../assets/paint/agent-5.png"),
        ];
        self.characters.resize_with(ART.len(), Vec::new);
        let image = &mut self.characters[index];
        if image.is_empty() {
            image.resize(SIDE * SIDE * 4, 0);
            decode(ART[index], image);
        }
        image
    }

    pub fn agent(
        &mut self,
        f: &mut Frame,
        theme: Theme,
        agent: &Agent,
        center: (i32, i32),
        selected: bool,
        step: i32,
    ) {
        let seed = agent.id.bytes().fold(0usize, |hash, b| {
            hash.wrapping_mul(31).wrapping_add(b as usize)
        });
        let variant = match theme {
            Theme::Reef => seed % 3,
            Theme::Ember => 3 + seed % 2,
            _ => [5, 4, 5, 1][seed % 4],
        };
        let index = if agent.skin.accent().is_some() {
            (variant + agent.skin as usize) % 6
        } else {
            variant
        };
        let image = self.character(index);
        let (x, y) = center;
        let accent = agent.skin.accent().unwrap_or_else(|| agent.status.color());
        f.fill(rect(x - 12, y + 12, 24, 4), BG);
        f.fill(
            rect(x - 10, y + 13, 20, 2),
            if selected { 0xffffff } else { accent },
        );
        let scale = f.scale;
        let size = 32 * scale;
        for row in 0..size {
            let dst = ((y - 16 + step) as usize * scale + row) * WIDTH * scale
                + (x - 16) as usize * scale;
            let sy = row * SIDE / size;
            for (col, pixel) in f.pixels[dst..dst + size].iter_mut().enumerate() {
                let i = (sy * SIDE + col * SIDE / size) * 4;
                let alpha = image[i + 3] as u32;
                if alpha == 0 {
                    continue;
                }
                let blend = |channel: u8, shift: u32| {
                    let old = (*pixel >> shift) & 255;
                    ((channel as u32 * alpha + old * (255 - alpha) + 127) / 255) << shift
                };
                *pixel = blend(image[i], 16) | blend(image[i + 1], 8) | blend(image[i + 2], 0);
            }
        }
        if selected || agent.status.needs_attention() {
            f.box_fill(rect(x + 7, y - 17, 11, 11), accent, BG);
            f.text(
                x + 9,
                y - 15,
                match agent.status {
                    Status::Waiting => "?",
                    Status::Approval => "!",
                    Status::Failed => "X",
                    _ => "*",
                },
                accent,
                1,
            );
        }
    }
}

// Keep one continuous landscape behind the eight labeled seating areas.
pub const AREAS: [crate::art::Rect; 8] = [
    rect(122, 115, 164, 157),
    rect(291, 102, 109, 110),
    rect(18, 232, 99, 110),
    rect(122, 277, 164, 65),
    rect(291, 217, 109, 60),
    rect(291, 282, 109, 60),
    rect(18, 102, 99, 60),
    rect(18, 167, 99, 60),
];
pub const CAPACITY: [usize; 8] = [9, 4, 4, 3, 2, 2, 2, 2];
pub fn seat(zone: usize, n: usize) -> (i32, i32) {
    let area = AREAS[zone];
    let cols = if area.w > 110 { 3 } else { 2 };
    let rows = CAPACITY[zone] as i32 / cols;
    let i = n as i32;
    (
        area.x + (2 * (i % cols) + 1) * area.w / (2 * cols),
        area.y + 16 + (2 * (i / cols) + 1) * (area.h - 16) / (2 * rows) - 5,
    )
}

pub fn section(f: &mut Frame, status: Status, count: usize, active: bool) {
    let r = AREAS[status.zone()];
    let color = status.color();
    let line = if active { 0xffffff } else { color };
    f.fill(rect(r.x, r.y + 14, 1, r.h - 14), line);
    f.fill(rect(r.x + r.w - 1, r.y + 14, 1, r.h - 14), line);
    f.fill(rect(r.x, r.y + r.h - 1, r.w, 1), line);
    let (bg, fg) = if active { (color, BG) } else { (BG, color) };
    f.rounded(rect(r.x, r.y, r.w, 16), 4, bg);
    let title = match status {
        Status::Waiting => "Needs input",
        Status::Approval => "Approval",
        _ => status.label(),
    };
    f.label(r.x + 5, r.y + 2, r.w - 34, title, fg);
    f.label(r.x + r.w - 25, r.y + 2, 25, &count.to_string(), fg);
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn seats_and_assets_fit() {
        let mut seats = Vec::new();
        for (zone, count) in CAPACITY.iter().enumerate() {
            for i in 0..*count {
                let (x, y) = seat(zone, i);
                let area = AREAS[zone];
                assert!(!AREAS[..zone].iter().any(|a| a.overlaps(area)));
                let r = rect(x - 23, y - 17, 46, 43);
                assert!(
                    area.hit(r.x, r.y)
                        && r.y >= area.y + 16
                        && area.hit(r.x + r.w - 1, r.y + r.h - 1)
                );
                assert!(r.x >= 14 && r.x + r.w <= 404 && r.y >= 69 && r.y + r.h <= 346);
                assert!(seats.iter().all(|other| !r.overlaps(*other)));
                seats.push(r);
            }
        }
        let mut gallery = Gallery::default();
        let mut frame = Frame::scaled(2);
        for theme in [Theme::Dojo, Theme::Reef, Theme::Ember] {
            gallery.draw(&mut frame, theme, background(theme).unwrap());
        }
        for i in 0..6 {
            assert_eq!(gallery.character(i).len(), SIDE * SIDE * 4);
        }
    }
}

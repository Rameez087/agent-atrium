// The picker replaces the room panel. The roster remains available beside it.
use crate::art::{
    rect, room_background, Frame, Rect, Theme, BG, INK, LINE, MUTED, PANEL, PINK, WIDTH,
};

const THUMB_W: usize = 48;
const THUMB_H: usize = 29;
const COLS: usize = 2;

pub fn card(index: usize) -> Rect {
    rect(
        22 + (index % COLS) as i32 * 188,
        94 + (index / COLS) as i32 * 43,
        182,
        39,
    )
}

pub fn hit(x: i32, y: i32) -> Option<usize> {
    (0..Theme::ALL.len()).find(|&index| card(index).hit(x, y))
}

#[derive(Default)]
pub struct Picker {
    pub cursor: Option<usize>,
    previews: Vec<Vec<u32>>,
}

impl Picker {
    pub fn toggle(&mut self, room: Theme) {
        self.cursor = if self.cursor.is_some() {
            None
        } else {
            Some(room.index())
        };
    }

    pub fn move_focus(&mut self, delta: i32) {
        if let Some(index) = &mut self.cursor {
            *index = (*index as i32 + delta).rem_euclid(Theme::ALL.len() as i32) as usize;
        }
    }

    pub fn commit(&mut self) -> Option<Theme> {
        self.cursor.take().map(|index| Theme::ALL[index])
    }

    pub fn draw(&mut self, frame: &mut Frame, active: Theme) {
        if self.previews.is_empty() {
            let mut scene = Frame::new();
            for theme in Theme::ALL {
                scene.pixels.fill(BG);
                if let Some(bytes) = crate::paint::background(theme) {
                    crate::paint::Gallery::default().draw(&mut scene, theme, bytes);
                } else {
                    room_background(&mut scene, theme);
                    crate::rooms::landmarks(&mut scene, theme);
                }
                let mut preview = Vec::with_capacity(THUMB_W * THUMB_H);
                for row in 0..THUMB_H {
                    for column in 0..THUMB_W {
                        let x = 20 + column * 378 / THUMB_W;
                        let y = 75 + row * 271 / THUMB_H;
                        preview.push(scene.pixels[y * WIDTH + x]);
                    }
                }
                self.previews.push(preview);
            }
        }
        frame.box_fill(rect(14, 69, 390, 305), LINE, 0x1c1c28);
        frame.text(22, 79, "ROOMS", INK, 1);
        frame.text(75, 79, "Arrows  Enter  Esc", MUTED, 1);
        for (index, theme) in Theme::ALL.into_iter().enumerate() {
            let area = card(index);
            let focus = self.cursor == Some(index);
            let border = if focus {
                0xf7dcb5
            } else if theme == active {
                PINK
            } else {
                LINE
            };
            frame.box_fill(area, border, if focus { 0x383144 } else { PANEL });
            for row in 0..THUMB_H {
                for col in 0..THUMB_W {
                    frame.fill(
                        rect(area.x + 5 + col as i32, area.y + 6 + row as i32, 1, 1),
                        self.previews[index][row * THUMB_W + col],
                    );
                }
            }
            frame.text(area.x + 59, area.y + 10, theme.label(), INK, 1);
            if theme == active {
                frame.text(area.x + 59, area.y + 23, "Current", PINK, 1);
            } else {
                frame.text(area.x + 59, area.y + 23, theme.sound(), MUTED, 1);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn room_cards_have_no_overlap_and_fit_their_labels() {
        for (index, theme) in Theme::ALL.into_iter().enumerate() {
            let r = card(index);
            assert!(r.x >= 14 && r.x + r.w <= 404 && r.y >= 69 && r.y + r.h <= 354);
            assert!(theme.label().chars().count() * 8 <= (r.w - 63) as usize);
            assert!(theme.sound().chars().count() * 8 <= (r.w - 63) as usize);
            assert_eq!(hit(r.x + 1, r.y + 1), Some(index));
            for other in (index + 1)..Theme::ALL.len() {
                let next = card(other);
                assert!(r.x + r.w <= next.x || r.y + r.h <= next.y);
            }
        }
    }
}

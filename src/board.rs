use crate::{
    art::{self, rect, Frame, Theme, BG, HEIGHT, INK, LINE, MUTED, PANEL, PINK, WIDTH, ZONES},
    atmosphere::{Playback, Preset},
    discovery::Discovery,
    model::{self, Agent, Status},
    paint,
    room_picker::{self, Picker},
    skins,
};
use minifb::{Key, KeyRepeat, MouseButton, MouseMode, Window, WindowOptions};
use std::{
    collections::HashMap,
    error::Error,
    io,
    path::Path,
    time::{Duration, Instant},
};

const PAGE: usize = 7;
const ROW_HEIGHT: i32 = 26;
const ROSTER_ROWS: art::Rect = rect(419, 126, 199, PAGE as i32 * ROW_HEIGHT);
const ROOMS: art::Rect = rect(172, 12, 127, 43);
const AMBIENCE: art::Rect = rect(305, 12, 114, 43);
const MUTE: art::Rect = rect(425, 12, 47, 43);
const VOLUME: art::Rect = rect(476, 27, 89, 25);
const SEATS: [usize; Status::COUNT] = [12, 4, 9, 4, 4, 4, 3, 3];
#[cfg(windows)]
const FULLSCREEN_BUTTON: art::Rect = rect(576, 12, 50, 43);
#[cfg(windows)]
const SKIN_BUTTON: art::Rect = rect(419, 366, 133, 14);
#[cfg(windows)]
const LINK_BUTTON: art::Rect = rect(555, 366, 63, 14);
#[cfg(not(windows))]
const SKIN_BUTTON: art::Rect = rect(419, 366, 199, 14);
const FILTERS: [Option<Status>; Status::COUNT + 1] = [
    None,
    Some(Status::Waiting),
    Some(Status::Approval),
    Some(Status::Working),
    Some(Status::Idle),
    Some(Status::Done),
    Some(Status::Failed),
    Some(Status::Interrupted),
    Some(Status::Closed),
];

pub fn source(dir: &Path, demo: Option<u16>, discovered: &mut Discovery) -> io::Result<Vec<Agent>> {
    match demo {
        Some(count) => Ok(model::demo(count.into())),
        None => {
            let mut agents = discovered.merge(model::load(dir)?);
            skins::apply(dir, &mut agents);
            Ok(agents)
        }
    }
}

#[cfg(any(windows, test))]
fn scene_cursor(point: (f32, f32), window: (usize, usize)) -> Option<(i32, i32)> {
    let (width, height) = (window.0 as f32, window.1 as f32);
    if width == 0.0 || height == 0.0 {
        return None;
    }
    let (scene_width, scene_height) = if width / height < WIDTH as f32 / HEIGHT as f32 {
        (width, (width / (WIDTH as f32 / HEIGHT as f32)).floor())
    } else {
        ((height * (WIDTH as f32 / HEIGHT as f32)).floor(), height)
    };
    let x = point.0 - ((width - scene_width) / 2.0).floor();
    let y = point.1 - ((height - scene_height) / 2.0).floor();
    if x < 0.0 || y < 0.0 || x >= scene_width || y >= scene_height {
        return None;
    }
    Some((
        (x * WIDTH as f32 / scene_width) as i32,
        (y * HEIGHT as f32 / scene_height) as i32,
    ))
}

type Point = (i32, i32);
const CENTER_AISLE: i32 = 202;
const CROSS_AISLE: i32 = 213;

#[derive(Clone, Copy)]
struct Motion {
    route: [Point; 6],
    since: Instant,
}

impl Motion {
    fn new(start: Point, end: Point, since: Instant) -> Self {
        fn aisle(x: i32) -> i32 {
            match x {
                ..=121 => 117,
                122..=278 => CENTER_AISLE,
                _ => 286,
            }
        }

        if start == end {
            return Self {
                route: [end; 6],
                since,
            };
        }

        let from = aisle(start.0);
        let to = aisle(end.0);
        let crossing = if from == to { end.1 } else { CROSS_AISLE };
        Self {
            route: [
                start,
                (from, start.1),
                (from, crossing),
                (to, crossing),
                (to, end.1),
                end,
            ],
            since,
        }
    }

    fn end(self) -> Point {
        self.route[5]
    }

    fn point(self, now: Instant) -> (Point, i32, bool) {
        let elapsed = now.saturating_duration_since(self.since).as_millis();
        let mut distance = (elapsed / 6).min(i32::MAX as u128) as i32;
        for pair in self.route.windows(2) {
            let (x, y) = pair[0];
            let dx = pair[1].0 - x;
            let dy = pair[1].1 - y;
            let length = dx.abs() + dy.abs();
            if distance < length {
                let step = (elapsed / 95 % 3) as i32 - 1;
                return (
                    (x + dx.signum() * distance, y + dy.signum() * distance),
                    step,
                    true,
                );
            }
            distance -= length;
        }
        (self.end(), 0, false)
    }
}

fn sound_row(index: usize) -> art::Rect {
    rect(22, 94 + index as i32 * 25, 374, 22)
}

#[cfg(any(windows, test))]
fn terminal_owner<'a>(agent: &'a Agent, agents: &'a [Agent]) -> &'a Agent {
    agent
        .parent
        .as_ref()
        .and_then(|id| agents.iter().find(|a| &a.id == id))
        .unwrap_or(agent)
}

pub struct View {
    theme: Theme,
    still: bool,
    selected: Option<String>,
    pointer: Option<Point>,
    filter: usize,
    page: usize,
    search: String,
    searching: bool,
    motions: HashMap<String, Motion>,
    hit_sprites: Vec<(art::Rect, String)>,
    rows: Vec<String>,
    pages: usize,
    started: Instant,
    picker: Picker,
    sound: Preset,
    sound_cursor: Option<usize>,
    volume: u8,
    last_volume: u8,
    #[cfg(windows)]
    selected_linked: bool,
    gallery: paint::Gallery,
    scenery: Option<(Theme, Frame)>,
}

impl View {
    pub fn new(theme: Theme, still: bool) -> Self {
        Self {
            theme,
            still,
            selected: None,
            pointer: None,
            filter: 0,
            page: 0,
            search: String::new(),
            searching: false,
            motions: HashMap::new(),
            hit_sprites: Vec::new(),
            rows: Vec::new(),
            pages: 1,
            started: Instant::now(),
            picker: Picker::default(),
            sound: Preset::Room,
            sound_cursor: None,
            volume: 0,
            last_volume: 35,
            #[cfg(windows)]
            selected_linked: false,
            gallery: paint::Gallery::default(),
            scenery: None,
        }
    }

    fn cycle_filter(&mut self) {
        self.filter = (self.filter + 1) % FILTERS.len();
        self.page = 0;
    }

    fn matches(&self, agent: &Agent) -> bool {
        FILTERS[self.filter].is_none_or(|status| agent.status == status)
            && (self.search.is_empty()
                || agent.name.to_lowercase().contains(&self.search)
                || agent.id.to_lowercase().contains(&self.search))
    }

    fn page_by(&mut self, next: bool) {
        self.page = if next {
            (self.page + 1).min(self.pages - 1)
        } else {
            self.page.saturating_sub(1)
        };
    }

    fn select_row(&mut self, next: bool) {
        let Some(first) = self.rows.first() else {
            return;
        };
        let current = self
            .selected
            .as_ref()
            .and_then(|id| self.rows.iter().position(|row| id == row));
        let id = current.map_or(first, |i| {
            &self.rows[if next {
                (i + 1).min(self.rows.len() - 1)
            } else {
                i.saturating_sub(1)
            }]
        });
        self.selected = Some(id.clone());
    }

    fn cycle_skin(&self, agents: &mut [Agent], dir: &Path, demo: bool) -> io::Result<()> {
        if let Some(agent) = agents.iter_mut().find(|a| self.is_selected(a)) {
            let skin = agent.skin.next();
            if !demo {
                skins::save(dir, agent, skin)?;
            }
            agent.skin = skin;
        }
        Ok(())
    }

    fn target_at(&self, x: i32, y: i32) -> Option<&str> {
        if ROSTER_ROWS.hit(x, y) {
            self.rows
                .get(((y - ROSTER_ROWS.y) / ROW_HEIGHT) as usize)
                .map(String::as_str)
        } else {
            self.hit_sprites
                .iter()
                .rev()
                .find(|(r, _)| r.hit(x, y))
                .map(|(_, id)| id.as_str())
        }
    }

    fn click(&mut self, x: i32, y: i32) {
        if MUTE.hit(x, y) {
            self.toggle_sound();
        } else if VOLUME.hit(x, y) {
            self.drag_volume(x);
        } else if ROOMS.hit(x, y) {
            self.toggle_rooms();
        } else if AMBIENCE.hit(x, y) {
            self.toggle_sound_menu();
        } else if self.sound_cursor.is_some() && rect(14, 69, 390, 305).hit(x, y) {
            if let Some(index) = (0..Preset::ALL.len()).find(|i| sound_row(*i).hit(x, y)) {
                self.select_sound(index);
            }
            return;
        } else if self.picker.cursor.is_some() && rect(14, 69, 390, 305).hit(x, y) {
            if let Some(index) = room_picker::hit(x, y) {
                self.picker.cursor = Some(index);
                self.select_room();
            }
            return;
        } else if let Some(index) = FILTERS.iter().position(|status| {
            status.is_some_and(|state| {
                let area = if paint::background(self.theme).is_some() {
                    paint::AREAS[state.zone()]
                } else {
                    ZONES[state.zone()]
                };
                rect(area.x, area.y, area.w, 16).hit(x, y)
            })
        }) {
            self.filter = if self.filter == index { 0 } else { index };
            self.page = 0;
            self.search.clear();
        } else if rect(515, 75, 101, 20).hit(x, y) {
            self.cycle_filter();
        } else if rect(419, 100, 199, 21).hit(x, y) {
            self.searching = true;
            return;
        } else if rect(418, 310, 36, 17).hit(x, y) {
            self.page_by(false);
        } else if rect(584, 310, 34, 17).hit(x, y) {
            self.page_by(true);
        } else if let Some(id) = self.target_at(x, y) {
            self.selected = Some(id.to_owned());
        }
        self.searching = false;
    }

    fn toggle_rooms(&mut self) {
        self.sound_cursor = None;
        self.picker.toggle(self.theme);
    }

    fn toggle_sound_menu(&mut self) {
        self.picker.cursor = None;
        self.sound_cursor = match self.sound_cursor {
            Some(_) => None,
            None => Preset::ALL.iter().position(|preset| *preset == self.sound),
        };
    }

    fn select_sound(&mut self, index: usize) {
        self.sound = Preset::ALL[index];
        self.sound_cursor = None;
        if self.volume == 0 {
            self.volume = self.last_volume;
        }
    }

    fn toggle_sound(&mut self) {
        self.volume = if self.volume == 0 {
            self.last_volume
        } else {
            0
        };
    }

    fn drag_volume(&mut self, x: i32) {
        let width = VOLUME.w - 1;
        self.set_volume((((x - VOLUME.x).clamp(0, width) * 100 + width / 2) / width) as u8);
    }

    fn change_volume(&mut self, up: bool) {
        self.set_volume(if up {
            self.volume.saturating_add(5)
        } else {
            self.volume.saturating_sub(5)
        });
    }
    fn set_volume(&mut self, value: u8) {
        self.volume = value.min(100);
        if self.volume > 0 {
            self.last_volume = self.volume;
        }
    }

    fn select_room(&mut self) {
        if let Some(theme) = self.picker.commit() {
            self.theme = theme;
        }
    }

    fn draw_room(&mut self, frame: &mut Frame, agents: &[Agent]) {
        if let Some(focus) = self.sound_cursor {
            self.hit_sprites.clear();
            frame.box_fill(rect(14, 69, 390, 305), LINE, PANEL);
            frame.text(22, 79, "SOUND", INK, 1);
            for (index, preset) in Preset::ALL.into_iter().enumerate() {
                let row = sound_row(index);
                let active = self.sound == preset;
                frame.box_fill(row, if focus == index { PINK } else { LINE }, BG);
                if active {
                    frame.text(row.x + 6, row.y + 8, "*", PINK, 1);
                }
                frame.text(row.x + 19, row.y + 8, preset.label(), INK, 1);
                frame.text(
                    row.x + 159,
                    row.y + 8,
                    &clip(preset.description(), 26),
                    MUTED,
                    1,
                );
            }
            frame.text(
                22,
                354,
                "Up/Down  Enter to play  V mute  [ ] level",
                MUTED,
                1,
            );
            return;
        }
        if self.picker.cursor.is_some() {
            self.hit_sprites.clear();
            self.picker.draw(frame, self.theme);
            return;
        }
        if let Some(bytes) = paint::background(self.theme) {
            self.scenery = None;
            self.gallery.draw(frame, self.theme, bytes);
            self.draw_agents(frame, agents);
            return;
        }
        self.gallery = paint::Gallery::default();
        let (theme, room) = self.scenery.get_or_insert_with(|| {
            let mut room = Frame::new();
            art::room_background(&mut room, self.theme);
            crate::rooms::landmarks(&mut room, self.theme);
            (self.theme, room)
        });
        if *theme != self.theme {
            art::room_background(room, self.theme);
            crate::rooms::landmarks(room, self.theme);
            *theme = self.theme;
        }
        for y in 69..374 {
            let start = y * WIDTH + 14;
            if frame.scale == 1 {
                frame.pixels[start..start + 390].copy_from_slice(&room.pixels[start..start + 390]);
            } else {
                let dst = (y * 2 * WIDTH + 14) * 2;
                for (pair, color) in frame.pixels[dst..dst + 780]
                    .chunks_exact_mut(2)
                    .zip(&room.pixels[start..start + 390])
                {
                    pair.fill(*color);
                }
                frame.pixels.copy_within(dst..dst + 780, dst + WIDTH * 2);
            }
        }
        if !self.still {
            crate::rooms::air(frame, self.theme, self.started.elapsed().as_millis());
        }
        self.draw_agents(frame, agents);
    }

    pub fn draw(&mut self, f: &mut Frame, agents: &[Agent], demo: bool, error: Option<&str>) {
        f.pixels.fill(BG);
        f.rounded(rect(14, 16, 30, 34), 9, 0x354840);
        for (dx, dy) in [(0, -6), (-6, -1), (6, -1), (-4, 5), (4, 5)] {
            f.disc(29 + dx, 33 + dy, 4, 0xa7d5bc);
        }
        f.disc(29, 33, 3, PINK);
        f.typeset(rect(51, 15, 119, 22), "Agent Atrium", INK, true);
        f.disc(54, 43, 2, if demo { PINK } else { 0x8fdbc2 });
        f.label(
            61,
            37,
            108,
            if demo {
                "Demo sessions"
            } else {
                "Live sessions"
            },
            MUTED,
        );
        for (area, title, value) in [
            (ROOMS, "Room   ·   T", self.theme.label()),
            (
                AMBIENCE,
                "Sound   ·   A",
                self.sound.resolve(self.theme).label(),
            ),
        ] {
            f.rounded(area, 7, PANEL);
            f.label(area.x + 10, area.y + 7, area.w - 20, title, MUTED);
            f.label(area.x + 10, area.y + 23, area.w - 18, value, INK);
            for i in 0..4 {
                f.fill(rect(area.x + area.w - 16 + i, area.y + 10 + i, 1, 1), PINK);
                f.fill(rect(area.x + area.w - 10 - i, area.y + 10 + i, 1, 1), PINK);
            }
        }
        f.rounded(rect(425, 12, 145, 43), 7, PANEL);
        f.rounded(rect(430, 17, 39, 33), 6, 0x334047);
        f.label(
            434,
            27,
            36,
            if self.volume == 0 { "Play" } else { "Mute" },
            INK,
        );
        f.label(476, 17, 52, "Volume", MUTED);
        f.label(533, 17, 36, &format!("{}%", self.volume), PINK);
        let width = (VOLUME.w - 1) * self.volume as i32 / 100;
        f.rounded(rect(VOLUME.x, 37, VOLUME.w, 4), 2, LINE);
        f.fill(rect(VOLUME.x, 37, width, 4), PINK);
        f.disc(VOLUME.x + width, 39, 5, INK);
        #[cfg(windows)]
        {
            f.rounded(FULLSCREEN_BUTTON, 7, PANEL);
            f.label(591, 19, 32, "F11", PINK);
            f.label(581, 35, 43, "Full size", INK);
        }
        f.fill(rect(14, 61, 612, 1), LINE);
        self.draw_room(f, agents);
        self.draw_roster(f, agents, demo);
        if let Some(message) = error {
            f.text(15, 385, &clip(message, 75), Status::Failed.color(), 1);
        } else if agents.is_empty() {
            f.text(15, 385, "Watching for local Claude Code sessions", MUTED, 1);
        } else {
            f.text(
                15,
                385,
                "V   Mute       [  ]   Volume       S   Skin       /   Search       F   Filter       M   Motion",
                MUTED,
                1,
            );
        }
    }

    fn draw_agents(&mut self, f: &mut Frame, agents: &[Agent]) {
        let now = Instant::now();
        let mut groups: [Vec<&Agent>; Status::COUNT] = std::array::from_fn(|_| Vec::new());
        for agent in agents {
            groups[agent.status.zone()].push(agent);
        }
        let old_motions = std::mem::take(&mut self.motions);
        let mut display = Vec::new();
        self.hit_sprites.clear();

        let painted = paint::background(self.theme).is_some();
        for (zone, group) in groups.into_iter().enumerate() {
            let r = ZONES[zone];
            let seats = if painted {
                paint::CAPACITY[zone]
            } else {
                SEATS[zone]
            };
            let mut visible: Vec<_> = group.iter().copied().take(seats).collect();
            if let Some(selected) = group.iter().skip(seats).find(|a| self.is_selected(a)) {
                visible[seats - 1] = selected;
            }
            let count = group.len();

            let status = *FILTERS.iter().flatten().find(|s| s.zone() == zone).unwrap();
            let active = FILTERS[self.filter] == Some(status);
            if painted {
                paint::section(f, status, count, active);
            } else {
                let (bg, fg) = if active {
                    (status.color(), BG)
                } else {
                    (BG, status.color())
                };
                f.fill(rect(r.x, r.y, r.w, 14), bg);
                f.fill(rect(r.x, r.y + 14, r.w, 2), status.color());
                f.label(r.x + 3, r.y + 1, r.w - 28, status.label(), fg);
                f.label(r.x + r.w - 24, r.y + 1, 24, &count.to_string(), fg);
            }
            for (seat, agent) in visible.into_iter().enumerate() {
                let end = if painted {
                    paint::seat(zone, seat)
                } else {
                    location(zone, seat)
                };
                let motion = match old_motions.get(&agent.id) {
                    _ if self.still => Motion::new(end, end, now),
                    Some(old) if old.end() == end => *old,
                    Some(old) => Motion::new(old.point(now).0, end, now),
                    None => Motion::new(end, end, now),
                };
                self.motions.insert(agent.id.clone(), motion);
                let ((x, y), step, moving) = if self.still {
                    (end, 0, false)
                } else {
                    motion.point(now)
                };
                let shift = if !painted && !self.still && !moving && agent.status == Status::Idle {
                    let tick = self.started.elapsed().as_millis() as usize / 350;
                    [0, 1, 3, 4, 3, 1][(tick + seat) % 6]
                } else {
                    0
                };
                display.push((x + shift, y, step, agent, moving));
            }
        }
        // Keep status labels and settled sprites readable during crossing animations.
        display.sort_by_key(|&(_, y, _, agent, moving)| (moving, !self.is_selected(agent), y));
        for (x, y, step, agent, moving) in display {
            if painted {
                let bounds = if moving {
                    rect(x - 16, y - 17, 34, 34)
                } else {
                    rect(x - 23, y - 17, 46, 43)
                };
                if moving
                    && paint::AREAS
                        .iter()
                        .any(|a| rect(a.x, a.y, a.w, 16).overlaps(bounds))
                {
                    continue;
                }
                if moving
                    && self
                        .hit_sprites
                        .iter()
                        .any(|(other, _)| other.overlaps(bounds))
                {
                    continue;
                }
                let selected = self.is_selected(agent);
                self.gallery
                    .agent(f, self.theme, agent, (x, y), selected, step);
                if !moving {
                    let (bg, fg) = if selected {
                        (INK, BG)
                    } else {
                        (BG, agent.status.color())
                    };
                    f.rounded(rect(x - 23, y + 14, 46, 12), 3, bg);
                    f.label(x - 21, y + 14, 42, &agent.name, fg);
                }
                self.hit_sprites.push((bounds, agent.id.clone()));
                continue;
            }
            let bounds = sprite_bounds(x, y);
            if moving
                && (ZONES
                    .iter()
                    .any(|area| rect(area.x, area.y, area.w, 16).overlaps(bounds))
                    || self
                        .hit_sprites
                        .iter()
                        .any(|(other, _)| other.overlaps(bounds)))
            {
                continue;
            }
            let seed = agent.id.bytes().fold(0_usize, |hash, b| {
                hash.wrapping_mul(31).wrapping_add(b as usize)
            });
            art::sprite(
                f,
                self.theme,
                x,
                y,
                seed,
                agent.status,
                self.is_selected(agent),
                step,
                !moving && agent.status == Status::Working,
                agent.skin,
            );
            self.hit_sprites.push((bounds, agent.id.clone()));
        }
        let hover = self.pointer.and_then(|(x, y)| self.target_at(x, y));
        if painted || hover.is_some() {
            f.rounded(rect(14, 349, 390, 26), 5, PANEL);
            if let Some(agent) = agents.iter().find(|a| hover == Some(a.id.as_str())) {
                f.label(
                    21,
                    350,
                    376,
                    &format!("{}   ·   {}", agent.status.label(), agent.name),
                    agent.status.color(),
                );
                f.label(21, 362, 376, &agent.detail, INK);
            } else {
                f.label(
                    21,
                    356,
                    376,
                    "Click a heading to filter or reset. Hover over an agent for details.",
                    MUTED,
                );
            }
        }
        if !painted && !self.still && self.theme == Theme::Dojo {
            let tick = self.started.elapsed().as_millis() as i32 / 150;
            for (i, (px, py)) in [(44, 147), (86, 176), (43, 203)].into_iter().enumerate() {
                let drift = (tick + i as i32 * 9) % 24;
                f.fill(rect(px + drift, py + drift / 2, 2, 1), PINK);
            }
        }
    }

    fn is_selected(&self, agent: &Agent) -> bool {
        self.selected.as_deref() == Some(&agent.id)
    }

    fn draw_roster(&mut self, f: &mut Frame, agents: &[Agent], _demo: bool) {
        f.rounded(rect(413, 69, 213, 313), 8, PANEL);
        f.text(421, 82, &format!("Agents   {}", agents.len()), INK, 1);
        f.rounded(rect(515, 75, 101, 20), 5, 0x334047);
        let label = FILTERS[self.filter].map_or("All", Status::label);
        f.label(524, 79, 76, label, INK);
        f.text(603, 82, ">", PINK, 1);
        f.box_fill(
            rect(419, 100, 199, 21),
            if self.searching { PINK } else { LINE },
            BG,
        );
        let search = if self.search.is_empty() {
            if self.searching {
                "Type a name..."
            } else {
                "/ Search agents"
            }
        } else {
            &self.search
        };
        f.label(425, 105, 186, &clip(search, 23), MUTED);

        let mut roster: Vec<_> = agents.iter().filter(|agent| self.matches(agent)).collect();
        roster.sort_by(|a, b| {
            priority(a.status)
                .cmp(&priority(b.status))
                .then_with(|| b.updated.cmp(&a.updated))
                .then_with(|| a.id.cmp(&b.id))
        });
        self.pages = roster.len().div_ceil(PAGE).max(1);
        self.page = self.page.min(self.pages - 1);
        self.rows.clear();
        for (row, agent) in roster.iter().skip(self.page * PAGE).take(PAGE).enumerate() {
            let y = ROSTER_ROWS.y + row as i32 * ROW_HEIGHT;
            let selected = self.is_selected(agent);
            f.fill(
                rect(419, y, 199, ROW_HEIGHT - 1),
                if selected {
                    0x485046
                } else if row % 2 == 0 {
                    0x252e37
                } else {
                    PANEL
                },
            );
            f.disc(426, y + 7, 2, agent.status.color());
            if agent.skin.accent().is_some() {
                agent.skin.marker(f, 434, y + 4, 1);
            }
            let caption = if agent.parent.is_some() {
                format!("> {}", agent.name)
            } else {
                agent.name.clone()
            };
            let name_x = if agent.skin.accent().is_some() {
                446
            } else {
                433
            };
            let status_x = 565;
            f.label(name_x, y + 2, status_x - name_x - 4, &caption, INK);
            f.text(
                status_x,
                y + 4,
                agent.status.label(),
                agent.status.color(),
                1,
            );
            f.label(433, y + 12, 181, &agent.detail, MUTED);
            self.rows.push(agent.id.clone());
        }
        if self.rows.is_empty() {
            f.text(
                426,
                136,
                if agents.is_empty() {
                    "No agents yet"
                } else {
                    "No matching agents"
                },
                MUTED,
                1,
            );
        }
        f.rounded(rect(419, 310, 35, 17), 5, 0x334047);
        f.rounded(rect(584, 310, 34, 17), 5, 0x334047);
        f.text(432, 315, "<", if self.page > 0 { INK } else { MUTED }, 1);
        f.text(
            597,
            315,
            ">",
            if self.page + 1 < self.pages {
                INK
            } else {
                MUTED
            },
            1,
        );
        f.text(
            500,
            315,
            &format!("{} / {}", self.page + 1, self.pages),
            MUTED,
            1,
        );
        f.rounded(rect(419, 332, 199, 34), 5, BG);

        if let Some(agent) = agents.iter().find(|a| self.is_selected(a)) {
            let headline = if let Some(parent) = &agent.parent {
                let parent_name = agents
                    .iter()
                    .find(|a| &a.id == parent)
                    .map_or(parent.as_str(), |a| &a.name);
                format!("{} > {}", parent_name, agent.name)
            } else {
                agent.name.clone()
            };
            let (title, more_title) = wrap(&headline, 23);
            f.text(425, 336, &title, agent.status.color(), 1);
            let (first, rest) = wrap(&agent.detail, 23);
            if more_title.is_empty() {
                f.text(425, 346, &first, INK, 1);
                f.text(425, 356, &clip(rest, 23), INK, 1);
            } else {
                f.text(425, 346, &clip(more_title, 23), agent.status.color(), 1);
                f.text(425, 356, &clip(&agent.detail, 23), INK, 1);
            }
            f.box_fill(SKIN_BUTTON, LINE, BG);
            #[cfg(windows)]
            if !_demo {
                f.box_fill(LINK_BUTTON, LINE, BG);
                f.label(
                    560,
                    367,
                    56,
                    if self.selected_linked {
                        "Linked · L"
                    } else {
                        "Link · L"
                    },
                    if self.selected_linked {
                        0x8fdbc2
                    } else {
                        MUTED
                    },
                );
            }
            f.text(425, 370, &format!("S {} >", agent.skin.label()), PINK, 1);
        } else {
            f.label(426, 342, 185, "Select an agent for details", MUTED);
        }
    }
}

fn priority(status: Status) -> usize {
    match status {
        Status::Waiting => 0,
        Status::Approval => 1,
        Status::Failed => 2,
        Status::Working => 3,
        Status::Interrupted => 4,
        Status::Idle => 5,
        Status::Done => 6,
        Status::Closed => 7,
    }
}

fn sprite_bounds(x: i32, y: i32) -> art::Rect {
    rect(x - 10, y - 15, 21, 28)
}

fn location(zone: usize, seat: usize) -> Point {
    let index = seat as i32;
    match zone {
        0 => (
            [137, 158, 179, 223, 244, 265][seat % 6],
            183 + index / 6 * 69,
        ),
        1 => (304 + index % 4 * 24, 148),
        2 => (40 + index % 3 * 25, 255 + index / 3 * 31),
        3 => (304 + index % 4 * 24, 277),
        4 => (304 + index % 4 * 24, 214),
        5 => (304 + index % 4 * 24, 327),
        6 => (39 + index * 25, 147),
        _ => (39 + index * 25, 201),
    }
}

fn clip(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.into();
    }
    let mut result: String = text.chars().take(max.saturating_sub(3)).collect();
    result.push_str("...");
    result
}

fn wrap(text: &str, width: usize) -> (String, &str) {
    let Some((cut, _)) = text.char_indices().nth(width) else {
        return (text.into(), "");
    };
    let point = text[..cut].rfind(' ').filter(|pos| *pos > 0).unwrap_or(cut);
    (text[..point].into(), text[point..].trim_start())
}

fn key_char(key: Key) -> Option<char> {
    const KEYS: [Key; 26] = [
        Key::A,
        Key::B,
        Key::C,
        Key::D,
        Key::E,
        Key::F,
        Key::G,
        Key::H,
        Key::I,
        Key::J,
        Key::K,
        Key::L,
        Key::M,
        Key::N,
        Key::O,
        Key::P,
        Key::Q,
        Key::R,
        Key::S,
        Key::T,
        Key::U,
        Key::V,
        Key::W,
        Key::X,
        Key::Y,
        Key::Z,
    ];
    const DIGITS: [Key; 10] = [
        Key::Key0,
        Key::Key1,
        Key::Key2,
        Key::Key3,
        Key::Key4,
        Key::Key5,
        Key::Key6,
        Key::Key7,
        Key::Key8,
        Key::Key9,
    ];
    if let Some(i) = KEYS.iter().position(|k| *k == key) {
        return Some((b'a' + i as u8) as char);
    }
    if let Some(i) = DIGITS.iter().position(|k| *k == key) {
        return Some((b'0' + i as u8) as char);
    }
    match key {
        Key::Space => Some(' '),
        Key::Minus => Some('-'),
        _ => None,
    }
}

pub fn desktop(
    dir: &Path,
    theme: Theme,
    demo: Option<u16>,
    compact: bool,
    still: bool,
) -> Result<(), Box<dyn Error>> {
    let scale = if compact { 1 } else { 2 };
    let mut window = Window::new(
        "Agent Atrium",
        WIDTH * scale,
        HEIGHT * scale,
        WindowOptions {
            #[cfg(windows)]
            resize: true,
            #[cfg(windows)]
            scale_mode: minifb::ScaleMode::AspectRatioStretch,
            ..WindowOptions::default()
        },
    )?;
    #[cfg(windows)]
    if let Ok(exe) = std::env::current_exe() {
        use std::os::windows::ffi::OsStrExt;
        let icon = exe.with_file_name("AgentCommons.ico");
        if icon.is_file() {
            let path: Vec<u16> = icon
                .as_os_str()
                .encode_wide()
                .chain(std::iter::once(0))
                .collect();
            window.set_icon(minifb::Icon::Path(path.as_ptr()));
        }
    }
    window.set_target_fps(12);
    let mut f = Frame::scaled(scale);
    let mut view = View::new(theme, still);
    let mut sound = Playback::default();
    let mut last_sound = (Preset::Room.resolve(theme), 0);
    let mut sound_problem = None;
    #[cfg(windows)]
    let mut fullscreen = crate::fullscreen::Fullscreen::default();
    #[cfg(windows)]
    let mut terminals = crate::terminal_window::Terminals::open(dir);
    #[cfg(windows)]
    let mut last_click: Option<(String, Instant)> = None;
    #[cfg(windows)]
    let mut terminal_message: Option<(String, Instant)> = None;
    let mut agents = Vec::new();
    let mut discovered = Discovery::local();
    let mut previous_mouse = false;
    let mut dragging = false;
    let mut read_at = Instant::now();
    let mut loaded_demo = false;
    let mut issue = None;
    let mut last_attention = None;
    let mut skin_issue = None;
    #[cfg(windows)]
    let mut window_issue = None;
    while window.is_open() {
        if !loaded_demo && Instant::now() >= read_at {
            match source(dir, demo, &mut discovered) {
                Ok(state) => {
                    agents = state;
                    loaded_demo = demo.is_some();
                    issue = None;
                }
                Err(error) => issue = Some(format!("State directory: {error}")),
            }
            read_at =
                Instant::now() + Duration::from_millis(if demo.is_some() { 5000 } else { 400 });
            let attention = agents.iter().filter(|a| a.status.needs_attention()).count();
            if last_attention != Some(attention) {
                window.set_title(&if attention == 0 {
                    "Agent Atrium".into()
                } else {
                    format!("Agent Atrium | {attention} need attention")
                });
                last_attention = Some(attention);
            }
        }
        let mouse = window.get_mouse_down(MouseButton::Left);
        if !mouse {
            dragging = false;
        }
        #[cfg(windows)]
        let cursor = window
            .get_unscaled_mouse_pos(MouseMode::Discard)
            .and_then(|point| scene_cursor(point, window.get_size()));
        #[cfg(not(windows))]
        let cursor = window
            .get_mouse_pos(MouseMode::Discard)
            .map(|(x, y)| (x as i32 / scale as i32, y as i32 / scale as i32));
        view.pointer = cursor;
        if mouse && (!previous_mouse || dragging) {
            if let Some((x, y)) = cursor {
                if dragging || VOLUME.hit(x, y) {
                    dragging = true;
                    view.searching = false;
                    view.drag_volume(x);
                } else {
                    #[cfg(windows)]
                    if FULLSCREEN_BUTTON.hit(x, y) {
                        window_issue = (!fullscreen.toggle(&window))
                            .then_some("Could not change fullscreen mode");
                        previous_mouse = mouse;
                        continue;
                    }
                    #[cfg(windows)]
                    if demo.is_none() {
                        if LINK_BUTTON.hit(x, y) {
                            if let Some(id) = view.selected.as_deref() {
                                terminals.begin_link(
                                    agents
                                        .iter()
                                        .find(|agent| agent.id == id)
                                        .map(|agent| terminal_owner(agent, &agents))
                                        .map(|owner| owner.session.as_deref().unwrap_or(&owner.id))
                                        .unwrap_or(id),
                                );
                            }
                        } else if let Some(id) = view.target_at(x, y) {
                            let now = Instant::now();
                            if last_click.as_ref().is_some_and(|(previous, when)| {
                                previous == id
                                    && now.duration_since(*when) <= Duration::from_millis(500)
                            }) {
                                last_click = None;
                                if let Some(agent) = agents.iter().find(|agent| agent.id == id) {
                                    let agent = terminal_owner(agent, &agents);
                                    let unique_name = agents
                                        .iter()
                                        .filter(|other| {
                                            other.parent.is_none()
                                                && other.status != Status::Closed
                                                && crate::tab_title::matches(
                                                    &other.name,
                                                    &agent.name,
                                                )
                                        })
                                        .take(2)
                                        .count()
                                        == 1;
                                    terminal_message = terminals
                                        .focus(
                                            agent.session.as_deref().unwrap_or(id),
                                            if unique_name { &agent.name } else { "" },
                                            &discovered,
                                        )
                                        .err()
                                        .map(|message| {
                                            (message.into(), now + Duration::from_secs(10))
                                        });
                                }
                            } else {
                                last_click = Some((id.into(), now));
                            }
                        } else {
                            last_click = None;
                        }
                    }
                    if SKIN_BUTTON.hit(x, y) {
                        view.searching = false;
                        skin_issue = view
                            .cycle_skin(&mut agents, dir, demo.is_some())
                            .err()
                            .map(|error| format!("Skin: {error}"));
                    } else {
                        view.click(x, y);
                    }
                }
            }
        }
        previous_mouse = mouse;
        for key in window.get_keys_pressed(KeyRepeat::No) {
            #[cfg(windows)]
            if key == Key::F11
                || (key == Key::Escape
                    && fullscreen.active()
                    && !view.searching
                    && view.picker.cursor.is_none()
                    && view.sound_cursor.is_none())
            {
                window_issue =
                    (!fullscreen.toggle(&window)).then_some("Could not change fullscreen mode");
                continue;
            }
            if let Some(index) = view.sound_cursor.filter(|_| !view.searching) {
                match key {
                    Key::Escape | Key::A => view.toggle_sound_menu(),
                    Key::T => view.toggle_rooms(),
                    Key::Up => {
                        view.sound_cursor =
                            Some((index + Preset::ALL.len() - 1) % Preset::ALL.len())
                    }
                    Key::Down => view.sound_cursor = Some((index + 1) % Preset::ALL.len()),
                    Key::Enter => view.select_sound(index),
                    Key::V => view.toggle_sound(),
                    Key::LeftBracket => view.change_volume(false),
                    Key::RightBracket => view.change_volume(true),
                    _ => {}
                }
                continue;
            }
            if view.picker.cursor.is_some() && !view.searching {
                match key {
                    Key::Escape | Key::T => view.toggle_rooms(),
                    Key::A => view.toggle_sound_menu(),
                    Key::Left => view.picker.move_focus(-1),
                    Key::Right => view.picker.move_focus(1),
                    Key::Up => view.picker.move_focus(-2),
                    Key::Down => view.picker.move_focus(2),
                    Key::Enter => view.select_room(),
                    Key::V => view.toggle_sound(),
                    Key::LeftBracket => view.change_volume(false),
                    Key::RightBracket => view.change_volume(true),
                    _ => {}
                }
                continue;
            }
            if view.searching {
                match key {
                    Key::Escape => {
                        view.search.clear();
                        view.searching = false;
                        view.page = 0;
                    }
                    Key::Enter => view.searching = false,
                    Key::Backspace => {
                        view.search.pop();
                        view.page = 0;
                    }
                    _ if view.search.len() < 48 => {
                        if let Some(ch) = key_char(key) {
                            view.search.push(ch);
                            view.page = 0;
                        }
                    }
                    _ => {}
                }
            } else {
                match key {
                    Key::Escape if !view.search.is_empty() => {
                        view.search.clear();
                        view.page = 0;
                    }
                    Key::Escape => return Ok(()),
                    Key::Slash => view.searching = true,
                    Key::T => view.toggle_rooms(),
                    Key::A => view.toggle_sound_menu(),
                    Key::V => view.toggle_sound(),
                    Key::LeftBracket => view.change_volume(false),
                    Key::RightBracket => view.change_volume(true),
                    #[cfg(windows)]
                    Key::L if demo.is_none() => {
                        if let Some(id) = view.selected.as_deref() {
                            terminals.begin_link(
                                agents
                                    .iter()
                                    .find(|agent| agent.id == id)
                                    .map(|agent| terminal_owner(agent, &agents))
                                    .map(|owner| owner.session.as_deref().unwrap_or(&owner.id))
                                    .unwrap_or(id),
                            );
                        }
                    }
                    Key::S => {
                        skin_issue = view
                            .cycle_skin(&mut agents, dir, demo.is_some())
                            .err()
                            .map(|error| format!("Skin: {error}"));
                    }
                    Key::F => view.cycle_filter(),
                    Key::M => view.still = !view.still,
                    Key::PageDown => view.page_by(true),
                    Key::PageUp => view.page_by(false),
                    Key::Down => view.select_row(true),
                    Key::Up => view.select_row(false),
                    _ => {}
                }
            }
        }
        #[cfg(windows)]
        if let Some(message) = terminals.tick().or_else(|| {
            demo.is_none()
                .then(|| terminals.observe(&discovered, &agents))
                .flatten()
        }) {
            terminal_message = Some((message, Instant::now() + Duration::from_secs(6)));
        }
        let track = view.sound.resolve(view.theme);
        if !dragging && last_sound != (track, view.volume) {
            sound_problem = if sound.sync(track, view.volume) {
                None
            } else {
                view.volume = 0;
                Some(if cfg!(windows) {
                    "Audio unavailable on this device"
                } else {
                    "Desktop audio needs FFplay. The browser view also supports sound."
                })
            };
            last_sound = (track, view.volume);
        }
        let draw_issue = skin_issue.as_deref().or(issue.as_deref()).or(sound_problem);
        #[cfg(windows)]
        let draw_issue = window_issue
            .or_else(|| {
                terminal_message
                    .as_ref()
                    .filter(|(_, until)| Instant::now() < *until)
                    .map(|(message, _)| message.as_str())
            })
            .or(draw_issue);
        #[cfg(windows)]
        {
            view.selected_linked = agents
                .iter()
                .find(|a| view.is_selected(a))
                .is_some_and(|a| {
                    let owner = terminal_owner(a, &agents);
                    terminals.linked(owner.session.as_deref().unwrap_or(&owner.id))
                });
        }
        view.draw(&mut f, &agents, demo.is_some(), draw_issue);
        window.update_with_buffer(&f.pixels, WIDTH * scale, HEIGHT * scale)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn room_selection_and_mute_are_independent() {
        let mut view = View::new(Theme::Dojo, true);
        view.click(ROOMS.x + 1, ROOMS.y + 1);
        view.picker.move_focus(-1);
        assert!(view.picker.cursor.is_some());
        view.select_room();
        assert!(view.theme == Theme::Ember);
        assert_eq!(view.volume, 0);
        view.click(AMBIENCE.x + 1, AMBIENCE.y + 1);
        let index = Preset::ALL
            .iter()
            .position(|preset| *preset == Preset::Rain)
            .unwrap();
        let row = sound_row(index);
        view.click(row.x + 1, row.y + 1);
        assert_eq!(view.sound, Preset::Rain);
        view.change_volume(true);
        assert_eq!(view.volume, 40);
        view.toggle_sound();
        assert_eq!(view.volume, 0);
        view.toggle_sound();
        assert_eq!(view.volume, 40);
        view.click(ROOMS.x + 1, ROOMS.y + 1);
        let index = Theme::Reef.index();
        let room = room_picker::card(index);
        view.click(room.x + 1, room.y + 1);
        assert!(view.theme == Theme::Reef);
        assert_eq!(view.sound.resolve(view.theme), Preset::Rain);
        assert_eq!(view.volume, 40);
    }

    #[test]
    fn child_uses_parent_terminal() {
        let mut agents = model::demo(2);
        agents[1].parent = Some(agents[0].id.clone());
        assert_eq!(terminal_owner(&agents[1], &agents).id, agents[0].id);
    }
    #[test]
    fn slider_clamps_and_restores_last_nonzero_value() {
        let mut view = View::new(Theme::Reef, true);
        view.drag_volume(VOLUME.x + 44);
        assert_eq!(view.volume, 50);
        view.drag_volume(999);
        assert_eq!(view.volume, 100);
        view.drag_volume(-5);
        assert_eq!(view.volume, 0);
        view.click(MUTE.x + 1, MUTE.y + 1);
        assert_eq!(view.volume, 100);
    }

    #[test]
    fn sound_rows_fit_beside_roster_and_leave_space_for_controls() {
        for (index, preset) in Preset::ALL.into_iter().enumerate() {
            let row = sound_row(index);
            assert!(row.x + row.w < ROSTER_ROWS.x);
            assert!(row.y + row.h < 354);
            assert!(19 + preset.label().len() * 8 < 159);
            if index > 0 {
                assert!(!row.overlaps(sound_row(index - 1)));
            }
        }
    }

    #[test]
    fn seats_avoid_labels_neighbors_and_roster() {
        let mut seats = Vec::new();
        for (zone, count) in SEATS.into_iter().enumerate() {
            for seat in 0..count {
                let (x, y) = location(zone, seat);
                let bounds = sprite_bounds(x, y);
                assert!(bounds.x >= 14 && bounds.x + bounds.w < 404);
                assert!(bounds.y >= 69 && bounds.y + bounds.h < 346);
                assert!(ZONES
                    .iter()
                    .all(|area| !bounds.overlaps(rect(area.x, area.y, area.w, 16))));
                assert!(seats.iter().all(|other| !bounds.overlaps(*other)));
                seats.push(bounds);
            }
        }
    }

    #[test]
    fn all_statuses_have_distinct_zones_with_visible_seats() {
        let mut statuses: Vec<_> = FILTERS.iter().flatten().copied().collect();
        statuses.sort_by_key(|status| status.zone());
        assert_eq!(
            statuses
                .iter()
                .map(|status| status.zone())
                .collect::<Vec<_>>(),
            (0..Status::COUNT).collect::<Vec<_>>()
        );
        for status in statuses {
            let zone = status.zone();
            for seat in 0..SEATS[zone] {
                let (x, y) = location(zone, seat);
                assert!(ZONES[zone].hit(x, y));
            }
        }
    }

    #[test]
    fn resized_window_hit_testing_accounts_for_letterboxing() {
        assert_eq!(
            scene_cursor((1920.0, 1080.0), (3840, 2160)),
            Some((320, 200))
        );
        assert_eq!(scene_cursor((10.0, 300.0), (1920, 1080)), None);
        assert_eq!(scene_cursor((400.0, 10.0), (800, 900)), None);
        assert_eq!(scene_cursor((423.0, 372.0), (640, 400)), Some((423, 372)));
        assert_eq!(scene_cursor((0.0, 0.0), (0, 0)), None);
    }

    #[test]
    fn moving_agents_cross_the_shared_aisle_and_can_change_destination() {
        let now = Instant::now();
        let start = location(0, 11);
        let end = location(1, 3);
        let motion = Motion::new(start, end, now);
        assert_eq!(motion.route[2], (CENTER_AISLE, CROSS_AISLE));
        assert_eq!(motion.route[3], (286, CROSS_AISLE));
        assert_eq!(motion.point(now).0, start);

        let during = now + Duration::from_millis(500);
        let current = motion.point(during).0;
        let rest = location(2, 0);
        let redirect = Motion::new(current, rest, during);
        assert_eq!(redirect.point(during).0, current);
        assert_eq!(
            redirect.point(during + Duration::from_secs(4)),
            (rest, 0, false)
        );
    }

    #[test]
    fn crowded_room_keeps_all_agents_in_roster_and_reveals_selected_sprite() {
        let mut agents = model::demo(50);
        for agent in &mut agents {
            agent.status = Status::Waiting;
        }
        let mut f = Frame::new();
        let mut view = View::new(Theme::Dojo, true);
        view.selected = Some(agents[49].id.clone());
        view.draw(&mut f, &agents, true, None);
        assert_eq!(view.pages, 50_usize.div_ceil(PAGE));
        assert_eq!(
            view.hit_sprites.len(),
            paint::CAPACITY[Status::Waiting.zone()]
        );
        assert!(view.hit_sprites.iter().any(|(_, id)| id == &agents[49].id));
        let mut rows = Vec::new();
        for page in 0..view.pages {
            view.page = page;
            view.draw(&mut f, &agents, true, None);
            rows.extend(view.rows.clone());
        }
        rows.sort();
        rows.dedup();
        assert_eq!(rows.len(), 50);
    }

    #[test]
    fn section_headers_toggle_and_show_only_the_matching_state() {
        let agents = model::demo(50);
        for theme in [Theme::Reef, Theme::Office] {
            let mut view = View::new(theme, true);
            let mut frame = Frame::new();
            for status in FILTERS.iter().flatten() {
                let area = if theme == Theme::Office {
                    ZONES[status.zone()]
                } else {
                    paint::AREAS[status.zone()]
                };
                view.click(area.x + 5, area.y + 5);
                view.draw(&mut frame, &agents, true, None);
                assert_eq!(FILTERS[view.filter], Some(*status));
                assert!(!view.rows.is_empty());
                for id in &view.rows {
                    assert!(agents.iter().any(|a| a.id == *id && a.status == *status));
                }
                view.click(area.x + 5, area.y + 5);
                assert_eq!(view.filter, 0);
            }
        }
    }

    #[test]
    fn needs_attention_is_first_and_search_applies() {
        let agents = model::demo(50);
        let mut view = View::new(Theme::Office, true);
        let mut f = Frame::new();
        view.draw(&mut f, &agents, true, None);
        let waiting = agents
            .iter()
            .filter(|agent| agent.status == Status::Waiting)
            .count();
        let states: Vec<_> = view
            .rows
            .iter()
            .map(|id| agents.iter().find(|agent| &agent.id == id).unwrap().status)
            .collect();
        assert!(states[..waiting.min(PAGE)]
            .iter()
            .all(|status| *status == Status::Waiting));
        assert!(!states[waiting.min(PAGE)..].contains(&Status::Waiting));
        view.search = "aki".into();
        view.draw(&mut f, &agents, true, None);
        assert_eq!(view.rows.len(), 4);
    }
}

#[cfg(all(test, target_os = "linux"))]
mod memory {
    use super::*;

    #[test]
    #[ignore = "Run separately in a release build to measure renderer RSS"]
    fn repeated_room_switches() {
        let count = std::env::var("BENCH_AGENTS")
            .unwrap_or("50".into())
            .parse()
            .unwrap();
        let scale = std::env::var("BENCH_SCALE")
            .unwrap_or("2".into())
            .parse()
            .unwrap();
        let agents = model::demo(count);
        let mut view = View::new(Theme::Dojo, false);
        let mut frame = Frame::scaled(scale);
        for cycle in 0..=30 {
            for theme in [Theme::Reef, Theme::Ember, Theme::Dojo] {
                view.theme = theme;
                view.draw(&mut frame, &agents, true, None);
                std::hint::black_box(&frame.pixels);
            }
            if [0, 10, 20, 30].contains(&cycle) {
                let info = std::fs::read_to_string("/proc/self/status").unwrap();
                for line in info
                    .lines()
                    .filter(|l| l.starts_with("VmRSS:") || l.starts_with("VmHWM:"))
                {
                    println!("{count} agents scale {scale} cycle {cycle} {line}");
                }
            }
        }
    }
}

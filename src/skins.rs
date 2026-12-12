use crate::{
    art::{rect, Frame},
    model::{self, Agent},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    fs,
    io::{self, Read, Write},
    path::Path,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Skin {
    #[default]
    Original,
    Captain,
    Scout,
    Scholar,
    Pilot,
    Royal,
}

impl Skin {
    pub const ALL: [Self; 6] = [
        Self::Original,
        Self::Captain,
        Self::Scout,
        Self::Scholar,
        Self::Pilot,
        Self::Royal,
    ];

    pub fn next(self) -> Self {
        Self::ALL[(self as usize + 1) % Self::ALL.len()]
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Original => "Original",
            Self::Captain => "Captain",
            Self::Scout => "Scout",
            Self::Scholar => "Scholar",
            Self::Pilot => "Pilot",
            Self::Royal => "Royal",
        }
    }

    pub fn accent(self) -> Option<u32> {
        match self {
            Self::Original => None,
            Self::Captain => Some(0x88caff),
            Self::Scout => Some(0x73efa8),
            Self::Scholar => Some(0xdbacff),
            Self::Pilot => Some(0xff9076),
            Self::Royal => Some(0xffda72),
        }
    }

    pub fn marker(self, frame: &mut Frame, x: i32, y: i32, scale: i32) {
        let (Some(color), rows) = (
            self.accent(),
            match self {
                Self::Original => ["......."; 7],
                Self::Captain => [
                    "...#...", "..###..", ".#####.", "#######", ".#####.", "..###..", "...#...",
                ],
                Self::Scout => [
                    "...#...", "..###..", "..###..", ".#####.", ".#####.", "#######", "#######",
                ],
                Self::Scholar => [
                    ".#####.", "##...##", "#.....#", "#.....#", "#.....#", "##...##", ".#####.",
                ],
                Self::Pilot => [
                    "##...##", ".##.##.", "..###..", "...#...", "..###..", ".##.##.", "##...##",
                ],
                Self::Royal => [
                    "#..#..#", "#.###.#", "#######", "#######", ".#####.", ".#####.", ".......",
                ],
            },
        ) else {
            return;
        };
        frame.fill(
            rect(x - scale - 1, y - scale - 1, 9 * scale + 2, 9 * scale + 2),
            0x161923,
        );
        for (dy, row) in rows.iter().enumerate() {
            for (dx, symbol) in row.bytes().enumerate() {
                if symbol == b'#' {
                    frame.fill(
                        rect(x + dx as i32 * scale, y + dy as i32 * scale, scale, scale),
                        color,
                    );
                }
            }
        }
    }

    pub fn backdrop(self, frame: &mut Frame, x: i32, y: i32) {
        if let Some(color) = self.accent() {
            frame.fill(rect(x - 9, y + 8, 19, 4), 0x272933);
            frame.fill(rect(x - 8, y + 9, 17, 2), color);
        }
    }

    pub fn draw(self, frame: &mut Frame, x: i32, y: i32) {
        let mut paint = |dx, dy, width, height, color| {
            frame.fill(rect(x + dx, y + dy, width, height), color);
        };
        match self {
            Self::Original => {}
            Self::Captain => {
                paint(-5, -11, 11, 5, 0x34455f);
                paint(-4, -10, 9, 2, 0xece7da);
                paint(-7, -6, 15, 2, 0x2b405b);
                paint(-1, -9, 3, 3, 0xffcc78);
            }
            Self::Scout => {
                paint(-6, 3, 12, 3, 0x57d9bb);
                paint(2, 5, 4, 4, 0x339487);
                paint(3, 7, 2, 2, 0xc8ffdc);
            }
            Self::Scholar => {
                for x in [-5, 2] {
                    paint(x, -4, 5, 5, 0x39284b);
                    paint(x + 1, -3, 3, 3, 0xcaa6ff);
                    paint(x + 1, -3, 1, 1, 0xffecfb);
                }
                paint(0, -2, 2, 1, 0x39284b);
            }
            Self::Pilot => {
                paint(-6, -8, 13, 4, 0xcb8648);
                paint(-7, -5, 2, 4, 0xffbe68);
                paint(5, -5, 2, 4, 0xffbe68);
                for x in [-5, 1] {
                    paint(x, -8, 5, 3, 0x54404c);
                    paint(x + 1, -7, 3, 1, 0xb2e5eb);
                }
                paint(-7, 4, 13, 2, 0xdf6f61);
                paint(-9, 5, 4, 2, 0xf79b70);
            }
            Self::Royal => {
                paint(-6, -9, 13, 3, 0xffd576);
                for x in [-6, 0, 5] {
                    paint(x, -12, 2, 4, 0xffda79);
                }
                paint(-1, -9, 3, 2, 0xe482be);
                paint(-6, 2, 2, 6, 0xa368d0);
                paint(5, 2, 2, 6, 0xa368d0);
            }
        }
    }
}

fn agent_key(agent: &Agent) -> &str {
    agent.session.as_deref().unwrap_or(&agent.id)
}

pub fn apply(dir: &Path, agents: &mut [Agent]) {
    let Ok(entries) = fs::read_dir(dir.join("skins")) else {
        return;
    };
    let mut choices = HashMap::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("json")
            || !entry.file_type().is_ok_and(|kind| kind.is_file())
        {
            continue;
        }
        let Some(key) = path
            .file_stem()
            .and_then(|key| key.to_str())
            .filter(|key| model::valid_id(key))
        else {
            continue;
        };
        if let Ok(file) = fs::File::open(&path) {
            if let Ok(skin) = serde_json::from_reader::<_, Skin>(file.take(128)) {
                choices.insert(key.to_ascii_lowercase(), skin);
            }
        }
    }
    for agent in agents {
        if let Some(skin) = choices.get(&agent_key(agent).to_ascii_lowercase()) {
            agent.skin = *skin;
        }
    }
}

pub fn save(dir: &Path, agent: &Agent, skin: Skin) -> io::Result<()> {
    let key = agent_key(agent);
    if !model::valid_id(key) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Invalid skin preference ID",
        ));
    }
    let dir = dir.join("skins");
    let file = dir.join(format!("{}.json", key.to_ascii_lowercase()));
    if skin == Skin::Original {
        return match fs::remove_file(file) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
            result => result,
        };
    }
    fs::create_dir_all(&dir)?;
    let mut staged = tempfile::NamedTempFile::new_in(&dir)?;
    serde_json::to_writer(&mut staged, &skin)?;
    staged.flush()?;
    staged.persist(file)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choice_is_per_session_and_survives_renames_and_resets() {
        let dir = tempfile::tempdir().unwrap();
        let mut agents = model::demo(2);
        for agent in &mut agents {
            agent.skin = Skin::Original;
        }
        let mut named = agents[0].clone();
        named.session = Some(named.id.clone());
        named.id = "manual-review".into();
        save(dir.path(), &named, Skin::Royal).unwrap();
        save(dir.path(), &named, Skin::Scout).unwrap();
        agents[0].name = "Renamed chat".into();
        apply(dir.path(), &mut agents);
        assert_eq!(agents[0].skin, Skin::Scout);
        assert_eq!(agents[1].skin, Skin::Original);
        assert!(model::load(dir.path()).unwrap().is_empty());
        save(dir.path(), &agents[0], Skin::Original).unwrap();
        agents[0].skin = Skin::Original;
        apply(dir.path(), &mut agents);
        assert_eq!(agents[0].skin, Skin::Original);
        assert_eq!(Skin::Royal.next(), Skin::Original);
    }
}

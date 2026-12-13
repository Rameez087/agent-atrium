use crate::art::Theme;

const RATE: u32 = 22_050;
const BLOCK: usize = 256;
const FRAMES: usize = 1 + (BLOCK - 4) * 2;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Preset {
    #[default]
    Room,
    Fire,
    Rain,
    Wind,
    Forest,
    Water,
    RoomTone,
    Lofi,
    FireLofi,
    RainLofi,
}

impl Preset {
    pub const ALL: [Self; 10] = [
        Self::Room,
        Self::Fire,
        Self::Rain,
        Self::Wind,
        Self::Forest,
        Self::Water,
        Self::RoomTone,
        Self::Lofi,
        Self::FireLofi,
        Self::RainLofi,
    ];

    pub fn id(self) -> &'static str {
        [
            "room",
            "fire",
            "rain",
            "wind",
            "forest",
            "water",
            "room-tone",
            "lofi",
            "fire-lofi",
            "rain-lofi",
        ][self as usize]
    }

    pub fn label(self) -> &'static str {
        [
            "Follow room",
            "Campfire",
            "Window rain",
            "Wind",
            "Forest birds",
            "Running water",
            "Room tone",
            "Lo-fi",
            "Fire + lo-fi",
            "Rain + lo-fi",
        ][self as usize]
    }

    pub fn description(self) -> &'static str {
        [
            "Changes with the room",
            "Wood crackling outdoors",
            "Soft drops against glass",
            "Low, steady outdoor gusts",
            "Leaves and distant calls",
            "A creek in the distance",
            "Soft ventilation hum",
            "First Snow - HoliznaCC0",
            "Crackling wood and music",
            "Rain on glass and music",
        ][self as usize]
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|sound| sound.id() == id)
    }

    pub fn resolve(self, theme: Theme) -> Self {
        if self != Self::Room {
            return self;
        }
        match theme {
            Theme::Dojo | Theme::Woodland | Theme::Aviary => Self::Forest,
            Theme::Office | Theme::Orbit => Self::RoomTone,
            Theme::Reef => Self::Water,
            Theme::Rain => Self::Rain,
            Theme::Snow => Self::Wind,
            Theme::Hearth | Theme::Forge | Theme::Ember => Self::Fire,
        }
    }

    fn recording(self) -> &'static [u8] {
        match self {
            Self::Fire => include_bytes!("../assets/audio/fire.ima"),
            Self::Rain => include_bytes!("../assets/audio/rain.ima"),
            Self::Wind => include_bytes!("../assets/audio/wind.ima"),
            Self::Forest => include_bytes!("../assets/audio/forest.ima"),
            Self::Water => include_bytes!("../assets/audio/water.ima"),
            Self::RoomTone => include_bytes!("../assets/audio/fan.ima"),
            Self::Lofi => include_bytes!("../assets/audio/lofi.ima"),
            Self::Room | Self::FireLofi | Self::RainLofi => &[],
        }
    }
}

// Each asset is mono Microsoft IMA ADPCM in fixed-size blocks.
// A block starts with its predictor and step index, followed by low-nibble-first codes.
fn decode(recording: &[u8]) -> Vec<i16> {
    const INDEX_DELTA: [i32; 8] = [-1, -1, -1, -1, 2, 4, 6, 8];
    const STEPS: [i32; 89] = [
        7, 8, 9, 10, 11, 12, 13, 14, 16, 17, 19, 21, 23, 25, 28, 31, 34, 37, 41, 45, 50, 55, 60,
        66, 73, 80, 88, 97, 107, 118, 130, 143, 157, 173, 190, 209, 230, 253, 279, 307, 337, 371,
        408, 449, 494, 544, 598, 658, 724, 796, 876, 963, 1060, 1166, 1282, 1411, 1552, 1707, 1878,
        2066, 2272, 2499, 2749, 3024, 3327, 3660, 4026, 4428, 4871, 5358, 5894, 6484, 7132, 7845,
        8630, 9493, 10442, 11487, 12635, 13899, 15289, 16818, 18500, 20350, 22385, 24623, 27086,
        29794, 32767,
    ];
    let mut pcm = Vec::with_capacity(recording.len() / BLOCK * FRAMES);
    for block in recording.chunks_exact(BLOCK) {
        let mut predictor = i32::from(i16::from_le_bytes([block[0], block[1]]));
        let mut index = i32::from(block[2]).min(88);
        pcm.push(predictor as i16);
        for &packed in &block[4..] {
            for code in [packed & 15, packed >> 4] {
                let nibble = i32::from(code & 7);
                let step = STEPS[index as usize];
                let delta = ((nibble * 2 + 1) * step) >> 3;
                predictor += if code & 8 == 0 { delta } else { -delta };
                predictor = predictor.clamp(-32768, 32767);
                index = (index + INDEX_DELTA[nibble as usize]).clamp(0, 88);
                pcm.push(predictor as i16);
            }
        }
    }
    pcm
}

pub fn wave(track: Preset, volume: f32) -> Vec<u8> {
    let mut pcm = match track {
        Preset::FireLofi | Preset::RainLofi => {
            let ambience = if track == Preset::FireLofi {
                Preset::Fire
            } else {
                Preset::Rain
            };
            let ambience = decode(ambience.recording());
            let mut music = decode(Preset::Lofi.recording());
            let len = music.len();
            let fade = RATE as usize;
            for (i, sample) in music.iter_mut().enumerate() {
                // Bring the overlay to the same phase at the combined loop seam.
                let ambient = ambience[i % ambience.len()] as f32;
                let blended = if len - i <= fade {
                    let cross = (len - i - 1) as f32 / fade as f32;
                    let restart = ambience[(ambience.len() + i % ambience.len()
                        - len % ambience.len())
                        % ambience.len()] as f32;
                    ambient * cross + restart * (1.0 - cross)
                } else {
                    ambient
                };
                *sample = (*sample as f32 * 0.65 + blended * 0.52) as i16;
            }
            music
        }
        _ => decode(track.recording()),
    };
    let bytes = (pcm.len() * 2) as u32;
    let mut wav = Vec::with_capacity(44 + bytes as usize);
    wav.extend(b"RIFF");
    wav.extend((36 + bytes).to_le_bytes());
    wav.extend(b"WAVEfmt ");
    wav.extend(16_u32.to_le_bytes());
    wav.extend(1_u16.to_le_bytes());
    wav.extend(1_u16.to_le_bytes());
    wav.extend(RATE.to_le_bytes());
    wav.extend((RATE * 2).to_le_bytes());
    wav.extend(2_u16.to_le_bytes());
    wav.extend(16_u16.to_le_bytes());
    wav.extend(b"data");
    wav.extend(bytes.to_le_bytes());
    for sample in pcm.drain(..) {
        wav.extend(((f32::from(sample) * volume.clamp(0.0, 1.0)) as i16).to_le_bytes());
    }
    wav
}

#[derive(Default)]
pub struct Playback {
    current: Option<(Preset, u8)>,
    started: Option<std::time::Instant>,
    #[cfg(windows)]
    memory: Vec<u8>,
    #[cfg(not(windows))]
    child: Option<std::process::Child>,
    #[cfg(not(windows))]
    track: Option<tempfile::NamedTempFile>,
}

impl Playback {
    pub fn sync(&mut self, track: Preset, level: u8) -> bool {
        let requested = (level != 0).then_some((track, level));
        if self.current == requested {
            return true;
        }
        let resume = self.current.is_some_and(|(old, _)| old == track);
        self.stop();
        let Some(requested) = requested else {
            return true;
        };
        let mut wav = wave(track, f32::from(level.min(100)) / 100.0);
        // Resume near the previous playhead when the backend reopens a loop.
        if let Some(origin) = self.started.filter(|_| resume) {
            let samples = (origin.elapsed().as_secs_f64() * RATE as f64) as usize;
            let frames = (wav.len() - 44) / 2;
            if frames > 0 {
                wav[44..].rotate_left(2 * (samples % frames));
            }
        } else {
            self.started = Some(std::time::Instant::now());
        }
        let success = self.start(wav);
        if success {
            self.current = Some(requested);
        }
        success
    }

    #[cfg(windows)]
    fn start(&mut self, wav: Vec<u8>) -> bool {
        self.memory = wav;
        const SND_ASYNC: u32 = 1;
        const SND_NODEFAULT: u32 = 2;
        const SND_MEMORY: u32 = 4;
        const SND_LOOP: u32 = 8;
        // The vector owns the bytes until stop cancels the asynchronous loop.
        unsafe {
            play(
                self.memory.as_ptr(),
                SND_ASYNC | SND_NODEFAULT | SND_MEMORY | SND_LOOP,
            )
        }
    }

    #[cfg(not(windows))]
    fn start(&mut self, wav: Vec<u8>) -> bool {
        use std::{
            io::Write,
            process::{Command, Stdio},
        };
        let Ok(mut track) = tempfile::NamedTempFile::new() else {
            return false;
        };
        if track.write_all(&wav).is_err() || track.flush().is_err() {
            return false;
        }
        let child = Command::new("ffplay")
            .args(["-loop", "0", "-nodisp", "-loglevel", "error", "-f", "wav"])
            .arg(track.path())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        match child {
            Ok(child) => {
                self.child = Some(child);
                self.track = Some(track);
                true
            }
            Err(_) => false,
        }
    }

    fn stop(&mut self) {
        #[cfg(windows)]
        if !self.memory.is_empty() {
            unsafe {
                play(std::ptr::null(), 0);
            }
            self.memory = Vec::new();
        }
        #[cfg(not(windows))]
        {
            if let Some(mut child) = self.child.take() {
                let _ = child.kill();
                let _ = child.wait();
            }
            self.track = None;
        }
        self.current = None;
    }
}

#[cfg(windows)]
unsafe fn play(wave: *const u8, flags: u32) -> bool {
    #[link(name = "winmm")]
    extern "system" {
        fn PlaySoundW(sound: *const u16, module: isize, flags: u32) -> i32;
    }
    unsafe { PlaySoundW(wave.cast(), 0, flags) != 0 }
}

impl Drop for Playback {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recorded_choices_and_mixes_decode_to_distinct_quiet_loops() {
        let mut fingerprints = std::collections::HashSet::new();
        for track in Preset::ALL.into_iter().skip(1) {
            let data = wave(track, 0.85);
            assert_eq!(&data[..4], b"RIFF");
            assert_eq!(&data[8..12], b"WAVE");
            assert_eq!(u32::from_le_bytes(data[24..28].try_into().unwrap()), RATE);
            assert_eq!(
                u32::from_le_bytes(data[40..44].try_into().unwrap()) as usize,
                data.len() - 44
            );
            let mut samples = data[44..]
                .chunks_exact(2)
                .map(|p| i16::from_le_bytes([p[0], p[1]]));
            let first = samples.next().unwrap();
            let last = samples.next_back().unwrap();
            let peak = samples.map(i16::unsigned_abs).max().unwrap();
            assert!((300..16_000).contains(&peak), "{track:?}: {peak}");
            assert!(
                (i32::from(first) - i32::from(last)).abs() < 3500,
                "{track:?}"
            );
            assert!(fingerprints.insert(data));
        }
    }

    #[test]
    fn every_room_has_a_recorded_default_and_overrides_follow_the_user() {
        for room in Theme::ALL {
            assert!(!Preset::Room.resolve(room).recording().is_empty());
            assert_eq!(Preset::Rain.resolve(room), Preset::Rain);
        }
    }
}

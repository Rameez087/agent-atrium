// Original soundscapes synthesized to a mono PCM loop with no media downloads.
use crate::art::Theme;
use std::f32::consts::TAU;

const RATE: u32 = 16_000;
const SECONDS: u32 = 20;

struct Climate {
    rumble: f32,
    air: f32,
    wash: f32,
    notes: &'static [(f32, f32, f32)],
    taps: f32,
}

const CLIMATES: [Climate; 10] = [
    Climate {
        rumble: 0.04,
        air: 0.15,
        wash: 0.05,
        notes: &[(2.0, 920.0, 0.06), (8.1, 690.0, 0.05), (15.2, 1150.0, 0.06)],
        taps: 0.0,
    },
    Climate {
        rumble: 0.21,
        air: 0.07,
        wash: 0.09,
        notes: &[(5.5, 195.0, 0.026), (13.0, 240.0, 0.03)],
        taps: 0.12,
    },
    Climate {
        rumble: 0.07,
        air: 0.23,
        wash: 0.06,
        notes: &[
            (1.7, 1870.0, 0.12),
            (2.3, 1430.0, 0.11),
            (8.1, 1980.0, 0.10),
            (14.2, 1320.0, 0.11),
        ],
        taps: 0.02,
    },
    Climate {
        rumble: 0.20,
        air: 0.03,
        wash: 0.27,
        notes: &[
            (0.8, 230.0, 0.09),
            (5.5, 360.0, 0.06),
            (10.5, 190.0, 0.10),
            (15.7, 410.0, 0.06),
        ],
        taps: 0.03,
    },
    Climate {
        rumble: 0.12,
        air: 0.23,
        wash: 0.12,
        notes: &[
            (0.9, 1250.0, 0.10),
            (3.1, 1570.0, 0.13),
            (3.5, 1710.0, 0.08),
            (10.2, 1220.0, 0.10),
            (17.5, 1630.0, 0.12),
        ],
        taps: 0.015,
    },
    Climate {
        rumble: 0.17,
        air: 0.15,
        wash: 0.08,
        notes: &[],
        taps: 0.31,
    },
    Climate {
        rumble: 0.10,
        air: 0.43,
        wash: 0.24,
        notes: &[],
        taps: 0.045,
    },
    Climate {
        rumble: 0.19,
        air: 0.05,
        wash: 0.12,
        notes: &[(4.0, 275.0, 0.035), (11.8, 410.0, 0.03)],
        taps: 0.0,
    },
    Climate {
        rumble: 0.23,
        air: 0.19,
        wash: 0.10,
        notes: &[
            (3.3, 641.0, 0.15),
            (3.7, 826.0, 0.09),
            (11.3, 562.0, 0.12),
            (16.2, 744.0, 0.11),
        ],
        taps: 0.055,
    },
    Climate {
        rumble: 0.14,
        air: 0.11,
        wash: 0.30,
        notes: &[(3.0, 348.0, 0.025), (13.3, 465.0, 0.02)],
        taps: 0.01,
    },
];

pub fn wave(theme: Theme, volume: f32) -> Vec<u8> {
    let climate = &CLIMATES[theme.index()];
    let size = (RATE * SECONDS) as usize;
    let mut samples = Vec::with_capacity(size);
    let (mut random, mut slow, mut soft, mut tap) = (
        0x6a09e667_u32 ^ ((theme.index() as u32 + 1) * 7919),
        0.0,
        0.0,
        0.0,
    );
    for i in 0..size {
        random ^= random << 13;
        random ^= random >> 17;
        random ^= random << 5;
        let white = (random >> 8) as f32 / 8_388_608.0 - 1.0;
        slow += (white - slow) * 0.012;
        soft += (white - soft) * 0.13;
        if random % 1607 == 0 {
            tap = (random >> 24) as f32 / 255.0;
        }
        tap *= if theme == Theme::Hearth { 0.945 } else { 0.877 };
        let t = i as f32 / RATE as f32;
        let swell = 0.68 + 0.32 * (TAU * t / 5.0).cos();
        let hum_frequency = match theme {
            Theme::Office => 60.0,
            Theme::Orbit => 52.0,
            Theme::Forge => 36.0,
            _ => 29.0,
        };
        let hum = (TAU * t * hum_frequency).sin() * climate.rumble * 0.17;
        let mut tone = 0.0;
        for &(start, frequency, level) in climate.notes {
            let age = t - start;
            if (0.0..1.35).contains(&age) {
                let bend = if matches!(theme, Theme::Woodland | Theme::Aviary) {
                    220.0
                } else {
                    45.0
                };
                let ring = (TAU * age * (frequency + age * bend)).sin();
                let overtone = (TAU * age * frequency * 2.43).sin();
                let envelope = (age * 35.0).min(1.0) * (-age * 5.3).exp();
                tone += (ring * 0.75 + overtone * 0.25) * envelope * level;
            }
        }
        let hiss = white * climate.air * 0.36 + soft * 1.25 * climate.wash;
        samples.push(
            (slow * climate.rumble + hiss * swell + hum + tone + white * tap * climate.taps)
                * volume,
        );
    }
    // Crossfade the tail into the first quarter second so playback does not click.
    let fade = RATE as usize / 4;
    for i in 0..fade {
        let mix = i as f32 / fade as f32;
        samples[i] = samples[size - fade + i] * (1.0 - mix) + samples[i] * mix;
    }
    let bytes = ((size - fade) * 2) as u32;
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
    for sample in &samples[..size - fade] {
        wav.extend(((sample.clamp(-0.93, 0.93) * i16::MAX as f32) as i16).to_le_bytes());
    }
    wav
}

#[derive(Default)]
pub struct Playback {
    current: Option<(Theme, u8)>,
    #[cfg(windows)]
    memory: Vec<u8>,
    #[cfg(not(windows))]
    child: Option<std::process::Child>,
    #[cfg(not(windows))]
    track: Option<tempfile::NamedTempFile>,
}

impl Playback {
    pub fn sync(&mut self, theme: Theme, level: u8) -> bool {
        let requested = (level != 0).then_some((theme, level));
        if self.current == requested {
            return true;
        }
        self.stop();
        let Some(requested) = requested else {
            return true;
        };
        let wav = wave(theme, [0.0, 0.28, 0.50, 0.75][usize::from(level.min(3))]);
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
            self.memory.clear();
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
    fn ten_distinct_normalized_loop_files() {
        let mut fingerprints = std::collections::HashSet::new();
        for theme in Theme::ALL {
            let data = wave(theme, 0.5);
            assert_eq!(&data[..4], b"RIFF");
            assert_eq!(&data[8..12], b"WAVE");
            assert_eq!(
                u32::from_le_bytes(data[40..44].try_into().unwrap()) as usize,
                data.len() - 44
            );
            let pcm: Vec<_> = data[44..]
                .chunks_exact(2)
                .map(|p| i16::from_le_bytes([p[0], p[1]]))
                .collect();
            assert!(pcm.iter().any(|&sample| sample.unsigned_abs() > 100));
            assert!((i32::from(pcm[0]) - i32::from(*pcm.last().unwrap())).abs() < 6500);
            assert!(fingerprints.insert(data));
        }
    }
}

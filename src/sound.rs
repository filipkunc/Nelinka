//! One shared native/WebAudio sound bank for campaign and editor playtests.
use crate::platform::audio::{
    PlaySoundParams, Sound, load_sound_from_bytes, play_sound, stop_sound,
};
use nelinka::{
    simulation::{Game, GroundMaterial},
    sound_cues::{SoundCue, SoundCues},
};
use std::f32::consts::TAU;

struct Bank {
    cue: SoundCue,
    variants: Vec<Sound>,
    last: Option<usize>,
}
pub struct Sounds {
    bank: Vec<Bank>,
    cues: Option<SoundCues>,
    muted: bool,
    seed: u32,
    // Two short footfalls may overlap naturally; a third retires the oldest.
    footsteps: Vec<(usize, usize)>,
}
impl Sounds {
    pub async fn new() -> Self {
        let mut bank = Vec::new();
        for cue in SoundCue::ALL {
            let recorded = recordings(cue);
            let synthesized;
            let data: Vec<&[u8]> = if recorded.is_empty() {
                synthesized = synthesize(cue);
                vec![&synthesized]
            } else {
                recorded.to_vec()
            };
            let mut variants = Vec::new();
            for bytes in data {
                match load_sound_from_bytes(bytes).await {
                    Ok(sound) => variants.push(sound),
                    Err(error) => eprintln!("Could not load {cue:?} sound: {error}"),
                }
            }
            bank.push(Bank {
                cue,
                variants,
                last: None,
            });
        }
        Self {
            bank,
            cues: None,
            muted: false,
            seed: 0x6e656c69,
            footsteps: Vec::new(),
        }
    }
    pub fn muted(&self) -> bool {
        self.muted
    }
    pub fn set_muted(&mut self, muted: bool) {
        if muted && !self.muted {
            self.stop();
        }
        self.muted = muted;
    }
    pub fn stop(&self) {
        for bank in &self.bank {
            for sound in &bank.variants {
                stop_sound(sound);
            }
        }
    }
    pub fn reset(&mut self, game: &Game) {
        self.stop();
        self.footsteps.clear();
        self.cues = Some(SoundCues::new(game));
    }
    pub fn step(&mut self, game: &Game) {
        let Some(cues) = &mut self.cues else {
            return;
        };
        for cue in cues.update(game) {
            if self.muted {
                continue;
            }
            let index = self.bank.iter().position(|bank| bank.cue == cue).unwrap();
            let len = self.bank[index].variants.len();
            if len == 0 {
                continue;
            }
            self.seed ^= self.seed << 13;
            self.seed ^= self.seed >> 17;
            self.seed ^= self.seed << 5;
            let variant = match self.bank[index].last {
                Some(last) if len > 1 => (last + 1 + self.seed as usize % (len - 1)) % len,
                _ => self.seed as usize % len,
            };
            if matches!(cue, SoundCue::Step(_) | SoundCue::Land(_)) {
                if self.footsteps.len() == 2 {
                    let (bank, voice) = self.footsteps.remove(0);
                    stop_sound(&self.bank[bank].variants[voice]);
                }
                self.footsteps.push((index, variant));
            } else {
                for sound in &self.bank[index].variants {
                    stop_sound(sound);
                }
            }
            let sound = &self.bank[index].variants[variant];
            stop_sound(sound);
            let volume = match cue {
                SoundCue::Bark => 0.7,
                SoundCue::Step(_) => 0.28,
                SoundCue::Land(_) => 0.52,
                SoundCue::Splash => 0.65,
                _ => 0.55,
            };
            // Small gain changes complement distinct recordings without changing
            // their pitch or the simulation's deterministic movement.
            let variation = if len > 1 {
                0.94 + (self.seed % 13) as f32 * 0.01
            } else {
                1.
            };
            play_sound(
                sound,
                PlaySoundParams {
                    volume: volume * variation,
                },
            );
            self.bank[index].last = Some(variant);
        }
    }
}

fn recordings(cue: SoundCue) -> &'static [&'static [u8]] {
    macro_rules! steps {
        ($material:literal) => {
            &[
                include_bytes!(concat!("../assets/audio/", $material, "-1.wav")),
                include_bytes!(concat!("../assets/audio/", $material, "-2.wav")),
                include_bytes!(concat!("../assets/audio/", $material, "-3.wav")),
                include_bytes!(concat!("../assets/audio/", $material, "-4.wav")),
                include_bytes!(concat!("../assets/audio/", $material, "-5.wav")),
            ]
        };
    }
    match cue {
        SoundCue::Bark => &[include_bytes!("../assets/nelinka-bark.wav")],
        SoundCue::Step(material) | SoundCue::Land(material) => match material {
            GroundMaterial::Grass => steps!("grass"),
            GroundMaterial::Soil => steps!("soil"),
            GroundMaterial::Wood => steps!("wood"),
            GroundMaterial::Stone => steps!("stone"),
        },
        SoundCue::Splash => &[
            include_bytes!("../assets/audio/splash-1.wav"),
            include_bytes!("../assets/audio/splash-2.wav"),
            include_bytes!("../assets/audio/splash-3.wav"),
        ],
        _ => &[],
    }
}

/// Original jump, spring and musical feedback cues. Generated once at
/// startup as mono PCM WAV; no runtime asset fetches or external synthesizer.
fn synthesize(cue: SoundCue) -> Vec<u8> {
    use SoundCue::*;
    let (duration, notes): (f32, &[f32]) = match cue {
        Jump => (0.19, &[]),
        Spring => (0.38, &[]),
        Treat => (0.32, &[880., 1320.]),
        Rescue => (0.55, &[659.25, 880., 1108.73]),
        Key => (0.5, &[783.99, 1174.66, 1567.98]),
        Checkpoint => (0.65, &[523.25, 659.25, 783.99]),
        Activate => (0.42, &[392., 587.33]),
        Calm => (0.5, &[659.25, 523.25, 392.]),
        Respawn => (0.46, &[392., 329.63, 261.63]),
        Win => (1.25, &[523.25, 659.25, 783.99, 1046.5]),
        Bark | Step(_) | Land(_) | Splash => unreachable!("Recorded foley"),
    };
    let rate = 22050u32;
    let count = (duration * rate as f32) as u32;
    let mut wav = Vec::with_capacity(44 + count as usize * 2);
    wav.extend(b"RIFF");
    wav.extend((36 + count * 2).to_le_bytes());
    wav.extend(b"WAVEfmt ");
    wav.extend(16u32.to_le_bytes());
    wav.extend(1u16.to_le_bytes());
    wav.extend(1u16.to_le_bytes());
    wav.extend(rate.to_le_bytes());
    wav.extend((rate * 2).to_le_bytes());
    wav.extend(2u16.to_le_bytes());
    wav.extend(16u16.to_le_bytes());
    wav.extend(b"data");
    wav.extend((count * 2).to_le_bytes());
    let mut seed = 0x12345678u32;
    let mut noise = 0.;
    for i in 0..count {
        let t = i as f32 / rate as f32;
        let progress = t / duration;
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        noise += ((seed as f32 / u32::MAX as f32 * 2. - 1.) - noise) * 0.22;
        let envelope = (t / 0.008).min(1.) * (1. - progress).powi(2);
        let sample = match cue {
            Jump => envelope * (noise * 0.14 + (TAU * (290. * t + 1000. * t * t)).sin() * 0.16),
            Spring => {
                envelope
                    * (TAU * (220. * t + 700. * t * t) + 2. * (TAU * 18. * t).sin()).sin()
                    * 0.28
            }
            _ => notes
                .iter()
                .enumerate()
                .map(|(n, frequency)| {
                    let age = t - n as f32 * if cue == Win { 0.18 } else { 0.075 };
                    if age < 0. {
                        return 0.;
                    }
                    let attack = (age / 0.006).min(1.);
                    let tone =
                        (TAU * frequency * age).sin() + 0.22 * (TAU * frequency * 2. * age).sin();
                    tone * attack * (-age * 9.).exp() * 0.22 * ((duration - t) / 0.04).min(1.)
                })
                .sum(),
        };
        wav.extend(((sample.clamp(-1., 1.) * i16::MAX as f32) as i16).to_le_bytes());
    }
    wav
}

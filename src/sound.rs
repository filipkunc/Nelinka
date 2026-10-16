//! One shared native/WebAudio sound bank for campaign and editor playtests.
use macroquad::audio::{PlaySoundParams, Sound, load_sound_from_bytes, play_sound, stop_sound};
use nelinka::{
    simulation::Game,
    sound_cues::{SoundCue, SoundCues},
};
use std::f32::consts::TAU;

pub struct Sounds {
    bank: Vec<Option<Sound>>,
    cues: Option<SoundCues>,
    muted: bool,
}
impl Sounds {
    pub async fn new() -> Self {
        let mut bank = Vec::new();
        for cue in SoundCue::ALL {
            let data = if cue == SoundCue::Bark {
                include_bytes!("../assets/nelinka-bark.wav").to_vec()
            } else {
                synthesize(cue)
            };
            match load_sound_from_bytes(&data).await {
                Ok(sound) => bank.push(Some(sound)),
                Err(error) => {
                    eprintln!("Could not load {cue:?} sound: {error}");
                    bank.push(None);
                }
            }
        }
        Self {
            bank,
            cues: None,
            muted: false,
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
        for sound in self.bank.iter().flatten() {
            stop_sound(sound);
        }
    }
    pub fn reset(&mut self, game: &Game) {
        self.stop();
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
            if let Some(sound) = &self.bank[cue as usize] {
                // Bound polyphony: at most one voice per cue, with no catch-up
                // burst when a slow frame consumes several simulation ticks.
                stop_sound(sound);
                play_sound(
                    sound,
                    PlaySoundParams {
                        looped: false,
                        volume: if cue == SoundCue::Bark { 0.7 } else { 0.55 },
                    },
                );
            }
        }
    }
}

/// Original, deterministic soft foley and marimba-like cues. Generated once at
/// startup as mono PCM WAV; no runtime asset fetches or external synthesizer.
fn synthesize(cue: SoundCue) -> Vec<u8> {
    use SoundCue::*;
    let (duration, notes): (f32, &[f32]) = match cue {
        Step => (0.085, &[]),
        Land => (0.16, &[]),
        Jump => (0.19, &[]),
        Splash => (0.48, &[]),
        Spring => (0.38, &[]),
        Treat => (0.32, &[880., 1320.]),
        Rescue => (0.55, &[659.25, 880., 1108.73]),
        Key => (0.5, &[783.99, 1174.66, 1567.98]),
        Checkpoint => (0.65, &[523.25, 659.25, 783.99]),
        Activate => (0.42, &[392., 587.33]),
        Calm => (0.5, &[659.25, 523.25, 392.]),
        Respawn => (0.46, &[392., 329.63, 261.63]),
        Win => (1.25, &[523.25, 659.25, 783.99, 1046.5]),
        Bark => unreachable!("The bark uses the credited recording"),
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
            Step => envelope * (noise * 0.23 + (TAU * 140. * t).sin() * 0.06),
            Land => envelope * (noise * 0.35 + (TAU * 85. * t).sin() * 0.17),
            Jump => envelope * (noise * 0.14 + (TAU * (290. * t + 1000. * t * t)).sin() * 0.16),
            Spring => {
                envelope
                    * (TAU * (220. * t + 700. * t * t) + 2. * (TAU * 18. * t).sin()).sin()
                    * 0.28
            }
            Splash => envelope * (noise * 0.8 + (TAU * (120. * t + 180. * t * t)).sin() * 0.06),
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

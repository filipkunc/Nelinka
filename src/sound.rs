//! One shared native/WebAudio sound bank for campaign and editor playtests.
use crate::platform::audio::{
    PlaySoundParams, Sound, load_sound_from_bytes, play_sound, set_sound_volume, stop_sound,
};
use nelinka::{
    creature_sound::{CreatureSounds, waterfall_gain},
    simulation::{Game, GroundMaterial},
    sound_cues::{SoundCue, SoundCues},
};
use std::{cell::Cell, f32::consts::TAU};

struct Bank {
    cue: SoundCue,
    variants: Vec<Sound>,
    last: Option<usize>,
}
pub struct Sounds {
    bank: Vec<Bank>,
    cues: Option<SoundCues>,
    creatures: Option<CreatureSounds>,
    waterfall_volume: Cell<f32>,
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
                synthesized = (0..if is_creature(cue) { 3 } else { 1 })
                    .map(|variant| synthesize(cue, variant))
                    .collect::<Vec<_>>();
                synthesized.iter().map(Vec::as_slice).collect()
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
            creatures: None,
            waterfall_volume: Cell::new(0.),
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
        self.waterfall_volume.set(0.);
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
        self.creatures = Some(CreatureSounds::new(game));
    }
    pub fn step(&mut self, game: &Game) {
        let Some(cues) = &mut self.cues else {
            return;
        };
        let mut events: Vec<_> = cues.update(game).into_iter().map(|cue| (cue, 1.)).collect();
        if let Some(creatures) = &mut self.creatures {
            events.extend(
                creatures
                    .update(game)
                    .into_iter()
                    .map(|voice| (voice.cue, voice.gain)),
            );
        }
        self.update_waterfall(game);
        for (cue, gain) in events {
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
                SoundCue::BeeBuzz => 0.24,
                SoundCue::HedgehogSnuffle => 0.46,
                SoundCue::HedgehogRustle => 0.38,
                SoundCue::FrogCroak => 0.68,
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
                    volume: volume * variation * gain,
                    looped: false,
                },
            );
            self.bank[index].last = Some(variant);
        }
    }
    fn update_waterfall(&self, game: &Game) {
        let Some(sound) = self
            .bank
            .iter()
            .find(|b| b.cue == SoundCue::Waterfall)
            .and_then(|b| b.variants.first())
        else {
            return;
        };
        let target = if self.muted {
            0.
        } else {
            // Continuous ambience sits below footsteps and wildlife calls.
            waterfall_gain(game) * 0.18
        };
        let previous = self.waterfall_volume.get();
        let volume = previous + (target - previous) * 0.045;
        if volume < 0.0001 {
            if previous > 0. {
                stop_sound(sound);
            }
            self.waterfall_volume.set(0.);
        } else {
            if previous == 0. {
                play_sound(
                    sound,
                    PlaySoundParams {
                        volume,
                        looped: true,
                    },
                );
            } else {
                set_sound_volume(sound, volume);
            }
            self.waterfall_volume.set(volume);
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
fn synthesize(cue: SoundCue, variant: u32) -> Vec<u8> {
    use SoundCue::*;
    let (duration, notes): (f32, &[f32]) = match cue {
        BeeBuzz => (1.35, &[]),
        HedgehogSnuffle => (0.72, &[]),
        HedgehogRustle => (0.36, &[]),
        Waterfall => (6., &[]),
        FrogCroak => (0.86, &[]),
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
    let mut seed = 0x12345678u32 ^ variant.wrapping_mul(0x9e3779b9);
    let pitch = 1. + (variant as f32 - 1.) * 0.075;
    let mut noise = 0.;
    let mut breath_low = 0.;
    for i in 0..count {
        let t = i as f32 / rate as f32;
        let progress = t / duration;
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        let white = seed as f32 / u32::MAX as f32 * 2. - 1.;
        noise += (white - noise) * 0.22;
        breath_low += (noise - breath_low) * 0.035;
        let envelope = (t / 0.008).min(1.) * (1. - progress).powi(2);
        let sample = match cue {
            BeeBuzz => {
                let fade = (t / 0.16).min(1.) * ((duration - t) / 0.24).min(1.);
                let phase = TAU * 185. * pitch * t + 1.3 * (TAU * 4.3 * t).sin();
                let wings = phase.sin() + 0.38 * (phase * 2.).sin() + 0.16 * (phase * 3.).sin();
                fade * (0.75 + 0.25 * (TAU * 11. * t).sin()) * (wings * 0.24 + noise * 0.12)
            }
            Waterfall => {
                // Broad spray over a low rushing body, without pitched tones.
                let surge = 0.88 + 0.07 * (TAU * t / 2.7).sin() + 0.05 * (TAU * t / 0.83).sin();
                surge * (noise * 0.72 + breath_low * 1.15 + (white - noise) * 0.055)
            }
            HedgehogRustle => {
                let sweep = (std::f32::consts::PI * progress).sin().powf(1.3);
                let blades = 0.45 + 0.55 * (noise.abs() * 5.).min(1.);
                sweep * blades * ((white - noise) * 0.17 + noise * 0.22)
            }
            HedgehogSnuffle => {
                // Airy, irregular sniffs: no pitched oscillator or rhythmic rattle.
                let shift = variant as f32 * 0.018;
                let breath = (-((t - 0.13 - shift) / 0.045).powi(2)).exp()
                    + 0.65 * (-((t - 0.34 + shift) / 0.07).powi(2)).exp()
                    + 0.25 * (-((t - 0.54) / 0.09).powi(2)).exp();
                let air = noise - breath_low;
                let fade = (t / 0.025).min(1.) * ((duration - t) / 0.10).min(1.);
                fade * breath * (air * 0.42 + breath_low * 0.85)
            }
            FrogCroak => {
                // Two short throat calls, with a softer second syllable. The old
                // rapid amplitude pulses sounded more like an electronic rattle.
                [(0.035, 0.19, 1.), (0.33, 0.30, 0.75)]
                    .into_iter()
                    .map(|(start, length, strength)| {
                        let age = t - start;
                        if age <= 0. || age >= length {
                            return 0.;
                        }
                        let mouth = (std::f32::consts::PI * age / length).sin().powf(1.4);
                        let phase = TAU * pitch * (112. * age - 48. * age * age);
                        // Broad throat resonances above a quiet, descending fundamental.
                        let throat = 0.18 * phase.sin()
                            + 0.50 * (phase * 3. + 0.25 * noise).sin()
                            + 0.22 * (phase * 6.).sin()
                            + 0.10 * (phase * 7.).sin();
                        mouth * strength * (throat * 0.34 + noise * 0.09)
                    })
                    .sum::<f32>()
            }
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
    if cue == Waterfall {
        // Overlap the tail into the beginning, then remove that beginning.
        // The resulting loop has no silent gap or abrupt noise seam.
        let overlap = 4410usize;
        let mut samples: Vec<f32> = wav[44..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|b| i16::from_le_bytes([b[0], b[1]]) as f32)
            .collect();
        let end = samples.len() - overlap;
        for i in 0..overlap {
            let mix = i as f32 / overlap as f32;
            samples[end + i] = samples[end + i] * (1. - mix).sqrt() + samples[i] * mix.sqrt();
        }
        wav.truncate(44);
        for sample in &samples[overlap..] {
            wav.extend((*sample as i16).to_le_bytes());
        }
        let size = (wav.len() - 44) as u32;
        wav[4..8].copy_from_slice(&(36 + size).to_le_bytes());
        wav[40..44].copy_from_slice(&size.to_le_bytes());
    }
    wav
}

fn is_creature(cue: SoundCue) -> bool {
    matches!(
        cue,
        SoundCue::BeeBuzz
            | SoundCue::HedgehogSnuffle
            | SoundCue::HedgehogRustle
            | SoundCue::FrogCroak
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn creature_variants_are_distinct_non_clipping_and_fade_to_silence() {
        for cue in [
            SoundCue::BeeBuzz,
            SoundCue::HedgehogSnuffle,
            SoundCue::HedgehogRustle,
            SoundCue::FrogCroak,
        ] {
            let variants: Vec<_> = (0..3).map(|v| synthesize(cue, v)).collect();
            assert_ne!(variants[0], variants[1]);
            assert_ne!(variants[1], variants[2]);
            for wav in variants {
                let samples: Vec<_> = wav[44..]
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|s| i16::from_le_bytes([s[0], s[1]]))
                    .collect();
                assert_eq!(samples[0], 0);
                assert!(samples.last().unwrap().abs() < 10);
                let peak = samples.iter().map(|s| s.abs()).max().unwrap();
                assert!(peak > 1000 && peak < i16::MAX);
            }
        }
    }
}

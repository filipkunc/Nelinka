//! Nearby wildlife voices, observed independently of gameplay and undo state.
use crate::{objects::ObjectKind, simulation::Game, sound_cues::SoundCue};

#[derive(Clone, Copy, Debug)]
pub struct CreatureVoice {
    pub cue: SoundCue,
    pub gain: f32,
}

pub struct CreatureSounds {
    time: f32,
    next: Vec<f32>,
    gait: Vec<f32>,
    phases: Vec<u8>,
    ready: [f32; 4],
    seed: u32,
}
impl CreatureSounds {
    pub fn new(g: &Game) -> Self {
        Self {
            time: g.time,
            next: g
                .level
                .objects
                .iter()
                .map(|o| g.time + 0.15 + (o.id % 17) as f32 * 0.07)
                .collect(),
            gait: g.objects.iter().map(|s| s.gait_distance).collect(),
            phases: g.objects.iter().map(|s| s.phase).collect(),
            ready: [g.time; 4],
            seed: 0x62656573,
        }
    }
    pub fn update(&mut self, g: &Game) -> Vec<CreatureVoice> {
        if g.time < self.time || g.objects.len() != self.next.len() {
            *self = Self::new(g);
            return vec![];
        }
        if g.time == self.time {
            return vec![];
        }
        self.time = g.time;
        let mut candidates: [Option<CreatureVoice>; 4] = [None; 4];
        for (i, (object, state)) in g.level.objects.iter().zip(&g.objects).enumerate() {
            let took_off = self.phases[i] == 1 && state.phase == 2;
            self.phases[i] = state.phase;
            let (slot, cue, radius, interval) = match object.kind {
                ObjectKind::Bee => (0, SoundCue::BeeBuzz, 520., 1.45),
                ObjectKind::Hedgehog => (1, SoundCue::HedgehogSnuffle, 300., 2.1),
                ObjectKind::Frog => (2, SoundCue::FrogCroak, 740., 4.8),
                _ => continue,
            };
            if state.asleep > 0. || g.won {
                continue;
            }
            let gain = (1. - state.position.distance(g.position) / radius)
                .clamp(0., 1.)
                .powi(2);
            if slot == 1 && state.gait_distance - self.gait[i] >= 12. {
                self.gait[i] = state.gait_distance;
                if gain > 0.
                    && g.time >= self.ready[3]
                    && candidates[3].is_none_or(|old| gain > old.gain)
                {
                    candidates[3] = Some(CreatureVoice {
                        cue: SoundCue::HedgehogRustle,
                        gain,
                    });
                }
            }
            if gain <= 0. || g.time < self.ready[slot] || g.time < self.next[i] {
                continue;
            }
            // Wait for an actual crouch-to-hop transition, even when the call
            // cooldown expires while resting or already in flight.
            if slot == 2 && !took_off {
                continue;
            }
            self.seed ^= self.seed << 13;
            self.seed ^= self.seed >> 17;
            self.seed ^= self.seed << 5;
            self.next[i] = g.time + interval + (self.seed % 1000) as f32 / 1000. * interval * 0.45;
            let voice = CreatureVoice { cue, gain };
            if candidates[slot].is_none_or(|old| gain > old.gain) {
                candidates[slot] = Some(voice);
            }
        }
        // One voice per species bounds dense levels and keeps player cues clear.
        let mut voices = vec![];
        for (slot, candidate) in candidates.into_iter().enumerate() {
            if let Some(voice) = candidate {
                self.ready[slot] = g.time + [1.4, 0.9, 4.5, 0.38][slot];
                voices.push(voice);
            }
        }
        voices
    }
}

/// Distance to the entire authored water sheet, including the foot of tall falls.
/// A shared loop uses the strongest source so dense scenery cannot pile up gain.
pub fn waterfall_gain(g: &Game) -> f32 {
    if g.won {
        return 0.;
    }
    g.level
        .objects
        .iter()
        .zip(&g.objects)
        .filter(|(o, _)| o.kind == ObjectKind::Waterfall)
        .map(|(o, state)| {
            let (min, max) = o.bounds_at(state.position);
            let distance = g.position.distance(g.position.clamp(min, max));
            (1. - distance / 800.).clamp(0., 1.).powi(2)
        })
        .fold(0., f32::max)
}

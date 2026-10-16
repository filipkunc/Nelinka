//! Presentation-only sound transitions. No device, window, or gameplay mutations.
use crate::{objects::ObjectKind, simulation::Game};
use glam::Vec2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum SoundCue {
    Bark,
    Step,
    Jump,
    Land,
    Treat,
    Rescue,
    Key,
    Checkpoint,
    Spring,
    Activate,
    Calm,
    Splash,
    Respawn,
    Win,
}
impl SoundCue {
    pub const ALL: [Self; 14] = [
        Self::Bark,
        Self::Step,
        Self::Jump,
        Self::Land,
        Self::Treat,
        Self::Rescue,
        Self::Key,
        Self::Checkpoint,
        Self::Spring,
        Self::Activate,
        Self::Calm,
        Self::Splash,
        Self::Respawn,
        Self::Win,
    ];
}

/// Observe after each fixed simulation tick, including while muted. Recreate on
/// start/restart/restore so old pickups and checkpoints never replay their sounds.
pub struct SoundCues {
    time: f32,
    bark: f32,
    velocity_y: f32,
    grounded: bool,
    distance: f32,
    feet: Vec2,
    respawns: u64,
    checkpoint: Option<u32>,
    won: bool,
    collected: Vec<bool>,
    objects: Vec<(bool, bool, f32)>,
}
impl SoundCues {
    pub fn new(g: &Game) -> Self {
        Self {
            time: g.time,
            bark: g.bark,
            velocity_y: g.velocity.y,
            grounded: g.grounded,
            distance: g.distance,
            feet: g.feet(),
            respawns: g.respawn_count,
            checkpoint: g.checkpoint,
            won: g.won,
            collected: g.collected.clone(),
            objects: g
                .objects
                .iter()
                .map(|s| (s.activated, s.asleep > 0., s.spring_at))
                .collect(),
        }
    }
    pub fn update(&mut self, g: &Game) -> Vec<SoundCue> {
        if g.time < self.time
            || g.collected.len() != self.collected.len()
            || g.objects.len() != self.objects.len()
        {
            *self = Self::new(g);
            return vec![];
        }
        let mut cues = vec![];
        let mut emit = |cue| {
            if !cues.contains(&cue) {
                cues.push(cue);
            }
        };
        if g.bark > self.bark {
            emit(SoundCue::Bark);
        }
        for (collected, previous) in g.collected.iter().zip(&mut self.collected) {
            if *collected && !*previous {
                emit(SoundCue::Treat);
            }
            *previous = *collected;
        }
        let mut spring = false;
        for ((object, state), previous) in g
            .level
            .objects
            .iter()
            .zip(&g.objects)
            .zip(&mut self.objects)
        {
            if state.activated && !previous.0 {
                emit(match object.kind {
                    ObjectKind::Duckling => SoundCue::Rescue,
                    ObjectKind::Key | ObjectKind::Secret => SoundCue::Key,
                    _ => SoundCue::Activate,
                });
            }
            if state.asleep > 0. && !previous.1 {
                emit(SoundCue::Calm);
            }
            if state.spring_at > previous.2 && state.spring_at.is_finite() {
                spring = true;
                emit(SoundCue::Spring);
            }
            *previous = (state.activated, state.asleep > 0., state.spring_at);
        }
        if g.respawn_count != self.respawns {
            let water = g.level.objects.iter().any(|o| {
                o.kind == ObjectKind::Water
                    && (self.feet.x - o.position.x).abs() < o.size.x * 0.5 + 16.
                    && (self.feet.y - o.position.y).abs() < 60.
            });
            emit(if water {
                SoundCue::Splash
            } else {
                SoundCue::Respawn
            });
        } else {
            if !spring && g.velocity.y < -200. && self.velocity_y >= -1. {
                emit(SoundCue::Jump);
            }
            if !self.grounded && g.grounded && self.velocity_y > 120. {
                emit(SoundCue::Land);
            }
            if g.grounded
                && self.grounded
                && (g.distance / 36.).floor() > (self.distance / 36.).floor()
            {
                emit(SoundCue::Step);
            }
        }
        if g.checkpoint.is_some() && g.checkpoint != self.checkpoint {
            emit(SoundCue::Checkpoint);
        }
        if g.won && !self.won {
            emit(SoundCue::Win);
        }
        self.time = g.time;
        self.bark = g.bark;
        self.velocity_y = g.velocity.y;
        self.grounded = g.grounded;
        self.distance = g.distance;
        self.feet = g.feet();
        self.respawns = g.respawn_count;
        self.checkpoint = g.checkpoint;
        self.won = g.won;
        cues
    }
}

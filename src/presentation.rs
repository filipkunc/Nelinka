//! Interpolated display state between fixed physics steps. Never feeds collision.
use crate::simulation::Game;
use glam::{Vec2, vec2};

#[derive(Clone, Copy, Default, Debug)]
pub struct RenderPose {
    pub position: Vec2,
    pub feet: Vec2,
    pub velocity: Vec2,
    pub ground_angle: f32,
    pub grounded: bool,
    pub facing: f32,
    pub distance: f32,
    pub time: f32,
    pub landing_age: f32,
    pub respawn_count: u64,
}

impl RenderPose {
    pub(crate) fn capture(game: &Game) -> Self {
        Self {
            position: game.position,
            feet: if game.grounded {
                vec2(game.position.x, game.ground_visual_y)
            } else {
                game.feet()
            },
            velocity: game.velocity,
            ground_angle: game.ground_angle,
            grounded: game.grounded,
            facing: game.facing,
            distance: game.distance,
            time: game.time,
            landing_age: game.landing_age,
            respawn_count: game.respawn_count,
        }
    }

    pub(crate) fn interpolate(self, current: Self, alpha: f32) -> Self {
        if self.respawn_count != current.respawn_count {
            return current;
        }
        let alpha = alpha.clamp(0., 1.);
        let mix = |a: f32, b: f32| a + (b - a) * alpha;
        Self {
            position: self.position.lerp(current.position, alpha),
            feet: self.feet.lerp(current.feet, alpha),
            velocity: self.velocity.lerp(current.velocity, alpha),
            ground_angle: mix(self.ground_angle, current.ground_angle),
            distance: mix(self.distance, current.distance),
            time: mix(self.time, current.time),
            landing_age: if current.landing_age < self.landing_age {
                current.landing_age
            } else {
                mix(self.landing_age, current.landing_age)
            },
            ..current
        }
    }
}

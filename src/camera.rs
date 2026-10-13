//! Play camera behavior, kept independent of the window and renderer.
use crate::{presentation::RenderPose, simulation::HALF};
use glam::{Vec2, vec2};

#[derive(Default)]
pub struct FollowCamera {
    pub center: Vec2,
    previous_position: Vec2,
    respawn_count: u64,
}

impl FollowCamera {
    fn vertical_room(visible_height: f32) -> f32 {
        (visible_height * 0.5 - HALF.y - 16.).max(0.)
    }

    pub fn reset(&mut self, game: &RenderPose, look_ahead: f32, visible_height: f32) {
        let bias = 60_f32.min(Self::vertical_room(visible_height) * 0.6);
        self.center = game.position + vec2(look_ahead * game.facing, -bias);
        self.previous_position = game.position;
        self.respawn_count = game.respawn_count;
    }

    pub fn update(
        &mut self,
        game: &RenderPose,
        look_ahead: f32,
        visible_height: f32,
        elapsed: f32,
    ) {
        if self.respawn_count != game.respawn_count {
            // A teleport starts a new view; never pan across the intervening pit.
            self.reset(game, look_ahead, visible_height);
            return;
        }
        // Follow horizontal travel immediately. Only changes of look-ahead ease:
        // smoothing world position itself makes a stopped character slide back
        // on screen while the camera finishes catching up.
        self.center.x += game.position.x - self.previous_position.x;
        let room = Self::vertical_room(visible_height);
        let bias = 60_f32.min(room * 0.6);
        let target = game.position + vec2(look_ahead * game.facing, -bias);
        let elapsed = elapsed.clamp(0., 0.1);
        self.center.x += (target.x - self.center.x) * (1. - (-elapsed * 5.).exp());
        // Increase tracking continuously with fall speed before reaching the
        // viewport edge. Keep a final bound for resize/zoom and long frames.
        let lag_budget = ((room - bias) * 0.8).max(1.);
        let vertical_rate = 5_f32.max(game.velocity.y.abs() / lag_budget);
        self.center.y += (target.y - self.center.y) * (1. - (-elapsed * vertical_rate).exp());
        self.center.y = self
            .center
            .y
            .clamp(game.position.y - room, game.position.y + room);
        self.previous_position = game.position;
    }
}

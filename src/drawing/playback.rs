//! Fixed-step preview playtests own their simulation snapshot and never save it.
use crate::{
    camera::FollowCamera,
    document::Level,
    presentation::RenderPose,
    simulation::{DT, Game, Input},
};

pub struct Playback {
    pub game: Game,
    pub camera: FollowCamera,
    pub paused: bool,
    accumulator: f32,
}
impl Playback {
    pub fn new(level: &Level, visible_height: f32) -> Result<Self, String> {
        level.validate()?;
        if !level.objects.is_empty() {
            return Err("Play mode currently supports levels without objects; those levels remain view-only until their rendering is ported".into());
        }
        let mut value = Self {
            game: Game::new(level, None),
            camera: FollowCamera::default(),
            paused: false,
            accumulator: 0.,
        };
        value.reset_camera(visible_height);
        Ok(value)
    }
    pub fn pose(&self) -> RenderPose {
        self.game.render_pose(if self.game.won {
            1.
        } else {
            self.accumulator / DT
        })
    }
    pub fn advance(&mut self, elapsed: f32, input: Input, fall: bool, visible_height: f32) {
        if self.paused || self.game.won {
            return;
        }
        let elapsed = if elapsed.is_finite() {
            elapsed.clamp(0., 0.1)
        } else {
            0.
        };
        self.accumulator += elapsed;
        while self.accumulator >= DT {
            self.game.step_with_fall(input, fall);
            self.accumulator -= DT;
            if self.game.won {
                break;
            }
        }
        self.camera
            .update(&self.pose(), 100., visible_height, elapsed);
    }
    pub fn restart(&mut self, visible_height: f32) {
        self.game.restart();
        self.accumulator = 0.;
        self.paused = false;
        self.reset_camera(visible_height);
    }
    pub fn reset_camera(&mut self, visible_height: f32) {
        self.camera
            .reset(&self.game.render_pose(1.), 100., visible_height);
    }
}

//! Campaign presentation; the authored levels and progress stay in the headless core.
use crate::render::{PAPER, Renderer, View, button, label};
use macroquad::prelude::*;
use nelinka::{
    camera::FollowCamera,
    campaign::{self, Progress},
    simulation::{DT, Game, Input},
};

#[cfg(target_arch = "wasm32")]
#[link(wasm_import_module = "env")]
unsafe extern "C" {
    fn nelinka_player_mode() -> i32;
    fn nelinka_player_action() -> i32;
    fn nelinka_player_input() -> i32;
    fn nelinka_player_consumed();
    fn nelinka_player_load(pointer: *mut u8, capacity: usize) -> i32;
    fn nelinka_player_publish(pointer: *const u8, length: usize);
    fn nelinka_player_save(pointer: *const u8, length: usize);
}
pub fn enabled() -> bool {
    #[cfg(target_arch = "wasm32")]
    // Host returns a scalar; no shared memory.
    unsafe {
        nelinka_player_mode() == 1
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        false
    }
}
fn key_down(key: KeyCode) -> bool {
    !enabled() && is_key_down(key)
}
fn load() -> Progress {
    #[cfg(target_arch = "wasm32")]
    {
        let mut bytes = vec![0; 100_000];
        // Host bounds-checks against this allocated capacity.
        let len = unsafe { nelinka_player_load(bytes.as_mut_ptr(), bytes.len()) };
        if len > 0 && len as usize <= bytes.len() {
            return std::str::from_utf8(&bytes[..len as usize])
                .ok()
                .and_then(|s| Progress::from_json(s).ok())
                .unwrap_or_default();
        }
        Progress::default()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::fs::read_to_string("campaign-progress-v2.json")
            .or_else(|_| std::fs::read_to_string("campaign-progress.json"))
            .ok()
            .and_then(|s| Progress::from_json(&s).ok())
            .unwrap_or_default()
    }
}
fn save(progress: &Progress) {
    let json = serde_json::to_string(progress).expect("Serializable progress");
    #[cfg(target_arch = "wasm32")]
    // Host copies these borrowed bytes synchronously.
    unsafe {
        nelinka_player_save(json.as_ptr(), json.len());
    }
    #[cfg(not(target_arch = "wasm32"))]
    if let Err(error) = std::fs::write("campaign-progress-v2.json.tmp", json)
        .and_then(|_| std::fs::rename("campaign-progress-v2.json.tmp", "campaign-progress-v2.json"))
    {
        eprintln!("Could not save campaign: {error}");
    }
}

pub struct Player {
    game: Game,
    renderer: Renderer,
    sounds: crate::sound::Sounds,
    camera: FollowCamera,
    progress: Progress,
    index: usize,
    mode: &'static str,
    accumulator: f32,
    published: String,
}
impl Player {
    pub fn new(sounds: crate::sound::Sounds) -> Self {
        let progress = load();
        let index = progress.current;
        let game = Game::new(&campaign::level(index).unwrap(), None);
        let mut p = Self {
            game,
            renderer: Renderer::new(),
            sounds,
            camera: FollowCamera::default(),
            progress,
            index,
            mode: "menu",
            accumulator: 0.,
            published: String::new(),
        };
        p.reset_camera();
        p
    }
    fn zoom() -> f32 {
        (screen_height() / 620.)
            .min(screen_width() / 600.)
            .clamp(0.6, 1.8)
    }
    fn reset_camera(&mut self) {
        self.camera.reset(
            &self.game.render_pose(1.),
            100.,
            screen_height() / Self::zoom(),
        );
    }
    fn start(&mut self, index: usize, resume: bool) {
        if index >= campaign::COUNT {
            return;
        }
        self.index = index;
        self.game = Game::new(&campaign::level(index).unwrap(), None);
        if resume {
            let _ = self.game.restore_progress(&self.progress.runs[index]);
        }
        self.sounds.reset(&self.game);
        self.progress.update(index, &self.game);
        save(&self.progress);
        self.mode = "playing";
        self.accumulator = 0.;
        self.reset_camera();
    }
    fn action(&mut self, action: i32) {
        let previous_mode = self.mode;
        match action {
            1 => self.mode = "menu",
            2 if self.mode == "paused" => self.mode = "playing",
            2 => self.start(
                self.progress.current,
                !self.progress.completed[self.progress.current],
            ),
            3 => self.start(self.index, false),
            4 if self.game.won && self.index + 1 < campaign::COUNT => {
                self.start(self.index + 1, true)
            }
            5 if self.mode == "playing" => self.mode = "paused",
            10..=14 => {
                let index = (action - 10) as usize;
                self.start(index, !self.progress.completed[index]);
            }
            _ => {}
        }
        if self.mode != "playing" {
            self.accumulator = 0.;
            if previous_mode == "playing" {
                self.sounds.stop();
            }
        }
    }
    pub fn frame(&mut self) {
        #[cfg(target_arch = "wasm32")]
        // Scalar mailbox values, consumed once per frame.
        let (action, bits) = unsafe { (nelinka_player_action(), nelinka_player_input()) };
        #[cfg(not(target_arch = "wasm32"))]
        let (action, bits) = (0, 0);
        if enabled() {
            self.sounds.set_muted(bits & 16 != 0);
        } else if is_key_pressed(KeyCode::M) {
            self.sounds.set_muted(!self.sounds.muted());
        }
        self.action(action);
        if !enabled() && is_key_pressed(KeyCode::Escape) {
            self.action(if self.mode == "playing" {
                5
            } else if self.mode == "paused" {
                2
            } else {
                1
            });
        }
        if self.mode == "playing" {
            let input = Input {
                direction: (bits & 2 != 0 || key_down(KeyCode::Right) || key_down(KeyCode::D)) as u8
                    as f32
                    - (bits & 1 != 0 || key_down(KeyCode::Left) || key_down(KeyCode::A)) as u8
                        as f32,
                jump: bits & 4 != 0
                    || key_down(KeyCode::Space)
                    || key_down(KeyCode::Up)
                    || key_down(KeyCode::W),
                bark: bits & 8 != 0 || key_down(KeyCode::E),
            };
            let fall = bits & 32 != 0 || key_down(KeyCode::Down);
            self.accumulator = (self.accumulator + get_frame_time()).min(0.1);
            let stepped = self.accumulator >= DT;
            while self.accumulator >= DT {
                self.game.step_with_fall(input, fall);
                self.sounds.step(&self.game);
                self.accumulator -= DT;
            }
            if stepped {
                #[cfg(target_arch = "wasm32")]
                // Clear queued taps only after a simulation tick consumes them.
                unsafe {
                    nelinka_player_consumed();
                }
            }
            let previous = self.progress.clone();
            self.progress.update(self.index, &self.game);
            if previous != self.progress {
                save(&self.progress);
            }
            if self.game.won {
                self.mode = "won";
            }
        }
        let pose = self.game.render_pose(if self.mode == "playing" {
            self.accumulator / DT
        } else {
            1.
        });
        if self.mode == "playing" {
            self.camera.update(
                &pose,
                100.,
                screen_height() / Self::zoom(),
                get_frame_time(),
            );
        }
        self.renderer.scene(
            &self.game.level,
            View {
                center: self.camera.center,
                zoom: Self::zoom(),
                canvas: None,
            },
            Some((&self.game, pose)),
            None,
            false,
            false,
        );
        self.publish();
        if !enabled() {
            self.native_ui();
        }
    }
    fn publish(&mut self) {
        let json = serde_json::json!({"mode": self.mode, "index": self.index, "chapters": campaign::chapters(), "progress": self.progress, "rescued": self.game.rescued().0, "ducks": self.game.rescued().1, "treats": self.game.collected.iter().filter(|v| **v).count(), "totalTreats": self.game.collected.len(), "key": self.game.has_key(), "barking": self.game.bark > 0.}).to_string();
        if json == self.published {
            return;
        }
        #[cfg(target_arch = "wasm32")]
        // Host decodes synchronously and retains no pointer into WASM memory.
        unsafe {
            nelinka_player_publish(json.as_ptr(), json.len());
        }
        self.published = json;
    }
    fn native_ui(&mut self) {
        if button(
            if self.sounds.muted() {
                "Zvuk: vypnutý [M]"
            } else {
                "Zvuk: zapnutý [M]"
            },
            Rect::new(screen_width() - 210., 12., 194., 36.),
            false,
        ) {
            self.sounds.set_muted(!self.sounds.muted());
        }
        label(
            &format!(
                "{}   Kachňátka {}/{}   Pamlsky {}   Esc: pauza",
                self.game.level.name,
                self.game.rescued().0,
                self.game.rescued().1,
                self.game.collected.iter().filter(|v| **v).count()
            ),
            24.,
            36.,
            22.,
            PAPER,
        );
        if self.mode == "playing" {
            return;
        }
        draw_rectangle(
            0.,
            60.,
            screen_width(),
            screen_height() - 60.,
            Color::new(0.08, 0.15, 0.13, 0.9),
        );
        label("NELINKA — pět lesních dobrodružství", 40., 110., 30., PAPER);
        for (i, chapter) in campaign::chapters().iter().enumerate() {
            if button(
                &chapter.title,
                Rect::new(40., 145. + i as f32 * 52., 340., 44.),
                false,
            ) {
                self.action(10 + i as i32);
            }
        }
        if button("Pokračovat", Rect::new(420., 145., 220., 44.), false) {
            self.action(2);
        }
        label(
            "Šipky / A D: pohyb · mezerník: skok · E: štěknout",
            40.,
            450.,
            20.,
            PAPER,
        );
    }
}

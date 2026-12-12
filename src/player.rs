//! Campaign presentation; the authored levels and progress stay in the headless core.
use crate::platform::*;
use crate::render::{PAPER, Renderer, View, button, label};
use nelinka::{
    camera::FollowCamera,
    campaign::{self, Progress},
    custom_campaign::{CustomCampaign, SessionProgress},
    document::Level,
    simulation::{DT, Game, Input},
};

pub fn enabled() -> bool {
    #[cfg(target_arch = "wasm32")]
    {
        crate::web::player_mode()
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
        let mut text = crate::web::load("nelinka-campaign-v5");
        if text.is_empty() {
            text = crate::web::load("nelinka-campaign-v4");
        }
        if text.is_empty() {
            text = crate::web::load("nelinka-campaign-v3");
        }
        if text.is_empty() {
            text = crate::web::load("nelinka-campaign-v2");
        }
        if text.is_empty() {
            text = crate::web::load("nelinka-campaign-v1");
        }
        if text.len() > 100_000 {
            return Progress::default();
        }
        Progress::from_json(&text).unwrap_or_default()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::fs::read_to_string("campaign-progress-v5.json")
            .or_else(|_| std::fs::read_to_string("campaign-progress-v4.json"))
            .or_else(|_| std::fs::read_to_string("campaign-progress-v3.json"))
            .or_else(|_| std::fs::read_to_string("campaign-progress-v2.json"))
            .or_else(|_| std::fs::read_to_string("campaign-progress.json"))
            .ok()
            .and_then(|s| Progress::from_json(&s).ok())
            .unwrap_or_default()
    }
}
fn save(progress: &Progress) {
    let json = serde_json::to_string(progress).expect("Serializable progress");
    #[cfg(target_arch = "wasm32")]
    if !crate::web::save("nelinka-campaign-v5", &json) {
        crate::web::storage_error();
    }
    #[cfg(not(target_arch = "wasm32"))]
    if let Err(error) = std::fs::write("campaign-progress-v5.json.tmp", json)
        .and_then(|_| std::fs::rename("campaign-progress-v5.json.tmp", "campaign-progress-v5.json"))
    {
        eprintln!("Could not save campaign: {error}");
    }
}

pub struct Player {
    game: Game,
    renderer: Renderer,
    sounds: crate::sound::Sounds,
    camera: FollowCamera,
    progress: SessionProgress,
    levels: Vec<Level>,
    chapters: Vec<campaign::Chapter>,
    custom: Option<CustomCampaign>,
    index: usize,
    mode: &'static str,
    accumulator: f32,
    english: bool,
    published: String,
}
impl Player {
    pub fn new(sounds: crate::sound::Sounds) -> Self {
        #[cfg(target_arch = "wasm32")]
        let custom = CustomCampaign::from_json(&crate::web::custom_campaign()).ok();
        #[cfg(not(target_arch = "wasm32"))]
        let custom: Option<CustomCampaign> = None;
        let levels = custom
            .as_ref()
            .map(|c| c.levels.clone())
            .unwrap_or_else(|| {
                (0..campaign::COUNT)
                    .map(|i| campaign::level(i).unwrap())
                    .collect()
            });
        let chapters = custom
            .as_ref()
            .map(|c| {
                c.levels
                    .iter()
                    .enumerate()
                    .map(|(i, l)| campaign::Chapter {
                        id: i.to_string(),
                        title: l.name.clone(),
                        subtitle: c.name.clone(),
                        description: c.name.clone(),
                    })
                    .collect()
            })
            .unwrap_or_else(campaign::chapters);
        let progress = if custom.is_some() {
            SessionProgress::new(levels.len())
        } else {
            load().into()
        };
        #[cfg(target_arch = "wasm32")]
        let progress = if let Some(c) = &custom {
            let stored = crate::web::load("nelinka-custom-progress-v1");
            serde_json::from_str::<(CustomCampaign, SessionProgress)>(&stored)
                .ok()
                .filter(|(saved, p)| {
                    serde_json::to_string(saved).ok() == serde_json::to_string(c).ok()
                        && p.validate(&levels)
                })
                .map(|(_, p)| p)
                .unwrap_or(progress)
        } else {
            progress
        };
        let index = progress.current;
        let game = Game::new(&levels[index], None);
        let mut p = Self {
            game,
            renderer: Renderer::new(),
            sounds,
            camera: FollowCamera::default(),
            progress,
            levels,
            chapters,
            custom,
            index,
            mode: "menu",
            accumulator: 0.,
            english: false,
            published: String::new(),
        };
        p.localize_signs();
        p.reset_camera();
        p
    }
    fn save_progress(&self) {
        if self.custom.is_none() {
            save(&self.progress.builtin());
        }
        #[cfg(target_arch = "wasm32")]
        if let Some(c) = &self.custom {
            let text = serde_json::to_string(&(c, &self.progress)).expect("Serializable progress");
            if !crate::web::save("nelinka-custom-progress-v1", &text) {
                crate::web::storage_error();
            }
        }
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
        if index >= self.levels.len() {
            return;
        }
        self.index = index;
        self.game = Game::new(&self.levels[index], None);
        self.localize_signs();
        if resume {
            let _ = self.game.restore_progress(&self.progress.runs[index]);
        }
        self.sounds.reset(&self.game);
        self.progress.update(index, &self.game);
        self.save_progress();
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
            4 if self.game.won && self.index + 1 < self.levels.len() => {
                self.start(self.index + 1, true)
            }
            5 if self.mode == "playing" => self.mode = "paused",
            n if n >= 10 && (n - 10) < self.levels.len() as i32 => {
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
    fn localize_signs(&mut self) {
        if self.custom.is_none() {
            campaign::localize_signs(
                &mut self.game.level,
                &self.chapters[self.index].id,
                self.english,
            );
        }
    }
    fn set_english(&mut self, english: bool) {
        if self.english == english {
            return;
        }
        self.english = english;
        if self.custom.is_none() {
            self.chapters = if english {
                campaign::english_chapters()
            } else {
                campaign::chapters()
            };
        }
        self.localize_signs();
    }
    pub fn frame(&mut self, performance: &mut crate::performance::Performance) {
        #[cfg(target_arch = "wasm32")]
        // Scalar mailbox values, consumed once per frame.
        let (action, bits) = (crate::web::player_action(), crate::web::player_input());
        #[cfg(not(target_arch = "wasm32"))]
        let (action, bits) = (0, 0);
        if enabled() {
            self.set_english(bits & 64 != 0);
            self.sounds.set_muted(bits & 16 != 0);
        } else if is_key_pressed(KeyCode::M) {
            self.sounds.set_muted(!self.sounds.muted());
        }
        if action == 6 && self.mode == "paused" {
            performance.toggle();
        }
        if action == 7 && self.mode == "paused" {
            performance.bones = !performance.bones;
        }
        self.renderer.show_bones(performance.bones);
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
                direction: ((bits & 2 != 0 || key_down(KeyCode::Right) || key_down(KeyCode::D))
                    as u8 as f32
                    - (bits & 1 != 0 || key_down(KeyCode::Left) || key_down(KeyCode::A)) as u8
                        as f32)
                    * if bits & 128 != 0
                        || key_down(KeyCode::LeftShift)
                        || key_down(KeyCode::RightShift)
                    {
                        nelinka::animation::WALK_PACE
                    } else {
                        1.
                    },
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
                crate::web::player_consumed();
            }
            let previous = self.progress.clone();
            self.progress.update(self.index, &self.game);
            if previous != self.progress {
                self.save_progress();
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
        if !enabled() {
            self.native_ui(performance);
        }
        self.publish(performance);
    }
    fn publish(&mut self, performance: &crate::performance::Performance) {
        let json = serde_json::json!({"performanceOpen": performance.is_open(),"bones":performance.bones, "mode": self.mode, "index": self.index, "campaignName": self.custom.as_ref().map(|c| &c.name), "chapters": self.chapters, "progress": self.progress, "rescued": self.game.rescued().0, "ducks": self.game.rescued().1, "treats": self.game.collected.iter().filter(|v| **v).count(), "totalTreats": self.game.collected.len(), "key": self.game.has_key(), "barking": self.game.bark > 0.}).to_string();
        if json == self.published {
            return;
        }
        #[cfg(target_arch = "wasm32")]
        crate::web::publish(&json);
        self.published = json;
    }
    fn native_ui(&mut self, performance: &mut crate::performance::Performance) {
        let english = self.english;
        let tr = |cs: &'static str, en: &'static str| if english { en } else { cs };
        if button(
            if self.sounds.muted() {
                tr("Zvuk: vypnutý [M]", "Sound off [M]")
            } else {
                tr("Zvuk: zapnutý [M]", "Sound on [M]")
            },
            Rect::new(screen_width() - 210., 12., 194., 36.),
            false,
        ) {
            self.sounds.set_muted(!self.sounds.muted());
        }
        label(
            &format!(
                "{}   {} {}/{}   {} {}   Esc: {}",
                self.chapters[self.index].title,
                tr("Kachňátka", "Ducklings"),
                self.game.rescued().0,
                self.game.rescued().1,
                tr("Pamlsky", "Treats"),
                self.game.collected.iter().filter(|v| **v).count(),
                tr("pauza", "pause")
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
        label(
            tr(
                "NELINKA — pět lesních dobrodružství",
                "NELINKA — five forest adventures",
            ),
            40.,
            110.,
            30.,
            PAPER,
        );
        if button(
            tr("English", "Čeština"),
            Rect::new(420., 265., 220., 44.),
            false,
        ) {
            self.set_english(!english);
        }
        for i in 0..self.chapters.len() {
            if button(
                &self.chapters[i].title,
                Rect::new(40., 145. + i as f32 * 52., 340., 44.),
                false,
            ) {
                self.action(10 + i as i32);
            }
        }
        if button(
            tr("Pokračovat", "Continue"),
            Rect::new(420., 145., 220., 44.),
            false,
        ) {
            self.action(2);
        }
        if self.mode == "paused"
            && button(
                if performance.is_open() {
                    tr("Výkon (F10): zapnutý", "Performance (F10): on")
                } else {
                    tr("Výkon (F10): vypnutý", "Performance (F10): off")
                },
                Rect::new(420., 205., 300., 44.),
                performance.is_open(),
            )
        {
            performance.toggle();
        }
        if self.mode == "paused"
            && button(
                tr("Zobrazit kosti (F8)", "Show bones (F8)"),
                Rect::new(420., 325., 300., 44.),
                performance.bones,
            )
        {
            performance.bones = !performance.bones;
        }
        label(
            tr(
                "Šipky / A D: pohyb · mezerník: skok · E: štěknout",
                "Arrows / A D: move · Space: jump · E: bark",
            ),
            40.,
            490.,
            20.,
            PAPER,
        );
    }
}

mod ui;
#[cfg(not(target_arch = "wasm32"))]
mod workspace_ui;
use crate::platform::*;
use crate::{render::*, storage};
use nelinka::document::Material;
use nelinka::objects::{Object, ObjectHandle, ObjectKind};
use nelinka::{
    camera::FollowCamera,
    document::*,
    editor::*,
    simulation::{DT, Game, Input},
};

#[derive(Clone)]
enum Drag {
    ResizeObject {
        original: Object,
        handle: ObjectHandle,
        start: Vec2,
    },
    NewWater {
        start: Vec2,
        kind: ObjectKind,
    },
    Object {
        selection: Selection,
        start: Vec2,
        a: Vec2,
        b: Vec2,
        surface: Option<Surface>,
        handle: Option<SurfaceHandle>,
    },
    Erase {
        last: Vec2,
    },
    NewSurface {
        start: Vec2,
        tool: Tool,
    },
}

pub struct App {
    pub editor: Editor,
    #[cfg(target_arch = "wasm32")]
    tabs: nelinka::document_tabs::DocumentTabs,
    #[cfg(target_arch = "wasm32")]
    library: nelinka::browser_library::BrowserLibrary,
    game: Option<Game>,
    renderer: Renderer,
    sounds: crate::sound::Sounds,
    drag: Option<Drag>,
    last_mouse: Vec2,
    play_camera: FollowCamera,
    play_zoom: f32,
    test_position: Vec2,
    accumulator: f32,
    status: String,
    grid: bool,
    collisions: bool,
    ui: ui::EditorUi,
    #[cfg(not(target_arch = "wasm32"))]
    workspace: nelinka::workspace::Workspace,
    #[cfg(not(target_arch = "wasm32"))]
    workspace_ui: workspace_ui::WorkspaceUi,
}
impl App {
    pub fn new(play: bool, sounds: crate::sound::Sounds) -> Self {
        let demo = Level::from_json(include_str!("../levels/uvod.json"))
            .expect("Bundled level is validated by tests");
        let (level, status) = match storage::load() {
            Ok(l) => (l, "Loaded your saved level".into()),
            Err(_) => (
                demo,
                "Ready. Drag a terrain shape, then press Tab to play.".into(),
            ),
        };
        #[cfg(target_arch = "wasm32")]
        let (library, status) = {
            use nelinka::browser_library::{BrowserLibrary, STORAGE_KEY};
            let text = crate::web::load(STORAGE_KEY);
            if text.is_empty() {
                (BrowserLibrary::default(), status)
            } else {
                match BrowserLibrary::from_json(&text) {
                    Ok(library) => (library, status),
                    Err(error) => (
                        BrowserLibrary::default(),
                        format!("Could not load library: {error}"),
                    ),
                }
            }
        };
        let mut app = Self {
            #[cfg(not(target_arch = "wasm32"))]
            workspace: nelinka::workspace::Workspace::new(
                std::path::Path::new("levels")
                    .canonicalize()
                    .unwrap_or_else(|_| std::env::current_dir().unwrap()),
                if status == "Loaded your saved level" {
                    std::path::Path::new("level.json").canonicalize().ok()
                } else {
                    None
                },
            ),
            #[cfg(not(target_arch = "wasm32"))]
            workspace_ui: workspace_ui::WorkspaceUi::default(),
            #[cfg(target_arch = "wasm32")]
            tabs: nelinka::document_tabs::DocumentTabs::default(),
            #[cfg(target_arch = "wasm32")]
            library,
            test_position: level.spawn,
            editor: Editor::new(level),
            game: None,
            renderer: Renderer::new(),
            sounds,
            drag: None,
            last_mouse: Vec2::ZERO,
            play_camera: FollowCamera::default(),
            play_zoom: 1.5,
            accumulator: 0.,
            status,
            grid: false,
            collisions: false,
            ui: ui::EditorUi::default(),
        };
        app.editor.camera = app.editor.level.spawn + vec2(100., -80.);
        #[cfg(not(target_arch = "wasm32"))]
        {
            prevent_quit();
            app.refresh_explorer();
        }
        if play {
            app.start(false);
        }
        app
    }
    fn view(&self) -> View {
        View {
            canvas: Some(self.ui.canvas),
            center: if self.game.is_some() {
                self.play_camera.center
            } else {
                self.editor.camera
            },
            zoom: if self.game.is_some() {
                self.play_zoom
            } else {
                self.editor.zoom
            },
        }
    }
    fn look_ahead(&self, zoom: f32) -> f32 {
        (self.ui.canvas.w * 0.2 / zoom).clamp(35., 140.)
    }
    fn visible_height(&self, zoom: f32) -> f32 {
        self.ui.canvas.h.max(0.) / zoom
    }
    fn delete_selected(&mut self) {
        self.finish_drag();
        self.editor.delete_selection();
        self.status = "Removed selection. Ctrl+Z restores it.".into();
    }
    fn start(&mut self, here: bool) {
        self.finish_drag();
        self.ui.palette_drag = None;
        let g = Game::new(
            &self.editor.level,
            if here { Some(self.test_position) } else { None },
        );
        self.play_camera.reset(
            &g.render_pose(1.),
            self.look_ahead(self.play_zoom),
            self.visible_height(self.play_zoom),
        );
        self.sounds.reset(&g);
        self.game = Some(g);
        self.accumulator = 0.;
        self.status = "Playtest snapshot. Tab returns to your untouched document.".into();
    }
    fn stop(&mut self) {
        self.sounds.stop();
        self.game = None;
        self.accumulator = 0.;
        self.status = "Back in the editor. Camera, selection and undo history preserved.".into();
    }
    fn finish_drag(&mut self) {
        self.drag = None;
        if let Err(e) = self.editor.commit() {
            self.status = e;
        }
    }
    fn save(&mut self) {
        self.finish_drag();
        #[cfg(not(target_arch = "wasm32"))]
        self.save_tab();
        #[cfg(target_arch = "wasm32")]
        match self.save_browser() {
            Ok(()) => {
                self.editor.mark_saved();
                self.status = if cfg!(target_arch = "wasm32") {
                    "Saved in this browser. Export JSON for a portable copy."
                } else {
                    "Saved level.json in the working directory."
                }
                .into();
            }
            Err(e) => self.status = e,
        }
    }
    fn load(&mut self) {
        self.finish_drag();
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.workspace_ui.sidebar = workspace_ui::SidebarTab::Explorer;
            self.refresh_explorer();
            self.status = "Choose a level in Explorer, or use Open folder.".into();
        }
        #[cfg(target_arch = "wasm32")]
        match storage::load() {
            Ok(level) => {
                self.editor.begin();
                self.editor.level = level;
                self.editor.selection = None;
                let _ = self.editor.commit();
                self.editor.mark_saved();
                self.status = "Loaded saved level. Undo restores the previous document.".into();
            }
            Err(e) => self.status = e,
        }
    }
    #[cfg(target_arch = "wasm32")]
    fn persist_library(&self) -> Result<(), String> {
        if crate::web::save(
            nelinka::browser_library::STORAGE_KEY,
            &self.library.to_json()?,
        ) {
            Ok(())
        } else {
            Err("Browser storage is full or unavailable. Export JSON before closing.".into())
        }
    }
    #[cfg(target_arch = "wasm32")]
    fn save_browser(&mut self) -> Result<(), String> {
        storage::save(&self.editor.level)?;
        if self.library.contains(self.tabs.source()) {
            self.library
                .save(self.tabs.source(), self.editor.level.clone())?;
            self.persist_library()?;
        }
        Ok(())
    }
    #[cfg(target_arch = "wasm32")]
    fn open_browser(&mut self, level: Level, source: String) -> Result<(), String> {
        if self.game.is_some() {
            self.stop();
        }
        self.ui.sign = None;
        self.ui.property_edit = false;
        self.tabs.open(&mut self.editor, level, source)?;
        self.status = "Opened level tab. Each tab keeps its own edits and undo history.".into();
        Ok(())
    }
    #[cfg(target_arch = "wasm32")]
    fn workshop_request(&mut self) {
        let request = crate::web::workshop_request();
        if request.is_empty() {
            return;
        }
        let result = (|| -> Result<serde_json::Value, String> {
            let value: serde_json::Value =
                serde_json::from_str(&request).map_err(|e| e.to_string())?;
            let action = value["action"].as_str().ok_or("Missing action")?;
            let text = value["text"].as_str().unwrap_or("");
            self.finish_drag();
            match action {
                "inspect-import" => {
                    let value: serde_json::Value =
                        serde_json::from_str(text).map_err(|e| e.to_string())?;
                    let kind = if value["format"] == "nelinka-campaign" {
                        nelinka::custom_campaign::CustomCampaign::from_json(text)?;
                        "campaign"
                    } else {
                        Level::from_json(text)?;
                        "level"
                    };
                    return Ok(serde_json::json!({"kind":kind}));
                }
                "campaign-export" => return Ok(serde_json::json!(self.library.export_campaign()?)),
                "library-export" => return Ok(serde_json::json!(self.library.level(text)?)),
                "campaign-import" => {
                    self.library.import_campaign(text)?;
                    self.persist_library()?;
                }
                "campaign-name" => {
                    self.library.rename_campaign(text)?;
                    self.persist_library()?;
                }
                "chapter-add" => {
                    self.library.add_chapter(text)?;
                    self.persist_library()?;
                }
                "remove" => {
                    self.library.remove(text)?;
                    self.persist_library()?;
                }
                "chapter-up" | "chapter-down" => {
                    self.library.move_chapter(text, action == "chapter-up")?;
                    self.persist_library()?;
                }
                "save-library" => {
                    self.editor.begin();
                    self.editor.level.name = text.into();
                    self.editor.commit()?;
                    let source = self
                        .library
                        .save(self.tabs.source(), self.editor.level.clone())?;
                    self.tabs.bind(source)?;
                    self.persist_library()?;
                    self.editor.mark_saved();
                }
                "library-open" => {
                    self.open_browser(self.library.level(text)?.clone(), text.into())?
                }
                "campaign-open" | "builtin-customize" => {
                    if action == "builtin-customize" {
                        self.library
                            .customize_builtin(value["discard"].as_bool().unwrap_or(false))?;
                        self.persist_library()?;
                    }
                    let sources: Vec<_> = self
                        .library
                        .view()
                        .chapters
                        .into_iter()
                        .map(|c| c.source)
                        .collect();
                    for source in sources {
                        self.open_browser(self.library.level(&source)?.clone(), source)?;
                    }
                }
                "switch" | "close" => {
                    let id = text.parse::<u64>().map_err(|e| e.to_string())?;
                    if self.game.is_some() {
                        self.stop();
                    }
                    self.ui.sign = None;
                    self.ui.property_edit = false;
                    if action == "switch" {
                        self.tabs.switch(&mut self.editor, id)?;
                    } else {
                        self.tabs.close(
                            &mut self.editor,
                            id,
                            value["discard"].as_bool().unwrap_or(false),
                        )?;
                    }
                }
                "open" => self.open_browser(Level::from_json(text)?, String::new())?,
                "new" => {
                    let mut level = Level::demo();
                    level.name = "Untitled".into();
                    level.objects.clear();
                    level.treats.clear();
                    level.surfaces.truncate(1);
                    level.exit = level.spawn + glam::vec2(400., 0.);
                    self.open_browser(level, String::new())?;
                }
                "snapshot" => return Ok(serde_json::json!(self.editor.level)),
                _ => return Err("Unknown workshop action".into()),
            }
            Ok(serde_json::Value::Null)
        })();
        crate::web::workshop_reply(
            &match result {
                Ok(value) => serde_json::json!({"value":value}),
                Err(error) => serde_json::json!({"error":error}),
            }
            .to_string(),
        );
    }
    pub fn frame(&mut self, root: &mut eframe::egui::Ui, bones: bool) {
        #[cfg(not(target_arch = "wasm32"))]
        self.workspace_shortcuts();
        if !self.ui.keyboard && is_key_pressed(KeyCode::Tab) {
            if self.game.is_some() {
                self.stop();
            } else {
                self.start(false);
            }
        }
        #[cfg(target_arch = "wasm32")]
        self.workshop_request();
        self.ui(root);
        #[cfg(target_arch = "wasm32")]
        crate::web::workshop_zoom(self.view().zoom);
        #[cfg(target_arch = "wasm32")]
        crate::web::workshop_state(
            &serde_json::json!({
                "tabs":self.tabs.info(&self.editor), "library":self.library.view(),
            })
            .to_string(),
        );
        let mouse: Vec2 = mouse_position().into();
        let ctrl = is_key_down(KeyCode::LeftControl)
            || is_key_down(KeyCode::RightControl)
            || is_key_down(KeyCode::LeftSuper);
        if !self.ui.keyboard && is_key_pressed(KeyCode::Escape) {
            if self.game.is_some() {
                self.stop();
            } else {
                self.editor.cancel();
                self.drag = None;
            }
        }
        if !self.ui.keyboard && is_key_pressed(KeyCode::F5) {
            self.start(false);
        }
        if !self.ui.keyboard && is_key_pressed(KeyCode::F6) && self.game.is_none() {
            self.start(true);
        }
        if !self.ui.keyboard && is_key_pressed(KeyCode::F3) {
            self.collisions = !self.collisions;
        }
        if self.game.is_some() && self.view().contains(mouse) && !self.ui.pointer {
            self.play_zoom = (self.play_zoom * (mouse_wheel().1 * 0.12).exp()).clamp(0.5, 2.5);
        }
        let look_ahead = self.look_ahead(self.play_zoom);
        let visible_height = self.visible_height(self.play_zoom);
        if let Some(g) = &mut self.game {
            if !self.ui.keyboard && is_key_pressed(KeyCode::R) {
                g.restart();
                self.sounds.reset(g);
                self.play_camera
                    .reset(&g.render_pose(1.), look_ahead, visible_height);
                self.accumulator = 0.;
            }
            let fall = is_key_down(KeyCode::Down);
            let input = if self.ui.keyboard {
                Input::default()
            } else {
                Input {
                    bark: is_key_down(KeyCode::E),
                    direction: ((is_key_down(KeyCode::Right) || is_key_down(KeyCode::D)) as u8
                        as f32
                        - (is_key_down(KeyCode::Left) || is_key_down(KeyCode::A)) as u8 as f32)
                        * if is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift) {
                            nelinka::animation::WALK_PACE
                        } else {
                            1.
                        },
                    jump: is_key_down(KeyCode::Space)
                        || is_key_down(KeyCode::Up)
                        || is_key_down(KeyCode::W),
                }
            };
            self.accumulator = (self.accumulator + get_frame_time()).min(0.1);
            while self.accumulator >= DT {
                g.step_with_fall(input, fall);
                self.sounds.step(g);
                self.accumulator -= DT;
            }
            self.play_camera.update(
                &g.render_pose(self.accumulator / DT),
                look_ahead,
                visible_height,
                get_frame_time(),
            );
        } else {
            #[cfg(target_arch = "wasm32")]
            if !self.ui.keyboard && ctrl && is_key_pressed(KeyCode::S) {
                self.save();
            }
            #[cfg(target_arch = "wasm32")]
            if !self.ui.keyboard && ctrl && is_key_pressed(KeyCode::O) {
                self.load();
            }
            if !self.ui.keyboard && ctrl && is_key_pressed(KeyCode::Z) {
                self.finish_drag();
                if is_key_down(KeyCode::LeftShift) {
                    self.editor.redo();
                } else {
                    self.editor.undo();
                }
            }
            if !self.ui.keyboard && ctrl && is_key_pressed(KeyCode::Y) {
                self.finish_drag();
                self.editor.redo();
            }
            if !self.ui.keyboard && ctrl && is_key_pressed(KeyCode::D) {
                self.finish_drag();
                self.editor.duplicate_selection();
            }
            if !self.ui.keyboard
                && ctrl
                && (is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift))
            {
                if is_key_pressed(KeyCode::RightBracket) {
                    self.finish_drag();
                    self.editor.reorder_selection(true);
                }
                if is_key_pressed(KeyCode::LeftBracket) {
                    self.finish_drag();
                    self.editor.reorder_selection(false);
                }
            }
            if !self.ui.keyboard && is_key_pressed(KeyCode::Delete)
                || (!self.ui.keyboard && is_key_pressed(KeyCode::Backspace))
            {
                self.delete_selected();
            }
            if !self.ui.keyboard && is_key_pressed(KeyCode::G) {
                self.grid = !self.grid;
            }
            if !self.ui.keyboard && !ctrl && is_key_pressed(KeyCode::N) {
                self.editor.snap = !self.editor.snap;
            }
            if !self.ui.keyboard && !ctrl {
                for (key, tool) in [
                    (KeyCode::V, Tool::Select),
                    (KeyCode::B, Tool::Shape(Material::Grass)),
                    (KeyCode::E, Tool::Erase),
                    (KeyCode::P, Tool::Shape(Material::Wood)),
                    (KeyCode::C, Tool::Treat),
                ] {
                    if !self.ui.keyboard && is_key_pressed(key) {
                        self.finish_drag();
                        self.editor.tool = tool;
                    }
                }
            }
            if self.view().contains(mouse) && !self.ui.pointer {
                let view = self.view();
                let before = view.world(mouse);
                let (_, wheel) = mouse_wheel();
                if wheel != 0. {
                    self.editor.zoom = (self.editor.zoom * (wheel * 0.12).exp()).clamp(0.25, 2.5);
                    self.editor.camera += before - self.view().world(mouse);
                }
                if is_mouse_button_down(MouseButton::Middle) {
                    self.editor.camera -= (mouse - self.last_mouse) / self.editor.zoom;
                }
                self.test_position = self.view().world(mouse);
                self.pointer(mouse);
            }
            if is_mouse_button_released(MouseButton::Left)
                || is_mouse_button_released(MouseButton::Right)
            {
                self.finish_drag();
            }
        }
        let view = self.view();
        // Preview a disposable document through the exact same renderer as a
        // placed object, including its real dimensions, anchor, ID and layering.
        let preview = self
            .ui
            .palette_drag
            .filter(|_| view.contains(mouse))
            .map(|tool| {
                let mut level = self.editor.level.clone();
                place_default(&mut level, tool, self.editor.snapped(view.world(mouse)));
                level
            });
        let level = preview
            .as_ref()
            .unwrap_or_else(|| self.game.as_ref().map_or(&self.editor.level, |g| &g.level));
        // Keep diagnostics out of cached palette thumbnails.
        self.renderer.show_bones(bones);
        self.renderer.scene(
            level,
            view,
            self.game
                .as_ref()
                .map(|g| (g, g.render_pose(self.accumulator / DT))),
            if self.game.is_none() && preview.is_none() {
                self.editor.selection
            } else {
                None
            },
            self.grid && self.game.is_none(),
            self.collisions,
        );
        if self.game.is_none() && self.ui.palette_drag.is_none() {
            self.ghost(view, mouse);
        }
        self.renderer.show_bones(false);
        self.last_mouse = mouse;
    }
    fn pointer(&mut self, mouse: Vec2) {
        let p = self.view().world(mouse);
        let snapped = if self.editor.tool == Tool::Shape(Material::Wood) {
            self.editor.branch_anchor(p, 12. / self.editor.zoom)
        } else {
            self.editor.snapped(p)
        };
        let left = is_mouse_button_pressed(MouseButton::Left);
        if self.drag.is_none() && left {
            self.editor.begin();
            if self.editor.tool == Tool::Erase {
                self.editor.erase_at(p, 8. / self.editor.zoom);
                self.drag = Some(Drag::Erase { last: p });
            } else {
                match self.editor.tool {
                    Tool::Select => {
                        self.editor.selection = self.editor.pick(p, 12. / self.editor.zoom);
                        if let Some(selection) = self.editor.selection {
                            let surface = if let Selection::Surface(id) = selection {
                                self.editor
                                    .level
                                    .surfaces
                                    .iter()
                                    .find(|s| s.id == id)
                                    .cloned()
                            } else {
                                None
                            };
                            let (a, b) = match selection {
                                Selection::Surface(_) => {
                                    let s = surface.as_ref().unwrap();
                                    (s.a, s.b)
                                }
                                Selection::Object(id) => {
                                    let o = self
                                        .editor
                                        .level
                                        .objects
                                        .iter()
                                        .find(|o| o.id == id)
                                        .unwrap();
                                    (o.position, o.position)
                                }
                                Selection::Treat(id) => {
                                    let t = self
                                        .editor
                                        .level
                                        .treats
                                        .iter()
                                        .find(|t| t.id == id)
                                        .unwrap();
                                    (t.position, t.position)
                                }
                                Selection::Spawn => {
                                    (self.editor.level.spawn, self.editor.level.spawn)
                                }
                                Selection::Exit => (self.editor.level.exit, self.editor.level.exit),
                            };
                            let handle = self.editor.handle_at(p, 12. / self.editor.zoom);
                            self.drag = if let Some(handle) =
                                self.editor.object_handle_at(p, 12. / self.editor.zoom)
                            {
                                let Selection::Object(id) = selection else {
                                    unreachable!()
                                };
                                Some(Drag::ResizeObject {
                                    original: self
                                        .editor
                                        .level
                                        .objects
                                        .iter()
                                        .find(|o| o.id == id)
                                        .unwrap()
                                        .clone(),
                                    handle,
                                    start: snapped,
                                })
                            } else {
                                Some(Drag::Object {
                                    selection,
                                    start: snapped,
                                    a,
                                    b,
                                    surface,
                                    handle,
                                })
                            };
                        }
                    }
                    tool @ (Tool::Shape(_) | Tool::RampUp | Tool::RampDown | Tool::Trunk) => {
                        self.drag = Some(Drag::NewSurface {
                            start: snapped,
                            tool,
                        });
                    }
                    Tool::Object(
                        kind @ (ObjectKind::Water
                        | ObjectKind::Waterfall
                        | ObjectKind::CaveBackdrop),
                    ) => {
                        self.drag = Some(Drag::NewWater {
                            start: snapped,
                            kind,
                        });
                    }
                    Tool::Object(kind) => {
                        self.editor.place_object(kind, snapped);
                        self.editor.tool = Tool::Select;
                        self.status = format!(
                            "{} placed. Drag to move; adjust settings in the inspector.",
                            kind.name()
                        );
                    }
                    Tool::Tree => {
                        self.editor.selection =
                            place_default(&mut self.editor.level, Tool::Tree, snapped);
                        self.editor.tool = Tool::Select;
                        self.status = "Tree planted. Select individual pieces to reshape; P adds branches. Ctrl+Z undoes the whole tree.".into();
                    }
                    Tool::Treat => {
                        let id = self.editor.level.next_id();
                        self.editor.level.treats.push(Treat {
                            id,
                            position: snapped,
                        });
                        self.editor.selection = Some(Selection::Treat(id));
                    }
                    Tool::Spawn => {
                        self.editor.level.spawn = snapped;
                        self.editor.selection = Some(Selection::Spawn);
                    }
                    Tool::Exit => {
                        self.editor.level.exit = snapped;
                        self.editor.selection = Some(Selection::Exit);
                    }
                    Tool::Erase => {}
                }
            }
        }
        if let Some(drag) = self.drag.clone() {
            match drag {
                Drag::ResizeObject {
                    original,
                    handle,
                    start,
                } => {
                    self.editor
                        .resize_object(&original, handle, snapped - start);
                }
                Drag::NewWater { start, kind } if is_mouse_button_released(MouseButton::Left) => {
                    let object = water_shape(self.editor.level.next_id(), kind, start, snapped);
                    self.editor.selection = Some(Selection::Object(object.id));
                    self.editor.level.objects.push(object);
                    self.editor.tool = Tool::Select;
                    self.status =
                        "Drag square handles to resize; drag body to move. N toggles snapping."
                            .into();
                }
                Drag::Erase { last } => {
                    if last.distance(p) > 0.5 && is_mouse_button_down(MouseButton::Left) {
                        let count = (last.distance(p) / (8. / self.editor.zoom))
                            .ceil()
                            .clamp(1., 1000.) as usize;
                        for i in 1..=count {
                            self.editor.erase_at(
                                last.lerp(p, i as f32 / count as f32),
                                8. / self.editor.zoom,
                            );
                        }
                        self.drag = Some(Drag::Erase { last: p });
                    }
                }
                Drag::Object {
                    selection,
                    start,
                    a,
                    b,
                    surface,
                    handle,
                } => {
                    if is_mouse_button_down(MouseButton::Left) {
                        let delta = snapped - start;
                        if let (Some(original), Some(handle)) = (surface.as_ref(), handle) {
                            self.editor.resize_surface(original, handle, delta);
                        } else {
                            match selection {
                                Selection::Surface(id) => {
                                    if let Some(s) =
                                        self.editor.level.surfaces.iter_mut().find(|s| s.id == id)
                                    {
                                        s.a = a + delta;
                                        s.b = b + delta;
                                    }
                                }
                                Selection::Treat(id) => {
                                    if let Some(t) =
                                        self.editor.level.treats.iter_mut().find(|t| t.id == id)
                                    {
                                        t.position = a + delta;
                                    }
                                }
                                Selection::Object(id) => {
                                    if let Some(o) =
                                        self.editor.level.objects.iter_mut().find(|o| o.id == id)
                                    {
                                        o.position = a + delta;
                                    }
                                }
                                Selection::Spawn => self.editor.level.spawn = a + delta,
                                Selection::Exit => self.editor.level.exit = a + delta,
                            }
                        }
                    }
                }
                Drag::NewSurface { start, tool } if is_mouse_button_released(MouseButton::Left) => {
                    let id = self.editor.level.next_id();
                    if let Some(surface) = make_surface(tool, id, start, snapped) {
                        self.editor.level.surfaces.push(surface);
                        self.editor.selection = Some(Selection::Surface(id));
                        self.editor.tool = Tool::Select;
                        self.status="Shape selected. Round handles: ends. Square handle: thickness. Drag body to move.".into();
                    }
                }
                _ => {}
            }
        }
    }
    fn ghost(&self, view: View, mouse: Vec2) {
        if !view.contains(mouse) {
            return;
        }
        let p = if self.editor.tool == Tool::Shape(Material::Wood) {
            self.editor
                .branch_anchor(view.world(mouse), 12. / view.zoom)
        } else {
            self.editor.snapped(view.world(mouse))
        };
        if let Some(Drag::NewWater { start, kind }) = self.drag {
            self.renderer
                .object_preview(&water_shape(0, kind, start, p), view, &self.editor.level);
            return;
        }
        let (start, tool) = if let Some(Drag::NewSurface { start, tool }) = self.drag {
            (start, tool)
        } else {
            (p, self.editor.tool)
        };
        if tool == Tool::Tree {
            for shape in tree_surfaces(p) {
                self.renderer
                    .surface_preview(&shape, view, self.editor.level.season);
            }
        }
        if let Tool::Object(kind) = tool {
            self.renderer.object_preview(
                &Object::new(self.editor.level.next_id(), kind, p),
                view,
                &self.editor.level,
            );
        }
        if let Some(shape) = make_surface(tool, self.editor.level.next_id(), start, p) {
            self.renderer
                .surface_preview(&shape, view, self.editor.level.season);
            let polygon = nelinka::geometry::Polygon::from_surface(&shape);
            for (a, b) in polygon
                .points
                .iter()
                .zip(polygon.points.iter().cycle().skip(1))
            {
                let a = view.screen(*a);
                let b = view.screen(*b);
                draw_line(a.x, a.y, b.x, b.y, 2., INK);
            }
        }
    }
}

/// A click keeps useful defaults; dragging authors a rectangle in either direction.
fn water_shape(id: u32, kind: ObjectKind, start: Vec2, end: Vec2) -> Object {
    let mut object = Object::new(id, kind, start);
    if start.distance(end) >= 8. {
        let lo = start.min(end);
        object.size = (end - start)
            .abs()
            .clamp(Vec2::splat(8.), Vec2::splat(2048.));
        object.position = lo + vec2(object.size.x * 0.5, 0.);
    }
    object
}

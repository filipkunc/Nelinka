use crate::{render::*, storage};
use macroquad::prelude::*;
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
    game: Option<Game>,
    renderer: Renderer,
    drag: Option<Drag>,
    last_mouse: Vec2,
    play_camera: FollowCamera,
    play_zoom: f32,
    test_position: Vec2,
    accumulator: f32,
    status: String,
    grid: bool,
    collisions: bool,
    object_page: Option<usize>,
    editing_sign: bool,
}
impl App {
    pub fn new(play: bool) -> Self {
        let demo = Level::from_json(include_str!("../levels/meadow.json"))
            .expect("Bundled level is validated by tests");
        let (level, status) = match storage::load() {
            Ok(l) => (l, "Loaded your saved level".into()),
            Err(_) => (
                demo,
                "Ready. Drag a terrain shape, then press Tab to play.".into(),
            ),
        };
        let mut app = Self {
            test_position: level.spawn,
            editor: Editor::new(level),
            game: None,
            renderer: Renderer::new(),
            drag: None,
            last_mouse: Vec2::ZERO,
            play_camera: FollowCamera::default(),
            play_zoom: 1.5,
            accumulator: 0.,
            status,
            grid: true,
            collisions: false,
            object_page: None,
            editing_sign: false,
        };
        app.editor.camera = app.editor.level.spawn + vec2(100., -80.);
        if play {
            app.start(false);
        }
        app
    }
    fn view(&self) -> View {
        View {
            fullscreen: false,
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
    fn look_ahead(zoom: f32) -> f32 {
        ((screen_width() - PANEL * 2.) * 0.2 / zoom).clamp(35., 140.)
    }
    fn visible_height(zoom: f32) -> f32 {
        (screen_height() - TOP - 36.).max(0.) / zoom
    }
    fn delete_selected(&mut self) {
        self.finish_drag();
        self.editor.delete_selection();
        self.status = "Removed selection. Ctrl+Z restores it.".into();
    }
    fn start(&mut self, here: bool) {
        self.finish_drag();
        let g = Game::new(
            &self.editor.level,
            if here { Some(self.test_position) } else { None },
        );
        self.play_camera.reset(
            &g.render_pose(1.),
            Self::look_ahead(self.play_zoom),
            Self::visible_height(self.play_zoom),
        );
        self.game = Some(g);
        self.accumulator = 0.;
        self.status = "Playtest snapshot. Tab returns to your untouched document.".into();
    }
    fn stop(&mut self) {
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
        match storage::save(&self.editor.level) {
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
    pub fn frame(&mut self) {
        if self.editing_sign {
            self.sign_input();
            let view = self.view();
            self.renderer.scene(
                &self.editor.level,
                view,
                None,
                self.editor.selection,
                self.grid,
                self.collisions,
            );
            self.ui();
            return;
        }
        while get_char_pressed().is_some() {}
        let mouse: Vec2 = mouse_position().into();
        let ctrl = is_key_down(KeyCode::LeftControl)
            || is_key_down(KeyCode::RightControl)
            || is_key_down(KeyCode::LeftSuper);
        if is_key_pressed(KeyCode::Tab) {
            if self.game.is_some() {
                self.stop();
            } else {
                self.start(false);
            }
        }
        if is_key_pressed(KeyCode::Escape) {
            if self.game.is_some() {
                self.stop();
            } else {
                self.editor.cancel();
                self.drag = None;
            }
        }
        if is_key_pressed(KeyCode::F5) {
            self.start(false);
        }
        if is_key_pressed(KeyCode::F6) && self.game.is_none() {
            self.start(true);
        }
        if is_key_pressed(KeyCode::F3) {
            self.collisions = !self.collisions;
        }
        if self.game.is_some() && View::canvas_contains(mouse) {
            self.play_zoom = (self.play_zoom * (mouse_wheel().1 * 0.12).exp()).clamp(0.5, 2.5);
        }
        if let Some(g) = &mut self.game {
            if is_key_pressed(KeyCode::R) {
                g.restart();
                self.play_camera.reset(
                    &g.render_pose(1.),
                    Self::look_ahead(self.play_zoom),
                    Self::visible_height(self.play_zoom),
                );
                self.accumulator = 0.;
            }
            let input = Input {
                bark: is_key_down(KeyCode::E),
                direction: (is_key_down(KeyCode::Right) || is_key_down(KeyCode::D)) as u8 as f32
                    - (is_key_down(KeyCode::Left) || is_key_down(KeyCode::A)) as u8 as f32,
                jump: is_key_down(KeyCode::Space)
                    || is_key_down(KeyCode::Up)
                    || is_key_down(KeyCode::W),
            };
            self.accumulator = (self.accumulator + get_frame_time()).min(0.1);
            while self.accumulator >= DT {
                g.step(input);
                self.accumulator -= DT;
            }
            self.play_camera.update(
                &g.render_pose(self.accumulator / DT),
                Self::look_ahead(self.play_zoom),
                Self::visible_height(self.play_zoom),
                get_frame_time(),
            );
        } else {
            if ctrl && is_key_pressed(KeyCode::S) {
                self.save();
            }
            if ctrl && is_key_pressed(KeyCode::O) {
                self.load();
            }
            if ctrl && is_key_pressed(KeyCode::Z) {
                self.finish_drag();
                if is_key_down(KeyCode::LeftShift) {
                    self.editor.redo();
                } else {
                    self.editor.undo();
                }
            }
            if ctrl && is_key_pressed(KeyCode::Y) {
                self.finish_drag();
                self.editor.redo();
            }
            if ctrl && is_key_pressed(KeyCode::D) {
                self.finish_drag();
                self.editor.duplicate_selection();
            }
            if is_key_pressed(KeyCode::Delete) || is_key_pressed(KeyCode::Backspace) {
                self.delete_selected();
            }
            if is_key_pressed(KeyCode::G) {
                self.grid = !self.grid;
            }
            if is_key_pressed(KeyCode::N) {
                self.editor.snap = !self.editor.snap;
            }
            if !ctrl {
                for (key, tool) in [
                    (KeyCode::V, Tool::Select),
                    (KeyCode::B, Tool::Shape(Material::Grass)),
                    (KeyCode::E, Tool::Erase),
                    (KeyCode::P, Tool::Shape(Material::Wood)),
                    (KeyCode::C, Tool::Treat),
                ] {
                    if is_key_pressed(key) {
                        self.finish_drag();
                        self.editor.tool = tool;
                    }
                }
            }
            if View::canvas_contains(mouse) {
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
        let level = self.game.as_ref().map_or(&self.editor.level, |g| &g.level);
        self.renderer.scene(
            level,
            view,
            self.game
                .as_ref()
                .map(|g| (g, g.render_pose(self.accumulator / DT))),
            if self.game.is_none() {
                self.editor.selection
            } else {
                None
            },
            self.grid && self.game.is_none(),
            self.collisions,
        );
        if self.game.is_none() {
            self.ghost(view, mouse);
        }
        self.ui();
        self.last_mouse = mouse;
    }
    fn pointer(&mut self, mouse: Vec2) {
        let p = self.view().world(mouse);
        let snapped = self.editor.snapped(p);
        let left = is_mouse_button_pressed(MouseButton::Left);
        let right = is_mouse_button_pressed(MouseButton::Right);
        if self.drag.is_none() && (left || right) {
            self.editor.begin();
            if right || self.editor.tool == Tool::Erase {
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
                    tool @ (Tool::Shape(_) | Tool::RampUp | Tool::RampDown) => {
                        self.drag = Some(Drag::NewSurface {
                            start: snapped,
                            tool,
                        });
                    }
                    Tool::Object(kind @ (ObjectKind::Water | ObjectKind::Waterfall)) => {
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
                    if last.distance(p) > 0.5
                        && (is_mouse_button_down(MouseButton::Left)
                            || is_mouse_button_down(MouseButton::Right))
                    {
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
        if !View::canvas_contains(mouse) {
            return;
        }
        let p = self.editor.snapped(view.world(mouse));
        if let Some(Drag::NewWater { start, kind }) = self.drag {
            self.renderer
                .object_preview(&water_shape(0, kind, start, p), view);
            return;
        }
        let (start, tool) = if let Some(Drag::NewSurface { start, tool }) = self.drag {
            (start, tool)
        } else {
            (p, self.editor.tool)
        };
        if let Tool::Object(kind) = tool {
            self.renderer.object_preview(&Object::new(0, kind, p), view);
        }
        if let Some(shape) = make_surface(tool, 0, start, p) {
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
    fn ui(&mut self) {
        let w = screen_width();
        let h = screen_height();
        draw_rectangle(0., 0., w, TOP, INK);
        draw_rectangle(0., TOP, PANEL, h - TOP, INK);
        draw_rectangle(w - PANEL, TOP, PANEL, h - TOP, INK);
        draw_rectangle(0., h - 36., w, 36., Color::from_hex(0x142025));
        if self.editing_sign {
            label("EDIT SIGN", 20., 32., 24., PAPER);
            self.inspector(w - PANEL + 18., TOP + 64., false);
            label(
                "Type text. Enter saves the edit; Esc cancels it.",
                PANEL + 18.,
                54.,
                17.,
                ACCENT,
            );
            return;
        }
        label("NELINKA", 20., 32., 26., PAPER);
        label("WORLD WORKSHOP", 20., 56., 13., MUTED);
        label(
            &format!(
                "{}{}",
                self.editor.level.name,
                if self.editor.dirty() {
                    "  / unsaved"
                } else {
                    ""
                }
            ),
            PANEL + 18.,
            31.,
            20.,
            PAPER,
        );
        label(
            if self.game.is_some() {
                "PLAYTEST / isolated snapshot"
            } else {
                "EDITOR / terrain shapes & objects"
            },
            PANEL + 18.,
            54.,
            14.,
            MUTED,
        );
        let play = self.game.is_some();
        // Apply play-mode changes after drawing. The controls below read the same
        // snapshot of `self.game` as the scene already drawn for this frame.
        let toggle_play = button(
            if play { "Stop  [Tab]" } else { "Play  [Tab]" },
            Rect::new(w - 210., 18., 190., 42.),
            true,
        );
        let test_here =
            button("Test here [F6]", Rect::new(w - 390., 18., 168., 42.), false) && !play;
        label("TOOLS", 20., TOP + 26., 14., MUTED);
        if !play {
            let terrain_tools = [
                ("Select / move     V", Tool::Select),
                ("Grass shape       B", Tool::Shape(Material::Grass)),
                ("Soil shape", Tool::Shape(Material::Soil)),
                ("Wood shape       P", Tool::Shape(Material::Wood)),
                ("Ramp up  27 deg", Tool::RampUp),
                ("Ramp down  27 deg", Tool::RampDown),
                ("Erase                 E", Tool::Erase),
                ("Treat                  C", Tool::Treat),
                ("Start position", Tool::Spawn),
                ("Home / exit", Tool::Exit),
            ];
            let tools: Vec<_> = if let Some(page) = self.object_page {
                ObjectKind::ALL
                    .iter()
                    .skip(page * 8)
                    .take(if page == 0 { 8 } else { 9 })
                    .map(|kind| (kind.name(), Tool::Object(*kind)))
                    .collect()
            } else {
                terrain_tools.to_vec()
            };
            for (i, (name, tool)) in tools.into_iter().enumerate() {
                if button(
                    name,
                    Rect::new(16., TOP + 42. + i as f32 * 24., 192., 22.),
                    self.editor.tool == tool,
                ) {
                    self.finish_drag();
                    self.editor.tool = tool;
                }
            }
            if button(
                if self.object_page.is_some() {
                    "Terrain"
                } else {
                    "Objects"
                },
                Rect::new(16., TOP + 286., 92., 28.),
                self.object_page.is_some(),
            ) {
                self.finish_drag();
                self.object_page = if self.object_page.is_some() {
                    None
                } else {
                    Some(0)
                };
            }
            if let Some(page) = self.object_page
                && button(
                    if page == 0 { "More >" } else { "< Back" },
                    Rect::new(116., TOP + 286., 92., 28.),
                    false,
                )
            {
                self.object_page = Some(1 - page);
            }
            let y = TOP + 338.;
            if button("Undo", Rect::new(16., y, 92., 30.), false) {
                self.finish_drag();
                self.editor.undo();
            }
            if button("Redo", Rect::new(116., y, 92., 30.), false) {
                self.finish_drag();
                self.editor.redo();
            }
            if button("Save", Rect::new(16., y + 38., 92., 30.), false) {
                self.save();
            }
            if button("Load", Rect::new(116., y + 38., 92., 30.), false) {
                self.load();
            }
            if button(
                if self.editor.snap {
                    "Snap 16 px: ON"
                } else {
                    "Snap: OFF"
                },
                Rect::new(16., y + 80., 192., 30.),
                self.editor.snap,
            ) {
                self.editor.snap = !self.editor.snap;
            }
            if h > 700. && button("Objects tour", Rect::new(16., y + 120., 192., 30.), false) {
                self.finish_drag();
                self.editor.begin();
                self.editor.level = Level::from_json(include_str!("../levels/objects-tour.json"))
                    .expect("Validated object tour");
                self.editor.selection = None;
                let _ = self.editor.commit();
                self.editor.camera = self.editor.level.spawn + vec2(100., -80.);
                self.status = "Objects tour loaded. Undo restores your level; Tab to play.".into();
            }
            if h > 640. {
                label("Wheel: zoom / MMB: pan", 20., h - 67., 14., MUTED);
            }
        } else {
            label("Move        A / D", 20., TOP + 60., 19., PAPER);
            label("Jump         Space", 20., TOP + 92., 19., PAPER);
            label("Bark          E", 20., TOP + 124., 19., PAPER);
            label("R: restart / Tab: edit", 20., TOP + 156., 17., PAPER);
            let g = self.game.as_ref().unwrap();
            let collected = g.collected.iter().filter(|v| **v).count();
            label(
                &format!("TREATS    {collected} / {}", g.collected.len()),
                20.,
                TOP + 220.,
                19.,
                ACCENT,
            );
            let (rescued, total) = g.rescued();
            label(
                &if total > 0 {
                    format!("DUCKLINGS    {rescued} / {total}")
                } else {
                    "Collect every treat,".into()
                },
                20.,
                TOP + 255.,
                16.,
                MUTED,
            );
            label(
                if g.has_key() {
                    "KEY FOUND"
                } else {
                    "E: calm nearby enemies"
                },
                20.,
                TOP + 310.,
                16.,
                ACCENT,
            );
            label("then find the doghouse.", 20., TOP + 278., 16., MUTED);
            if g.won {
                label("HOME AT LAST!", 20., TOP + 340., 23., ACCENT);
                label("R to explore again", 20., TOP + 368., 16., PAPER);
            }
        }
        let x = w - PANEL + 18.;
        label("INSPECTOR", x, TOP + 26., 14., MUTED);
        self.inspector(x, TOP + 64., play);
        if button(
            if self.collisions {
                "Collision overlay: ON"
            } else {
                "Collision overlay: OFF"
            },
            Rect::new(x - 2., h - 122., 192., 32.),
            self.collisions,
        ) {
            self.collisions = !self.collisions;
        }
        label(
            &format!("Zoom  {:.0}%", self.view().zoom * 100.),
            x,
            h - 64.,
            16.,
            MUTED,
        );
        let limit = ((w - 32.) / 7.5) as usize;
        let message: String = self.status.chars().take(limit).collect();
        label(&message, 16., h - 13., 15., PAPER);
        if toggle_play {
            if play {
                self.stop();
            } else {
                self.start(false);
            }
        } else if test_here {
            self.start(true);
        }
    }
    fn inspector(&mut self, x: f32, y: f32, play: bool) {
        if play {
            label("The document is safe.", x, y, 17., PAPER);
            label("Stop to keep editing.", x, y + 27., 17., MUTED);
            if let Some(game) = &self.game {
                if let Some(sign) = game.level.objects.iter().find(|o| {
                    o.kind == ObjectKind::Sign && game.position.distance(o.position) < 180.
                }) {
                    label("NEARBY SIGN", x, y + 80., 14., ACCENT);
                    for (i, line) in sign.text.chars().collect::<Vec<_>>().chunks(23).enumerate() {
                        label(
                            &line.iter().collect::<String>(),
                            x,
                            y + 110. + i as f32 * 23.,
                            16.,
                            PAPER,
                        );
                    }
                }
                label(
                    if game.checkpoint.is_some() {
                        "Checkpoint reached"
                    } else {
                        "No checkpoint yet"
                    },
                    x,
                    y + 330.,
                    16.,
                    MUTED,
                );
            }
            return;
        }
        match self.editor.selection {
            Some(Selection::Surface(id)) => {
                let p = self
                    .editor
                    .level
                    .surfaces
                    .iter()
                    .find(|p| p.id == id)
                    .unwrap()
                    .clone();
                label(&format!("TERRAIN #{id}"), x, y, 20., PAPER);
                label(
                    &format!("A   {:.0}, {:.0}", p.a.x, p.a.y),
                    x,
                    y + 35.,
                    17.,
                    MUTED,
                );
                label(
                    &format!("B   {:.0}, {:.0}", p.b.x, p.b.y),
                    x,
                    y + 61.,
                    17.,
                    MUTED,
                );
                label(
                    &format!(
                        "Angle  {:.1} deg",
                        (p.b.y - p.a.y).atan2(p.b.x - p.a.x).to_degrees()
                    ),
                    x,
                    y + 92.,
                    17.,
                    PAPER,
                );
                label("Square handle: thickness.", x, y + 118., 15., MUTED);
                let material = button(
                    match p.material {
                        Material::Grass => "Material: grass",
                        Material::Soil => "Material: soil",
                        Material::Wood => "Material: wood",
                    },
                    Rect::new(x - 2., y + 134., 192., 28.),
                    false,
                );
                let way = button(
                    if p.one_way {
                        "Collision: one-way"
                    } else {
                        "Collision: solid"
                    },
                    Rect::new(x - 2., y + 170., 192., 28.),
                    false,
                );
                label(
                    &format!("Thickness  {:.0}", p.depth),
                    x,
                    y + 226.,
                    17.,
                    PAPER,
                );
                let minus = button("-", Rect::new(x - 2., y + 238., 90., 28.), false);
                let plus = button("+", Rect::new(x + 100., y + 238., 90., 28.), false);
                if material || way || minus || plus {
                    self.editor.begin();
                    let p = self
                        .editor
                        .level
                        .surfaces
                        .iter_mut()
                        .find(|p| p.id == id)
                        .unwrap();
                    if material {
                        p.material = match p.material {
                            Material::Grass => Material::Soil,
                            Material::Soil => Material::Wood,
                            Material::Wood => Material::Grass,
                        };
                    }
                    if way {
                        p.one_way = !p.one_way;
                    }
                    if minus {
                        p.depth = (p.depth - 16.).max(8.);
                    }
                    if plus {
                        p.depth = (p.depth + 16.).min(MAX_DEPTH);
                    }
                    let _ = self.editor.commit();
                }
                if button("Duplicate", Rect::new(x - 2., y + 274., 192., 28.), false) {
                    self.editor.duplicate_selection();
                }
                if button(
                    "Delete  [Del]",
                    Rect::new(x - 2., y + 308., 192., 28.),
                    false,
                ) {
                    self.delete_selected();
                }
            }
            Some(Selection::Object(id)) => self.object_inspector(id, x, y),
            Some(selected) => {
                label(
                    match selected {
                        Selection::Treat(_) => "TREAT",
                        Selection::Spawn => "START",
                        _ => "HOME",
                    },
                    x,
                    y,
                    20.,
                    PAPER,
                );
                label("Drag to reposition.", x, y + 36., 17., MUTED);
                if matches!(selected, Selection::Treat(_))
                    && button("Delete", Rect::new(x - 2., y + 65., 192., 32.), false)
                {
                    self.delete_selected();
                }
            }
            None => {
                label("Make a little adventure.", x, y, 17., PAPER);
                for (i, line) in [
                    "Drag to create a shape.",
                    "Grass, soil, wood or ramp.",
                    "V selects existing objects.",
                    "Square handle: thickness.",
                    "",
                    "E / right-click erases.",
                    "Play from the start,",
                    "or press F6 at the cursor.",
                    "",
                    "Esc cancels a drag.",
                    "Wheel: zoom",
                    "F3 shows collision.",
                ]
                .iter()
                .enumerate()
                {
                    label(line, x, y + 36. + i as f32 * 23., 16., MUTED);
                }
            }
        }
    }
    fn sign_input(&mut self) {
        let Some(Selection::Object(id)) = self.editor.selection else {
            self.editing_sign = false;
            return;
        };
        if is_key_pressed(KeyCode::Escape) {
            self.editor.cancel();
            self.editing_sign = false;
            return;
        }
        if let Some(o) = self.editor.level.objects.iter_mut().find(|o| o.id == id) {
            if is_key_pressed(KeyCode::Backspace) {
                o.text.pop();
            }
            while let Some(c) = get_char_pressed() {
                if !c.is_control() && o.text.len() + c.len_utf8() <= 160 {
                    o.text.push(c);
                }
            }
        }
        // Characters and Enter can arrive between the same two rendered frames.
        // Consume the text queue before committing that edit.
        if is_key_pressed(KeyCode::Enter) {
            self.finish_drag();
            self.editing_sign = false;
        }
    }
    fn object_inspector(&mut self, id: u32, x: f32, y: f32) {
        let Some(object) = self
            .editor
            .level
            .objects
            .iter()
            .find(|o| o.id == id)
            .cloned()
        else {
            return;
        };
        label(object.kind.name(), x, y, 21., PAPER);
        label(&format!("Object #{id}"), x, y + 25., 14., MUTED);
        if self.editing_sign {
            label("Type your sign text.", x, y + 64., 16., ACCENT);
            label("Enter: done / Esc: cancel", x, y + 90., 14., MUTED);
            for (i, line) in object
                .text
                .chars()
                .collect::<Vec<_>>()
                .chunks(23)
                .enumerate()
            {
                label(
                    &line.iter().collect::<String>(),
                    x,
                    y + 125. + i as f32 * 22.,
                    15.,
                    PAPER,
                );
            }
            return;
        }
        let mut edited = object.clone();
        let rows = if object.kind.enemy() {
            vec![("Patrol", object.travel.x), ("Speed", object.speed)]
        } else if matches!(
            object.kind,
            ObjectKind::MovingLog | ObjectKind::LeafLift | ObjectKind::FlowerBridge
        ) {
            vec![
                ("Width", object.size.x),
                ("Travel X", object.travel.x),
                ("Travel Y", object.travel.y),
                ("Period", object.period),
            ]
        } else if object.kind.platform()
            || matches!(
                object.kind,
                ObjectKind::Gate | ObjectKind::Water | ObjectKind::Waterfall
            )
        {
            vec![("Width", object.size.x), ("Height", object.size.y)]
        } else {
            vec![]
        };
        let rows: Vec<_> = rows
            .into_iter()
            .filter(|(name, _)| object.kind != ObjectKind::FlowerBridge || *name != "Period")
            .collect();
        for (i, (name, value)) in rows.iter().enumerate() {
            let row = y + 62. + i as f32 * 44.;
            label(&format!("{name} {value:.0}"), x, row + 18., 16., PAPER);
            let less = button("-", Rect::new(x + 120., row, 30., 26.), false);
            let more = button("+", Rect::new(x + 156., row, 30., 26.), false);
            if less || more {
                let delta = if more { 1. } else { -1. };
                match *name {
                    "Width" => edited.size.x = (value + 16. * delta).clamp(8., 2048.),
                    "Height" => edited.size.y = (value + 16. * delta).clamp(8., 2048.),
                    "Patrol" => edited.travel.x = (value + 16. * delta).clamp(0., 2048.),
                    "Speed" => edited.speed = (value + 10. * delta).clamp(0., 400.),
                    "Travel X" => edited.travel.x = (value + 16. * delta).clamp(-2048., 2048.),
                    "Travel Y" => edited.travel.y = (value + 16. * delta).clamp(-2048., 2048.),
                    "Period" => edited.period = (value + delta * 0.5).clamp(1., 60.),
                    _ => {}
                }
            }
        }
        if edited != object {
            self.editor.begin();
            *self
                .editor
                .level
                .objects
                .iter_mut()
                .find(|o| o.id == id)
                .unwrap() = edited;
            if let Err(error) = self.editor.commit() {
                self.status = error;
            }
        }
        let row = y + 70. + rows.len() as f32 * 44.;
        if button("Duplicate", Rect::new(x - 2., row, 192., 28.), false) {
            self.editor.duplicate_selection();
        }
        if button(
            "Delete [Del]",
            Rect::new(x - 2., row + 34., 192., 28.),
            false,
        ) {
            self.delete_selected();
        }
        if object.kind == ObjectKind::Sign
            && button(
                "Edit sign text",
                Rect::new(x - 2., row + 68., 192., 28.),
                false,
            )
        {
            self.editor.begin();
            self.editing_sign = true;
        }
        let hint = match object.kind {
            ObjectKind::FlowerBridge => "Bark near bell to bloom.",
            ObjectKind::Gate => "Collect a key to open.",
            ObjectKind::Checkpoint => "Touch while grounded.",
            ObjectKind::Water => "Drag squares to resize.",
            ObjectKind::Waterfall => "Scenery; add water below.",
            ObjectKind::LeafLift | ObjectKind::MovingLog => "Drag gold end to set travel.",
            ObjectKind::Mushroom => "Land on cap to bounce.",
            ObjectKind::Duckling => "Rescue all to reach home.",
            ObjectKind::SinkingStone => "Warns, sinks, then rises.",
            k if k.enemy() => "E: bark to calm nearby.",
            _ => "Drag to reposition.",
        };
        label(hint, x, row + 112., 14., MUTED);
        if !object.handles().is_empty() {
            label("Squares: size / N: snap", x, row + 134., 14., MUTED);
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

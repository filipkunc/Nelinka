use crate::{render::*, storage};
use macroquad::prelude::*;
use nelinka::document::Material;
use nelinka::{
    document::*,
    editor::*,
    geometry::Polygon,
    simulation::{DT, Game, Input},
};

#[derive(Clone)]
enum Drag {
    Object {
        selection: Selection,
        start: Vec2,
        a: Vec2,
        b: Vec2,
        endpoint: Option<usize>,
    },
    Paint {
        last: (i32, i32),
    },
    NewPlatform {
        start: Vec2,
    },
}

pub struct App {
    pub editor: Editor,
    game: Option<Game>,
    renderer: Renderer,
    drag: Option<Drag>,
    last_mouse: Vec2,
    play_camera: Vec2,
    test_position: Vec2,
    accumulator: f32,
    status: String,
    grid: bool,
    collisions: bool,
}
impl App {
    pub fn new(play: bool) -> Self {
        let demo = Level::from_json(include_str!("../levels/meadow.json"))
            .expect("Bundled level is validated by tests");
        let (level, status) = match storage::load() {
            Ok(l) => (l, "Loaded your saved level".into()),
            Err(_) => (
                demo,
                "Ready. Paint a hillside, then press Tab to play.".into(),
            ),
        };
        let mut app = Self {
            test_position: level.spawn,
            editor: Editor::new(level),
            game: None,
            renderer: Renderer::new(),
            drag: None,
            last_mouse: Vec2::ZERO,
            play_camera: Vec2::ZERO,
            accumulator: 0.,
            status,
            grid: true,
            collisions: false,
        };
        app.editor.zoom = ((screen_width() - PANEL * 2. - 48.) / 2000.).clamp(0.25, 0.85);
        app.editor.camera = vec2(900., 300.);
        if play {
            app.start(false);
        }
        app
    }
    fn view(&self) -> View {
        View {
            center: if self.game.is_some() {
                self.play_camera
            } else {
                self.editor.camera
            },
            zoom: if self.game.is_some() {
                0.85
            } else {
                self.editor.zoom
            },
        }
    }
    fn start(&mut self, here: bool) {
        self.finish_drag();
        let g = Game::new(
            &self.editor.level,
            if here { Some(self.test_position) } else { None },
        );
        self.play_camera = g.position + vec2(220., -70.);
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
        if let Some(g) = &mut self.game {
            if is_key_pressed(KeyCode::R) {
                g.restart();
                self.accumulator = 0.;
            }
            let input = Input {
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
            let target = g.position + vec2(160. * g.facing, -80.);
            self.play_camera = self
                .play_camera
                .lerp(target, 1. - (-get_frame_time().min(0.1) * 5.).exp());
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
                self.finish_drag();
                self.editor.delete_selection();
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
                    (KeyCode::B, Tool::Tile(TileKind::Grass)),
                    (KeyCode::E, Tool::Erase),
                    (KeyCode::P, Tool::Platform),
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
            self.game.as_ref(),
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
    fn pick(&self, p: Vec2) -> Option<Selection> {
        if p.distance(self.editor.level.spawn) < 28. {
            return Some(Selection::Spawn);
        }
        if p.distance(self.editor.level.exit) < 35. {
            return Some(Selection::Exit);
        }
        for t in self.editor.level.treats.iter().rev() {
            if p.distance(t.position) < 22. {
                return Some(Selection::Treat(t.id));
            }
        }
        for platform in self.editor.level.platforms.iter().rev() {
            if Polygon::platform(platform).contains(p)
                || p.distance(platform.a) < 12. / self.editor.zoom
                || p.distance(platform.b) < 12. / self.editor.zoom
            {
                return Some(Selection::Platform(platform.id));
            }
        }
        None
    }
    fn pointer(&mut self, mouse: Vec2) {
        let p = self.view().world(mouse);
        let snapped = self.editor.snapped(p);
        let cell = ((p.x / TILE).floor() as i32, (p.y / TILE).floor() as i32);
        let left = is_mouse_button_pressed(MouseButton::Left);
        let right = is_mouse_button_pressed(MouseButton::Right);
        if self.drag.is_none() && (left || right) {
            self.editor.begin();
            if right || matches!(self.editor.tool, Tool::Tile(_) | Tool::Erase) {
                self.drag = Some(Drag::Paint { last: cell });
                self.paint(cell, right);
            } else {
                match self.editor.tool {
                    Tool::Select => {
                        self.editor.selection = self.pick(p);
                        if let Some(selection) = self.editor.selection {
                            let (a, b) = match selection {
                                Selection::Platform(id) => {
                                    let s = self
                                        .editor
                                        .level
                                        .platforms
                                        .iter()
                                        .find(|s| s.id == id)
                                        .unwrap();
                                    (s.a, s.b)
                                }
                                Selection::Treat(id) => {
                                    let p = self
                                        .editor
                                        .level
                                        .treats
                                        .iter()
                                        .find(|s| s.id == id)
                                        .unwrap()
                                        .position;
                                    (p, p)
                                }
                                Selection::Spawn => {
                                    (self.editor.level.spawn, self.editor.level.spawn)
                                }
                                Selection::Exit => (self.editor.level.exit, self.editor.level.exit),
                            };
                            let endpoint = if matches!(selection, Selection::Platform(_)) {
                                if p.distance(a) < 12. / self.editor.zoom {
                                    Some(0)
                                } else if p.distance(b) < 12. / self.editor.zoom {
                                    Some(1)
                                } else {
                                    None
                                }
                            } else {
                                None
                            };
                            self.drag = Some(Drag::Object {
                                selection,
                                start: snapped,
                                a,
                                b,
                                endpoint,
                            });
                        }
                    }
                    Tool::Platform => self.drag = Some(Drag::NewPlatform { start: snapped }),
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
                    _ => {}
                }
            }
        }
        if let Some(drag) = self.drag.clone() {
            match drag {
                Drag::Paint { last } => {
                    if is_mouse_button_down(MouseButton::Left)
                        || is_mouse_button_down(MouseButton::Right)
                    {
                        let count = (cell.0 - last.0)
                            .abs()
                            .max((cell.1 - last.1).abs())
                            .clamp(1, 500);
                        for i in 0..=count {
                            let t = i as f32 / count as f32;
                            let c = (
                                (last.0 as f32 + (cell.0 - last.0) as f32 * t).round() as i32,
                                (last.1 as f32 + (cell.1 - last.1) as f32 * t).round() as i32,
                            );
                            self.paint(c, is_mouse_button_down(MouseButton::Right));
                        }
                        self.drag = Some(Drag::Paint { last: cell });
                    }
                }
                Drag::Object {
                    selection,
                    start,
                    a,
                    b,
                    endpoint,
                } => {
                    if is_mouse_button_down(MouseButton::Left) {
                        let delta = snapped - start;
                        match selection {
                            Selection::Platform(id) => {
                                if let Some(platform) =
                                    self.editor.level.platforms.iter_mut().find(|p| p.id == id)
                                {
                                    platform.a = if endpoint == Some(1) { a } else { a + delta };
                                    platform.b = if endpoint == Some(0) { b } else { b + delta };
                                }
                            }
                            Selection::Treat(id) => {
                                if let Some(t) =
                                    self.editor.level.treats.iter_mut().find(|p| p.id == id)
                                {
                                    t.position = a + delta;
                                }
                            }
                            Selection::Spawn => self.editor.level.spawn = a + delta,
                            Selection::Exit => self.editor.level.exit = a + delta,
                        }
                    }
                }
                Drag::NewPlatform { start } if is_mouse_button_released(MouseButton::Left) => {
                    let (a, b) = if start.x < snapped.x {
                        (start, snapped)
                    } else {
                        (snapped, start)
                    };
                    if b.x - a.x >= 32. {
                        let id = self.editor.level.next_id();
                        self.editor.level.platforms.push(Platform {
                            id,
                            a,
                            b,
                            depth: 28.,
                            material: Material::Wood,
                            one_way: true,
                        });
                        self.editor.selection = Some(Selection::Platform(id));
                    }
                }
                _ => {}
            }
        }
    }
    fn paint(&mut self, cell: (i32, i32), erase: bool) {
        let kind = if erase {
            None
        } else {
            match self.editor.tool {
                Tool::Tile(kind) => Some(kind),
                _ => None,
            }
        };
        if cell.0.abs_diff(0) <= 1500 && cell.1.abs_diff(0) <= 1500 {
            self.editor.level.paint(cell.0, cell.1, kind);
        }
    }
    fn ghost(&self, view: View, mouse: Vec2) {
        if !View::canvas_contains(mouse) {
            return;
        }
        let p = view.world(mouse);
        if matches!(self.editor.tool, Tool::Tile(_) | Tool::Erase) {
            let p = view.screen((p / TILE).floor() * TILE);
            draw_rectangle_lines(p.x, p.y, TILE * view.zoom, TILE * view.zoom, 2., INK);
        }
        if let Some(Drag::NewPlatform { start }) = self.drag {
            let a = view.screen(start);
            let b = view.screen(self.editor.snapped(p));
            draw_line(a.x, a.y, b.x, b.y, 6., Color::from_hex(0x6f5132));
        }
    }
    fn ui(&mut self) {
        let w = screen_width();
        let h = screen_height();
        draw_rectangle(0., 0., w, TOP, INK);
        draw_rectangle(0., TOP, PANEL, h - TOP, INK);
        draw_rectangle(w - PANEL, TOP, PANEL, h - TOP, INK);
        draw_rectangle(0., h - 36., w, 36., Color::from_hex(0x142025));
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
                "EDITOR / textured terrain & objects"
            },
            PANEL + 18.,
            54.,
            14.,
            MUTED,
        );
        let play = self.game.is_some();
        if button(
            if play { "Stop  [Tab]" } else { "Play  [Tab]" },
            Rect::new(w - 210., 18., 190., 42.),
            true,
        ) {
            if play {
                self.stop();
            } else {
                self.start(false);
            }
        }
        if button("Test here [F6]", Rect::new(w - 390., 18., 168., 42.), false) && !play {
            self.start(true);
        }
        label("TOOLS", 20., TOP + 26., 14., MUTED);
        if !play {
            let tools = [
                ("Select / move     V", Tool::Select),
                ("Grass tile          B", Tool::Tile(TileKind::Grass)),
                ("Soil tile", Tool::Tile(TileKind::Soil)),
                ("Slope up     /", Tool::Tile(TileKind::Rise)),
                ("Slope down", Tool::Tile(TileKind::Fall)),
                ("Erase                 E", Tool::Erase),
                ("Platform            P", Tool::Platform),
                ("Treat                  C", Tool::Treat),
                ("Start position", Tool::Spawn),
                ("Home / exit", Tool::Exit),
            ];
            for (i, (name, tool)) in tools.into_iter().enumerate() {
                if button(
                    name,
                    Rect::new(16., TOP + 42. + i as f32 * 28., 192., 25.),
                    self.editor.tool == tool,
                ) {
                    self.finish_drag();
                    self.editor.tool = tool;
                }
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
            if h > 640. {
                label("Wheel: zoom / MMB: pan", 20., h - 67., 14., MUTED);
            }
        } else {
            label("Move        A / D", 20., TOP + 60., 19., PAPER);
            label("Jump         Space", 20., TOP + 92., 19., PAPER);
            label("Restart      R", 20., TOP + 124., 19., PAPER);
            label("Edit           Tab", 20., TOP + 156., 19., PAPER);
            let g = self.game.as_ref().unwrap();
            let collected = g.collected.iter().filter(|v| **v).count();
            label(
                &format!("TREATS    {collected} / {}", g.collected.len()),
                20.,
                TOP + 220.,
                19.,
                ACCENT,
            );
            label("Collect every treat,", 20., TOP + 255., 16., MUTED);
            label("then find the home flag.", 20., TOP + 278., 16., MUTED);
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
            &format!("Zoom  {:.0}%", self.editor.zoom * 100.),
            x,
            h - 64.,
            16.,
            MUTED,
        );
        let limit = ((w - 32.) / 7.5) as usize;
        let message: String = self.status.chars().take(limit).collect();
        label(&message, 16., h - 13., 15., PAPER);
    }
    fn inspector(&mut self, x: f32, y: f32, play: bool) {
        if play {
            label("The document is safe.", x, y, 17., PAPER);
            label("Stop to keep editing.", x, y + 27., 17., MUTED);
            return;
        }
        match self.editor.selection {
            Some(Selection::Platform(id)) => {
                let p = self
                    .editor
                    .level
                    .platforms
                    .iter()
                    .find(|p| p.id == id)
                    .unwrap()
                    .clone();
                label(&format!("PLATFORM #{id}"), x, y, 20., PAPER);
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
                label("Drag an endpoint to tilt.", x, y + 118., 15., MUTED);
                let wood = p.material == Material::Wood;
                let material = button(
                    if wood {
                        "Material: wood"
                    } else {
                        "Material: grass"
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
                    &format!("Depth  {:.0} px", p.depth),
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
                        .platforms
                        .iter_mut()
                        .find(|p| p.id == id)
                        .unwrap();
                    if material {
                        p.material = if wood {
                            Material::Grass
                        } else {
                            Material::Wood
                        };
                    }
                    if way {
                        p.one_way = !p.one_way;
                    }
                    if minus {
                        p.depth = (p.depth - 4.).max(8.);
                    }
                    if plus {
                        p.depth = (p.depth + 4.).min(256.);
                    }
                    let _ = self.editor.commit();
                }
                if button("Duplicate", Rect::new(x - 2., y + 280., 132., 28.), false) {
                    self.editor.duplicate_selection();
                }
                if button("Delete", Rect::new(x + 138., y + 280., 54., 28.), false) {
                    self.editor.delete_selection();
                }
            }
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
                    self.editor.delete_selection();
                }
            }
            None => {
                label("Make a little adventure.", x, y, 17., PAPER);
                for (i, line) in [
                    "Paint terrain with tiles.",
                    "Drag to draw a platform.",
                    "Select its endpoints",
                    "to change the slope.",
                    "",
                    "Place treats and a home.",
                    "Play from the start,",
                    "or press F6 at the cursor.",
                    "",
                    "Esc cancels a drag.",
                    "G toggles the grid.",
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
}

use crate::scenery::Scenery;
mod branch;
mod lighting;
mod season;
use crate::platform::*;
use nelinka::animation;
use nelinka::document::Material;
use nelinka::{
    document::*,
    editor::Selection,
    geometry::{Polygon, clip_rect, exposed_top_by, texture_pieces},
    presentation::RenderPose,
    simulation::Game,
};

pub const PANEL: f32 = 224.;
pub const TOP: f32 = if cfg!(target_arch = "wasm32") {
    88.
} else {
    126.
};
pub const INK: Color = Color::new(0.075, 0.11, 0.13, 1.);
pub const ACCENT: Color = Color::new(0.57, 0.88, 0.67, 1.);
pub const PAPER: Color = Color::new(0.91, 0.94, 0.89, 1.);
// A single font atlas lasts for the graphics process, like Macroquad's default font.
// It must not be destroyed by a TLS destructor after the OpenGL context has gone away.
static FONT: std::sync::OnceLock<Font> = std::sync::OnceLock::new();

#[derive(Clone, Copy)]
pub struct View {
    pub center: Vec2,
    pub zoom: f32,
    pub canvas: Option<Rect>,
}
impl View {
    pub fn origin(&self) -> Vec2 {
        self.bounds().center()
    }
    pub fn margin(&self) -> Vec2 {
        self.bounds().point()
    }
    pub fn screen(&self, p: Vec2) -> Vec2 {
        (p - self.center) * self.zoom + self.origin()
    }
    pub fn world(&self, p: Vec2) -> Vec2 {
        (p - self.origin()) / self.zoom + self.center
    }
    pub fn contains(&self, p: Vec2) -> bool {
        self.bounds().contains(p)
    }
    pub fn bounds(&self) -> Rect {
        self.canvas
            .unwrap_or(Rect::new(0., 0., screen_width(), screen_height()))
    }
}

struct TextureMapping {
    region: [f32; 4],
    origin: Vec2,
    tangent: Vec2,
    fade_depth: Option<f32>,
    tint: [f32; 4],
}

pub struct Renderer {
    scenery: Scenery,
    object_art: crate::object_render::ObjectArt,
    water: crate::water::WaterRenderer,
    effects: crate::effects::Effects,
    actions: Texture2D,
    walk: Texture2D,
    cached_level: Option<Level>,
    cached_terrain: std::collections::HashMap<nelinka::draw_order::DrawItem, Vec<Command>>,
    cached_polygons: Vec<Polygon>,
    cached_occluders: Vec<nelinka::lighting::Occluder>,
    shadow_textures: Vec<lighting::LightTexture>,
}
pub(crate) fn bone_chain(points: &[Vec2], far: bool) {
    let color = if far {
        Color::new(1., 0.63, 0.12, 1.)
    } else {
        Color::new(0.15, 1., 1., 1.)
    };
    for (width, ink) in [(3.5, INK), (1.6, color)] {
        for pair in points.windows(2) {
            draw_line(pair[0].x, pair[0].y, pair[1].x, pair[1].y, width, ink);
        }
        for p in points {
            draw_circle(p.x, p.y, width * 0.65, ink);
        }
    }
}
impl Renderer {
    pub fn show_bones(&mut self, show: bool) {
        self.object_art.show_bones = show;
    }

    pub fn new() -> Self {
        FONT.get_or_init(|| {
            let font = load_ttf_font_from_bytes(include_bytes!("../assets/NotoSans-Regular.ttf"))
                .expect("Embedded Noto Sans font");
            font.populate_font_cache(
                &Font::ascii_character_list(),
                (24. * screen_dpi_scale()).ceil() as u16,
            );
            font
        });
        let scenery = Scenery::new();
        let (ground, air) = nelinka::animation::paint::textures();
        let actions = Texture2D::from_rgba8(air.width(), air.height(), &air);
        let walk = Texture2D::from_rgba8(ground.width(), ground.height(), &ground);
        actions.set_filter(FilterMode::Linear);
        walk.set_filter(FilterMode::Linear);
        let object_art = crate::object_render::ObjectArt::new(scenery.terrain.clone());
        Self {
            scenery,
            object_art,
            water: crate::water::WaterRenderer::new(),
            effects: crate::effects::Effects::default(),
            actions,
            walk,
            cached_level: None,
            cached_terrain: Default::default(),
            cached_polygons: Vec::new(),
            cached_occluders: Vec::new(),
            shadow_textures: Vec::new(),
        }
    }
    /// The palette reuses its render targets when a tab changes tileset.
    pub fn paint_thumbnail(
        &self,
        target: &RenderTarget,
        tool: nelinka::editor::Tool,
        season: Season,
    ) {
        use nelinka::{
            editor::{Tool, make_surface},
            objects::{Object, ObjectKind},
        };
        let mut camera = Camera2D::from_display_rect(Rect::new(0., 0., 152., 120.));
        camera.render_target = Some(target.clone());
        camera.zoom.y = -camera.zoom.y;
        set_camera(&camera);
        clear_background(Color::new(0., 0., 0., 0.));
        let bounds = match tool {
            Tool::Trunk => Rect::new(-64., -344., 128., 368.),
            Tool::Tree => Rect::new(-248., -416., 512., 448.),
            Tool::Shape(Material::Wood) => Rect::new(-12., -35., 152., 80.),
            Tool::Shape(_) => Rect::new(-12., -16., 152., 104.),
            Tool::RampUp | Tool::RampDown => Rect::new(-12., -12., 152., 152.),
            Tool::Spawn => Rect::new(-45., -80., 90., 100.),
            Tool::Exit => Rect::new(-85., -120., 170., 140.),
            Tool::Object(kind) => match kind {
                ObjectKind::FlowerBridge => Rect::new(-45., -35., 560., 200.),
                ObjectKind::LeafLift => Rect::new(-95., -15., 190., 90.),
                ObjectKind::Hedgehog | ObjectKind::Frog | ObjectKind::Bee => {
                    Rect::new(-45., -70., 90., 85.)
                }
                ObjectKind::Duckling => Rect::new(-35., -40., 70., 80.),
                ObjectKind::Mushroom => Rect::new(-55., -10., 110., 80.),
                _ => {
                    let o = Object::new(0, kind, Vec2::ZERO);
                    let (lo, hi) = o.bounds_at(Vec2::ZERO);
                    Rect::new(lo.x - 15., lo.y - 15., hi.x - lo.x + 30., hi.y - lo.y + 30.)
                }
            },
            _ => Rect::new(-30., -30., 60., 60.),
        };
        let view = View {
            center: bounds.center(),
            zoom: (140. / bounds.w).min(108. / bounds.h),
            canvas: Some(Rect::new(0., 0., 152., 120.)),
        };
        if let Some(surface) = make_surface(tool, 0, Vec2::ZERO, Vec2::ZERO) {
            self.surface_preview(&surface, view, season);
        } else {
            match tool {
                Tool::Tree => {
                    for surface in nelinka::editor::tree_surfaces(Vec2::ZERO) {
                        self.surface_preview(&surface, view, season);
                    }
                }
                Tool::Object(kind) => {
                    let mut object = Object::new(0, kind, Vec2::ZERO);
                    if kind == ObjectKind::LeafLift {
                        object.travel = Vec2::ZERO;
                    }
                    if matches!(kind, ObjectKind::Water | ObjectKind::Waterfall) {
                        self.water.draw(&object, view, 0., &[], None);
                    } else {
                        self.object_art
                            .draw(&object, None, view, 0., (&self.scenery, season), 0.);
                    }
                }
                Tool::Treat => self.object_art.treat(Vec2::ZERO, view, 0.),
                Tool::Spawn => {
                    self.puppy(Vec2::ZERO, view, None, season);
                }
                Tool::Exit => self
                    .object_art
                    .home(Vec2::ZERO, view, (&self.scenery, season)),
                _ => {}
            }
        }
        // Flush the offscreen pass before reading; changing camera also restores drawing state.
        set_default_camera();
    }
    fn material(&self, points: &[Vec2], mapping: TextureMapping, view: View) {
        Self::textured_material(&self.scenery.terrain, points, mapping, view);
    }

    fn textured_material(
        texture: &Texture2D,
        points: &[Vec2],
        mapping: TextureMapping,
        view: View,
    ) {
        let TextureMapping {
            region: [sx, sy, sw, sh],
            origin,
            tangent,
            fade_depth,
            tint,
        } = mapping;
        // Two source pixels per world unit in BOTH axes, for every material.
        let repeat = vec2(sw, sh) * 0.5;
        let lo = view.world(view.margin() - vec2(40., 40.));
        let hi = view.world(vec2(
            view.bounds().right() + 40.,
            view.bounds().bottom() + 40.,
        ));
        let points = clip_rect(points, lo, hi);
        for piece in texture_pieces(&points, origin, tangent, repeat) {
            let vertices = piece
                .points
                .iter()
                .zip(&piece.uv)
                .map(|(world, uv)| {
                    let alpha = fade_depth.map_or(1., |depth| {
                        let top = origin.y + (world.x - origin.x) * tangent.y / tangent.x;
                        (1. - (world.y - top) / depth).clamp(0., 1.)
                    });
                    let p = view.screen(*world);
                    Vertex::new(
                        p.x,
                        p.y,
                        0.,
                        (sx + 0.5 + uv.x * (sw - 1.)) / texture.width(),
                        (sy + 0.5 + uv.y * (sh - 1.)) / texture.height(),
                        Color::new(tint[0], tint[1], tint[2], alpha * tint[3]),
                    )
                })
                .collect();
            let indices = (1..piece.points.len() - 1)
                .flat_map(|i| [0, i as u16, i as u16 + 1])
                .collect();
            draw_mesh(&Mesh {
                vertices,
                indices,
                texture: Some(texture.clone()),
            });
        }
    }

    pub fn surface_preview(&self, surface: &Surface, view: View, season: Season) {
        self.surface_body(surface, &Polygon::from_surface(surface), view, season);
        if surface.material == Material::Grass {
            self.grass_edge(surface.a, surface.b, surface.depth, view, season);
        } else if season == Season::Winter
            && matches!(surface.material, Material::Rock | Material::Wood)
        {
            self.snow_ledge(surface.a, surface.b, surface.depth, view);
        }
    }

    fn snow_ledge(&self, a: Vec2, b: Vec2, depth: f32, view: View) {
        // Let the powder straddle the walking edge. The painted gaps reveal the bark or stone.
        let rise = vec2(0., 2.);
        season::bank_edge(
            a - rise,
            b - rise,
            depth + rise.y,
            &self.scenery.winter().ledge,
            view,
            WHITE,
        );
    }

    fn surface_body(&self, surface: &Surface, polygon: &Polygon, view: View, season: Season) {
        if surface.material == Material::Wood {
            self.branch(surface, view, season);
            return;
        }
        let light = crate::scenery::outdoor_light(season);
        let (texture, region) = match self.scenery.seasonal(season) {
            Some(art) if surface.material != Material::Rock => {
                let bank = &art.bank;
                let top = if season == Season::Autumn { 0.42 } else { 0.78 };
                (
                    bank,
                    [
                        0.,
                        bank.height() * top,
                        bank.width(),
                        bank.height() * (1. - top),
                    ],
                )
            }
            _ => (&self.scenery.terrain, self.scenery.atlas.terrain[1]),
        };
        let [r, g, b, a] = surface.material.tint();
        Self::textured_material(
            texture,
            &polygon.points,
            TextureMapping {
                region,
                origin: Vec2::ZERO,
                tangent: Vec2::X,
                tint: [r * light.r, g * light.g, b * light.b, a],
                fade_depth: None,
            },
            view,
        );
    }

    fn grass_edge(&self, a: Vec2, b: Vec2, depth: f32, view: View, season: Season) {
        if let Some(art) = self.scenery.seasonal(season) {
            season::bank_edge(
                a,
                b,
                depth,
                &art.bank,
                view,
                crate::scenery::outdoor_light(season),
            );
            if season == Season::Winter {
                season::winter_stems(a, b, &self.scenery, view);
            }
            return;
        }
        let cap = depth.min(28.);
        self.material(
            &[a, b, b + vec2(0., cap), a + vec2(0., cap)],
            TextureMapping {
                region: [0., 160., 512., 96.],
                origin: a,
                tangent: b - a,
                tint: [1.; 4],
                fade_depth: Some(cap),
            },
            view,
        );
        self.scenery.edge(a, b, view, 0.);
        let len = b.x - a.x;
        for cell in (a.x / 64.).ceil() as i32..(b.x / 64.).floor() as i32 {
            let p = a.lerp(b, (cell as f32 * 64. - a.x) / len);
            let q = a.lerp(b, ((cell + 1) as f32 * 64. - a.x) / len);
            self.scenery.flowers(p, q, view, 0.);
        }
    }

    fn rebuild_terrain(&mut self, level: &Level) {
        use nelinka::draw_order::DrawItem;
        let polygons: Vec<_> = level.surfaces.iter().map(Polygon::from_surface).collect();
        let earth: Vec<_> = level
            .surfaces
            .iter()
            .filter(|s| s.material != Material::Wood)
            .collect();
        let earth_polygons: Vec<_> = earth.iter().map(|s| Polygon::from_surface(s)).collect();
        let view = View {
            center: Vec2::ZERO,
            zoom: 1.,
            canvas: Some(Rect::new(-1_000_000., -1_000_000., 2_000_000., 2_000_000.)),
        };
        let mut cached = std::collections::HashMap::new();
        for item in nelinka::draw_order::draw_order(level) {
            let vine = matches!(item, DrawItem::Object(i) if level.objects[i].kind == nelinka::objects::ObjectKind::HangingVines);
            if !matches!(item, DrawItem::Surface(_) | DrawItem::Grass(_)) && !vine {
                continue;
            }
            let commands = capture(|| match item {
                DrawItem::Surface(i) => {
                    let surface = &level.surfaces[i];
                    self.surface_body(surface, &polygons[i], view, level.season);
                    if level.season == Season::Winter
                        && matches!(surface.material, Material::Rock | Material::Wood)
                    {
                        for (a, b) in exposed_top_by(i, &polygons, |j| {
                            level.layer(level.surfaces[j].id) >= level.layer(surface.id)
                        }) {
                            self.snow_ledge(a, b, surface.depth, view);
                        }
                    }
                }
                DrawItem::Grass(surface_index) => {
                    let surface = &level.surfaces[surface_index];
                    let i = earth.iter().position(|s| s.id == surface.id).unwrap();
                    for (a, b) in exposed_top_by(i, &earth_polygons, |j| {
                        level.layer(earth[j].id) >= level.layer(surface.id)
                    }) {
                        self.grass_edge(a, b, surface.depth, view, level.season);
                    }
                }
                DrawItem::Object(i) => self.scenery.cave_vines(&level.objects[i], view),
                _ => {}
            });
            cached.insert(item, commands);
        }
        self.cached_occluders = polygons
            .iter()
            .map(|p| nelinka::lighting::Occluder::new(p.points.clone()))
            .collect();
        self.cached_polygons = polygons;
        self.cached_terrain = cached;
        self.cached_level = Some(level.clone());
    }
    pub fn scene(
        &mut self,
        level: &Level,
        view: View,
        game: Option<(&Game, RenderPose)>,
        selection: Option<Selection>,
        grid: bool,
        collisions: bool,
    ) {
        self.scenery.background(view, level.season);
        let time = game.map_or(get_time() as f32, |(_, pose)| pose.time);
        if level.season == Season::Autumn {
            season::rain(view, time);
        }
        scene_time(time);
        self.effects.update(game.map(|(g, _)| g));
        self.water
            .update(&level.objects, game.map(|(_, pose)| pose));
        if self.cached_level.as_ref() != Some(level) {
            self.rebuild_terrain(level);
        }
        let polygons = &self.cached_polygons;
        let lamps = lighting::visible_lamps(level, view);
        let mut moving_occluders = Vec::new();
        let grounded_preview = |object: &nelinka::objects::Object| {
            let mut preview = nelinka::objects::ObjectState::new(object);
            preview.place_on_terrain(object, polygons);
            preview
        };
        if grid {
            let lo = view.world(view.bounds().point());
            let hi = view.world(view.bounds().point() + view.bounds().size());
            for x in (lo.x / TILE).floor() as i32..=(hi.x / TILE).ceil() as i32 {
                let a = view.screen(vec2(x as f32 * TILE, lo.y));
                let b = view.screen(vec2(x as f32 * TILE, hi.y));
                draw_line(a.x, a.y, b.x, b.y, 1., Color::new(0.2, 0.35, 0.25, 0.13));
            }
            for y in (lo.y / TILE).floor() as i32..=(hi.y / TILE).ceil() as i32 {
                let a = view.screen(vec2(lo.x, y as f32 * TILE));
                let b = view.screen(vec2(hi.x, y as f32 * TILE));
                draw_line(a.x, a.y, b.x, b.y, 1., Color::new(0.2, 0.35, 0.25, 0.13));
            }
        }
        // Preserve the legacy passes within a layer; explicit layers move the
        // complete item (including its grass) across every visual category.
        let draw_order = nelinka::draw_order::draw_order(level);
        for item in draw_order.iter().copied() {
            use nelinka::draw_order::DrawItem;
            match item {
                DrawItem::Surface(_) | DrawItem::Grass(_) => {
                    if let Some(commands) = self.cached_terrain.get(&item) {
                        replay(commands, view.zoom, view.origin() - view.center * view.zoom);
                    }
                }
                DrawItem::Object(i) => {
                    let object = &level.objects[i];
                    if object.kind == nelinka::objects::ObjectKind::HangingVines {
                        // Vines only change when edited. Reuse their generated geometry
                        // while the camera moves, just like authored terrain.
                        let (lo, hi) = object.bounds_at(object.position);
                        let lo = view.screen(lo);
                        let hi = view.screen(hi);
                        if hi.x < view.bounds().x
                            || lo.x > view.bounds().right()
                            || hi.y < view.bounds().y
                            || lo.y > view.bounds().bottom()
                        {
                            continue;
                        }
                        if let Some(commands) = self.cached_terrain.get(&item) {
                            replay(commands, view.zoom, view.origin() - view.center * view.zoom);
                        }
                        if collisions {
                            self.object_art.outline(object, object.position, view);
                        }
                    } else if matches!(
                        object.kind,
                        nelinka::objects::ObjectKind::Water
                            | nelinka::objects::ObjectKind::Waterfall
                    ) {
                        self.water.draw(
                            object,
                            view,
                            time,
                            &self.effects.ripples,
                            game.map(|(_, pose)| pose),
                        );
                        if level.season == Season::Autumn
                            && object.kind == nelinka::objects::ObjectKind::Water
                        {
                            season::water_impacts(object, view, time);
                        }
                        if collisions {
                            self.object_art.outline(object, object.position, view);
                        }
                    } else {
                        let mut state = game.map(|(g, _)| g.objects[i].clone());
                        if let Some(s) = &mut state {
                            let (g, pose) = game.unwrap();
                            let alpha = ((pose.time - (g.time - nelinka::simulation::DT))
                                / nelinka::simulation::DT)
                                .clamp(0., 1.);
                            s.gait_distance = s.previous_gait_distance
                                + (s.gait_distance - s.previous_gait_distance) * alpha;
                            s.ground_angle = s.previous_ground_angle
                                + (s.ground_angle - s.previous_ground_angle) * alpha;
                            s.position = s.previous.lerp(s.position, alpha);
                            if object.kind == nelinka::objects::ObjectKind::Checkpoint {
                                s.activated = g.checkpoint == Some(object.id);
                            }
                        }
                        let mut preview = object.clone();
                        let ground_angle = if let Some(state) = &state {
                            state.ground_angle
                        } else {
                            let grounded = grounded_preview(object);
                            preview.position = grounded.position;
                            grounded.ground_angle
                        };
                        if !lamps.is_empty() {
                            moving_occluders.extend(nelinka::lighting::object(
                                &preview,
                                state.as_ref().map_or(preview.position, |s| s.position),
                                state.as_ref().is_some_and(|s| s.activated),
                                game.is_some(),
                            ));
                        }
                        self.object_art.draw(
                            &preview,
                            state.as_ref(),
                            view,
                            time,
                            (&self.scenery, level.season),
                            ground_angle,
                        );
                        if collisions {
                            self.object_art.outline(
                                &preview,
                                state.as_ref().map_or(preview.position, |s| s.position),
                                view,
                            );
                        }
                    }
                }
                DrawItem::Treat(i) => {
                    let t = &level.treats[i];
                    if game.is_some_and(|(g, _)| g.collected[i]) {
                        continue;
                    }
                    let bob = game.map_or(0., |(_, pose)| (pose.time * 3. + i as f32).sin() * 4.);
                    self.object_art
                        .treat(t.position + vec2(0., bob), view, time);
                }
            }
        }
        if let Some((g, _)) = game {
            for &(position, facing) in &g.snow_pawprints {
                if view.contains(view.screen(position)) {
                    self.scenery.winter_detail(
                        crate::scenery::WinterDetail::Pawprint,
                        position,
                        vec2(10., 8.),
                        facing < 0.,
                        view,
                    );
                }
            }
        }
        self.object_art
            .home(level.exit, view, (&self.scenery, level.season));
        if let Some((g, pose)) = game {
            if g.bark > 0. {
                crate::effects::bark(pose.position, pose.facing, g.bark, view);
            }
            let bounds = self.puppy(pose.feet, view, Some(&pose), level.season);
            for item in draw_order.iter().copied() {
                if let nelinka::draw_order::DrawItem::Object(i) = item {
                    self.water
                        .refract_puppy(&level.objects[i], view, pose, bounds);
                }
            }
            self.water.foreground(&level.objects, pose, view);
        } else {
            self.flag(level.spawn, view, Color::from_hex(0x467f75), "START");
            self.puppy(level.spawn, view, None, level.season);
        }
        if !lamps.is_empty() {
            let pose = game.map_or(
                RenderPose {
                    feet: level.spawn,
                    facing: 1.,
                    grounded: true,
                    landing_age: 1.,
                    ..Default::default()
                },
                |(_, pose)| pose,
            );
            moving_occluders.push(nelinka::lighting::puppy(pose));
            moving_occluders.push(nelinka::lighting::Occluder::rectangle(
                level.exit - vec2(66., 100.),
                level.exit + vec2(84., 3.),
            ));
        }
        lighting::draw(
            &mut self.shadow_textures,
            &lamps,
            &self.cached_occluders,
            &moving_occluders,
            view,
        );
        self.effects.draw(view, time);
        if collisions {
            for p in polygons {
                for (a, b) in p.points.iter().zip(p.points.iter().cycle().skip(1)) {
                    let a = view.screen(*a);
                    let b = view.screen(*b);
                    draw_line(a.x, a.y, b.x, b.y, 1.5, Color::from_hex(0x1c9c9d));
                }
            }
            if let Some((_, pose)) = game {
                let p = view.screen(pose.position - nelinka::simulation::HALF);
                let size = nelinka::simulation::HALF * 2. * view.zoom;
                draw_rectangle_lines(p.x, p.y, size.x, size.y, 2., MAGENTA);
            }
        }
        if let Some(selected) = selection {
            let points: Vec<Vec2> = match selected {
                Selection::Surface(id) => level
                    .surfaces
                    .iter()
                    .find(|p| p.id == id)
                    .map(|p| p.handles().to_vec())
                    .unwrap_or_default(),
                Selection::Treat(id) => level
                    .treats
                    .iter()
                    .find(|p| p.id == id)
                    .map(|p| vec![p.position])
                    .unwrap_or_default(),
                Selection::Object(id) => level
                    .objects
                    .iter()
                    .find(|o| o.id == id)
                    .map(|o| vec![grounded_preview(o).position])
                    .unwrap_or_default(),
                Selection::Spawn => vec![level.spawn],
                Selection::Exit => vec![level.exit],
            };
            if let Selection::Object(id) = selected
                && let Some(o) = level.objects.iter().find(|o| o.id == id)
            {
                self.object_art
                    .outline(o, grounded_preview(o).position, view);
                for (handle, position) in o.handles() {
                    let p = view.screen(position);
                    let travel = handle == nelinka::objects::ObjectHandle::Travel;
                    if travel {
                        let a = view.screen(o.position);
                        draw_line(a.x, a.y, p.x, p.y, 2., ACCENT);
                        label("Travel end", p.x + 12., p.y - 12., 16., INK);
                        draw_circle(p.x, p.y, 9., INK);
                        draw_circle(p.x, p.y, 6., ACCENT);
                        if o.kind == nelinka::objects::ObjectKind::LeafLift {
                            self.object_art.outline(o, position, view);
                        }
                    } else {
                        draw_rectangle(p.x - 7., p.y - 7., 14., 14., INK);
                        draw_rectangle(p.x - 4., p.y - 4., 8., 8., PAPER);
                    }
                }
                if o.kind.enemy()
                    || matches!(
                        o.kind,
                        nelinka::objects::ObjectKind::MovingLog
                            | nelinka::objects::ObjectKind::LeafLift
                    )
                {
                    let a = view.screen(if o.kind == nelinka::objects::ObjectKind::LeafLift {
                        o.position
                    } else {
                        o.position - o.travel
                    });
                    let b = view.screen(o.position + o.travel);
                    draw_line(a.x, a.y, b.x, b.y, 1.5, ACCENT);
                    draw_circle_lines(a.x, a.y, 5., 1., INK);
                    draw_circle_lines(b.x, b.y, 5., 1., INK);
                }
            }
            if let Selection::Surface(id) = selected
                && let Some(surface) = level.surfaces.iter().find(|s| s.id == id)
            {
                let polygon = Polygon::from_surface(surface);
                for (a, b) in polygon
                    .points
                    .iter()
                    .zip(polygon.points.iter().cycle().skip(1))
                {
                    let a = view.screen(*a);
                    let b = view.screen(*b);
                    draw_line(a.x, a.y, b.x, b.y, 1.5, INK);
                }
                let a = view.screen(surface.a.lerp(surface.b, 0.5));
                let b = view.screen(surface.handles()[2]);
                draw_line(a.x, a.y, b.x, b.y, 1., Color::new(0.05, 0.1, 0.1, 0.5));
            }
            if points.len() >= 2 {
                let a = view.screen(points[0]);
                let b = view.screen(points[1]);
                draw_line(a.x, a.y, b.x, b.y, 2., INK);
            }
            for (i, p) in points.into_iter().enumerate() {
                let p = view.screen(p);
                if i == 2 {
                    draw_rectangle(p.x - 7., p.y - 7., 14., 14., INK);
                    draw_rectangle(p.x - 4., p.y - 4., 8., 8., ACCENT);
                } else {
                    draw_circle(p.x, p.y, 7., INK);
                    draw_circle(p.x, p.y, 4., ACCENT);
                }
            }
        }
    }
    pub fn object_preview(&self, object: &nelinka::objects::Object, view: View, level: &Level) {
        if matches!(
            object.kind,
            nelinka::objects::ObjectKind::Water | nelinka::objects::ObjectKind::Waterfall
        ) {
            self.water.draw(object, view, get_time() as f32, &[], None);
        } else {
            let polygons: Vec<_> = level.surfaces.iter().map(Polygon::from_surface).collect();
            let mut grounded = nelinka::objects::ObjectState::new(object);
            grounded.place_on_terrain(object, &polygons);
            let mut preview = object.clone();
            preview.position = grounded.position;
            self.object_art.draw(
                &preview,
                None,
                view,
                get_time() as f32,
                (&self.scenery, level.season),
                grounded.ground_angle,
            );
        }
    }
    fn flag(&self, position: Vec2, view: View, color: Color, label: &str) {
        let p = view.screen(position);
        let z = view.zoom;
        draw_line(p.x, p.y, p.x, p.y - 75. * z, 3. * z, color);
        draw_triangle(
            vec2(p.x, p.y - 75. * z),
            vec2(p.x + 35. * z, p.y - 64. * z),
            vec2(p.x, p.y - 52. * z),
            color,
        );
        draw_text(label, p.x - 15. * z, p.y + 20. * z, 14. * z, color);
    }
    fn puppy(&self, feet: Vec2, view: View, game: Option<&RenderPose>, season: Season) -> Rect {
        let pose = game.copied().unwrap_or(RenderPose {
            feet,
            grounded: true,
            facing: 1.,
            landing_age: 1.,
            ..Default::default()
        });
        let (_, sprite) = nelinka::drawing::sprites::puppy_instance(pose);
        let texture = if pose.grounded {
            &self.walk
        } else {
            &self.actions
        };
        let crop = sprite.region;
        let rig = &animation::poses()[animation::pose_index(pose)];
        let p = view.screen(feet);
        draw_ellipse(
            p.x,
            p.y + 2.,
            38. * view.zoom,
            5. * view.zoom,
            0.,
            Color::new(0.1, 0.15, 0.1, 0.15),
        );
        let ax = sprite.axis_x * view.zoom;
        let ay = sprite.axis_y * view.zoom;
        let origin = view.screen(sprite.origin);
        let bend = ay.normalize() * sprite.bend * view.zoom;
        draw_instance(
            texture,
            Instance {
                origin: origin.to_array(),
                axis_x: ax.to_array(),
                axis_y: ay.to_array(),
                uv_origin: [crop[0] / texture.width(), crop[1] / texture.height()],
                uv_x: [crop[2] / texture.width(), 0.],
                uv_y: [0., crop[3] / texture.height()],
                bend: [bend.x, bend.y, 0., 0.],
                ..Default::default()
            },
            true,
        );
        let mut lo = origin;
        if let Some(art) = self.scenery.seasonal(season) {
            season::coat(&art.coat, origin, ax, ay, rig);
        }
        if self.object_art.show_bones {
            let map = |v: Vec2| {
                let uv = v / vec2(crop[2], crop[3]);
                origin
                    + ax * uv.x
                    + ay * uv.y
                    + bend * (std::f32::consts::PI * uv.x).sin() * (1. - uv.y)
            };
            for (i, leg) in rig.legs.iter().enumerate().rev() {
                let [a, b, c, d] = leg.joints.map(Vec2::from_array);
                let tip = d + Vec2::from_angle(leg.toe.to_radians()) * 22.;
                bone_chain(&[a, b, c, d, tip].map(map), i >= 2);
            }
            bone_chain(
                &[animation::RUN_PIVOT, vec2(132., 139.)].map(|p| map(rig.body_point(p))),
                false,
            );
            let ear = vec2(297., 58.);
            let end = ear + Vec2::from_angle(rig.ear.to_radians()).rotate(vec2(-13., 56.));
            bone_chain(&[ear, end].map(|p| map(rig.body_point(p))), false);
        }
        let mut hi = origin;
        for p in [origin + ax, origin + ay, origin + ax + ay] {
            lo = lo.min(p);
            hi = hi.max(p);
        }
        let bend = bend.abs();
        lo -= bend;
        hi += bend;
        Rect::new(lo.x, lo.y, hi.x - lo.x, hi.y - lo.y)
    }
}

pub fn label(text: &str, x: f32, y: f32, size: f32, color: Color) {
    draw_text_ex(
        text,
        x,
        y,
        TextParams {
            font: FONT.get(),
            font_size: 24,
            font_scale: size / 24.,
            color,
        },
    );
}
pub fn button(text: &str, rect: Rect, active: bool) -> bool {
    let hover = rect.contains(mouse_position().into());
    let fill = if active {
        ACCENT
    } else if hover {
        Color::from_hex(0x35454a)
    } else {
        Color::from_hex(0x243237)
    };
    draw_rectangle(rect.x, rect.y, rect.w, rect.h, fill);
    label(
        text,
        rect.x + 12.,
        rect.y + rect.h / 2. + 6.,
        18.,
        if active { INK } else { PAPER },
    );
    hover && is_mouse_button_pressed(MouseButton::Left)
}

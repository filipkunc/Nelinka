use crate::scenery::Scenery;
use macroquad::prelude::*;
use nelinka::animation::walk_pose;
use nelinka::document::Material;
use nelinka::{
    document::*,
    editor::Selection,
    geometry::{Polygon, clip_rect, exposed_top, texture_pieces},
    presentation::RenderPose,
    simulation::Game,
};

pub const PANEL: f32 = 224.;
pub const TOP: f32 = 88.;
pub const INK: Color = Color::new(0.075, 0.11, 0.13, 1.);
pub const MUTED: Color = Color::new(0.53, 0.63, 0.65, 1.);
pub const ACCENT: Color = Color::new(0.57, 0.88, 0.67, 1.);
pub const PAPER: Color = Color::new(0.91, 0.94, 0.89, 1.);
// A single font atlas lasts for the graphics process, like Macroquad's default font.
// It must not be destroyed by a TLS destructor after the OpenGL context has gone away.
static FONT: std::sync::OnceLock<Font> = std::sync::OnceLock::new();

#[derive(Clone, Copy)]
pub struct View {
    pub center: Vec2,
    pub zoom: f32,
    pub fullscreen: bool,
}
impl View {
    pub fn origin(&self) -> Vec2 {
        if self.fullscreen {
            vec2(screen_width(), screen_height()) * 0.5
        } else {
            vec2(screen_width() / 2., (TOP + screen_height() - 36.) / 2.)
        }
    }
    pub fn margin(&self) -> Vec2 {
        if self.fullscreen {
            Vec2::ZERO
        } else {
            vec2(PANEL, TOP)
        }
    }
    pub fn screen(&self, p: Vec2) -> Vec2 {
        (p - self.center) * self.zoom + self.origin()
    }
    pub fn world(&self, p: Vec2) -> Vec2 {
        (p - self.origin()) / self.zoom + self.center
    }
    pub fn canvas_contains(p: Vec2) -> bool {
        p.x > PANEL && p.x < screen_width() - PANEL && p.y > TOP && p.y < screen_height() - 36.
    }
}

struct TextureMapping {
    region: [f32; 4],
    origin: Vec2,
    tangent: Vec2,
    fade_depth: Option<f32>,
}

pub struct Renderer {
    scenery: Scenery,
    object_art: crate::object_render::ObjectArt,
    water: crate::water::WaterRenderer,
    effects: crate::effects::Effects,
    actions: Texture2D,
    walk: Texture2D,
}
impl Renderer {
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
        let actions = Texture2D::from_file_with_format(
            include_bytes!("../assets/nelinka-actions.png"),
            Some(ImageFormat::Png),
        );
        let walk = Texture2D::from_file_with_format(
            include_bytes!("../assets/nelinka-walk-v3.png"),
            Some(ImageFormat::Png),
        );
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
        }
    }
    fn material(&self, points: &[Vec2], mapping: TextureMapping, view: View) {
        let TextureMapping {
            region: [sx, sy, sw, sh],
            origin,
            tangent,
            fade_depth,
        } = mapping;
        // Two source pixels per world unit in BOTH axes, for every material.
        let repeat = vec2(sw, sh) * 0.5;
        let lo = view.world(view.margin() - vec2(40., 40.));
        let hi = view.world(vec2(
            screen_width() - view.margin().x + 40.,
            screen_height() + 40.,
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
                        (sx + 0.5 + uv.x * (sw - 1.)) / self.scenery.terrain.width(),
                        (sy + 0.5 + uv.y * (sh - 1.)) / self.scenery.terrain.height(),
                        Color::new(1., 1., 1., alpha),
                    )
                })
                .collect();
            let indices = (1..piece.points.len() - 1)
                .flat_map(|i| [0, i as u16, i as u16 + 1])
                .collect();
            draw_mesh(&Mesh {
                vertices,
                indices,
                texture: Some(self.scenery.terrain.clone()),
            });
        }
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
        self.scenery.background(view);
        let time = game.map_or(get_time() as f32, |(_, pose)| pose.time);
        self.effects.update(game.map(|(g, _)| g));
        let polygons: Vec<_> = level.surfaces.iter().map(Polygon::from_surface).collect();
        if grid {
            let lo = view.world(vec2(PANEL, TOP));
            let hi = view.world(vec2(screen_width() - PANEL, screen_height() - 36.));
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
        let lo = view.world(view.margin() - vec2(120., 180.));
        let hi = view.world(vec2(
            screen_width() - view.margin().x + 120.,
            screen_height() + 120.,
        ));
        // Draw all bodies first, with soil aligned in world space. Wood follows
        // an orthonormal frame along the top edge, so changing depth cannot shear it.
        for (i, surface) in level.surfaces.iter().enumerate() {
            let wood = surface.material == Material::Wood;
            self.material(
                &polygons[i].points,
                TextureMapping {
                    region: self.scenery.atlas.terrain[if wood { 2 } else { 1 }],
                    origin: if wood { surface.a } else { Vec2::ZERO },
                    tangent: if wood { surface.b - surface.a } else { Vec2::X },
                    fade_depth: None,
                },
                view,
            );
        }
        for (i, surface) in level.surfaces.iter().enumerate() {
            if surface.material != Material::Grass {
                continue;
            }
            for (a, b) in exposed_top(i, &polygons) {
                if b.x < lo.x || a.x > hi.x || a.y.min(b.y) > hi.y || a.y.max(b.y) < lo.y {
                    continue;
                }
                // A narrow grass-edge region, sampled at the same pixel density.
                let cap_depth = surface.depth.min(28.);
                self.material(
                    &[a, b, b + vec2(0., cap_depth), a + vec2(0., cap_depth)],
                    TextureMapping {
                        region: [0., 160., 512., 96.],
                        origin: a,
                        tangent: b - a,
                        fade_depth: Some(cap_depth),
                    },
                    view,
                );
                // Limit decoration work to the visible part of a long ground shape.
                let len = b.x - a.x;
                let left = a.lerp(b, ((lo.x - a.x) / len).clamp(0., 1.));
                let right = a.lerp(b, ((hi.x - a.x) / len).clamp(0., 1.));
                self.scenery.edge(a, b, view, time);
                for x in (left.x / 64.).ceil() as i32..(right.x / 64.).floor() as i32 {
                    let p = a.lerp(b, (x as f32 * 64. - a.x) / len);
                    let q = a.lerp(b, ((x + 1) as f32 * 64. - a.x) / len);
                    self.scenery.flowers(p, q, view, time);
                }
            }
        }
        for (i, object) in level.objects.iter().enumerate() {
            if matches!(
                object.kind,
                nelinka::objects::ObjectKind::Water | nelinka::objects::ObjectKind::Waterfall
            ) {
                continue;
            }
            let mut state = game.map(|(g, _)| g.objects[i].clone());
            if let Some(s) = &mut state {
                let (g, pose) = game.unwrap();
                let alpha = ((pose.time - (g.time - nelinka::simulation::DT))
                    / nelinka::simulation::DT)
                    .clamp(0., 1.);
                s.gait_distance -= (s.position.x - s.previous.x).abs() * (1. - alpha);
                s.position = s.previous.lerp(s.position, alpha);
                if object.kind == nelinka::objects::ObjectKind::Checkpoint {
                    s.activated = g.checkpoint == Some(object.id);
                }
            }
            self.object_art
                .draw(object, state.as_ref(), view, time, collisions);
        }
        // Water samples the painted scene already drawn, including platforms.
        for object in level.objects.iter().filter(|o| {
            matches!(
                o.kind,
                nelinka::objects::ObjectKind::Water | nelinka::objects::ObjectKind::Waterfall
            )
        }) {
            self.water.draw(object, view, time, &self.effects.ripples);
            if collisions {
                self.object_art.outline(object, object.position, view);
            }
        }
        for (i, t) in level.treats.iter().enumerate() {
            if game.is_some_and(|(g, _)| g.collected[i]) {
                continue;
            }
            let bob = game.map_or(0., |(_, pose)| (pose.time * 3. + i as f32).sin() * 4.);
            self.object_art
                .treat(t.position + vec2(0., bob), view, time);
        }
        self.object_art.home(level.exit, view);
        if let Some((g, pose)) = game {
            if g.bark > 0. {
                crate::effects::bark(pose.position, pose.facing, g.bark, view);
            }
            self.puppy(pose.feet, view, Some(&pose));
        } else {
            self.flag(level.spawn, view, Color::from_hex(0x467f75), "START");
            self.puppy(level.spawn, view, None);
        }
        self.effects.draw(view, time);
        if collisions {
            for p in &polygons {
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
                    .map(|o| vec![o.position])
                    .unwrap_or_default(),
                Selection::Spawn => vec![level.spawn],
                Selection::Exit => vec![level.exit],
            };
            if let Selection::Object(id) = selected
                && let Some(o) = level.objects.iter().find(|o| o.id == id)
            {
                self.object_art.outline(o, o.position, view);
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
    pub fn object_preview(&self, object: &nelinka::objects::Object, view: View) {
        if matches!(
            object.kind,
            nelinka::objects::ObjectKind::Water | nelinka::objects::ObjectKind::Waterfall
        ) {
            self.water.draw(object, view, get_time() as f32, &[]);
        } else {
            self.object_art
                .draw(object, None, view, get_time() as f32, false);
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
    fn puppy(&self, feet: Vec2, view: View, game: Option<&RenderPose>) {
        let pose = walk_pose(game.map_or(0., |g| g.distance));
        let grounded = game.is_none_or(|g| g.grounded);
        let (texture, crop, width, height) = if grounded {
            (&self.walk, pose.crop, pose.size[0], pose.size[1])
        } else {
            let crop = if game.is_some_and(|g| g.velocity.y < -30.) {
                [661., 168., 553., 372.]
            } else {
                [22., 779., 602., 272.]
            };
            (&self.actions, crop, crop[2] * 0.16, crop[3] * 0.16)
        };
        let angle = game.map_or(0., |g| g.ground_angle);
        let tangent = vec2(angle.cos(), angle.sin());
        let normal = vec2(-angle.sin(), angle.cos());
        let facing = game.map_or(1., |g| g.facing);
        let squash = game.map_or(0., |g| {
            if g.landing_age < 0.22 {
                (g.landing_age / 0.22 * std::f32::consts::PI).sin() * 0.20
            } else {
                0.
            }
        });
        let p = view.screen(feet);
        draw_ellipse(
            p.x,
            p.y + 2.,
            38. * view.zoom,
            5. * view.zoom,
            0.,
            Color::new(0.1, 0.15, 0.1, 0.15),
        );
        let mut vertices = vec![];
        let mut indices = vec![];
        for y in 0..=3 {
            for x in 0..=8 {
                let u = x as f32 / 8.;
                let v = y as f32 / 3.;
                let local = vec2(
                    (u - 0.5) * width * (1. + squash) * facing,
                    (v - 1.) * height * (1. - squash),
                );
                let bend = (u * std::f32::consts::PI).sin() * squash * 8. * (1. - v);
                let p = view.screen(feet + tangent * local.x + normal * (local.y + bend));
                vertices.push(Vertex::new(
                    p.x,
                    p.y,
                    0.,
                    (crop[0] + u * crop[2]) / texture.width(),
                    (crop[1] + v * crop[3]) / texture.height(),
                    WHITE,
                ));
            }
        }
        for y in 0..3 {
            for x in 0..8 {
                let i = (y * 9 + x) as u16;
                indices.extend([i, i + 1, i + 10, i, i + 10, i + 9]);
            }
        }
        draw_mesh(&Mesh {
            vertices,
            indices,
            texture: Some(texture.clone()),
        });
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
            ..Default::default()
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

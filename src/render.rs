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
}
impl View {
    pub fn origin(&self) -> Vec2 {
        vec2(screen_width() / 2., (TOP + screen_height() - 36.) / 2.)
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
            include_bytes!("../assets/nelinka-walk-v2.png"),
            Some(ImageFormat::Png),
        );
        actions.set_filter(FilterMode::Linear);
        walk.set_filter(FilterMode::Linear);
        Self {
            scenery,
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
        let lo = view.world(vec2(PANEL - 40., TOP - 40.));
        let hi = view.world(vec2(screen_width() - PANEL + 40., screen_height() + 40.));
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
        &self,
        level: &Level,
        view: View,
        game: Option<(&Game, RenderPose)>,
        selection: Option<Selection>,
        grid: bool,
        collisions: bool,
    ) {
        self.scenery.background(view);
        let time = game.map_or(0., |(_, pose)| pose.time);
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
        let lo = view.world(vec2(PANEL - 120., TOP - 180.));
        let hi = view.world(vec2(screen_width() - PANEL + 120., screen_height() + 120.));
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
        for (i, t) in level.treats.iter().enumerate() {
            if game.is_some_and(|(g, _)| g.collected[i]) {
                continue;
            }
            let bob = game.map_or(0., |(_, pose)| (pose.time * 3. + i as f32).sin() * 4.);
            let p = view.screen(t.position + vec2(0., bob));
            draw_circle(p.x, p.y, 13. * view.zoom, Color::from_hex(0xe2a947));
            draw_circle_lines(
                p.x,
                p.y,
                10. * view.zoom,
                2. * view.zoom,
                Color::from_hex(0xffe3a4),
            );
            draw_circle(
                p.x - 3. * view.zoom,
                p.y - 4. * view.zoom,
                2. * view.zoom,
                WHITE,
            );
        }
        self.flag(level.exit, view, Color::from_hex(0xce7961), "HOME");
        if let Some((_, pose)) = game {
            self.puppy(pose.feet, view, Some(&pose));
        } else {
            self.flag(level.spawn, view, Color::from_hex(0x467f75), "START");
            self.puppy(level.spawn, view, None);
        }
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
                Selection::Spawn => vec![level.spawn],
                Selection::Exit => vec![level.exit],
            };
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

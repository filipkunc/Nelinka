use macroquad::prelude::*;
use nelinka::document::Material;
use nelinka::{
    document::*,
    editor::Selection,
    geometry::{Polygon, strip_quads},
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

pub struct Renderer {
    atlas: Texture2D,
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
        // Original procedural atlas. Each material has a 64 px cell; texture coordinates
        // stay inside half-texel gutters when repeating a strip.
        let mut pixels = vec![0u8; 192 * 64 * 4];
        for y in 0..64 {
            for x in 0..192 {
                let cell = x / 64;
                let local = x % 64;
                let noise = ((local * 73 + y * 29 + local * y * 7) % 17) as f32 / 255.;
                let grass = (y as f32) < 9. + (local as f32 * 0.47).sin() * 3.;
                let base = match cell {
                    0 if grass => [0.36, 0.55, 0.24],
                    2 => {
                        let line =
                            (y + ((local as f32 * 0.13).sin() * 3.) as i32).rem_euclid(13) < 2;
                        if line {
                            [0.36, 0.23, 0.14]
                        } else {
                            [0.55, 0.37, 0.22]
                        }
                    }
                    _ => {
                        if (local * 3 + y * 11) % 47 < 3 {
                            [0.54, 0.38, 0.24]
                        } else {
                            [0.65, 0.47, 0.30]
                        }
                    }
                };
                let i = (y as usize * 192 + x as usize) * 4;
                for c in 0..3 {
                    pixels[i + c] = ((base[c] + noise) * 255.).min(255.) as u8;
                }
                pixels[i + 3] = 255;
            }
        }
        let atlas = Texture2D::from_rgba8(192, 64, &pixels);
        atlas.set_filter(FilterMode::Linear);
        let actions = Texture2D::from_file_with_format(
            include_bytes!("../assets/nelinka-actions.png"),
            Some(ImageFormat::Png),
        );
        let walk = Texture2D::from_file_with_format(
            include_bytes!("../assets/nelinka-walk.png"),
            Some(ImageFormat::Png),
        );
        actions.set_filter(FilterMode::Linear);
        walk.set_filter(FilterMode::Linear);
        Self {
            atlas,
            actions,
            walk,
        }
    }
    fn polygon(&self, points: &[Vec2], uvs: &[Vec2], cell: usize, view: View, tint: Color) {
        let vertices = points
            .iter()
            .zip(uvs)
            .map(|(p, uv)| {
                let p = view.screen(*p);
                Vertex::new(
                    p.x,
                    p.y,
                    0.,
                    (cell as f32 * 64. + 0.5 + uv.x * 63.) / 192.,
                    (0.5 + uv.y * 63.) / 64.,
                    tint,
                )
            })
            .collect();
        let indices = (1..points.len() - 1)
            .flat_map(|i| [0, i as u16, i as u16 + 1])
            .collect();
        draw_mesh(&Mesh {
            vertices,
            indices,
            texture: Some(self.atlas.clone()),
        });
    }
    fn strip(&self, a: Vec2, b: Vec2, depth: f32, cell: usize, view: View, bend: f32) {
        for (mut quad, u) in strip_quads(a, b, depth, 64.) {
            for p in &mut quad {
                let t = (p.x - a.x) / (b.x - a.x);
                p.y += (t * std::f32::consts::PI).sin() * bend;
            }
            self.polygon(
                &quad,
                &[vec2(0., 0.), vec2(u, 0.), vec2(u, 1.), vec2(0., 1.)],
                cell,
                view,
                WHITE,
            );
        }
    }
    pub fn scene(
        &self,
        level: &Level,
        view: View,
        game: Option<&Game>,
        selection: Option<Selection>,
        grid: bool,
        collisions: bool,
    ) {
        clear_background(Color::from_hex(0xcadbc9));
        // Quiet landscape behind the editable geometry.
        for i in -5..15 {
            let x = i as f32 * 260.;
            let p = view.screen(vec2(x, 580.));
            draw_ellipse(
                p.x,
                p.y,
                330. * view.zoom,
                270. * view.zoom,
                0.,
                Color::from_hex(0xb4c9b1),
            );
            let p = view.screen(vec2(x + 110., 700.));
            draw_ellipse(
                p.x,
                p.y,
                240. * view.zoom,
                300. * view.zoom,
                0.,
                Color::from_hex(0x9ab89d),
            );
        }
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
        let lo = view.world(vec2(PANEL - 64., TOP - 64.));
        let hi = view.world(vec2(screen_width() - PANEL + 64., screen_height() + 64.));
        for tile in &level.tiles {
            let o = vec2(tile.x as f32, tile.y as f32) * TILE;
            if o.x + TILE < lo.x || o.x > hi.x || o.y + TILE < lo.y || o.y > hi.y {
                continue;
            }
            let p = Polygon::tile(tile);
            let uv: Vec<_> = p.points.iter().map(|p| (*p - o) / TILE).collect();
            let cell = if tile.kind == TileKind::Grass { 0 } else { 1 };
            self.polygon(&p.points, &uv, cell, view, WHITE);
            if matches!(tile.kind, TileKind::Rise | TileKind::Fall) {
                self.strip(p.points[0], p.points[1], 10., 0, view, 0.);
            }
        }
        for platform in &level.platforms {
            let bend = game
                .filter(|g| g.landed_platform == Some(platform.id))
                .map_or(0., |g| {
                    if g.landing_age < 0.45 {
                        (g.landing_age * 20.).sin() * (1. - g.landing_age / 0.45) * 7.
                    } else {
                        0.
                    }
                });
            self.strip(
                platform.a,
                platform.b,
                platform.depth,
                if platform.material == Material::Wood {
                    2
                } else {
                    0
                },
                view,
                bend,
            );
        }
        for (i, t) in level.treats.iter().enumerate() {
            if game.is_some_and(|g| g.collected[i]) {
                continue;
            }
            let bob = game.map_or(0., |g| (g.time * 3. + i as f32).sin() * 4.);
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
        if let Some(g) = game {
            self.puppy(g.feet(), view, Some(g));
        } else {
            self.flag(level.spawn, view, Color::from_hex(0x467f75), "START");
            self.puppy(level.spawn, view, None);
        }
        if collisions {
            for p in level
                .tiles
                .iter()
                .map(Polygon::tile)
                .chain(level.platforms.iter().map(Polygon::platform))
            {
                for (a, b) in p.points.iter().zip(p.points.iter().cycle().skip(1)) {
                    let a = view.screen(*a);
                    let b = view.screen(*b);
                    draw_line(a.x, a.y, b.x, b.y, 1.5, Color::from_hex(0x1c9c9d));
                }
            }
            if let Some(g) = game {
                let p = view.screen(g.position - nelinka::simulation::HALF);
                let size = nelinka::simulation::HALF * 2. * view.zoom;
                draw_rectangle_lines(p.x, p.y, size.x, size.y, 2., MAGENTA);
            }
        }
        if let Some(selected) = selection {
            let points: Vec<Vec2> = match selected {
                Selection::Platform(id) => level
                    .platforms
                    .iter()
                    .find(|p| p.id == id)
                    .map(|p| vec![p.a, p.b])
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
            if points.len() == 2 {
                let a = view.screen(points[0]);
                let b = view.screen(points[1]);
                draw_line(a.x, a.y, b.x, b.y, 2., INK);
            }
            for p in points {
                let p = view.screen(p);
                draw_circle(p.x, p.y, 7., INK);
                draw_circle(p.x, p.y, 4., ACCENT);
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
    fn puppy(&self, feet: Vec2, view: View, game: Option<&Game>) {
        const WALK: [[f32; 4]; 8] = [
            [28., 227., 365., 195.],
            [397., 224., 368., 197.],
            [768., 220., 346., 210.],
            [1132., 214., 389., 167.],
            [24., 615., 369., 185.],
            [406., 627., 355., 178.],
            [771., 618., 364., 187.],
            [1151., 617., 371., 192.],
        ];
        let running = game.is_some_and(|g| g.grounded && g.velocity.x.abs() > 20.);
        let (texture, crop) = if running {
            (
                &self.walk,
                WALK[(game.unwrap().distance / 15.) as usize % 8],
            )
        } else {
            (
                &self.actions,
                if game.is_some_and(|g| !g.grounded && g.velocity.y < -30.) {
                    [661., 168., 553., 372.]
                } else if game.is_some_and(|g| !g.grounded && g.velocity.y > 30.) {
                    [22., 779., 602., 272.]
                } else {
                    [41., 208., 583., 317.]
                },
            )
        };
        let height = if running { 49. } else { crop[3] * 0.16 };
        let width = crop[2] * (height / crop[3]);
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
                let p = view.screen(feet + local + vec2(0., bend));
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

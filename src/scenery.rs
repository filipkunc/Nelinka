//! Painted scenery is cosmetic. All walkable surfaces still come from the document.
use crate::render::View;
use macroquad::prelude::*;
use serde::Deserialize;

#[derive(Deserialize)]
pub struct Atlas {
    pub terrain: [[f32; 4]; 3],
    pub plants: [[f32; 4]; 6],
}

pub struct Scenery {
    pub terrain: Texture2D,
    pub atlas: Atlas,
    background: Texture2D,
    plants: Texture2D,
}

fn texture(bytes: &[u8]) -> Texture2D {
    let texture = Texture2D::from_file_with_format(bytes, Some(ImageFormat::Png));
    texture.set_filter(FilterMode::Linear);
    texture
}

impl Scenery {
    pub fn new() -> Self {
        Self {
            terrain: texture(include_bytes!("../assets/meadow-terrain.png")),
            background: texture(include_bytes!("../assets/meadow-background.png")),
            plants: texture(include_bytes!("../assets/meadow-plants.png")),
            atlas: serde_json::from_str(include_str!("../assets/meadow-atlas.json"))
                .expect("Embedded meadow atlas"),
        }
    }

    pub fn background(&self, view: View) {
        clear_background(Color::from_hex(0xbad4d1));
        // Screen-filling distant art moves much more slowly than the authored world.
        // Mirrored repeats keep the panorama continuous even in very wide levels.
        let height = screen_height().max(620.) + 100.;
        let width = height * self.background.width() / self.background.height();
        let offset = view.center.x * view.zoom * 0.18;
        let first = (offset / width).floor() as i32 - 1;
        for i in first..=first + (screen_width() / width).ceil() as i32 + 2 {
            draw_texture_ex(
                &self.background,
                i as f32 * width - offset,
                view.margin().y
                    - 100.
                    - ((view.center.y - 300.) * view.zoom * 0.1).clamp(-120., 160.),
                WHITE,
                DrawTextureParams {
                    dest_size: Some(vec2(width, height)),
                    flip_x: i.rem_euclid(2) == 1,
                    ..Default::default()
                },
            );
        }
    }

    pub fn plant(&self, kind: usize, root: Vec2, width: f32, angle: f32, view: View, time: f32) {
        let [sx, sy, sw, sh] = self.atlas.plants[kind];
        let height = width * sh / sw;
        let p = view.screen(root);
        if p.x + width * view.zoom < 0.
            || p.x - width * view.zoom > screen_width()
            || p.y < view.margin().y - 20.
            || p.y - height * view.zoom > screen_height()
        {
            return;
        }
        let axis = vec2(angle.cos(), angle.sin());
        let up = vec2(angle.sin(), -angle.cos());
        let sway = (time * 1.7 + root.x * 0.017).sin() * 1.5;
        let points = [(-0.5, 1.), (0.5, 1.), (0.5, 0.), (-0.5, 0.)];
        let vertices = points
            .into_iter()
            .map(|(x, y)| {
                let world = root + axis * (x * width + sway * y) + up * (y * height);
                let p = view.screen(world);
                Vertex::new(
                    p.x,
                    p.y,
                    0.,
                    (sx + 0.5 + (x + 0.5) * (sw - 1.)) / self.plants.width(),
                    (sy + 0.5 + (1. - y) * (sh - 1.)) / self.plants.height(),
                    WHITE,
                )
            })
            .collect();
        draw_mesh(&Mesh {
            vertices,
            indices: vec![0, 1, 2, 0, 2, 3],
            texture: Some(self.plants.clone()),
        });
    }

    /// Tufts follow the surface; tall plants grow upright behind the character.
    pub fn edge(&self, a: Vec2, b: Vec2, view: View, time: f32) {
        let angle = (b.y - a.y).atan2(b.x - a.x);
        let count = (a.distance(b) / 38.).ceil().max(1.) as usize;
        for i in 0..count {
            let t = (i as f32 + 0.5) / count as f32;
            let mut root = a.lerp(b, t);
            root.y += 5.;
            let screen = view.screen(root);
            if screen.x < -80. || screen.x > screen_width() + 80. {
                continue;
            }
            let seed = (root.x * 0.137 + root.y * 0.071).sin();
            self.plant(0, root, 43. + seed * 8., angle, view, time);
        }
    }

    pub fn flowers(&self, a: Vec2, b: Vec2, view: View, time: f32) {
        let mut seed = (a.x as i32 as u32).wrapping_mul(0x9e3779b9)
            ^ (a.y as i32 as u32).wrapping_mul(0x85ebca6b);
        seed ^= seed >> 16;
        seed = seed.wrapping_mul(0x7feb352d);
        seed ^= seed >> 15;
        if seed % 5 > 1 {
            return;
        }
        let kind = [1, 2, 3, 4, 5][(seed / 5 % 5) as usize];
        let root = a.lerp(b, 0.3 + (seed % 40) as f32 / 100.) + vec2(0., 5.);
        self.plant(kind, root, 62. + (seed % 28) as f32, 0., view, time);
    }
}

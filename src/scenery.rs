//! Painted scenery is cosmetic. All walkable surfaces still come from the document.
use crate::platform::*;
use crate::render::View;
use nelinka::document::Season;
use serde::Deserialize;
use std::cell::OnceCell;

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
    vine_leaves: Texture2D,
    winter_details: Texture2D,
    winter: OnceCell<WinterArt>,
    autumn: OnceCell<AutumnArt>,
    leaf_shelter: OnceCell<Texture2D>,
}

pub enum WinterDetail {
    DuckTrack { left_foot: bool },
    Pawprint,
    Stems,
}

pub struct SeasonArt {
    pub field: Texture2D,
    pub bank: Texture2D,
    pub coat: Texture2D,
}

pub struct AutumnArt {
    landscape: SeasonArt,
    pub stone: Texture2D,
    pub reeds: Texture2D,
}

pub struct WinterArt {
    landscape: SeasonArt,
    pub stone: Texture2D,
    pub log: Texture2D,
    pub home: Texture2D,
    pub ledge: Texture2D,
}

/// Moonlit scenery retains its painted highlights. Characters and collectibles use their own light.
pub fn outdoor_light(season: Season) -> Color {
    match season {
        Season::Autumn => Color::new(0.70, 0.74, 0.96, 1.),
        _ => WHITE,
    }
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
            vine_leaves: texture(include_bytes!("../assets/meadow-cave-vines.png")),
            winter: Default::default(),
            autumn: Default::default(),
            leaf_shelter: Default::default(),
            winter_details: texture(include_bytes!("../assets/winter-details.png")),
            atlas: serde_json::from_str(include_str!("../assets/meadow-atlas.json"))
                .expect("Embedded meadow atlas"),
        }
    }

    pub fn seasonal(&self, season: Season) -> Option<&SeasonArt> {
        match season {
            Season::Meadow => None,
            Season::Winter => Some(&self.winter().landscape),
            Season::Autumn => Some(&self.autumn().landscape),
        }
    }

    pub fn winter(&self) -> &WinterArt {
        self.winter.get_or_init(|| WinterArt {
            landscape: SeasonArt {
                field: texture(include_bytes!("../assets/winter-field.png")),
                bank: texture(include_bytes!("../assets/winter-bank.png")),
                coat: texture(include_bytes!("../assets/winter-coat.png")),
            },
            stone: texture(include_bytes!("../assets/winter-stone.png")),
            log: texture(include_bytes!("../assets/winter-log.png")),
            home: texture(include_bytes!("../assets/winter-home.png")),
            ledge: texture(include_bytes!("../assets/winter-ledge.png")),
        })
    }

    pub fn autumn(&self) -> &AutumnArt {
        self.autumn.get_or_init(|| AutumnArt {
            landscape: SeasonArt {
                field: texture(include_bytes!("../assets/autumn-night.png")),
                bank: texture(include_bytes!("../assets/autumn-bank.png")),
                coat: texture(include_bytes!("../assets/autumn-coat.png")),
            },
            stone: texture(include_bytes!("../assets/autumn-stone.png")),
            reeds: texture(include_bytes!("../assets/autumn-reeds.png")),
        })
    }

    pub fn leaf_shelter(&self) -> &Texture2D {
        self.leaf_shelter
            .get_or_init(|| texture(include_bytes!("../assets/autumn-leaf.png")))
    }

    pub fn winter_detail(
        &self,
        kind: WinterDetail,
        center: Vec2,
        size: Vec2,
        flip: bool,
        view: View,
    ) {
        let source = match kind {
            WinterDetail::DuckTrack { .. } => Rect::new(46., 38., 111., 101.),
            WinterDetail::Pawprint => Rect::new(228., 30., 122., 128.),
            WinterDetail::Stems => Rect::new(402., 5., 150., 170.),
        };
        let corner = view.screen(center - size * 0.5);
        draw_texture_ex(
            &self.winter_details,
            corner.x,
            corner.y,
            WHITE,
            DrawTextureParams {
                source: Some(source),
                dest_size: Some(size * view.zoom),
                flip_x: flip,
                flip_y: matches!(kind, WinterDetail::DuckTrack { left_foot: true }),
                ..Default::default()
            },
        );
    }

    pub fn background(&self, view: View, season: Season) {
        let background = self
            .seasonal(season)
            .map_or(&self.background, |art| &art.field);
        clear_background(Color::from_hex(if season == Season::Autumn {
            0x242944
        } else {
            0xbad4d1
        }));
        // Screen-filling distant art moves much more slowly than the authored world.
        // Mirrored repeats keep the panorama continuous even in very wide levels.
        let height = screen_height().max(620.) + 100.;
        let width = height * background.width() / background.height();
        let offset = view.center.x * view.zoom * 0.18;
        let first = (offset / width).floor() as i32 - 1;
        for i in first..=first + (screen_width() / width).ceil() as i32 + 2 {
            draw_texture_ex(
                background,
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

    pub fn cave_vines(&self, object: &nelinka::objects::Object, view: View) {
        for triangle in nelinka::vines::generate(object.id, object.size, object.flip_x) {
            let points = triangle.points.map(|p| view.screen(object.position + p));
            let [r, g, b_color, alpha] = triangle.color;
            let color = Color::new(r, g, b_color, alpha);
            if let Some(uv) = triangle.uv {
                draw_mesh(&Mesh {
                    vertices: points
                        .into_iter()
                        .zip(uv)
                        .map(|(p, uv)| Vertex::new(p.x, p.y, 0., uv.x, uv.y, color))
                        .collect(),
                    indices: vec![0, 1, 2],
                    texture: Some(self.vine_leaves.clone()),
                });
            } else {
                draw_triangle(points[0], points[1], points[2], color);
            }
        }
    }

    pub fn grass_tuft(&self, anchor: Vec2, size: Vec2, flip: bool, view: View) {
        let [x, y, w, h] = self.atlas.plants[0];
        let p = view.screen(anchor - vec2(size.x * 0.5, 0.));
        draw_texture_ex(
            &self.plants,
            p.x,
            p.y,
            WHITE,
            DrawTextureParams {
                source: Some(Rect::new(x, y, w, h)),
                dest_size: Some(size * view.zoom),
                flip_x: flip,
                ..Default::default()
            },
        );
    }

    pub fn plant(&self, kind: usize, root: Vec2, width: f32, angle: f32, view: View, time: f32) {
        let [sx, sy, sw, sh] = self.atlas.plants[kind];
        let height = width * sh / sw;
        let p = view.screen(root);
        if p.x + width * view.zoom < view.bounds().x
            || p.x - width * view.zoom > view.bounds().right()
            || p.y < view.margin().y - 20.
            || p.y - height * view.zoom > view.bounds().bottom()
        {
            return;
        }
        let axis = vec2(angle.cos(), angle.sin());
        let up = vec2(angle.sin(), -angle.cos());
        let _ = time;
        let ax = axis * width * view.zoom;
        let ay = -up * height * view.zoom;
        let origin = p - ax * 0.5 - ay;
        draw_instance(
            &self.plants,
            Instance {
                origin: origin.to_array(),
                axis_x: ax.to_array(),
                axis_y: ay.to_array(),
                uv_origin: [
                    (sx + 0.5) / self.plants.width(),
                    (sy + 0.5) / self.plants.height(),
                ],
                uv_x: [(sw - 1.) / self.plants.width(), 0.],
                uv_y: [0., (sh - 1.) / self.plants.height()],
                bend: [0., 0., 1.5 * view.zoom, root.x * 0.017],
                ..Default::default()
            },
            false,
        );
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
            if screen.x < view.bounds().x - 80. || screen.x > view.bounds().right() + 80. {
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

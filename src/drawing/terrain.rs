//! Compile an immutable terrain snapshot once, rather than rebuilding it per frame.
//! A caller replaces the snapshot after geometry/layer edits (including undo/redo).
//! This first port covers terrain, grass caps and foliage; other scene passes
//! still belong to the existing renderer.
use super::{DrawList, Instance, Order, Quad, Texture};
use crate::{
    document::{Level, Material, Surface},
    draw_order::{DrawItem, draw_order},
    geometry::{Polygon, exposed_top_by},
};
use glam::{Vec2, vec2};
use serde::Deserialize;

#[derive(Deserialize)]
pub struct Atlas {
    pub terrain: [[f32; 4]; 3],
    pub plants: [[f32; 4]; 6],
}

impl Atlas {
    pub fn embedded() -> Self {
        serde_json::from_str(include_str!("../../assets/meadow-atlas.json"))
            .expect("Embedded terrain atlas")
    }
}

fn region([x, y, w, h]: [f32; 4], size: Vec2) -> [f32; 4] {
    [
        (x + 0.5) / size.x,
        (y + 0.5) / size.y,
        (w - 1.) / size.x,
        (h - 1.) / size.y,
    ]
}

fn material(
    surface: &Surface,
    source: [f32; 4],
    size: Vec2,
    origin: Vec2,
    tangent: Vec2,
) -> Instance {
    // Derive all corners from the same geometry used by collision and picking.
    let polygon = Polygon::from_surface(surface);
    let p = polygon.points[0];
    let axis_x = polygon.points[1] - p;
    let axis_y = polygon.points[3] - p;
    let tangent = tangent.normalize();
    let normal = tangent.perp();
    let repeat = vec2(source[2], source[3]) * 0.5;
    let uv = |v: Vec2| vec2(v.dot(tangent), v.dot(normal)) / repeat;
    Instance {
        origin: p,
        axis_x,
        axis_y,
        uv_origin: uv(p - origin),
        uv_x: uv(axis_x),
        uv_y: uv(axis_y),
        region: region(source, size),
        tint: surface.material.tint(),
        mirrored_repeat: true,
        ..Default::default()
    }
}

/// Dimensions come from the decoded artwork; the headless core needs no image library.
pub fn compile(
    level: &Level,
    atlas: &Atlas,
    terrain_size: Vec2,
    plant_size: Vec2,
) -> Result<DrawList, String> {
    level.validate()?;
    if !terrain_size.is_finite()
        || !plant_size.is_finite()
        || terrain_size.min_element() <= 0.
        || plant_size.min_element() <= 0.
    {
        return Err("Invalid atlas dimensions".into());
    }
    let mut list = DrawList::default();
    let earth: Vec<_> = level
        .surfaces
        .iter()
        .filter(|s| s.material != Material::Wood)
        .collect();
    let polygons: Vec<_> = earth.iter().map(|s| Polygon::from_surface(s)).collect();
    for item in draw_order(level) {
        list.set_order(Order::authored(item, level));
        match item {
            DrawItem::Surface(i) => {
                let s = &level.surfaces[i];
                let wood = s.material == Material::Wood;
                let tangent = if wood {
                    if s.depth > (s.b.x - s.a.x) * 1.5 {
                        Vec2::Y
                    } else {
                        s.b - s.a
                    }
                } else {
                    Vec2::X
                };
                list.quad(
                    Texture::Terrain,
                    Quad::Solid,
                    material(
                        s,
                        atlas.terrain[if wood { 2 } else { 1 }],
                        terrain_size,
                        if wood { s.a } else { Vec2::ZERO },
                        tangent,
                    ),
                );
            }
            DrawItem::Grass(i) => {
                let surface = &level.surfaces[i];
                let earth_index = earth.iter().position(|s| s.id == surface.id).unwrap();
                for (a, b) in exposed_top_by(earth_index, &polygons, |j| {
                    level.layer(earth[j].id) >= level.layer(surface.id)
                }) {
                    let cap = Surface {
                        a,
                        b,
                        depth: surface.depth.min(28.),
                        ..surface.clone()
                    };
                    list.quad(
                        Texture::Terrain,
                        Quad::Fade,
                        material(&cap, [0., 160., 512., 96.], terrain_size, a, b - a),
                    );
                    let angle = (b.y - a.y).atan2(b.x - a.x);
                    let count = (a.distance(b) / 38.).ceil().max(1.) as usize;
                    for i in 0..count {
                        let root = a.lerp(b, (i as f32 + 0.5) / count as f32) + vec2(0., 5.);
                        let seed = (root.x * 0.137 + root.y * 0.071).sin();
                        plant(
                            &mut list,
                            atlas,
                            plant_size,
                            0,
                            root,
                            43. + seed * 8.,
                            angle,
                        );
                    }
                    for x in (a.x / 64.).ceil() as i32..(b.x / 64.).floor() as i32 {
                        let p = a.lerp(b, (x as f32 * 64. - a.x) / (b.x - a.x));
                        let q = a.lerp(b, ((x + 1) as f32 * 64. - a.x) / (b.x - a.x));
                        let mut seed = (p.x as i32 as u32).wrapping_mul(0x9e3779b9)
                            ^ (p.y as i32 as u32).wrapping_mul(0x85ebca6b);
                        seed ^= seed >> 16;
                        seed = seed.wrapping_mul(0x7feb352d);
                        seed ^= seed >> 15;
                        if seed % 5 <= 1 {
                            plant(
                                &mut list,
                                atlas,
                                plant_size,
                                1 + (seed / 5 % 5) as usize,
                                p.lerp(q, 0.3 + (seed % 40) as f32 / 100.) + vec2(0., 5.),
                                62. + (seed % 28) as f32,
                                0.,
                            );
                        }
                    }
                }
            }
            DrawItem::Object(_) | DrawItem::Treat(_) => {}
        }
    }
    Ok(list)
}

#[allow(clippy::too_many_arguments)]
fn plant(
    list: &mut DrawList,
    atlas: &Atlas,
    size: Vec2,
    kind: usize,
    root: Vec2,
    width: f32,
    angle: f32,
) {
    let source = atlas.plants[kind];
    let height = width * source[3] / source[2];
    let axis = vec2(angle.cos(), angle.sin());
    let up = vec2(angle.sin(), -angle.cos());
    list.quad(
        Texture::Plants,
        Quad::Solid,
        Instance {
            origin: root - axis * (width * 0.5) + up * height,
            axis_x: axis * width,
            axis_y: -up * height,
            region: region(source, size),
            sway_amplitude: 1.5,
            sway_phase: root.x * 0.017,
            ..Default::default()
        },
    );
}

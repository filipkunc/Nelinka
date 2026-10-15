//! Cosmetic stream shader. Neither waves nor ripples feed the simulation.
use crate::render::View;
use macroquad::prelude::*;
use nelinka::objects::{Object, ObjectKind};

#[derive(Clone, Copy)]
pub struct Ripple {
    pub position: Vec2,
    pub started: f32,
    pub strength: f32,
}
pub struct WaterRenderer {
    material: Material,
    waterfall: Material,
}
impl WaterRenderer {
    pub fn new() -> Self {
        let material = load_material(
            ShaderSource::Glsl {
                vertex: include_str!("../assets/shaders/water.vert"),
                fragment: include_str!("../assets/shaders/water.frag"),
            },
            MaterialParams {
                uniforms: vec![
                    UniformDesc::new("Time", UniformType::Float1),
                    UniformDesc::new("Water", UniformType::Float4),
                    UniformDesc::new("Viewport", UniformType::Float4),
                    UniformDesc::new("Ripple0", UniformType::Float4),
                    UniformDesc::new("Ripple1", UniformType::Float4),
                    UniformDesc::new("Ripple2", UniformType::Float4),
                    UniformDesc::new("Ripple3", UniformType::Float4),
                ],
                ..Default::default()
            },
        )
        .expect("Embedded stream shader must compile on OpenGL/WebGL");
        let waterfall = load_material(
            ShaderSource::Glsl {
                vertex: include_str!("../assets/shaders/water.vert"),
                fragment: include_str!("../assets/shaders/waterfall.frag"),
            },
            MaterialParams {
                uniforms: vec![
                    UniformDesc::new("Time", UniformType::Float1),
                    UniformDesc::new("Water", UniformType::Float4),
                    UniformDesc::new("Viewport", UniformType::Float4),
                ],
                ..Default::default()
            },
        )
        .expect("Embedded waterfall shader must compile on OpenGL/WebGL");
        Self {
            material,
            waterfall,
        }
    }
    pub fn draw(&self, object: &Object, view: View, time: f32, ripples: &[Ripple]) {
        let origin = object.position - vec2(object.size.x * 0.5, 0.);
        let lo = view.screen(origin - vec2(0., 6.));
        let hi = view.screen(origin + object.size);
        if hi.x < 0. || lo.x > screen_width() || hi.y < 0. || lo.y > screen_height() {
            return;
        }
        let waterfall = object.kind == ObjectKind::Waterfall;
        let material = if waterfall {
            &self.waterfall
        } else {
            &self.material
        };
        material.set_uniform("Time", time);
        material.set_uniform(
            "Water",
            [origin.x.rem_euclid(4096.), object.size.x, object.size.y, 0.],
        );
        material.set_uniform(
            "Viewport",
            [
                screen_width(),
                screen_height(),
                view.screen(origin).y,
                view.zoom,
            ],
        );
        let nearby: Vec<_> = ripples
            .iter()
            .rev()
            .filter(|r| {
                time - r.started < 3.
                    && (r.position.y - origin.y).abs() < 24.
                    && r.position.x >= origin.x - 30.
                    && r.position.x <= origin.x + object.size.x + 30.
            })
            .take(4)
            .collect();
        for (i, name) in ["Ripple0", "Ripple1", "Ripple2", "Ripple3"]
            .into_iter()
            .enumerate()
        {
            let value = nearby.get(i).map_or([0., 10., 0., 0.], |r| {
                [
                    r.position.x - origin.x,
                    (time - r.started).max(0.),
                    r.strength,
                    0.,
                ]
            });
            if !waterfall {
                material.set_uniform(name, value);
            }
        }
        gl_use_material(material);
        let vertices = [
            vec2(0., -6.),
            vec2(object.size.x, -6.),
            object.size,
            vec2(0., object.size.y),
        ]
        .into_iter()
        .map(|local| {
            let p = view.screen(origin + local);
            Vertex::new(p.x, p.y, 0., local.x, local.y, WHITE)
        })
        .collect();
        draw_mesh(&Mesh {
            vertices,
            indices: vec![0, 1, 2, 0, 2, 3],
            texture: None,
        });
        gl_use_default_material();
        if waterfall {
            // Low, soft spray at the foot of the falling sheet.
            for i in 0..18 {
                let age = (time * 1.15 + i as f32 * 0.618).fract();
                let side = if i % 2 == 0 { -1. } else { 1. };
                let p = view.screen(
                    object.position
                        + vec2(
                            side * (object.size.x * 0.28 + age * 25.),
                            object.size.y - (age * std::f32::consts::PI).sin() * 17.,
                        ),
                );
                draw_circle(
                    p.x,
                    p.y,
                    (1. + age * 2.5) * view.zoom,
                    Color::new(0.86, 0.91, 0.77, (1. - age) * 0.5),
                );
            }
        }
    }
}

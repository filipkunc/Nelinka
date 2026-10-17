//! Cosmetic stream shader. Neither waves nor ripples feed the simulation.
use crate::platform::*;
use crate::render::View;
use nelinka::objects::{Object, ObjectKind};

#[derive(Clone, Copy)]
pub struct Ripple {
    pub position: Vec2,
    pub started: f32,
    pub strength: f32,
}
pub struct WaterRenderer;
impl WaterRenderer {
    pub fn new() -> Self {
        Self
    }
    pub fn draw(&self, object: &Object, view: View, time: f32, ripples: &[Ripple]) {
        let origin = object.position - vec2(object.size.x * 0.5, 0.);
        let lo = view.screen(origin - vec2(0., 6.));
        let hi = view.screen(origin + object.size);
        if hi.x < 0. || lo.x > screen_width() || hi.y < 0. || lo.y > screen_height() {
            return;
        }
        let waterfall = object.kind == ObjectKind::Waterfall;
        let mut uniforms = [0.; 32];
        uniforms[0] = time;
        uniforms[1] = if waterfall { 1. } else { 0. };
        uniforms[4..8].copy_from_slice(&[
            origin.x.rem_euclid(4096.),
            object.size.x,
            object.size.y,
            0.,
        ]);
        uniforms[8..12].copy_from_slice(&[
            screen_width(),
            screen_height(),
            view.screen(origin).y,
            view.zoom,
        ]);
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
        for (i, _name) in ["Ripple0", "Ripple1", "Ripple2", "Ripple3"]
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
                uniforms[12 + i * 4..16 + i * 4].copy_from_slice(&value);
            }
        }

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
        draw_water(
            &Mesh {
                vertices,
                indices: vec![0, 1, 2, 0, 2, 3],
                texture: None,
            },
            uniforms,
        );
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

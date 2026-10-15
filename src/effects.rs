//! Small bounded, deterministic cosmetic effects, derived from snapshot changes.
use crate::{render::View, water::Ripple};
use macroquad::prelude::*;
use nelinka::{objects::ObjectKind, simulation::Game};

struct Burst {
    position: Vec2,
    started: f32,
    color: Color,
    drops: bool,
}
pub struct Effects {
    last_time: Option<f32>,
    collected: Vec<bool>,
    activated: Vec<bool>,
    sleeping: Vec<bool>,
    previous_feet: Vec2,
    respawns: u64,
    checkpoint: Option<u32>,
    bursts: Vec<Burst>,
    pub ripples: Vec<Ripple>,
}
impl Default for Effects {
    fn default() -> Self {
        Self {
            last_time: None,
            collected: vec![],
            activated: vec![],
            sleeping: vec![],
            previous_feet: Vec2::ZERO,
            respawns: 0,
            checkpoint: None,
            bursts: vec![],
            ripples: vec![],
        }
    }
}
impl Effects {
    fn burst(&mut self, position: Vec2, time: f32, color: Color, drops: bool) {
        if self.bursts.len() == 64 {
            self.bursts.remove(0);
        }
        self.bursts.push(Burst {
            position,
            started: time,
            color,
            drops,
        });
    }
    pub fn update(&mut self, game: Option<&Game>) {
        let Some(g) = game else {
            *self = Self::default();
            return;
        };
        if self.last_time.is_some_and(|time| g.time < time)
            || self.collected.len() != g.collected.len()
            || self.activated.len() != g.objects.len()
        {
            *self = Self::default();
        }
        let last = self.last_time.unwrap_or(g.time);
        self.collected.resize(g.collected.len(), false);
        self.activated.resize(g.objects.len(), false);
        self.sleeping.resize(g.objects.len(), false);
        for (i, t) in g.level.treats.iter().enumerate() {
            if g.collected[i] && !self.collected[i] {
                self.burst(t.position, g.time, Color::from_hex(0xf2d18a), false);
            }
            self.collected[i] = g.collected[i];
        }
        for (i, (o, s)) in g.level.objects.iter().zip(&g.objects).enumerate() {
            if s.activated && !self.activated[i] {
                self.burst(
                    s.position,
                    g.time,
                    if o.kind == ObjectKind::FlowerBridge {
                        Color::from_hex(0xe8b3ba)
                    } else {
                        Color::from_hex(0xe7c878)
                    },
                    false,
                );
            }
            if s.asleep > 0. && !self.sleeping[i] {
                self.burst(
                    s.position - vec2(0., 24.),
                    g.time,
                    Color::from_hex(0xc4d8bd),
                    false,
                );
            }
            if s.spring_at > last && s.spring_at.is_finite() {
                self.burst(s.position, g.time, Color::from_hex(0xe8d5ab), false);
            }
            self.activated[i] = s.activated;
            self.sleeping[i] = s.asleep > 0.;
            if matches!(o.kind, ObjectKind::MovingLog | ObjectKind::SinkingStone)
                && (g.time * 3.).floor() > (last * 3.).floor()
            {
                for water in g
                    .level
                    .objects
                    .iter()
                    .filter(|o| o.kind == ObjectKind::Water)
                {
                    if (s.position.y + o.size.y - water.position.y).abs() < 45.
                        && (s.position.x - water.position.x).abs() < water.size.x * 0.5
                    {
                        self.ripples.push(Ripple {
                            position: vec2(s.position.x, water.position.y),
                            started: g.time,
                            strength: 1.2,
                        });
                    }
                }
            }
        }
        if self.last_time.is_some() && g.respawn_count != self.respawns {
            for water in g
                .level
                .objects
                .iter()
                .filter(|o| o.kind == ObjectKind::Water)
            {
                if (self.previous_feet.x - water.position.x).abs() < water.size.x * 0.5 + 16.
                    && (self.previous_feet.y - water.position.y).abs() < 90.
                {
                    let position = vec2(self.previous_feet.x, water.position.y);
                    self.ripples.push(Ripple {
                        position,
                        started: g.time,
                        strength: 3.5,
                    });
                    self.burst(position, g.time, Color::from_hex(0xb3d5c8), true);
                }
            }
        }
        if g.checkpoint != self.checkpoint && g.checkpoint.is_some() {
            self.burst(
                g.feet() - vec2(0., 45.),
                g.time,
                Color::from_hex(0xc6d3a1),
                false,
            );
        }
        self.bursts.retain(|b| g.time - b.started < 1.2);
        self.ripples.retain(|r| g.time - r.started < 3.);
        if self.ripples.len() > 32 {
            self.ripples.drain(..self.ripples.len() - 32);
        }
        self.previous_feet = g.feet();
        self.respawns = g.respawn_count;
        self.checkpoint = g.checkpoint;
        self.last_time = Some(g.time);
    }
    pub fn draw(&self, view: View, time: f32) {
        for b in &self.bursts {
            let age = (time - b.started).max(0.);
            let fade = (1. - age / 1.2).max(0.);
            for i in 0..12 {
                let phase = i as f32 * 2.39996;
                let speed = 22. + (i % 4) as f32 * 12.;
                let velocity = if b.drops {
                    vec2(phase.cos() * speed, -35. - speed)
                } else {
                    vec2(phase.cos() * speed, phase.sin() * speed - 25.)
                };
                let p = view.screen(
                    b.position
                        + velocity * age
                        + vec2(
                            0.,
                            if b.drops {
                                75. * age * age
                            } else {
                                -8. * age * age
                            },
                        ),
                );
                let color = Color::new(b.color.r, b.color.g, b.color.b, fade * 0.7);
                let radius = (1.2 + (i % 3) as f32 * 0.6) * view.zoom * fade;
                draw_circle(p.x, p.y, radius, color);
                if !b.drops && i % 3 == 0 {
                    draw_line(
                        p.x - radius * 2.,
                        p.y,
                        p.x + radius * 2.,
                        p.y,
                        view.zoom * fade,
                        color,
                    );
                    draw_line(
                        p.x,
                        p.y - radius * 2.,
                        p.x,
                        p.y + radius * 2.,
                        view.zoom * fade,
                        color,
                    );
                }
            }
        }
    }
}

pub fn bark(position: Vec2, facing: f32, remaining: f32, view: View) {
    let age = (0.35 - remaining).max(0.);
    let center = view.screen(position + vec2(facing * 28., -13.));
    let text = "WOOF!";
    let p = view.screen(position + vec2(facing * 40. - 22., -68. - age * 25.));
    let fade = (remaining / 0.12).clamp(0., 1.);
    crate::render::label(
        text,
        p.x + 1.5,
        p.y + 1.5,
        19. * view.zoom,
        Color::new(0.25, 0.29, 0.20, fade),
    );
    crate::render::label(
        text,
        p.x,
        p.y,
        19. * view.zoom,
        Color::new(1.0, 0.95, 0.72, fade),
    );
    for ring in 0..3 {
        let progress = (age / 0.35 - ring as f32 * 0.14).clamp(0., 1.);
        let radius = (20. + progress * 105.) * view.zoom;
        let alpha = (1. - progress * progress) * 0.95;
        for i in 0..22 {
            let a = -1.1 + i as f32 * 2.2 / 22.;
            let b = a + 2.2 / 22.;
            let from = center + vec2(a.cos() * facing, a.sin() * 0.68) * radius;
            let to = center + vec2(b.cos() * facing, b.sin() * 0.68) * radius;
            draw_line(
                from.x,
                from.y,
                to.x,
                to.y,
                5.5 * view.zoom,
                Color::new(0.29, 0.32, 0.21, alpha * 0.8),
            );
            draw_line(
                from.x,
                from.y,
                to.x,
                to.y,
                2.8 * view.zoom,
                Color::new(1.0, 0.94, 0.65, alpha),
            );
        }
    }
}

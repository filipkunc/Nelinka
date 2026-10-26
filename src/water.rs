//! Cosmetic stream shader. Neither waves nor ripples feed the simulation.
use crate::platform::*;
use crate::render::View;
use nelinka::objects::{Object, ObjectKind};
use nelinka::{
    presentation::RenderPose,
    waterfall::{Contact, Droplet, Spray},
};

#[derive(Clone, Copy)]
pub struct Ripple {
    pub position: Vec2,
    pub started: f32,
    pub strength: f32,
}
pub struct WaterRenderer {
    spray: Spray,
}
impl WaterRenderer {
    pub fn new() -> Self {
        Self {
            spray: Spray::default(),
        }
    }
    pub fn update(&mut self, objects: &[Object], pose: Option<RenderPose>) {
        self.spray.update(objects, pose);
    }
    pub fn draw(
        &self,
        object: &Object,
        view: View,
        time: f32,
        ripples: &[Ripple],
        pose: Option<RenderPose>,
    ) {
        let origin = object.position - vec2(object.size.x * 0.5, 0.);
        let lo = view.screen(origin - vec2(30., 6.));
        let hi = view.screen(origin + object.size + vec2(30., 8.));
        if hi.x < 0. || lo.x > screen_width() || hi.y < 0. || lo.y > screen_height() {
            return;
        }
        let uniforms = Self::uniforms(object, view, time, ripples, pose);
        Self::sheet(object, view, uniforms, vec2(0., -6.), object.size);
        if object.kind == ObjectKind::Waterfall {
            self.foam(object, view, time);
        }
    }

    fn uniforms(
        object: &Object,
        view: View,
        time: f32,
        ripples: &[Ripple],
        pose: Option<RenderPose>,
    ) -> [f32; 32] {
        let origin = object.position - vec2(object.size.x * 0.5, 0.);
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
        if let Some(pose) = pose
            && let Some(contact) = Contact::new(object, pose)
        {
            let center = contact.center - origin;
            uniforms[12..16].copy_from_slice(&[
                center.x,
                center.y,
                contact.radius.x,
                contact.radius.y,
            ]);
            uniforms[16] = contact.strength;
            uniforms[17] = pose.velocity.x;
        }

        uniforms
    }

    fn sheet(object: &Object, view: View, uniforms: [f32; 32], lo: Vec2, hi: Vec2) {
        let origin = object.position - vec2(object.size.x * 0.5, 0.);
        let vertices = [lo, vec2(hi.x, lo.y), hi, vec2(lo.x, hi.y)]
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
    }

    /// The scene already contains the falling sheet. Refract the newly drawn
    /// dog without applying another water tint to the background or her coat.
    pub fn refract_puppy(&self, object: &Object, view: View, pose: RenderPose, bounds: Rect) {
        if object.kind != ObjectKind::Waterfall {
            return;
        }
        let origin = object.position - vec2(object.size.x * 0.5, 0.);
        // A feather outside the sprite keeps its edges refracted too, including
        // the tail, airborne poses, slope tilt and landing squash.
        let feather = 8.;
        let puppy_lo = view.world(bounds.point()) - origin - Vec2::splat(feather);
        let puppy_hi = view.world(bounds.point() + bounds.size()) - origin + Vec2::splat(feather);
        let lo = puppy_lo
            .max(Vec2::ZERO)
            .max(view.world(view.bounds().point()) - origin);
        let hi = puppy_hi
            .min(object.size)
            .min(view.world(view.bounds().point() + view.bounds().size()) - origin);
        if lo.x >= hi.x || lo.y >= hi.y {
            return;
        }
        let mut uniforms = Self::uniforms(object, view, pose.time, &[], Some(pose));
        uniforms[1] = 2.; // Refraction only, after the puppy has been drawn.
        uniforms[20..24].copy_from_slice(&[puppy_lo.x, puppy_lo.y, puppy_hi.x, puppy_hi.y]);
        // Copy just this patch, plus the maximum shader displacement and filter
        // footprint. Coordinates are logical pixels; the GPU applies DPI once.
        let margin = 8. * view.zoom + (0.002 * screen_width().max(screen_height())).max(2.);
        let screen_lo = view.screen(origin + lo) - Vec2::splat(margin);
        let screen_hi = view.screen(origin + hi) + Vec2::splat(margin);
        uniforms[28..32].copy_from_slice(&[screen_lo.x, screen_lo.y, screen_hi.x, screen_hi.y]);
        Self::sheet(object, view, uniforms, lo, hi);
    }

    fn foam(&self, object: &Object, view: View, time: f32) {
        let origin = object.position - vec2(object.size.x * 0.5, 0.);
        // Flattened, overlapping foam dabs and short falling droplets,
        // using the same muted cream/teal palette as the falling sheet.
        for i in 0..9 {
            let phase = i as f32 * 2.39996;
            let x = (i as f32 + 0.5) / 9. * object.size.x;
            let p =
                view.screen(origin + vec2(x, object.size.y - 2. + (time * 2. + phase).sin() * 1.5));
            draw_ellipse(
                p.x,
                p.y,
                (object.size.x / 11.).clamp(2., 12.) * view.zoom,
                (2. + (time * 2.4 + phase).sin() * 0.6) * view.zoom,
                0.,
                Color::new(0.80, 0.87, 0.77, 0.19),
            );
        }
        for i in 0..14 {
            let age = (time * 1.25 + i as f32 * 0.618).fract();
            let side = if i % 2 == 0 { -1. } else { 1. };
            let p = view.screen(
                object.position
                    + vec2(
                        side * (object.size.x * (0.12 + (i % 3) as f32 * 0.1) + age * 20.),
                        object.size.y
                            - (age * std::f32::consts::PI).sin() * (8. + (i % 4) as f32 * 3.),
                    ),
            );
            draw_ellipse(
                p.x,
                p.y,
                (0.7 + age * 0.5) * view.zoom,
                (1.3 + age) * view.zoom,
                side * 0.35,
                Color::new(0.85, 0.91, 0.82, (1. - age) * 0.48),
            );
        }
    }

    /// A few broken rivulets cross the back; detached spray persists briefly
    /// after leaving the sheet. Ordinary alpha geometry needs no scene copy.
    pub fn foreground(&self, objects: &[Object], pose: RenderPose, view: View) {
        for object in objects {
            let Some(contact) = Contact::new(object, pose) else {
                continue;
            };
            let origin = object.position - vec2(object.size.x * 0.5, 0.);
            for i in 0..9 {
                let phase = i as f32 * 2.39996;
                let x = contact.left + (contact.right - contact.left) * (i as f32 + 0.5) / 9.;
                let crest = contact.crest(x);
                let length =
                    (7. + (pose.time * 10. + phase).sin() * 3.).min(contact.bottom - crest.y);
                let a = view.screen(crest);
                let b = view.screen(crest + vec2(0., length));
                let alpha = (0.22 + (pose.time * 7. + phase).sin() * 0.09) * contact.strength;
                draw_line(
                    a.x,
                    a.y,
                    b.x,
                    b.y,
                    (1.7 + phase.sin() * 0.5) * view.zoom,
                    Color::new(0.80, 0.89, 0.82, alpha),
                );
                // Small pale beads where the downward water strikes the coat.
                if crest.y > origin.y + 2. && length > 1. {
                    draw_ellipse(
                        a.x,
                        a.y,
                        2.1 * view.zoom,
                        0.85 * view.zoom,
                        0.,
                        Color::new(0.90, 0.94, 0.85, alpha * 1.7),
                    );
                }
            }
        }
        for drop in &self.spray.drops {
            let age = (pose.time - drop.started).max(0.);
            let fade = (1. - age / Droplet::LIFETIME).clamp(0., 1.);
            let p = view.screen(drop.position(pose.time));
            let tail = view.screen(drop.position((pose.time - 0.018).max(drop.started)));
            let color = Color::new(0.84, 0.92, 0.86, fade * 0.70);
            draw_line(tail.x, tail.y, p.x, p.y, drop.size * view.zoom, color);
            draw_circle(p.x, p.y, drop.size * 0.65 * view.zoom, color);
        }
    }
}

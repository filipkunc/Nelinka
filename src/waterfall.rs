//! Cosmetic waterfall contact and spray. Never changes collision or authored objects.
use crate::{
    objects::{Object, ObjectKind},
    presentation::RenderPose,
};
use glam::{Vec2, vec2};

#[derive(Clone, Copy, Debug)]
pub struct Contact {
    pub center: Vec2,
    pub radius: Vec2,
    pub left: f32,
    pub right: f32,
    pub top: f32,
    pub bottom: f32,
    pub strength: f32,
}

impl Contact {
    pub fn new(object: &Object, pose: RenderPose) -> Option<Self> {
        if object.kind != ObjectKind::Waterfall {
            return None;
        }
        let normal = vec2(-pose.ground_angle.sin(), pose.ground_angle.cos());
        // A soft proxy for the dog's back, following its displayed feet and slope.
        // It is intentionally independent of the smaller physics box.
        let center = pose.feet + vec2(pose.facing * 5., 0.) - normal * 23.;
        let radius = vec2(37., 13. + pose.ground_angle.sin().abs() * 18.);
        let (lo, hi) = object.bounds_at(object.position);
        let nearest = center.clamp(lo, hi);
        if ((nearest - center) / radius).length_squared() >= 1. {
            return None;
        }
        let left = lo.x.max(center.x - radius.x);
        let right = hi.x.min(center.x + radius.x);
        let top = lo.y.max(center.y - radius.y);
        let bottom = hi.y.min(center.y + radius.y);
        Some(Self {
            center,
            radius,
            left,
            right,
            top,
            bottom,
            strength: ((right - left) / 14.)
                .min((bottom - top) / 10.)
                .clamp(0., 1.),
        })
    }

    /// Top of the curved back, clipped to the authored falling sheet.
    pub fn crest(self, x: f32) -> Vec2 {
        let x = x.clamp(self.left, self.right);
        let u = ((x - self.center.x) / self.radius.x).clamp(-1., 1.);
        vec2(
            x,
            (self.center.y - self.radius.y * (1. - u * u).sqrt()).clamp(self.top, self.bottom),
        )
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Droplet {
    pub origin: Vec2,
    pub velocity: Vec2,
    pub started: f32,
    pub size: f32,
}
impl Droplet {
    pub const LIFETIME: f32 = 0.65;
    pub fn position(self, time: f32) -> Vec2 {
        let age = (time - self.started).max(0.);
        self.origin + self.velocity * age + vec2(0., 150. * age * age)
    }
}

#[derive(Default)]
pub struct Spray {
    previous: Option<RenderPose>,
    pub drops: Vec<Droplet>,
}
impl Spray {
    pub const CAPACITY: usize = 96;

    pub fn update(&mut self, objects: &[Object], pose: Option<RenderPose>) {
        let Some(pose) = pose else {
            *self = Self::default();
            return;
        };
        let Some(previous) = self.previous.replace(pose) else {
            return;
        };
        if pose.respawn_count != previous.respawn_count
            || pose.time < previous.time
            || pose.time - previous.time > 0.25
        {
            self.drops.clear();
            return;
        }
        self.drops
            .retain(|d| pose.time - d.started < Droplet::LIFETIME);
        // Fixed emission times keep spray density independent of display refresh.
        let first = (previous.time * 30.).floor() as u32 + 1;
        let last = (pose.time * 30.).floor() as u32;
        for tick in first..=last {
            let time = tick as f32 / 30.;
            let alpha = (time - previous.time) / (pose.time - previous.time);
            let sample = previous.interpolate(pose, alpha);
            for object in objects {
                let Some(contact) = Contact::new(object, sample) else {
                    continue;
                };
                let speed = sample.velocity.length().min(400.);
                let count = if speed > 65. { 2 } else { 1 };
                for n in 0..count {
                    let seed = tick
                        .wrapping_mul(747796405)
                        .wrapping_add(object.id.wrapping_mul(2891336453))
                        .wrapping_add(n * 277803737);
                    let u = (seed % 997) as f32 / 997.;
                    let v = ((seed >> 12) % 991) as f32 / 991.;
                    let x = contact.left + (contact.right - contact.left) * (0.08 + u * 0.84);
                    let side = if x < contact.center.x { -1. } else { 1. };
                    if self.drops.len() == Self::CAPACITY {
                        self.drops.remove(0);
                    }
                    self.drops.push(Droplet {
                        origin: contact.crest(x),
                        velocity: vec2(
                            side * (20. + v * 34. + speed * 0.12) + sample.velocity.x * 0.3,
                            -25. - u * 38. - speed * 0.10,
                        ),
                        started: time,
                        size: (0.8 + v * 0.8) * contact.strength,
                    });
                }
            }
        }
    }
}

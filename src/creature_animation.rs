//! Cosmetic creature poses and sprite registration, usable without a GPU.
use glam::{Vec2, vec2};
use serde::Deserialize;

pub const HEDGEHOG_STRIDE: f32 = 28.;
pub const DUCKLING_CYCLE: f32 = 4.8;

#[derive(Clone, Copy, Debug, Deserialize)]
pub struct SpriteFrame {
    pub crop: [f32; 4],
    /// Foot contact in source pixels, relative to the crop's upper-left corner.
    pub anchor: [f32; 2],
}
#[derive(Debug, Deserialize)]
pub struct CreatureSheet {
    /// One scale for every frame: individual poses are never stretched to fit.
    pub scale: f32,
    pub frames: [SpriteFrame; 8],
}
#[derive(Clone, Copy, Debug)]
pub struct CreaturePose {
    pub frame: usize,
    pub offset: Vec2,
    pub flip: bool,
    pub stretch: Vec2,
}

pub fn hedgehog_pose(
    distance: f32,
    moving: bool,
    sleeping: bool,
    facing: f32,
    time: f32,
) -> CreaturePose {
    let breath = (time * std::f32::consts::TAU / 2.4).sin();
    CreaturePose {
        frame: if sleeping {
            6 + usize::from(breath > 0.)
        } else if moving {
            ((distance.rem_euclid(HEDGEHOG_STRIDE) / HEDGEHOG_STRIDE * 6.) as usize).min(5)
        } else {
            0
        },
        offset: Vec2::ZERO,
        flip: facing < 0.,
        stretch: vec2(
            1.,
            1. + if sleeping {
                breath * 0.018
            } else if !moving {
                breath * 0.008
            } else {
                0.
            },
        ),
    }
}

/// Waddle a few pixels either side of the rescue anchor, rest and blink, then
/// return. This bounded motion never changes the rescue target or level state.
pub fn duckling_pose(time: f32, id: u32) -> CreaturePose {
    let phase = (time + (id % 17) as f32 * 0.23).rem_euclid(DUCKLING_CYCLE);
    let flip = phase >= DUCKLING_CYCLE * 0.5;
    let leg = phase.rem_euclid(DUCKLING_CYCLE * 0.5);
    let moving = leg < 1.2;
    let t = (leg / 1.2).min(1.);
    let progress = t * t * (3. - 2. * t);
    let x = -10. + progress * 20.;
    CreaturePose {
        frame: if moving {
            ((progress * 2.).fract() * 6.) as usize
        } else if leg > 2.20 && leg < 2.34 {
            7
        } else {
            6
        },
        offset: vec2(if flip { -x } else { x }, 0.),
        flip,
        stretch: vec2(
            1.,
            1. + if moving {
                0.
            } else {
                (time * 3.).sin() * 0.012
            },
        ),
    }
}

#[derive(Debug, Deserialize)]
pub struct CreatureAtlas {
    pub hedgehog: CreatureSheet,
    pub duckling: CreatureSheet,
}

/// A painted cutout in the evaluated armature's side-view plane. The unit
/// axis rotates the artwork. Joints are already in the same posed space.
#[derive(Deserialize)]
pub struct Layer {
    pub crop: [f32; 4],
    pub origin: Vec2,
    pub axis: Vec2,
    pub joints: [Vec2; 2],
    pub far: bool,
}
pub type Clip = [Vec<Layer>; 8];

impl CreaturePose {
    pub fn map(self, point: Vec2, sheet: &CreatureSheet, angle: f32) -> Vec2 {
        let anchor = Vec2::from_array(sheet.frames[self.frame].anchor);
        let flip = vec2(if self.flip { -1. } else { 1. }, 1.);
        Vec2::from_angle(angle)
            .rotate(self.offset + (point - anchor) * flip * self.stretch * sheet.scale)
    }
}

/// A weighted atlas mesh, in world units relative to bottom center.
/// Facing mirrors the paint only. The bend stays in the slope's local axes.
#[derive(Clone, Copy, Debug, Deserialize)]
pub struct MeshPose {
    pub sprite: usize,
    pub size: Vec2,
    pub bend: Vec2,
    pub joint: Vec2,
}

impl MeshPose {
    fn oscillate(self, positive: Self, negative: Self, wave: f32) -> Self {
        let target = if wave < 0. { negative } else { positive };
        let t = wave.abs();
        Self {
            size: self.size.lerp(target.size, t),
            bend: self.bend.lerp(target.bend, t),
            joint: self.joint.lerp(target.joint, t),
            ..self
        }
    }

    pub fn joints(self) -> [Vec2; 3] {
        [Vec2::ZERO, self.joint, self.bend - Vec2::Y * self.size.y]
    }

    /// Same weight as the vertex shader, for attachments such as closed lids.
    pub fn map(self, uv: Vec2, flip: bool) -> Vec2 {
        let u = if flip { 1. - uv.x } else { uv.x };
        let weight = (u * std::f32::consts::PI).sin() * (1. - uv.y);
        vec2(u - 0.5, uv.y - 1.) * self.size + self.bend * weight
    }
}

pub fn bee_pose(time: f32, sleeping: bool) -> MeshPose {
    static CLIP: std::sync::OnceLock<[MeshPose; 4]> = std::sync::OnceLock::new();
    let &[flight, down, up, sleep] = CLIP.get_or_init(|| {
        serde_json::from_str(include_str!("animation/bee.json")).expect("Bee poses")
    });
    if sleeping {
        sleep
    } else {
        flight.oscillate(down, up, (time * 36.).sin())
    }
}

pub fn frog_pose(phase: u8, sleeping: bool, wind: f32) -> MeshPose {
    static CLIP: std::sync::OnceLock<[MeshPose; 6]> = std::sync::OnceLock::new();
    let &[rest, crouch, hop, sleep, exhale, inhale] = CLIP.get_or_init(|| {
        serde_json::from_str(include_str!("animation/frog.json")).expect("Frog poses")
    });
    if sleeping {
        sleep.oscillate(exhale, inhale, wind)
    } else {
        match phase {
            1 => crouch,
            2 => hop,
            _ => rest,
        }
    }
}

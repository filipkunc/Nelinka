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

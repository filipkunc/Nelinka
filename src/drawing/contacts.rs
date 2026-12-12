//! Local grounding under feet. These never enter the projected lamp mask.
use super::{Instance, sprites::puppy_instance};
use crate::{
    animation,
    creature_animation::{Clip, CreaturePose, CreatureSheet},
    presentation::RenderPose,
};
use glam::Vec2;

fn contact(feet: Vec2, angle: f32, along: f32, lift: f32, radius: f32) -> Option<Instance> {
    let strength = 1. - (lift / (0.65 * radius)).clamp(0., 1.);
    if strength <= 0. {
        return None;
    }
    let tangent = Vec2::from_angle(angle);
    let center = feet + tangent * along;
    let x = tangent * radius * (1.2 - 0.2 * strength);
    let y = tangent.perp() * radius * 0.23;
    Some(Instance {
        origin: center - x - y,
        axis_x: x * 2.,
        axis_y: y * 2.,
        tint: [0.1, 0.07, 0.05, 0.24 * strength * strength],
        ..Default::default()
    })
}

pub fn puppy(pose: RenderPose) -> impl Iterator<Item = Instance> {
    let (_, sprite) = puppy_instance(pose);
    let rig = &animation::poses()[animation::pose_index(pose)];
    let scale = sprite.axis_y.length() / sprite.region[3];
    rig.legs.iter().filter_map(move |leg| {
        if !pose.grounded {
            return None;
        }
        let heel = Vec2::from_array(leg.joints[3]);
        let toe = leg.toe_tip();
        // Painted heel/toe radii include the ink. Ground ink ends at row 224
        // inside the 228-pixel cell. A raised heel can still push off on a toe.
        let sole = (heel.y + 15.).max(toe.y + 13.);
        let mid = (heel.x + toe.x) * 0.5;
        let along = (mid / sprite.region[2] - 0.5) * sprite.axis_x.length() * pose.facing;
        contact(
            pose.feet,
            pose.ground_angle,
            along,
            (224. - sole) * scale,
            7.,
        )
    })
}

pub fn creature<'a>(
    pose: CreaturePose,
    sheet: &'a CreatureSheet,
    clip: &'a Clip,
    feet: Vec2,
    angle: f32,
) -> impl Iterator<Item = Instance> + 'a {
    // The exported cutouts are ordered feet first, then body. Frame zero
    // plants each foot and registers its own distance from ankle to sole.
    let layers = &clip[pose.frame];
    layers[..layers.len() - 1]
        .iter()
        .zip(&clip[0])
        .filter_map(move |(layer, rest)| {
            let ankle = layer.joints[1];
            let along = pose.map(ankle, sheet, 0.).x;
            let lift = (rest.joints[1].y - ankle.y) * sheet.scale * pose.stretch.y;
            contact(feet, angle, along, lift, 5.)
        })
}

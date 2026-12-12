//! Compact joint palette for direct GPU painting. See assets/shaders/puppy.wgsl.
use super::{POSES, poses};
use glam::Vec2;

pub const PARTS: &[u8] = include_bytes!("../../assets/nelinka-parts.png");
pub const SHADER: &str = include_str!("../../assets/shaders/puppy.wgsl");
pub const ROWS_PER_POSE: usize = 14;

pub fn palette() -> Vec<[f32; 4]> {
    let mut rows = Vec::with_capacity(POSES * ROWS_PER_POSE + THIGH.len() + SHOULDER.len());
    for pose in poses() {
        let [dx, dy, pitch] = pose.root;
        let turn = Vec2::from_angle(pitch.to_radians());
        let ear = Vec2::from_angle(pose.ear.to_radians());
        rows.push([dx, dy, turn.x, turn.y]);
        rows.push([ear.x, ear.y, 0., 0.]);
        for leg in &pose.legs {
            let [a, b, c, d] = leg.joints;
            rows.push([a[0], a[1], b[0], b[1]]);
            rows.push([c[0], c[1], d[0], d[1]]);
            let toe = Vec2::from_angle(leg.toe.to_radians());
            let axis = (Vec2::from_array(d) - Vec2::from_array(a)).normalize();
            rows.push([toe.x, toe.y, axis.x, axis.y]);
        }
    }
    for strip in [THIGH, SHOULDER] {
        for &(y, left, right) in strip {
            rows.push([y, left, right, 0.]);
        }
    }
    rows
}
// Painted UV bounds across the thigh, hock and paw in the first v3 cell.
// Leave the old ink outside the samples. The animated contour supplies its own.
pub(super) const THIGH: &[(f32, f32, f32)] = &[
    (308., 100., 136.),
    (327., 91., 141.),
    (342., 92., 145.),
    (353., 97., 142.),
    (366., 105., 134.),
    (376., 105., 127.),
    (385., 102., 129.),
    (393., 114., 144.),
    (402., 126., 153.),
    (412., 134., 146.),
    (416., 136., 145.),
];
pub(super) const SHOULDER: &[(f32, f32, f32)] = &[
    (320., 223., 239.),
    (332., 219., 256.),
    (344., 221., 269.),
    (355., 227., 272.),
    (367., 237., 277.),
    (378., 255., 286.),
    (389., 271., 294.),
    (399., 284., 311.),
    (410., 292., 305.),
    (416., 296., 303.),
];

#[cfg(test)]
mod tests {
    use super::*;
    use naga::valid::{Capabilities, ValidationFlags, Validator};

    #[test]
    fn both_renderers_accept_the_packed_pose_data() {
        for base in [
            include_str!("../../assets/shaders/draw.wgsl"),
            include_str!("../../assets/shaders/scene.wgsl"),
        ] {
            let code = format!("{base}\n{SHADER}");
            let module = naga::front::wgsl::parse_str(&code).unwrap();
            Validator::new(ValidationFlags::all(), Capabilities::default())
                .validate(&module)
                .unwrap();
            let rig = module
                .global_variables
                .iter()
                .find(|(_, v)| v.name.as_deref() == Some("rig"))
                .unwrap()
                .1;
            let naga::TypeInner::Struct { span, .. } = module.types[rig.ty].inner else {
                panic!("expected a uniform struct")
            };
            assert_eq!(span as usize, std::mem::size_of_val(palette().as_slice()));
        }
    }
}

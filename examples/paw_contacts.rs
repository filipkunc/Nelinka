//! Export the same run contacts for the article's comparison canvas.
use glam::{Vec2, vec2};
use nelinka::{
    animation::{RUN_FRAMES, RUN_STRIDE, WALK_SCALE},
    drawing::contacts,
    presentation::RenderPose,
};

fn main() {
    let frames: Vec<Vec<_>> = (0..RUN_FRAMES)
        .map(|i| {
            let pose = RenderPose {
                feet: vec2(228., 224.) * WALK_SCALE,
                grounded: true,
                facing: 1.,
                landing_age: 1.,
                distance: (i as f32 + 0.5) * RUN_STRIDE / RUN_FRAMES as f32,
                velocity: vec2(285., 0.),
                ..Default::default()
            };
            contacts::puppy(pose)
                .map(|shadow| {
                    let center = shadow.position(Vec2::splat(0.5)) / WALK_SCALE;
                    [
                        center.x,
                        center.y,
                        shadow.axis_x.x / (2. * WALK_SCALE),
                        shadow.axis_y.y / (2. * WALK_SCALE),
                        shadow.tint[3],
                    ]
                })
                .collect()
        })
        .collect();
    println!("{}", serde_json::to_string(&frames).unwrap());
}

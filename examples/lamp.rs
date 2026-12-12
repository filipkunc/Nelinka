//! Small standalone WebAssembly export of the game's shadow geometry.
//! cargo build --locked --release --no-default-features --target wasm32-unknown-unknown --example lamp
//! Pin target/wasm32-unknown-unknown/release/examples/lamp.wasm and
//! assets/shaders/light.wgsl together for the interactive diagram.

use glam::vec2;
use nelinka::{
    lighting::{self, Occluder},
    presentation::RenderPose,
};
use std::cell::RefCell;

thread_local! {
    static FRAME: RefCell<Vec<f32>> = const { RefCell::new(Vec::new()) };
}

/// Returns a borrowed buffer, valid until the next call on this thread.
/// Layout in f32s: radius, lamp x/y, then three lists (puppy, ledge, triangles).
/// Each list starts with its point count followed by world-space x/y pairs.
#[unsafe(no_mangle)]
pub extern "C" fn lamp(x: f32) -> *const f32 {
    let center = vec2(x, 95.);
    let casters = [
        lighting::puppy(RenderPose {
            feet: vec2(220., 205.),
            facing: 1.,
            grounded: true,
            // Same running frame as the article's still image.
            distance: 10.5 * nelinka::animation::RUN_STRIDE / nelinka::animation::RUN_FRAMES as f32,
            velocity: vec2(285., 0.),
            landing_age: 1.,
            ..Default::default()
        }),
        Occluder::new(vec![
            vec2(310., 220.),
            vec2(520., 185.),
            vec2(520., 380.),
            vec2(396., 380.),
            vec2(310., 247.),
        ]),
    ];
    let triangles = lighting::project(center, &casters);
    FRAME.with_borrow_mut(|out| {
        out.clear();
        out.extend([lighting::LIGHT_RADIUS, center.x, center.y]);
        for caster in casters {
            out.push(caster.points.len() as f32);
            for point in caster.points {
                out.extend(point.to_array());
            }
        }
        out.push((triangles.len() * 3) as f32);
        for point in triangles.into_iter().flatten() {
            out.extend((point + center).to_array());
        }
        out.as_ptr()
    })
}

/// Sample a landing with the gait held at the last running frame. Output lists
/// the vertex count, index count, (x, y, u, v) tuples and triangle indices.
/// The returned buffer is borrowed until the next diagram call.
#[unsafe(no_mangle)]
pub extern "C" fn landing(ms: f32) -> *const f32 {
    use nelinka::{
        animation::{RUN_FRAMES, RUN_STRIDE, WALK_SCALE},
        drawing::sprites::{bent_point, deform_grid, puppy_instance},
    };
    let (_, sprite) = puppy_instance(RenderPose {
        feet: vec2(288., 244.) * WALK_SCALE,
        grounded: true,
        facing: 1.,
        landing_age: ms.clamp(0., 220.) / 1000.,
        distance: RUN_STRIDE * (1. - 0.5 / RUN_FRAMES as f32),
        velocity: vec2(285., 0.),
        ..Default::default()
    });
    let (vertices, indices) = deform_grid();
    FRAME.with_borrow_mut(|out| {
        out.clear();
        out.extend([vertices.len() as f32, indices.len() as f32]);
        for uv in vertices {
            out.extend((bent_point(&sprite, uv) / WALK_SCALE).to_array());
            out.extend(uv.to_array());
        }
        out.extend(indices.into_iter().map(f32::from));
        out.as_ptr()
    })
}

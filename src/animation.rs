//! Sprite registration and distance-based gait, independent of the renderer.

/// One complete eight-pose walk covers this many world units.
pub const WALK_STRIDE: f32 = 160.;
pub const WALK_SCALE: f32 = 0.25;

#[derive(Clone, Copy, Debug)]
pub struct WalkPose {
    pub crop: [f32; 4],
    /// The same virtual canvas and foot baseline are used for every pose.
    pub size: [f32; 2],
}

pub fn walk_pose(distance: f32) -> WalkPose {
    let frame = ((distance.rem_euclid(WALK_STRIDE) / WALK_STRIDE * 8.) as usize).min(7);
    // The generated sheet has different row padding. These fixed-height windows
    // align the actual feet, without stretching each pose to its bounding box.
    WalkPose {
        crop: [
            (frame % 4) as f32 * 384.,
            if frame < 4 { 200. } else { 643. },
            384.,
            228.,
        ],
        size: [384. * WALK_SCALE, 228. * WALK_SCALE],
    }
}

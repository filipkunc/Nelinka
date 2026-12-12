//! Sprite registration and distance-based gait, independent of the renderer.

/// World distance between audible steps and visible snow prints at full speed.
pub const STEP_SPACING: f32 = RUN_STRIDE / 2.;
pub const WALK_STRIDE: f32 = 42.;
// Classic covers 120 units at 260 units/s. Match its cadence at 285 units/s.
pub const RUN_STRIDE: f32 = 132.;
pub const CELL_WIDTH: u32 = 456;
pub const WALK_PACE: f32 = 0.25;

pub const WALK_FRAMES: usize = 8;
pub const RUN_FRAMES: usize = 24;
/// Shoulder pivot shared by the painted body, ear, bones and seasonal coat.
pub const RUN_PIVOT: glam::Vec2 = glam::vec2(249., 130.);
#[cfg(any(
    feature = "desktop",
    feature = "wgpu-preview",
    feature = "pose-preview"
))]
pub mod paint;
pub mod rig;

#[derive(serde::Deserialize)]
pub struct Pose {
    pub root: [f32; 3],
    pub ear: f32,
    /// Near hind, near fore, far hind, far fore.
    pub legs: [Chain; 4],
}

#[derive(serde::Deserialize)]
pub struct Chain {
    pub joints: [[f32; 2]; 4],
    pub toe: f32,
}

impl Chain {
    pub fn toe_tip(&self) -> glam::Vec2 {
        glam::Vec2::from_array(self.joints[3]) + glam::Vec2::from_angle(self.toe.to_radians()) * 13.
    }
}

pub const GROUND_FRAMES: usize = WALK_FRAMES + RUN_FRAMES;
pub const POSES: usize = GROUND_FRAMES + 2;
pub fn poses() -> &'static [Pose; POSES] {
    static DATA: std::sync::OnceLock<[Pose; POSES]> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::from_str::<Vec<Pose>>(include_str!("animation/poses.json"))
            .expect("Blender poses")
            .try_into()
            .unwrap_or_else(|_| panic!("Wrong pose count"))
    })
}

pub const WALK_SCALE: f32 = 0.25;

#[derive(Clone, Copy, Debug)]
pub struct WalkPose {
    pub frame: usize,
    pub running: bool,
    pub crop: [f32; 4],
    /// The same virtual canvas and foot baseline are used for every pose.
    pub size: [f32; 2],
}

pub fn walk_pose(distance: f32) -> WalkPose {
    ground_pose(distance, WALK_PACE * 285.)
}

pub fn ground_pose(distance: f32, speed: f32) -> WalkPose {
    let running = speed.abs() > 150.;
    let (stride, count) = if running {
        (RUN_STRIDE, RUN_FRAMES)
    } else {
        (WALK_STRIDE, WALK_FRAMES)
    };
    let frame = ((distance.rem_euclid(stride) / stride * count as f32) as usize).min(count - 1);

    WalkPose {
        frame,
        running,
        crop: crop(frame + if running { WALK_FRAMES } else { 0 }),
        size: [CELL_WIDTH as f32 * WALK_SCALE, 228. * WALK_SCALE],
    }
}

impl WalkPose {
    pub fn index(self) -> usize {
        self.frame + if self.running { WALK_FRAMES } else { 0 }
    }
}

pub fn pose_index(p: crate::presentation::RenderPose) -> usize {
    if p.grounded {
        ground_pose(p.distance, p.velocity.x).index()
    } else {
        GROUND_FRAMES + usize::from(p.velocity.y >= -30.)
    }
}

/// Ground and airborne textures each start at cell zero.
pub fn crop(index: usize) -> [f32; 4] {
    let cell = if index < GROUND_FRAMES {
        index
    } else {
        index - GROUND_FRAMES
    };
    [
        (cell % 4) as f32 * CELL_WIDTH as f32,
        (cell / 4 * 256) as f32,
        CELL_WIDTH as f32,
        228.,
    ]
}
impl Pose {
    pub fn body_point(&self, point: glam::Vec2) -> glam::Vec2 {
        let [dx, dy, pitch] = self.root;
        RUN_PIVOT
            + glam::vec2(dx, dy)
            + glam::Vec2::from_angle(pitch.to_radians()).rotate(point - RUN_PIVOT)
    }
}

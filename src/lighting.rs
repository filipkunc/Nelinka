//! Headless area-light visibility. Shadows are cosmetic and never enter physics.
use crate::{
    objects::{Object, ObjectKind},
    presentation::RenderPose,
};
use glam::{Vec2, vec2};

pub const LIGHT_RADIUS: f32 = 360.;
// Wider penumbra for a gentler blend into the surrounding cave light.
pub const SOURCE_RADIUS: f32 = 24.;
pub const SHADOW_SAMPLES: usize = 4096;
pub const SHADOW_RANGE: f32 = LIGHT_RADIUS + 1.;
pub fn lamp_center(position: Vec2) -> Vec2 {
    position + vec2(0., 76.)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Occluder {
    pub points: Vec<Vec2>,
    pub lo: Vec2,
    pub hi: Vec2,
}
impl Occluder {
    pub fn new(points: Vec<Vec2>) -> Self {
        let lo = points
            .iter()
            .copied()
            .fold(Vec2::splat(f32::INFINITY), Vec2::min);
        let hi = points
            .iter()
            .copied()
            .fold(Vec2::splat(f32::NEG_INFINITY), Vec2::max);
        Self { points, lo, hi }
    }
    pub fn rectangle(lo: Vec2, hi: Vec2) -> Self {
        Self::new(vec![lo, vec2(hi.x, lo.y), hi, vec2(lo.x, hi.y)])
    }
    pub fn near(&self, center: Vec2, radius: f32) -> bool {
        center.clamp(self.lo, self.hi).distance_squared(center) <= radius * radius
    }
    pub fn contains(&self, p: Vec2) -> bool {
        if p.cmplt(self.lo).any() || p.cmpgt(self.hi).any() {
            return false;
        }
        let mut inside = false;
        for (a, b) in self.points.iter().zip(self.points.iter().cycle().skip(1)) {
            if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
                inside = !inside;
            }
        }
        inside
    }
    fn interval(&self, source: Vec2, direction: Vec2, inside: bool) -> Option<[f32; 2]> {
        let end = source + direction * SHADOW_RANGE;
        if source.min(end).cmpgt(self.hi).any() || source.max(end).cmplt(self.lo).any() {
            return None;
        }
        let mut entry = f32::INFINITY;
        let mut exit = 0_f32;
        for (a, b) in self.points.iter().zip(self.points.iter().cycle().skip(1)) {
            let edge = *b - *a;
            let cross = direction.perp_dot(edge);
            if cross.abs() < 0.000001 {
                continue;
            }
            let t = (*a - source).perp_dot(edge) / cross;
            let u = (*a - source).perp_dot(direction) / cross;
            if t >= 0. && (0. ..=1.).contains(&u) {
                entry = entry.min(t);
                exit = exit.max(t);
            }
        }
        if inside {
            entry = 0.;
        }
        if entry < SHADOW_RANGE {
            Some([entry, exit.min(SHADOW_RANGE)])
        } else {
            None
        }
    }
}

/// Light-local angular depth map. Each texel keeps the nearest caster's entry
/// and exit depths, so its own interior receives light without a moving
/// point-in-polygon toggle at coarse lighting vertices. No frame history/jitter.
#[derive(Clone)]
pub struct ShadowMap {
    pub depths: Vec<[f32; 2]>,
}
impl ShadowMap {
    pub fn new(center: Vec2, blockers: &[&Occluder]) -> Self {
        let mut map = Self {
            depths: vec![[SHADOW_RANGE; 2]; SHADOW_SAMPLES],
        };
        map.add(center, blockers);
        map
    }
    /// Merge in caster order, preserving nearest-entry tie behavior.
    pub fn add(&mut self, center: Vec2, blockers: &[&Occluder]) {
        static DIRECTIONS: std::sync::OnceLock<[Vec2; SHADOW_SAMPLES]> = std::sync::OnceLock::new();
        let directions = DIRECTIONS.get_or_init(|| {
            std::array::from_fn(|i| {
                let angle = i as f32 * std::f32::consts::TAU / SHADOW_SAMPLES as f32;
                vec2(angle.cos(), angle.sin())
            })
        });
        for caster in blockers {
            let inside = caster.contains(center);
            for (nearest, &direction) in self.depths.iter_mut().zip(directions) {
                if let Some(interval) = caster.interval(center, direction, inside)
                    && interval[0] < nearest[0]
                {
                    *nearest = interval;
                }
            }
        }
    }
    /// Conservative exit-depth bounds for every texel touched by the PCF kernel.
    /// Sliding extrema keep this O(samples), including the angular wrap seam.
    pub fn filter_bounds(&self) -> Vec<[f32; 2]> {
        use std::collections::VecDeque;
        let radius = (SOURCE_RADIUS / LIGHT_RADIUS * SHADOW_SAMPLES as f32 / std::f32::consts::TAU)
            .max(1.)
            .ceil() as usize
            + 1;
        let window = radius * 2 + 1;
        let mut low: VecDeque<(usize, f32)> = VecDeque::new();
        let mut high: VecDeque<(usize, f32)> = VecDeque::new();
        let mut bounds = Vec::with_capacity(SHADOW_SAMPLES);
        for i in 0..SHADOW_SAMPLES + 2 * radius {
            let depth = self.depths[(i + SHADOW_SAMPLES - radius) % SHADOW_SAMPLES][1];
            while low.front().is_some_and(|&(index, _)| index + window <= i) {
                low.pop_front();
            }
            while high.front().is_some_and(|&(index, _)| index + window <= i) {
                high.pop_front();
            }
            while low.back().is_some_and(|&(_, value)| value >= depth) {
                low.pop_back();
            }
            while high.back().is_some_and(|&(_, value)| value <= depth) {
                high.pop_back();
            }
            low.push_back((i, depth));
            high.push_back((i, depth));
            if i + 1 >= window {
                bounds.push([low[0].1, high[0].1]);
            }
        }
        bounds
    }
    /// Row zero stores caster depths; row one stores conservative filter bounds.
    pub fn texture_rgba8(&self) -> Vec<u8> {
        let mut bytes = self.rgba8();
        bytes.extend(
            Self {
                depths: self.filter_bounds(),
            }
            .rgba8(),
        );
        bytes
    }
    /// RG and BA are independent 16-bit UNORM depths. The GPU decodes texels
    /// before filtering comparisons; filtering packed bytes would be incorrect.
    pub fn rgba8(&self) -> Vec<u8> {
        self.depths
            .iter()
            .flat_map(|pair| {
                pair.iter().flat_map(|d| {
                    let value = (d / SHADOW_RANGE * 65535.).round().clamp(0., 65535.) as u16;
                    value.to_be_bytes()
                })
            })
            .collect()
    }
    /// CPU reference for the per-pixel PCF shader (used by headless regressions).
    pub fn visibility(&self, delta: Vec2) -> f32 {
        let distance = delta.length();
        if distance < 0.01 {
            return 1.;
        }
        let coordinate = delta.y.atan2(delta.x).rem_euclid(std::f32::consts::TAU)
            * SHADOW_SAMPLES as f32
            / std::f32::consts::TAU;
        // Constant angular filter support avoids bandwidth changes when the
        // nearest caster switches at a silhouette (a source of temporal popping).
        let width =
            (SOURCE_RADIUS / LIGHT_RADIUS * SHADOW_SAMPLES as f32 / std::f32::consts::TAU).max(1.);
        let compare = |index: i32| {
            let [front, back] = self.depths[index.rem_euclid(SHADOW_SAMPLES as i32) as usize];
            let beyond = (distance - back - 0.75).clamp(0., 1.);
            if distance <= front + 0.75 {
                1.
            } else {
                1. - beyond * beyond * (3. - 2. * beyond)
            }
        };
        let mut light = 0.;
        let mut total = 0.;
        for tap in -16_i32..=16 {
            let weight = (17 - tap.abs()) as f32;
            let x = coordinate + tap as f32 / 16. * width;
            let base = x.floor() as i32;
            light += weight
                * (compare(base) * (1. - x.fract().rem_euclid(1.))
                    + compare(base + 1) * x.fract().rem_euclid(1.));
            total += weight;
        }
        light / total
    }
}

/// Per-light world-space cache. Geometry equality makes removal, motion, layer
/// rebuilds, and light relocation safe without frame counters or camera keys.
#[derive(Default)]
pub struct ShadowCache {
    center: Option<Vec2>,
    terrain: Vec<Occluder>,
    moving: Vec<Occluder>,
    terrain_map: Option<ShadowMap>,
    combined: Option<ShadowMap>,
}
impl ShadowCache {
    /// Returns a map only when its GPU texture needs updating.
    pub fn update(
        &mut self,
        center: Vec2,
        terrain: &[&Occluder],
        moving: &[&Occluder],
    ) -> Option<&ShadowMap> {
        let static_changed =
            self.center != Some(center) || !self.terrain.iter().eq(terrain.iter().copied());
        if !static_changed && self.moving.iter().eq(moving.iter().copied()) {
            return None;
        }
        if static_changed {
            self.terrain_map = Some(ShadowMap::new(center, terrain));
            self.terrain = terrain.iter().map(|o| (*o).clone()).collect();
        }
        let mut combined = self.terrain_map.as_ref().unwrap().clone();
        combined.add(center, moving);
        self.combined = Some(combined);
        self.center = Some(center);
        self.moving = moving.iter().map(|o| (*o).clone()).collect();
        self.combined.as_ref()
    }
}

pub fn visibility(center: Vec2, target: Vec2, blockers: &[&Occluder]) -> f32 {
    ShadowMap::new(center, blockers).visibility(target - center)
}
pub fn illumination(center: Vec2, target: Vec2, blockers: &[&Occluder]) -> f32 {
    let distance = center.distance(target) / LIGHT_RADIUS;
    if distance >= 1. {
        return 0.;
    }
    (1. - distance * distance).max(0.).powi(2) * visibility(center, target, blockers)
}

/// A small, articulated silhouette, registered to the same feet/slope/facing
/// as the painted puppy. Deliberately independent of her narrow physics box.
pub fn puppy(pose: RenderPose) -> Occluder {
    let tangent = vec2(pose.ground_angle.cos(), pose.ground_angle.sin());
    let normal = tangent.perp();
    let squash = if pose.landing_age < 0.22 {
        (pose.landing_age / 0.22 * std::f32::consts::PI).sin() * 0.20
    } else {
        0.
    };
    let height = if pose.grounded {
        57.
    } else if pose.velocity.y < -30. {
        59.5
    } else {
        43.5
    };
    let points = [
        (-0.45, -0.3),
        (-0.53, -0.55),
        (-0.32, -0.44),
        (-0.20, -0.57),
        (0.15, -0.57),
        (0.19, -0.88),
        (0.34, -0.98),
        (0.44, -0.77),
        (0.51, -0.62),
        (0.38, -0.45),
        (0.29, -0.3),
        (0.28, 0.),
        (0.15, 0.),
        (0.10, -0.28),
        (-0.15, -0.28),
        (-0.20, 0.),
        (-0.32, 0.),
        (-0.33, -0.30),
    ];
    Occluder::new(
        points
            .into_iter()
            .map(|(x, y)| {
                pose.feet
                    + tangent * x * 96. * pose.facing * (1. + squash)
                    + normal * y * height * (1. - squash)
            })
            .collect(),
    )
}

/// Simple silhouettes for scenery and creatures, using their rendered position.
/// Transparent scenery, light sources and collected/open objects cannot cast.
pub fn object(o: &Object, position: Vec2, activated: bool, playing: bool) -> Vec<Occluder> {
    use ObjectKind::*;
    if matches!(o.kind, CaveBackdrop | MineLamp | Water | Waterfall)
        || activated && matches!(o.kind, Duckling | Key | Secret | Gate)
        || playing && !activated && o.kind == FlowerBridge
    {
        return vec![];
    }
    if o.kind.platform() && o.kind != Mushroom {
        return o
            .platform_positions(position)
            .iter()
            .map(|p| {
                let (lo, hi) = o.platform_polygon(*p).bounds();
                Occluder::rectangle(lo, hi)
            })
            .collect();
    }
    let (lo, hi) = o.bounds_at(position);
    if o.kind.enemy() || matches!(o.kind, Duckling | Key | Secret) {
        let center = (lo + hi) * 0.5;
        let radius = (hi - lo) * 0.5;
        return vec![Occluder::new(
            (0..10)
                .map(|i| {
                    let angle = i as f32 * std::f32::consts::TAU / 10.;
                    center + vec2(angle.cos(), angle.sin()) * radius
                })
                .collect(),
        )];
    }
    vec![Occluder::rectangle(lo, hi)]
}

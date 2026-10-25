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
    /// Conservative angular coverage of the bounds, including the wrap seam.
    /// Most moving sprites occupy a small part of a light's circle. Rays outside
    /// this interval cannot hit any edge, even for a concave silhouette.
    fn ray_range(&self, center: Vec2) -> std::ops::Range<usize> {
        // Match the edge intersection's floating-point tolerance near a corner;
        // an unexpanded angular bound can drop grazing hits rounded onto an edge.
        let padding = self.lo.abs().max(self.hi.abs()).max_element().max(1.) * f32::EPSILON * 8.;
        let lo = self.lo - Vec2::splat(padding);
        let hi = self.hi + Vec2::splat(padding);
        if center.cmpge(lo).all() && center.cmple(hi).all() {
            return 0..SHADOW_SAMPLES;
        }
        let tau = std::f32::consts::TAU;
        let mut angles = [lo, vec2(hi.x, lo.y), hi, vec2(lo.x, hi.y)].map(|p| {
            let delta = p - center;
            delta.y.atan2(delta.x).rem_euclid(tau)
        });
        angles.sort_by(f32::total_cmp);
        // The complement of the largest gap contains the whole rectangle.
        let gap = (0..4)
            .max_by(|&a, &b| {
                let size =
                    |i: usize| angles[(i + 1) % 4] + if i == 3 { tau } else { 0. } - angles[i];
                size(a).total_cmp(&size(b))
            })
            .unwrap();
        let start = angles[(gap + 1) % 4];
        let end = angles[gap] + if gap == 3 { 0. } else { tau };
        let scale = SHADOW_SAMPLES as f32 / tau;
        (start * scale).floor() as usize..(end * scale).ceil() as usize + 1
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
        let directions = ray_directions();
        for caster in blockers {
            let inside = caster.contains(center);
            for index in caster.ray_range(center) {
                let index = index % SHADOW_SAMPLES;
                let direction = directions[index];
                let nearest = &mut self.depths[index];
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
        let mut bytes = Vec::with_capacity(SHADOW_SAMPLES * 8);
        self.write_texture_rgba8(&mut bytes);
        bytes
    }
    /// Reuse the upload allocation across moving-shadow updates.
    pub fn write_texture_rgba8(&self, bytes: &mut Vec<u8>) {
        self.write_texture_rgba8_with_scratch(bytes, &mut Vec::new());
    }
    /// Fixed-window block extrema: two linear scans, with reused packed scratch.
    /// Quantization is monotonic, so min/max of encoded depths exactly matches
    /// encoding the reference floating-point bounds.
    pub fn write_texture_rgba8_with_scratch(
        &self,
        bytes: &mut Vec<u8>,
        scratch: &mut Vec<[u16; 2]>,
    ) {
        self.write_rgba8(bytes);
        let radius = (SOURCE_RADIUS / LIGHT_RADIUS * SHADOW_SAMPLES as f32 / std::f32::consts::TAU)
            .max(1.)
            .ceil() as usize
            + 1;
        let window = radius * 2 + 1;
        let count = SHADOW_SAMPLES + 2 * radius;
        scratch.resize(count * 2, [0; 2]);
        let depth = |i: usize| {
            let index = ((i + SHADOW_SAMPLES - radius) % SHADOW_SAMPLES) * 4;
            u16::from_be_bytes([bytes[index + 2], bytes[index + 3]])
        };
        let (prefix, suffix) = scratch.split_at_mut(count);
        for start in (0..count).step_by(window) {
            let end = (start + window).min(count);
            let mut extrema = [u16::MAX, 0];
            for (offset, entry) in prefix[start..end].iter_mut().enumerate() {
                let value = depth(start + offset);
                extrema = [extrema[0].min(value), extrema[1].max(value)];
                *entry = extrema;
            }
            let mut extrema = [u16::MAX, 0];
            for (offset, entry) in suffix[start..end].iter_mut().enumerate().rev() {
                let value = depth(start + offset);
                extrema = [extrema[0].min(value), extrema[1].max(value)];
                *entry = extrema;
            }
        }
        bytes.resize(SHADOW_SAMPLES * 8, 0);
        for (i, packed) in bytes[SHADOW_SAMPLES * 4..]
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .enumerate()
        {
            let left = scratch[count + i];
            let right = scratch[i + window - 1];
            packed[..2].copy_from_slice(&left[0].min(right[0]).to_be_bytes());
            packed[2..].copy_from_slice(&left[1].max(right[1]).to_be_bytes());
        }
    }
    /// RG and BA are independent 16-bit UNORM depths. The GPU decodes texels
    /// before filtering comparisons; filtering packed bytes would be incorrect.
    pub fn rgba8(&self) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(self.depths.len() * 4);
        self.write_rgba8(&mut bytes);
        bytes
    }
    pub fn write_rgba8(&self, bytes: &mut Vec<u8>) {
        bytes.clear();
        bytes.reserve(self.depths.len() * 4);
        Self::pack_depths(&self.depths, bytes);
    }
    fn pack_depths(depths: &[[f32; 2]], bytes: &mut Vec<u8>) {
        let start = bytes.len();
        bytes.resize(start + depths.len() * 4, 0);
        for (&[front, back], packed) in depths
            .iter()
            .zip(bytes[start..].as_chunks_mut::<4>().0.iter_mut())
        {
            // Depths are nonnegative. The saturating cast already clamps to
            // UNORM16; adding half a unit rounds without a per-value round call.
            let front = (front / SHADOW_RANGE * 65535. + 0.5) as u16;
            let back = (back / SHADOW_RANGE * 65535. + 0.5) as u16;
            let [a, b] = front.to_be_bytes();
            let [c, d] = back.to_be_bytes();
            packed.copy_from_slice(&[a, b, c, d]);
        }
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

fn ray_directions() -> &'static [Vec2; SHADOW_SAMPLES] {
    static DIRECTIONS: std::sync::OnceLock<[Vec2; SHADOW_SAMPLES]> = std::sync::OnceLock::new();
    DIRECTIONS.get_or_init(|| {
        std::array::from_fn(|i| {
            let angle = i as f32 * std::f32::consts::TAU / SHADOW_SAMPLES as f32;
            vec2(angle.cos(), angle.sin())
        })
    })
}

struct CachedCaster {
    shape: Occluder,
    hits: Vec<(usize, [f32; 2])>,
}
impl CachedCaster {
    fn new(center: Vec2, shape: &Occluder) -> Self {
        let inside = shape.contains(center);
        let directions = ray_directions();
        let range = shape.ray_range(center);
        let count = range.len().min(SHADOW_SAMPLES);
        let mut intervals = vec![[f32::INFINITY, 0.]; count];
        // Rasterize each edge over its own angular span instead of testing every
        // silhouette edge against every ray in the caster's bounding box.
        for (a, b) in shape.points.iter().zip(shape.points.iter().cycle().skip(1)) {
            let edge = *b - *a;
            let bounds = Occluder {
                points: Vec::new(),
                lo: a.min(*b),
                hi: a.max(*b),
            };
            for ray in bounds.ray_range(center) {
                let index = ray % SHADOW_SAMPLES;
                let slot = (index + SHADOW_SAMPLES - range.start % SHADOW_SAMPLES) % SHADOW_SAMPLES;
                if slot >= count {
                    continue;
                }
                let direction = directions[index];
                let cross = direction.perp_dot(edge);
                if cross.abs() < 0.000001 {
                    continue;
                }
                let t = (*a - center).perp_dot(edge) / cross;
                let u = (*a - center).perp_dot(direction) / cross;
                if t >= 0. && (0. ..=1.).contains(&u) {
                    intervals[slot][0] = intervals[slot][0].min(t);
                    intervals[slot][1] = intervals[slot][1].max(t);
                }
            }
        }
        let hits = intervals
            .into_iter()
            .enumerate()
            .filter_map(|(slot, [front, back])| {
                let front = if inside { 0. } else { front };
                (front < SHADOW_RANGE).then_some((
                    (range.start + slot) % SHADOW_SAMPLES,
                    [front, back.min(SHADOW_RANGE)],
                ))
            })
            .collect();
        Self {
            shape: shape.clone(),
            hits,
        }
    }
}

/// Per-light world-space cache. Geometry equality makes removal, motion, layer
/// rebuilds, and light relocation safe without frame counters or camera keys.
#[derive(Default)]
pub struct ShadowCache {
    center: Option<Vec2>,
    terrain: Vec<Occluder>,
    moving: Vec<CachedCaster>,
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
        if !static_changed
            && self
                .moving
                .iter()
                .map(|c| &c.shape)
                .eq(moving.iter().copied())
        {
            return None;
        }
        if static_changed {
            self.terrain_map = Some(ShadowMap::new(center, terrain));
            self.terrain = terrain.iter().map(|o| (*o).clone()).collect();
        }
        if self.center != Some(center) {
            self.moving.clear();
        }
        self.moving.truncate(moving.len());
        for (index, shape) in moving.iter().enumerate() {
            if index == self.moving.len() {
                self.moving.push(CachedCaster::new(center, shape));
            } else if self.moving[index].shape != **shape {
                self.moving[index] = CachedCaster::new(center, shape);
            }
        }
        let terrain_map = self.terrain_map.as_ref().unwrap();
        let combined = self.combined.get_or_insert_with(|| terrain_map.clone());
        combined.depths.clone_from(&terrain_map.depths);
        // Preserve authored caster order and nearest-entry ties exactly.
        for caster in &self.moving {
            for &(index, depth) in &caster.hits {
                if depth[0] < combined.depths[index][0] {
                    combined.depths[index] = depth;
                }
            }
        }
        self.center = Some(center);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn angular_culling_matches_all_rays_at_seams_edges_and_inside_bounds() {
        let level =
            crate::document::Level::from_json(include_str!("../levels/burrow.json")).unwrap();
        let mut casters: Vec<_> = level
            .surfaces
            .iter()
            .map(|s| Occluder::new(crate::geometry::Polygon::from_surface(s).points))
            .collect();
        casters.push(puppy(RenderPose {
            feet: vec2(150., 100.),
            facing: -1.,
            ground_angle: 0.3,
            ..Default::default()
        }));
        casters.push(Occluder::rectangle(vec2(10., -0.01), vec2(11., 0.01)));
        for caster in &casters {
            for center in [
                Vec2::ZERO,
                caster.lo,
                caster.hi,
                (caster.lo + caster.hi) * 0.5,
                caster.lo - vec2(0.01, 0.),
                caster.hi + vec2(0., 0.01),
                vec2(1650., 428.),
            ] {
                let map = ShadowMap::new(center, &[caster]);
                let mut cache = ShadowCache::default();
                let cached = cache.update(center, &[], &[caster]).unwrap();
                assert_eq!(
                    cached.depths, map.depths,
                    "cached edge rasterization at {center:?}"
                );
                let inside = caster.contains(center);
                for (i, actual) in map.depths.iter().enumerate() {
                    let angle = i as f32 * std::f32::consts::TAU / SHADOW_SAMPLES as f32;
                    let expected = caster
                        .interval(center, vec2(angle.cos(), angle.sin()), inside)
                        .unwrap_or([SHADOW_RANGE; 2]);
                    assert_eq!(
                        *actual, expected,
                        "ray {i}, center {center:?}, caster {:?}",
                        caster.points
                    );
                }
            }
        }
    }
}

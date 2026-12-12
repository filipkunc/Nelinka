//! Cosmetic shadow geometry: project convex outlines away from a lamp.
//! Rendering rasterizes their union and softens it; no ray maps or physics state.
use crate::{
    geometry::clip_rect,
    objects::{Object, ObjectKind},
    presentation::RenderPose,
};
use glam::{Vec2, vec2};

pub const LIGHT_RADIUS: f32 = 360.;
pub fn lamp_center(position: Vec2) -> Vec2 {
    position + vec2(0., 76.)
}

/// Convex caster in either winding order. Terrain uses its authored polygon;
/// animated sprites use the convex outline of their painted frame.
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
    pub fn near(&self, center: Vec2) -> bool {
        center.clamp(self.lo, self.hi).distance_squared(center) <= LIGHT_RADIUS * LIGHT_RADIUS
    }
}

/// Light-local triangles, clipped to the mask's square. Extruding only the far
/// edges keeps a caster's own interior lit. Opaque mask drawing makes overlapping
/// shadows a union, so they do not get darker at triangle or caster overlaps.
/// A lamp inside/on a caster ignores that caster: a stable artistic convention
/// for overlapping editor objects, without a singular projection at the emitter.
pub fn project(center: Vec2, casters: &[Occluder]) -> Vec<[Vec2; 3]> {
    let mut triangles = Vec::new();
    let bounds = Vec2::splat(LIGHT_RADIUS);
    for caster in casters {
        if caster.points.len() < 3 || !caster.near(center) {
            continue;
        }
        let edges = || {
            caster
                .points
                .iter()
                .zip(caster.points.iter().cycle().skip(1))
        };
        let origin = caster.points[0];
        let area: f32 = edges()
            .map(|(a, b)| (*a - origin).perp_dot(*b - origin))
            .sum();
        if area.abs() < 0.001 {
            continue;
        }
        let winding = area.signum();
        if edges().all(|(a, b)| (*b - *a).perp_dot(center - *a) * winding >= -0.001) {
            continue;
        }
        for (a, b) in edges() {
            let a = *a - center;
            let b = *b - center;
            let edge = b - a;
            let distance = edge.perp_dot(-a) * winding / edge.length().max(0.001);
            if distance <= 0.001 || distance > LIGHT_RADIUS * 2_f32.sqrt() {
                continue;
            }
            // A common scale preserves a straight far edge. Put its supporting
            // line beyond the mask, even for a wide caster very close to a lamp.
            let scale = 1. + LIGHT_RADIUS * 2. / distance;
            let polygon = clip_rect(&[a, b, b * scale, a * scale], -bounds, bounds);
            for i in 1..polygon.len().saturating_sub(1) {
                triangles.push([polygon[0], polygon[i], polygon[i + 1]]);
            }
        }
    }
    triangles
}

mod outlines;

fn mapped(points: &[[i16; 2]], map: impl Fn(Vec2) -> Vec2) -> Occluder {
    Occluder::new(
        points
            .iter()
            .map(|&[x, y]| map(vec2(x as f32, y as f32)))
            .collect(),
    )
}

/// Use the sprite's frame and affine transform, including landing squash.
/// The tiny non-linear bend stays cosmetic to keep the polygon convex.
pub fn puppy(pose: RenderPose) -> Occluder {
    let (_, sprite) = crate::drawing::sprites::puppy_instance(pose);
    let frame = crate::animation::pose_index(pose);
    mapped(outlines::PUPPY[frame], |p| {
        sprite.origin
            + sprite.axis_x * (p.x / sprite.region[2])
            + sprite.axis_y * (p.y / sprite.region[3])
    })
}

pub fn creature(
    kind: ObjectKind,
    pose: crate::creature_animation::CreaturePose,
    sheet: &crate::creature_animation::CreatureSheet,
    feet: Vec2,
    angle: f32,
) -> Occluder {
    let frames = match kind {
        ObjectKind::Duckling => outlines::DUCKLING,
        ObjectKind::Hedgehog => outlines::HEDGEHOG,
        _ => unreachable!("only rigged creatures have a creature sheet"),
    };
    mapped(frames[pose.frame], |p| feet + pose.map(p, sheet, angle))
}

/// Frog and bee atlas frames. Keep the small wing flutter out of the cached mask.
pub fn painted(index: usize, feet: Vec2, size: Vec2, flip: bool, angle: f32) -> Occluder {
    let axis = Vec2::from_angle(angle);
    let scale = vec2(if flip { -size.x } else { size.x }, size.y);
    mapped(outlines::SPRITES[index], |p| {
        feet + axis.rotate((p / 1000. - vec2(0.5, 1.)) * scale)
    })
}

/// Simple silhouettes for scenery and creatures, using their rendered position.
/// Transparent scenery, small collectibles, lights and removed objects do not cast.
pub fn object(o: &Object, position: Vec2, activated: bool, playing: bool) -> Vec<Occluder> {
    use ObjectKind::*;
    if matches!(
        o.kind,
        CaveBackdrop
            | CaveEdge
            | HangingVines
            | LooseRock
            | GrassTuft
            | DuckTrack
            | LeafShelter
            | MineLamp
            | Water
            | Waterfall
            | Key
            | Secret
    ) || activated && matches!(o.kind, Duckling | Gate)
        || playing && !activated && o.kind == FlowerBridge
    {
        return vec![];
    }
    if o.kind.platform() && o.kind != Mushroom {
        return o
            .platform_positions(position)
            .iter()
            .map(|p| Occluder::new(o.platform_polygon(*p).points))
            .collect();
    }
    let (lo, hi) = o.bounds_at(position);
    if o.kind.enemy() || o.kind == Duckling {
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

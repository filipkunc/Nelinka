//! The same convex geometry feeds collision and textured mesh generation.
use crate::document::Surface;
use glam::{Vec2, vec2};

#[derive(Clone, Debug)]
pub struct Polygon {
    pub points: Vec<Vec2>,
    pub one_way: bool,
}

impl Polygon {
    pub fn from_surface(p: &Surface) -> Self {
        Self {
            points: vec![p.a, p.b, p.b + vec2(0., p.depth), p.a + vec2(0., p.depth)],
            one_way: p.one_way,
        }
    }
    pub fn bounds(&self) -> (Vec2, Vec2) {
        self.points.iter().fold(
            (Vec2::splat(f32::INFINITY), Vec2::splat(f32::NEG_INFINITY)),
            |(lo, hi), p| (lo.min(*p), hi.max(*p)),
        )
    }
    /// Top-edge height at x. All authored surfaces run left to right.
    pub fn surface(&self, x: f32) -> Option<f32> {
        let a = self.points[0];
        let b = self.points[1];
        if x < a.x || x > b.x || b.x <= a.x {
            return None;
        }
        Some(a.y + (b.y - a.y) * (x - a.x) / (b.x - a.x))
    }
    /// Highest top-surface point under the character's footprint.
    pub fn support_y(&self, x: f32, half_width: f32) -> Option<f32> {
        let a = self.points[0];
        let b = self.points[1];
        let left = (x - half_width).max(a.x);
        let right = (x + half_width).min(b.x);
        if right <= left {
            return None;
        }
        if self.one_way {
            self.surface(x.clamp(a.x, b.x))
        } else {
            Some(self.surface(left)?.min(self.surface(right)?))
        }
    }

    pub fn contains(&self, p: Vec2) -> bool {
        self.points
            .iter()
            .zip(self.points.iter().cycle().skip(1))
            .all(|(a, b)| (*b - *a).perp_dot(p - *a) >= 0.)
    }
    /// Minimum separating translation for an axis-aligned character box.
    pub fn separation(&self, center: Vec2, half: Vec2) -> Option<Vec2> {
        let mut best = Vec2::ZERO;
        let mut distance = f32::INFINITY;
        let axes = [Vec2::X, Vec2::Y].into_iter().chain(
            self.points
                .iter()
                .zip(self.points.iter().cycle().skip(1))
                .map(|(a, b)| (*b - *a).perp().normalize_or_zero()),
        );
        for axis in axes {
            if axis.length_squared() < 0.5 {
                continue;
            }
            let (lo, hi) = self
                .points
                .iter()
                .map(|p| p.dot(axis))
                .fold((f32::INFINITY, f32::NEG_INFINITY), |(a, b), p| {
                    (a.min(p), b.max(p))
                });
            let mid = center.dot(axis);
            let radius = half.dot(axis.abs());
            let negative = lo - (mid + radius);
            let positive = hi - (mid - radius);
            if negative >= -0.0001 || positive <= 0.0001 {
                return None;
            }
            let d = if negative.abs() < positive.abs() {
                negative
            } else {
                positive
            };
            if d.abs() < distance {
                distance = d.abs();
                best = axis * d;
            }
        }
        Some(best)
    }
}

/// Clip convex geometry, preserving its authored outline at each texture repeat.
fn clip(points: &[Vec2], axis: usize, bound: f32, greater: bool) -> Vec<Vec2> {
    let mut output = Vec::new();
    if points.is_empty() {
        return output;
    }
    let signed = |p: Vec2| (p[axis] - bound) * if greater { 1. } else { -1. };
    let mut before = *points.last().unwrap();
    let mut d0 = signed(before);
    for &p in points {
        let d1 = signed(p);
        if (d0 >= 0.) != (d1 >= 0.) {
            output.push(before.lerp(p, d0 / (d0 - d1)));
        }
        if d1 >= 0. {
            output.push(p);
        }
        before = p;
        d0 = d1;
    }
    output
}
pub fn clip_rect(points: &[Vec2], lo: Vec2, hi: Vec2) -> Vec<Vec2> {
    let p = clip(points, 0, lo.x, true);
    let p = clip(&p, 0, hi.x, false);
    let p = clip(&p, 1, lo.y, true);
    clip(&p, 1, hi.y, false)
}

pub struct TexturePiece {
    pub points: Vec<Vec2>,
    pub uv: Vec<Vec2>,
}

/// Orthonormal material coordinates, independent of the shape's dimensions.
/// Each repeat is clipped and mirrored: atlas UVs stay within one material and
/// mismatched painted image edges meet without a visible texture discontinuity.
pub fn texture_pieces(
    points: &[Vec2],
    origin: Vec2,
    tangent: Vec2,
    repeat: Vec2,
) -> Vec<TexturePiece> {
    if points.len() < 3 || !repeat.is_finite() || repeat.min_element() <= 0. {
        return vec![];
    }
    let tangent = tangent.normalize_or_zero();
    if tangent.length_squared() < 0.5 {
        return vec![];
    }
    let normal = tangent.perp();
    let coords: Vec<_> = points
        .iter()
        .map(|p| vec2((*p - origin).dot(tangent), (*p - origin).dot(normal)) / repeat)
        .collect();
    let (lo, hi) = coords.iter().fold(
        (Vec2::splat(f32::INFINITY), Vec2::splat(f32::NEG_INFINITY)),
        |(lo, hi), p| (lo.min(*p), hi.max(*p)),
    );
    let mut result = vec![];
    for y in lo.y.floor() as i32..hi.y.ceil() as i32 {
        for x in lo.x.floor() as i32..hi.x.ceil() as i32 {
            let cell = vec2(x as f32, y as f32);
            let polygon = clip_rect(&coords, cell, cell + Vec2::ONE);
            if polygon.len() < 3 {
                continue;
            }
            let world = polygon
                .iter()
                .map(|p| origin + tangent * (p.x * repeat.x) + normal * (p.y * repeat.y))
                .collect();
            let uv = polygon
                .iter()
                .map(|p| {
                    let mut uv = (*p - cell).clamp(Vec2::ZERO, Vec2::ONE);
                    if x.rem_euclid(2) == 1 {
                        uv.x = 1. - uv.x;
                    }
                    if y.rem_euclid(2) == 1 {
                        uv.y = 1. - uv.y;
                    }
                    uv
                })
                .collect();
            result.push(TexturePiece { points: world, uv });
        }
    }
    result
}

/// Only exposed portions get grass caps and plants. Overlapping banks no longer
/// leave a grass stripe or flowers embedded in the face of the hill above them.
pub fn exposed_top(index: usize, polygons: &[Polygon]) -> Vec<(Vec2, Vec2)> {
    exposed_top_by(index, polygons, |_| true)
}

/// Restrict visual occluders without changing physical geometry.
pub fn exposed_top_by(
    index: usize,
    polygons: &[Polygon],
    occludes: impl Fn(usize) -> bool,
) -> Vec<(Vec2, Vec2)> {
    let a = polygons[index].points[0];
    let b = polygons[index].points[1];
    let start = a - vec2(0., 0.1);
    let delta = b - a;
    let mut spans = vec![(0.0_f32, 1.0_f32)];
    for (i, poly) in polygons.iter().enumerate() {
        if i == index || !occludes(i) {
            continue;
        }
        let mut lo = 0.0_f32;
        let mut hi = 1.0_f32;
        for (p, q) in poly.points.iter().zip(poly.points.iter().cycle().skip(1)) {
            let edge = *q - *p;
            let value = edge.perp_dot(start - *p);
            let rate = edge.perp_dot(delta);
            if rate.abs() < 0.00001 {
                if value < 0. {
                    lo = 1.;
                    hi = 0.;
                    break;
                }
            } else if rate > 0. {
                lo = lo.max(-value / rate);
            } else {
                hi = hi.min(-value / rate);
            }
        }
        if hi <= lo {
            continue;
        }
        spans = spans
            .into_iter()
            .flat_map(|(l, r)| {
                let mut remaining = vec![];
                if r <= lo || l >= hi {
                    remaining.push((l, r));
                } else {
                    if l < lo {
                        remaining.push((l, lo));
                    }
                    if r > hi {
                        remaining.push((hi, r));
                    }
                }
                remaining
            })
            .collect();
    }
    spans
        .into_iter()
        .filter(|(l, r)| (r - l) * delta.length() > 0.5)
        .map(|(l, r)| (a.lerp(b, l), a.lerp(b, r)))
        .collect()
}

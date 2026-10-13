//! The same convex geometry feeds collision and textured mesh generation.
use crate::document::{Platform, TILE, Tile, TileKind};
use glam::{Vec2, vec2};

#[derive(Clone, Debug)]
pub struct Polygon {
    pub points: Vec<Vec2>,
    pub one_way: bool,
}

impl Polygon {
    pub fn tile(t: &Tile) -> Self {
        let o = vec2(t.x as f32, t.y as f32) * TILE;
        let local = match t.kind {
            TileKind::Rise => vec![vec2(0., TILE), vec2(TILE, 0.), vec2(TILE, TILE)],
            TileKind::Fall => vec![Vec2::ZERO, vec2(TILE, TILE), vec2(0., TILE)],
            _ => vec![Vec2::ZERO, vec2(TILE, 0.), vec2(TILE, TILE), vec2(0., TILE)],
        };
        Self {
            points: local.into_iter().map(|p| p + o).collect(),
            one_way: false,
        }
    }
    pub fn platform(p: &Platform) -> Self {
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

/// Four vertices per repeat: UVs never leave the atlas region or stretch across a long platform.
pub fn strip_quads(a: Vec2, b: Vec2, depth: f32, repeat: f32) -> Vec<([Vec2; 4], f32)> {
    if !a.is_finite() || !b.is_finite() || b.x <= a.x || repeat <= 0.0 {
        return Vec::new();
    }
    let length = a.distance(b);
    let count = (length / repeat).ceil().max(1.) as usize;
    (0..count)
        .map(|i| {
            let start = (i as f32 * repeat / length).min(1.);
            let end = ((i + 1) as f32 * repeat / length).min(1.);
            let l = a.lerp(b, start);
            let r = a.lerp(b, end);
            (
                [l, r, r + vec2(0., depth), l + vec2(0., depth)],
                (end - start) * length / repeat,
            )
        })
        .collect()
}

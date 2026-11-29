//! Bark dressing follows the shared authored surface. Small twigs and leaves are
//! cosmetic; the continuous, readable top edge remains the actual platform.
use super::*;
use std::f32::consts::{PI, TAU};

impl Renderer {
    pub(super) fn branch(&self, s: &Surface, view: View, season: Season) {
        let a = view.screen(s.a);
        let b = view.screen(s.b);
        let bounds = view.bounds();
        let margin = 60. * view.zoom;
        if b.x < bounds.x - margin
            || a.x > bounds.right() + margin
            || a.y.min(b.y) > bounds.bottom() + margin
            || a.y.max(b.y) + s.depth * view.zoom < bounds.y - margin
        {
            return;
        }
        // Deep wood uses upright bark; this is cosmetic only. Both styles draw
        // the exact same authored polygon used by collision and editor picking.
        if s.depth > (s.b.x - s.a.x) * 1.5 {
            self.trunk(s, view, season);
            return;
        }
        let edge = s.b - s.a;
        let seed = (s.id.wrapping_mul(2654435761) % 997) as f32 / 997.;
        let width = edge.x;
        let body = |t: f32, depth: f32| s.a + edge * t + vec2(0., depth * s.depth);
        let mapping = || TextureMapping {
            region: self.scenery.atlas.terrain[2],
            origin: s.a,
            tangent: edge,
            tint: crate::scenery::outdoor_light(season).array(),
            fade_depth: None,
        };
        // Sparse offshoots sit behind the load-bearing limb, with tapered tips.
        let count = (width / 210.).ceil().clamp(1., 40.) as usize;
        if width >= 80. && s.depth <= 100. {
            for i in 0..count {
                let t = (i as f32 + 0.25 + seed * 0.35) / count as f32;
                let root = body(t, 0.55);
                let p = view.screen(root);
                if p.x < bounds.x - 70. || p.x > bounds.right() + 70. {
                    continue;
                }
                let direction = if (i + s.id as usize).is_multiple_of(2) {
                    1.
                } else {
                    -1.
                };
                let reach = 28. + seed * 16.;
                let tip = root + vec2(direction * reach, -s.depth * 0.55 - reach * 0.7);
                let control = root + vec2(direction * reach * 0.65, -2.);
                self.twig(root, control, tip, s.depth.min(28.) * 0.20, view);
                if season == Season::Winter {
                    continue;
                }
                leaf(
                    tip - vec2(direction * 3., 0.),
                    vec2(direction * 12., -5.),
                    seed,
                    season,
                    view,
                );
                leaf(
                    tip - vec2(direction * 9., -2.),
                    vec2(-direction * 8., -10.),
                    1. - seed,
                    season,
                    view,
                );
            }
        }
        // Keep every point of the authored collision body visible. Bark caps add
        // only a few pixels outside its ends; they do not shrink or bend the top.
        self.material(&Polygon::from_surface(s).points, mapping(), view);
        let cap = (s.depth * 0.23).clamp(2., 9.);
        for (end, direction) in [(s.a, -1.), (s.b, 1.)] {
            let points: Vec<_> = (0..=12)
                .map(|i| {
                    let angle = i as f32 / 12. * PI;
                    let dx = angle.sin() * cap * direction;
                    end + vec2(
                        dx,
                        (1. - angle.cos()) * s.depth * 0.5 + dx * edge.y / edge.x,
                    )
                })
                .collect();
            self.material(&points, mapping(), view);
        }
        // Gentle cylindrical shading and longitudinal grain break up the flat
        // plank appearance without stretching the existing painted bark texture.
        let strips = 12;
        for i in 0..strips {
            let v0 = i as f32 / strips as f32;
            let v1 = (i + 1) as f32 / strips as f32;
            let shade = if v0 < 0.35 {
                Color::new(0.96, 0.77, 0.46, (0.35 - v0) * 0.22)
            } else {
                Color::new(0.12, 0.08, 0.04, (v0 - 0.35) * 0.30)
            };
            quad(
                [body(0., v0), body(1., v0), body(1., v1), body(0., v1)],
                shade,
                view,
            );
        }
        let samples = (width / 18.).ceil().clamp(4., 460.) as usize;
        for row in 0..5 {
            let base = (row as f32 + 0.7) / 5.8;
            let point = |t: f32| {
                body(t, base)
                    + vec2(
                        0.,
                        (t * width * 0.045 + row as f32 * 2.1 + seed * 5.).sin()
                            * s.depth.min(40.)
                            * 0.045,
                    )
            };
            for i in 0..samples {
                let t = i as f32 / samples as f32;
                let next = (i + 1) as f32 / samples as f32;
                if view.screen(point(next)).x < bounds.x - margin
                    || view.screen(point(t)).x > bounds.right() + margin
                {
                    continue;
                }
                line(
                    point(t),
                    point(next),
                    0.8,
                    Color::new(0.14, 0.09, 0.045, 0.24),
                    view,
                );
                line(
                    point(t) + vec2(0., 1.2),
                    point(next) + vec2(0., 1.2),
                    0.65,
                    Color::new(0.85, 0.64, 0.35, 0.20),
                    view,
                );
            }
        }
        // Knots are embedded in the bark instead of drawn as sawn end-grain.
        let knots = (width / 260.).ceil().clamp(1., 32.) as usize;
        for i in 0..knots {
            let t = (i as f32 + 0.45 + seed * 0.18) / knots as f32;
            let center = body(t, 0.52);
            let p = view.screen(center);
            if p.x < bounds.x - 30. || p.x > bounds.right() + 30. {
                continue;
            }
            let rx = s.depth.clamp(8., 32.) * 0.55;
            let ry = s.depth.clamp(8., 32.) * 0.22;
            for ring in 0..3 {
                let scale = 1. - ring as f32 * 0.27;
                for n in 0..24 {
                    let point = |n: usize| {
                        let angle = n as f32 / 24. * TAU;
                        let dx = angle.cos() * rx * scale;
                        center + vec2(dx, angle.sin() * ry * scale + dx * edge.y / edge.x)
                    };
                    line(
                        point(n),
                        point(n + 1),
                        1.,
                        Color::new(0.14, 0.08, 0.035, 0.6),
                        view,
                    );
                }
            }
        }
        // Center the rim on the silhouette. An inset highlight exposes a
        // fraction of a pixel of dark bark above it on shallow slopes.
        line(
            s.a,
            s.b,
            1.6,
            match season {
                Season::Winter => Color::from_hex(0xe4dae1),
                Season::Autumn => Color::new(0.77, 0.76, 0.68, 0.61),
                Season::Meadow => Color::new(0.77, 0.65, 0.39, 0.45),
            },
            view,
        );
        line(
            s.a + vec2(0., s.depth - 0.7),
            s.b + vec2(0., s.depth - 0.7),
            1.4,
            Color::new(0.18, 0.11, 0.05, 0.65),
            view,
        );
    }

    fn trunk(&self, s: &Surface, view: View, season: Season) {
        self.material(
            &Polygon::from_surface(s).points,
            TextureMapping {
                region: self.scenery.atlas.terrain[2],
                origin: s.a,
                tangent: Vec2::Y,
                tint: crate::scenery::outdoor_light(season).array(),
                fade_depth: None,
            },
            view,
        );
        let width = s.b.x - s.a.x;
        let body = |u: f32, v: f32| s.a.lerp(s.b, u) + vec2(0., s.depth * v);
        for i in 0..12 {
            let u = i as f32 / 12.;
            let next = (i + 1) as f32 / 12.;
            let shade = if u < 0.4 {
                Color::new(0.96, 0.77, 0.46, (0.4 - u) * 0.3)
            } else {
                Color::new(0.12, 0.08, 0.04, (u - 0.4) * 0.45)
            };
            quad(
                [body(u, 0.), body(next, 0.), body(next, 1.), body(u, 1.)],
                shade,
                view,
            );
        }
        let seed = (s.id % 17) as f32;
        let rows = (width / 10.).ceil().clamp(3., 50.) as usize;
        let steps = (s.depth / 18.).ceil().clamp(4., 240.) as usize;
        for row in 0..rows {
            let u = (row as f32 + 0.5) / rows as f32;
            let point = |t: f32| {
                body(u, t)
                    + vec2(
                        (t * s.depth * 0.025 + row as f32 * 2.3 + seed).sin()
                            * width.min(80.)
                            * 0.025,
                        0.,
                    )
            };
            for n in 0..steps {
                let a = point(n as f32 / steps as f32);
                let b = point((n + 1) as f32 / steps as f32);
                line(a, b, 1.1, Color::new(0.14, 0.08, 0.04, 0.36), view);
                line(
                    a + vec2(1.5, 0.),
                    b + vec2(1.5, 0.),
                    0.8,
                    Color::new(0.86, 0.65, 0.36, 0.24),
                    view,
                );
            }
        }
        let knots = (s.depth / 160.).ceil().clamp(1., 24.) as usize;
        let knot_height = (s.depth / knots as f32 * 0.3).min(18.);
        for i in 0..knots {
            let center = body(0.35 + (i % 2) as f32 * 0.3, (i as f32 + 0.5) / knots as f32);
            for ring in 0..3 {
                let scale = 1. - ring as f32 * 0.25;
                let point = |n: usize| {
                    let angle = n as f32 / 24. * TAU;
                    center
                        + vec2(
                            angle.cos() * width.min(80.) * 0.13,
                            angle.sin() * knot_height,
                        ) * scale
                };
                for n in 0..24 {
                    line(
                        point(n),
                        point(n + 1),
                        1.,
                        Color::new(0.14, 0.08, 0.035, 0.6),
                        view,
                    );
                }
            }
        }
        line(s.a, s.b, 1.2, Color::new(0.77, 0.65, 0.39, 0.45), view);
    }

    fn twig(&self, a: Vec2, control: Vec2, b: Vec2, radius: f32, view: View) {
        let mut vertices = vec![];
        let mut indices = vec![];
        let [sx, sy, sw, sh] = self.scenery.atlas.terrain[2];
        for i in 0..=8 {
            let t = i as f32 / 8.;
            let point = a.lerp(control, t).lerp(control.lerp(b, t), t);
            let tangent = (control - a).lerp(b - control, t).normalize_or_zero();
            let normal = tangent.perp() * (radius * (1. - t) + 0.4);
            for side in [-1., 1.] {
                let p = view.screen(point + normal * side);
                vertices.push(Vertex::new(
                    p.x,
                    p.y,
                    0.,
                    (sx + 4. + t * (sw - 8.)) / self.scenery.terrain.width(),
                    (sy + sh * 0.12 + side * radius * 2.) / self.scenery.terrain.height(),
                    WHITE,
                ));
            }
            if i < 8 {
                let n = i * 2;
                indices.extend([n, n + 1, n + 2, n + 1, n + 3, n + 2]);
            }
        }
        draw_mesh(&Mesh {
            vertices,
            indices,
            texture: Some(self.scenery.terrain.clone()),
        });
    }
}

fn line(a: Vec2, b: Vec2, width: f32, color: Color, view: View) {
    let a = view.screen(a);
    let b = view.screen(b);
    draw_soft_line(a, b, width * view.zoom, color);
}
fn quad(points: [Vec2; 4], color: Color, view: View) {
    let p = points.map(|p| view.screen(p));
    draw_triangle(p[0], p[1], p[2], color);
    draw_triangle(p[0], p[2], p[3], color);
}
fn leaf(root: Vec2, axis: Vec2, variation: f32, season: Season, view: View) {
    let normal = axis.normalize_or_zero().perp();
    let mid = root + axis * 0.48;
    let tip = root + axis;
    let (dark, light) = if season == Season::Autumn {
        (
            Color::new(0.54 + variation * 0.13, 0.26, 0.09, 0.95),
            Color::new(0.77 + variation * 0.08, 0.42 + variation * 0.11, 0.12, 0.95),
        )
    } else {
        (
            Color::new(0.30 + variation * 0.09, 0.37 + variation * 0.10, 0.14, 0.95),
            Color::new(0.51 + variation * 0.08, 0.55 + variation * 0.09, 0.22, 0.95),
        )
    };
    quad([root, mid + normal * 3.4, tip, mid], dark, view);
    quad([root, mid, tip, mid - normal * 3.4], light, view);
    line(root, tip, 0.6, Color::new(0.24, 0.29, 0.11, 0.75), view);
}

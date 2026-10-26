//! Deterministic cosmetic foliage in object-local coordinates; no collision or GPU state.
use crate::cave::noise;
use glam::{Vec2, vec2};

#[derive(Clone, Debug, PartialEq)]
pub struct Triangle {
    pub points: [Vec2; 3],
    pub color: [f32; 4],
    /// Coordinates in the retained painted vine artwork; stems use untextured washes.
    pub uv: Option<[Vec2; 3]>,
}

fn triangle(out: &mut Vec<Triangle>, points: [Vec2; 3], color: [f32; 4]) {
    out.push(Triangle {
        points,
        color,
        uv: None,
    });
}

fn stem(out: &mut Vec<Triangle>, a: Vec2, b: Vec2, width: f32, color: [f32; 4]) {
    // A translucent outer wash breaks up the hard wire edge of the old solid stroke.
    let pigment = 0.90 + noise((a.x * 31.) as i32, (a.y * 17.) as i32) * 0.10;
    for (spread, opacity) in [(1.9, 0.16), (1., 0.84)] {
        let n = (b - a).normalize_or_zero().perp() * width * spread * 0.5;
        let tint = [
            color[0] * pigment,
            color[1] * pigment,
            color[2] * pigment,
            color[3] * opacity,
        ];
        triangle(out, [a + n, b + n, b - n], tint);
        triangle(out, [a + n, b - n, a - n], tint);
    }
}

fn leaf(out: &mut Vec<Triangle>, root: Vec2, axis: Vec2, variation: f32) {
    // Registered individual leaves from meadow-cave-vines.png (971 x 1619).
    // These polygons keep neighboring stems out of each sample. The source's
    // translucent brush edges and pigment provide the silhouette and shading.
    let (source_root, source_tip, outline) = match (variation * 3.) as usize % 3 {
        0 => (
            vec2(484., 1438.),
            vec2(484., 1596.),
            [
                vec2(457., 1435.),
                vec2(510., 1435.),
                vec2(526., 1463.),
                vec2(523., 1518.),
                vec2(489., 1604.),
                vec2(464., 1591.),
                vec2(431., 1515.),
                vec2(431., 1465.),
            ],
        ),
        1 => (
            vec2(519., 773.),
            vec2(622., 938.),
            [
                vec2(519., 766.),
                vec2(564., 765.),
                vec2(609., 792.),
                vec2(635., 850.),
                vec2(636., 942.),
                vec2(616., 949.),
                vec2(523., 867.),
                vec2(510., 806.),
            ],
        ),
        _ => (
            vec2(539., 998.),
            vec2(587., 1123.),
            [
                vec2(536., 990.),
                vec2(566., 992.),
                vec2(591., 1015.),
                vec2(607., 1051.),
                vec2(603., 1102.),
                vec2(582., 1132.),
                vec2(541., 1094.),
                vec2(524., 1030.),
            ],
        ),
    };
    let source_axis = source_tip - source_root;
    let points = outline.map(|p| {
        let delta = (p - source_root) / source_axis.length_squared();
        root + axis * delta.dot(source_axis)
            + axis.perp() * delta.dot(source_axis.perp()) * (0.90 + variation * 0.20)
    });
    let color = [
        0.94 + variation * 0.06,
        0.94 + variation * 0.06,
        0.90 + variation * 0.08,
        0.96,
    ];
    for i in 1..outline.len() - 1 {
        out.push(Triangle {
            points: [points[0], points[i], points[i + 1]],
            color,
            uv: Some([outline[0], outline[i], outline[i + 1]].map(|p| p / vec2(971., 1619.))),
        });
    }
}

/// Width adds strands and height adds nodes, rather than stretching a sprite.
/// The ID seeds the pattern so moving, mirroring and saving do not randomize it.
pub fn generate(id: u32, size: Vec2, flip: bool) -> Vec<Triangle> {
    if !size.is_finite() || !size.cmpgt(Vec2::ZERO).all() {
        return Vec::new();
    }
    let size = size.min(Vec2::splat(2048.));
    let seed = id as i32;
    let scale = (size.x / 60.).min(size.y / 80.).min(1.);
    let strands = (size.x / 28.).round().clamp(1., 16.) as usize;
    let margin = (20. * scale).min(size.x * 0.3);
    let mut out = Vec::new();
    for strand in 0..strands {
        let k = strand as i32 * 137;
        let random = |n| noise(seed.wrapping_add(k), n);
        let x = margin + (size.x - 2. * margin) * (strand as f32 + 0.5) / strands as f32;
        let length = (size.y - 20. * scale)
            * if strand == strands / 2 {
                1.
            } else {
                0.55 + random(1) * 0.40
            };
        let phase = random(2) * std::f32::consts::TAU;
        let curl = (size.x / strands as f32 * 0.18).min(12.) * scale;
        let point = |t: f32| {
            vec2(
                x + ((t * 5.2 + phase).sin() - phase.sin()) * curl * (0.25 + t * 0.75),
                t * length,
            )
        };
        let samples = (length / (9. * scale)).ceil().clamp(2., 96.) as usize;
        for i in 0..samples {
            let t = i as f32 / samples as f32;
            stem(
                &mut out,
                point(t),
                point((i + 1) as f32 / samples as f32),
                (1.8 - t * 1.05) * scale,
                [0.36, 0.32, 0.16, 1.],
            );
        }
        let nodes = (length / (22. * scale)).floor().clamp(1., 96.) as usize;
        for i in 0..nodes {
            let v = random(10 + i as i32);
            let t = (i as f32 + 0.5 + v * 0.3) / (nodes + 1) as f32;
            let root = point(t);
            let side = if (i + strand).is_multiple_of(2) {
                1.
            } else {
                -1.
            };
            let petiole = root + vec2(side * (3. + v * 2.), 2. + v) * scale;
            stem(
                &mut out,
                root,
                petiole,
                0.65 * scale,
                [0.38, 0.36, 0.19, 1.],
            );
            let axis = vec2(side * (11. + v * 7.), 8. + random(200 + i as i32) * 9.) * scale;
            leaf(&mut out, petiole, axis, v);
        }
        leaf(
            &mut out,
            point(1.),
            vec2((random(3) - 0.5) * 8., 18.) * scale,
            random(4),
        );
    }
    // Paint the stems underneath the leaves, keeping each texture in one batch.
    out.sort_by_key(|triangle| triangle.uv.is_some());
    for triangle in &mut out {
        for p in &mut triangle.points {
            *p = p.clamp(Vec2::ZERO, size);
            p.x -= size.x * 0.5;
            if flip {
                p.x = -p.x;
            }
        }
    }
    out
}

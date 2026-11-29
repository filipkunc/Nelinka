use super::{RenderPose, View};
use crate::platform::*;

/// The top edge is exactly the authored edge. Mirrored tiles share the same
/// world-space phase across adjacent slopes and partially exposed surfaces.
pub(super) fn bank_edge(a: Vec2, b: Vec2, depth: f32, bank: &Texture2D, view: View, light: Color) {
    let width = bank.width() * 0.5;
    let height = bank.height() * 0.5;
    let cap = depth.min(height);
    for i in (a.x / width).floor() as i32..(b.x / width).ceil() as i32 {
        let tile = i as f32 * width;
        let left = a.x.max(tile);
        let right = b.x.min(tile + width);
        let edge = (b - a) / (b.x - a.x);
        let p = a + edge * (left - a.x);
        let start = (left - tile) / width;
        let flip = i.rem_euclid(2) == 1;
        draw_instance(
            bank,
            Instance {
                origin: view.screen(p).to_array(),
                axis_x: (edge * (right - left) * view.zoom).to_array(),
                axis_y: [0., cap * view.zoom],
                uv_origin: [if flip { 1. - start } else { start }, 0.],
                uv_x: [(right - left) / width * if flip { -1. } else { 1. }, 0.],
                uv_y: [0., cap / height],
                tint: light.array(),
                ..Default::default()
            },
            false,
        );
    }
}

pub(super) fn winter_stems(a: Vec2, b: Vec2, scenery: &crate::scenery::Scenery, view: View) {
    // Seed heads grow on the exposed edge and stay fixed as the camera moves.
    for cell in (a.x / 154.).floor() as i32..=(b.x / 154.).floor() as i32 {
        let seed = (cell as u32).wrapping_mul(2654435761);
        let x = cell as f32 * 154. + 16. + (seed % 113) as f32;
        if x < a.x || x >= b.x || seed % 5 == 1 {
            continue;
        }
        let size = vec2(22., 27.) * (0.72 + (seed % 61) as f32 * 0.012);
        let root = a.lerp(b, (x - a.x) / (b.x - a.x));
        scenery.winter_detail(
            crate::scenery::WinterDetail::Stems,
            root - vec2(0., size.y * 0.47),
            size,
            seed.is_multiple_of(2),
            view,
        );
    }
}

/// Jacket registration is in sprite-local coordinates. The limbs, gait, and
/// foot baseline still come from the original walk and airborne frames.
pub(super) fn coat(texture: &Texture2D, origin: Vec2, x: Vec2, y: Vec2, pose: Option<&RenderPose>) {
    let (canvas, collar_origin, back, hem) = match pose {
        Some(p) if !p.grounded && p.velocity.y < -30. => (
            vec2(384., 258.),
            vec2(41., 128.),
            vec2(185., -65.),
            vec2(63., 102.),
        ),
        Some(p) if !p.grounded => (
            vec2(384., 174.),
            vec2(39., 24.),
            vec2(203., 5.),
            vec2(54., 112.),
        ),
        _ => {
            let walk = nelinka::animation::walk_pose(pose.map_or(0., |p| p.distance));
            let column = (walk.crop[0] / walk.crop[2]) as usize;
            let shift = [0., -4., -11., -10.][column];
            (
                vec2(384., 228.),
                vec2(49. + shift, 61.),
                vec2(196., -5.),
                vec2(56., 125.),
            )
        }
    };
    let map = |p: Vec2| x * (p.x / canvas.x) + y * (p.y / canvas.y);
    draw_instance(
        texture,
        Instance {
            origin: (origin + map(collar_origin)).to_array(),
            axis_x: map(back).to_array(),
            axis_y: map(hem).to_array(),
            ..Default::default()
        },
        false,
    );
}

// Streaks stay behind the solid terrain. The closer drops are longer, brighter
// and move faster across the camera than the fine rain over the marsh.
pub(super) fn rain(view: View, time: f32) {
    let bounds = view.bounds();
    let margin = vec2(24., 56.);
    let extent = bounds.size() + 2. * margin;
    let area = bounds.w * bounds.h;
    let far = (area / 2350.).clamp(20., 1050.) as u32;
    let near = (area / 5500.).clamp(8., 450.) as u32;
    let camera = view.center * view.zoom;
    for i in 0..far + near {
        let seed = rain_seed(i);
        let offset = vec2((seed >> 16) as f32, (seed & 0xffff) as f32) / 65536.;
        let variation = 0.82 + (seed % 97) as f32 * 0.004;
        let (velocity, parallax, width, trail, alpha) = if i < far {
            (vec2(-157., 475.), 0.42, 0.9, 0.043, 0.54)
        } else {
            (vec2(-293., 820.), 0.84, 1.45, 0.052, 0.84)
        };
        let travel = velocity * variation;
        let p = bounds.point() - margin
            + (extent * offset + travel * time - camera * parallax).rem_euclid(extent);
        draw_streak(
            p,
            p + travel * trail,
            width * variation,
            Color::new(0.76, 0.85, 1., alpha),
        );
    }
}

fn rain_seed(mut value: u32) -> u32 {
    value ^= value >> 16;
    value = value.wrapping_mul(0x7feb352d);
    value ^= value >> 15;
    value = value.wrapping_mul(0x846ca68b);
    value ^ (value >> 16)
}

/// Each impact sends a brief pair of droplets up and a silver ring outwards.
/// Draw with the water so banks on a nearer layer naturally mask the ripples.
pub(super) fn water_impacts(object: &nelinka::objects::Object, view: View, time: f32) {
    let (lo, hi) = object.bounds_at(object.position);
    let bounds = view.bounds();
    let top = view.screen(lo).y;
    if top < bounds.y - 18. * view.zoom || top > bounds.bottom() + 12. * view.zoom {
        return;
    }
    let left = lo.x.max(view.world(bounds.point()).x - 12.);
    let right = hi.x.min(view.world(bounds.point() + bounds.size()).x + 12.);
    for cell in (left / 46.).floor() as i32..(right / 46.).ceil() as i32 {
        let seed = rain_seed(cell as u32 ^ object.id);
        let clock = time * (1.2 + (seed % 53) as f32 * 0.009) + (seed >> 16) as f32 / 65536.;
        let t = clock.fract();
        let hit = rain_seed(seed ^ clock.floor() as u32);
        let x = (cell as f32 + (hit & 0xffff) as f32 / 65536.) * 46.;
        let radius = (2. + t * 11.).min(x - lo.x).min(hi.x - x);
        if radius < 1. {
            continue;
        }
        let y = lo.y + object.size.y.min(12.) * (0.25 + (hit >> 16) as f32 / 100000.);
        let center = view.screen(vec2(x, y));
        let color = Color::new(0.78, 0.87, 1., 0.72 * (1. - t));
        let point = |i: usize| {
            let angle = std::f32::consts::TAU * i as f32 / 12.;
            center + vec2(angle.cos(), angle.sin() * 0.22) * radius * view.zoom
        };
        for i in 0..12 {
            draw_soft_line(point(i), point(i + 1), 0.75 * view.zoom, color);
        }
        if t < 0.24 {
            let lift = (t * std::f32::consts::PI / 0.24).sin() * view.zoom;
            for dx in [-1., 1.] {
                let drop = center + vec2(dx * 4., -8.) * lift;
                draw_soft_line(drop, drop + vec2(dx, -2.) * view.zoom, view.zoom, color);
            }
        }
    }
}

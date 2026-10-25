//! Cosmetic rock relief and old mine lanterns; none of these details are colliders.
use crate::{platform::*, render::View};
use nelinka::{geometry::clip_rect, objects::Object};

fn noise(x: i32, y: i32) -> f32 {
    let mut n = (x as u32).wrapping_mul(0x9e3779b9) ^ (y as u32).wrapping_mul(0x85ebca6b);
    n ^= n >> 16;
    n = n.wrapping_mul(0x7feb352d);
    (n >> 16) as f32 / 65535.
}

pub(super) fn relief(o: &Object, view: View) {
    let (lo, hi) = o.bounds_at(o.position);
    let lo = lo.max(view.world(view.bounds().point()));
    let hi = hi.min(view.world(view.bounds().point() + view.bounds().size()));
    if !hi.cmpgt(lo).all() {
        return;
    }
    // Shared, jittered corners produce continuous irregular strata across panels.
    let corner = |x: i32, y: i32| {
        vec2(
            x as f32 * 155. + noise(x, y) * 85.,
            y as f32 * 100. + noise(y, x) * 65.,
        )
    };
    for y in (lo.y / 100.).floor() as i32 - 1..=(hi.y / 100.).ceil() as i32 {
        for x in (lo.x / 155.).floor() as i32 - 1..=(hi.x / 155.).ceil() as i32 {
            let a = corner(x, y);
            let b = corner(x + 1, y);
            let c = corner(x + 1, y + 1);
            let d = corner(x, y + 1);
            let seed = noise(x + 31, y - 19);
            let polygon = clip_rect(&[a, b, c, d], lo, hi);
            let shade = Color::new(0.28, 0.32, 0.34, 0.018 + seed * 0.035);
            for i in 1..polygon.len().saturating_sub(1) {
                draw_triangle(
                    view.screen(polygon[0]),
                    view.screen(polygon[i]),
                    view.screen(polygon[i + 1]),
                    shade,
                );
            }
            // A thin, clipped dark seam follows each irregular layer.
            let seam = clip_rect(&[a, b, b + vec2(0., 2.), a + vec2(0., 3.)], lo, hi);
            for i in 1..seam.len().saturating_sub(1) {
                draw_triangle(
                    view.screen(seam[0]),
                    view.screen(seam[i]),
                    view.screen(seam[i + 1]),
                    Color::new(0.01, 0.015, 0.02, 0.35),
                );
            }
        }
    }
}

pub(super) fn lamp(o: &Object, view: View, _time: f32) {
    let z = view.zoom;
    let anchor = view.screen(o.position);
    let p = view.screen(nelinka::lighting::lamp_center(o.position));
    let warmth = 0.22;
    // Local glass bloom; scene-wide illumination and shadows are drawn together.
    let mut vertices = vec![Vertex::new(
        p.x,
        p.y,
        0.,
        0.,
        0.,
        Color::new(1., 0.63, 0.22, warmth),
    )];
    let mut indices = vec![];
    for i in 0..=48 {
        let angle = i as f32 * std::f32::consts::TAU / 48.;
        let q = p + vec2(angle.cos(), angle.sin()) * 28. * z;
        vertices.push(Vertex::new(
            q.x,
            q.y,
            0.,
            0.,
            0.,
            Color::new(1., 0.50, 0.12, 0.),
        ));
        if i > 0 {
            indices.extend([0, i as u16, i as u16 + 1]);
        }
    }
    draw_mesh(&Mesh {
        vertices,
        indices,
        texture: None,
    });
    let iron = Color::from_hex(0x302b24);
    let brass = Color::from_hex(0x997343);
    draw_line(anchor.x, anchor.y, p.x, p.y - 24. * z, 3. * z, iron);
    for i in 0..6 {
        draw_circle_lines(
            anchor.x,
            anchor.y + (i as f32 * 8. + 4.) * z,
            2.5 * z,
            z,
            brass,
        );
    }
    draw_circle_lines(p.x, p.y - 22. * z, 6. * z, 2. * z, brass);
    draw_rectangle(
        p.x - 12. * z,
        p.y - 14. * z,
        24. * z,
        29. * z,
        Color::from_hex(0xda8f32),
    );
    draw_ellipse(p.x, p.y, 9. * z, 15. * z, 0., Color::from_hex(0xffd578));
    draw_ellipse(
        p.x,
        p.y + 3. * z,
        3. * z,
        9. * z,
        0.,
        Color::from_hex(0xfff0ba),
    );
    for x in [-13., -6., 6., 13.] {
        draw_line(
            p.x + x * z,
            p.y - 15. * z,
            p.x + x * z,
            p.y + 16. * z,
            2. * z,
            iron,
        );
    }
    draw_rectangle(p.x - 17. * z, p.y - 19. * z, 34. * z, 6. * z, iron);
    draw_rectangle(p.x - 16. * z, p.y + 15. * z, 32. * z, 6. * z, iron);
    draw_line(
        p.x - 12. * z,
        p.y - 18. * z,
        p.x + 12. * z,
        p.y - 18. * z,
        z,
        brass,
    );
}

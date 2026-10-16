//! The closed leaf fills the authored barrier. Hinges, lock and the open leaf
//! are visual details; gameplay continues to use the shared object bounds.
use super::*;
use nelinka::geometry::texture_pieces;

impl ObjectArt {
    pub(super) fn gate(&self, o: &Object, pos: Vec2, view: View, open: bool) {
        let (lo, hi) = o.bounds_at(pos);
        let post = (o.size.x * 0.13).min(12.);
        let rail = (o.size.y * 0.065).min(14.);
        let dark = Color::from_hex(0x302c26);
        let metal = Color::from_hex(0x525b56);
        let z = view.zoom;
        let rect = |r: Rect, color: Color| {
            let p = view.screen(r.point());
            draw_rectangle(p.x, p.y, r.w * z, r.h * z, color);
        };
        let line = |a: Vec2, b: Vec2, width: f32, color: Color| {
            let a = view.screen(a);
            let b = view.screen(b);
            draw_line(a.x, a.y, b.x, b.y, width * z, color);
        };
        let left = lo.x + post;
        let right = hi.x - post;
        let top = lo.y + rail;
        let bottom = hi.y;
        let full_width = right - left;
        // A narrow side-on leaf leaves an unmistakably empty doorway when open.
        let leaf_width = if open { full_width * 0.12 } else { full_width };
        let leaf = Rect::new(left, top, leaf_width, bottom - top);
        self.gate_board(leaf, view, true);
        rect(leaf, Color::new(0.19, 0.12, 0.06, 0.16));
        if !open {
            let boards = (full_width / 14.).ceil().clamp(2., 32.) as usize;
            for i in 1..boards {
                let x = left + full_width * i as f32 / boards as f32;
                line(
                    vec2(x, top),
                    vec2(x, bottom),
                    1.2_f32.min(full_width * 0.03),
                    dark,
                );
                line(
                    vec2(x + 1., top),
                    vec2(x + 1., bottom),
                    0.65,
                    Color::new(0.84, 0.67, 0.4, 0.45),
                );
            }
            // The diagonal timber and broad horizontal rails read as a braced door,
            // rather than the open rungs of a ladder.
            let brace = (full_width * 0.16).min(9.);
            let a = vec2(left + brace * 0.5, bottom - o.size.y * 0.2);
            let b = vec2(right - brace * 0.5, top + o.size.y * 0.18);
            line(a, b, brace + 1., dark);
            line(a, b, brace, Color::from_hex(0x9a784b));
            line(
                a + vec2(0.7, 0.),
                b + vec2(0.7, 0.),
                0.75,
                Color::from_hex(0xb29766),
            );
            for t in [0.2, 0.8] {
                let y = top + (bottom - top) * t;
                self.gate_board(
                    Rect::new(left, y - rail * 0.5, leaf_width, rail),
                    view,
                    false,
                );
            }
        }
        // A lintel and two heavy jambs establish a doorway silhouette at every size.
        for x in [lo.x, hi.x - post] {
            self.gate_board(Rect::new(x, lo.y, post, o.size.y), view, true);
            line(
                vec2(x + post * 0.2, lo.y),
                vec2(x + post * 0.2, hi.y),
                0.8,
                Color::new(0.91, 0.77, 0.49, 0.4),
            );
        }
        self.gate_board(Rect::new(lo.x, lo.y, o.size.x, rail), view, false);
        // Forged hinge straps and pins remain attached to the left jamb.
        for t in [0.2, 0.8] {
            let y = top + (bottom - top) * t;
            let width = if open { post * 0.9 } else { full_width * 0.48 };
            let h = rail * 0.42;
            rect(Rect::new(left - post * 0.35, y - h * 0.5, width, h), dark);
            line(
                vec2(left - post * 0.15, y - rail * 0.65),
                vec2(left - post * 0.15, y + rail * 0.65),
                post * 0.45,
                metal,
            );
            for x in [left + width * 0.15, left + width * 0.65] {
                let p = view.screen(vec2(x, y));
                draw_circle(p.x, p.y, (h * 0.18).min(1.3) * z, Color::from_hex(0xb0aca0));
            }
        }
        if !open {
            // A brass padlock with a dark keyhole is clearly distinct from the
            // collectible key. Keep its dimensions inside even tiny authored gates.
            let w = (full_width * 0.48).min(19.);
            let h = (w * 1.2).min(o.size.y * 0.22);
            let center = vec2(right - w * 0.65, top + (bottom - top) * 0.52);
            rect(
                Rect::new(center.x - w * 0.75, center.y - h * 0.32, w * 1.4, h * 0.22),
                dark,
            );
            let shackle = center - vec2(0., h * 0.43);
            let radius = w * 0.29;
            for i in 0..12 {
                let point = |i: usize| {
                    let angle = std::f32::consts::PI * i as f32 / 12.;
                    shackle + vec2(-angle.cos(), -angle.sin()) * radius
                };
                line(point(i), point(i + 1), w * 0.14, metal);
            }
            rect(
                Rect::new(center.x - w * 0.5, center.y - h * 0.45, w, h),
                dark,
            );
            rect(
                Rect::new(center.x - w * 0.44, center.y - h * 0.4, w * 0.88, h * 0.88),
                Color::from_hex(0xc49b48),
            );
            line(
                center + vec2(-w * 0.37, -h * 0.32),
                center + vec2(w * 0.37, -h * 0.32),
                w * 0.08,
                Color::from_hex(0xf0d58b),
            );
            let p = view.screen(center - vec2(0., h * 0.07));
            draw_circle(p.x, p.y, w * 0.13 * z, dark);
            let a = view.screen(center + vec2(-w * 0.1, h * 0.22));
            let b = view.screen(center + vec2(w * 0.1, h * 0.22));
            draw_triangle(p, a, b, dark);
        }
    }

    fn gate_board(&self, rect: Rect, view: View, vertical: bool) {
        let points = [
            rect.point(),
            vec2(rect.right(), rect.y),
            vec2(rect.right(), rect.bottom()),
            vec2(rect.x, rect.bottom()),
        ];
        let tangent = if vertical { Vec2::Y } else { Vec2::X };
        for piece in texture_pieces(&points, rect.point(), tangent, vec2(256., 512.)) {
            let vertices = piece
                .points
                .iter()
                .zip(&piece.uv)
                .map(|(p, uv)| {
                    let p = view.screen(*p);
                    Vertex::new(
                        p.x,
                        p.y,
                        0.,
                        (1024.5 + uv.x * 511.) / self.wood.width(),
                        (0.5 + uv.y * 1023.) / self.wood.height(),
                        WHITE,
                    )
                })
                .collect();
            let indices = (1..piece.points.len() as u16 - 1)
                .flat_map(|i| [0, i, i + 1])
                .collect();
            draw_mesh(&Mesh {
                vertices,
                indices,
                texture: Some(self.wood.clone()),
            });
        }
        let p = view.screen(rect.point());
        draw_rectangle_lines(
            p.x,
            p.y,
            rect.w * view.zoom,
            rect.h * view.zoom,
            0.8 * view.zoom,
            Color::from_hex(0x493b29),
        );
    }
}

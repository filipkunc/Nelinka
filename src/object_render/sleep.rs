//! Closed lids registered to the painted face, following its flip, sway and slope.
use super::*;

impl ObjectArt {
    pub(super) fn closed_eye(
        &self,
        pose: nelinka::creature_animation::MeshPose,
        feet: Vec2,
        view: View,
        flip: bool,
        angle: f32,
    ) {
        // Source-pixel eye bounds and a small nearby patch of the creature's
        // skin/fur. Sampling that paint keeps the lid's texture in the same style.
        let (eye, radius, skin) = match pose.sprite {
            0 => (vec2(230., 160.), vec2(25., 31.), vec2(268., 175.)),
            3 => (vec2(1166., 238.), vec2(18., 24.), vec2(1131., 231.)),
            _ => return,
        };
        let [sx, sy, sw, sh] = self.atlas.sprites[pose.sprite];
        let screen = |source: Vec2| {
            let uv = (source - vec2(sx, sy)) / vec2(sw, sh);
            view.screen(feet + Vec2::from_angle(angle).rotate(pose.map(uv, flip)))
        };
        let mut vertices = Vec::new();
        let mut indices = Vec::new();
        let vertex = |point: Vec2, uv: Vec2| {
            let p = screen(point);
            Vertex::new(
                p.x,
                p.y,
                0.,
                uv.x / self.painted.width(),
                uv.y / self.painted.height(),
                WHITE,
            )
        };
        vertices.push(vertex(eye, skin));
        for i in 0..=32 {
            let a = i as f32 / 32. * std::f32::consts::TAU;
            let unit = vec2(a.cos(), a.sin());
            vertices.push(vertex(eye + unit * radius, skin + unit * vec2(7., 9.)));
            if i > 0 {
                indices.extend([0, i, i + 1]);
            }
        }
        draw_mesh(&Mesh {
            vertices,
            indices,
            texture: Some(self.painted.clone()),
        });
        let mut previous = None;
        for i in 0..=16 {
            let x = -0.82 + i as f32 / 16. * 1.64;
            let p = screen(eye + radius * vec2(x, 0.12 + 0.32 * (1. - (x / 0.82).powi(2))));
            if let Some(a) = previous {
                let a: Vec2 = a;
                draw_line(
                    a.x,
                    a.y,
                    p.x,
                    p.y,
                    5. * pose.size.x / sw * view.zoom,
                    Color::from_hex(0x382a18),
                );
            }
            previous = Some(p);
        }
    }
}

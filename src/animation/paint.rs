//! Rebuild the sprite cache once at load. Only shared premultiplied layers
//! and evaluated bone transforms cross the network.
use super::{CELL_WIDTH, Chain, GROUND_FRAMES, POSES, Pose, RUN_PIVOT};
use glam::{Vec2, vec2};
use tiny_skia::*;
const WIDTH: usize = CELL_WIDTH as usize;
// Painted UV bounds across the thigh, hock and paw in the first v3 cell.
// Leave the old ink outside the samples. The animated contour supplies its own.
const THIGH: &[(f32, f32, f32)] = &[
    (308., 100., 136.),
    (327., 91., 141.),
    (342., 92., 145.),
    (353., 97., 142.),
    (366., 105., 134.),
    (376., 105., 127.),
    (385., 102., 129.),
    (393., 114., 144.),
    (402., 126., 153.),
    (412., 134., 146.),
    (416., 136., 145.),
];
const SHOULDER: &[(f32, f32, f32)] = &[
    (320., 223., 239.),
    (332., 219., 256.),
    (344., 221., 269.),
    (355., 227., 272.),
    (367., 237., 277.),
    (378., 255., 286.),
    (389., 271., 294.),
    (399., 284., 311.),
    (410., 292., 305.),
    (416., 296., 303.),
];

fn fur(src: &Pixmap, front: bool, depth: f32, u: f32, far: bool) -> PremultipliedColorU8 {
    let strip = if front { SHOULDER } else { THIGH };
    let v = strip[0].0 + depth.clamp(0., 1.) * (416. - strip[0].0);
    let i = strip.partition_point(|k| k.0 < v).clamp(1, strip.len() - 1);
    let (a, l, r) = strip[i - 1];
    let (b, ll, rr) = strip[i];
    let t = (v - a) / (b - a);
    let x = (l + (ll - l) * t) * (1. - u) + (r + (rr - r) * t) * u;
    let c = src.pixels()[v.round() as usize * 384 + x.round() as usize];
    let shade = if far { 0.84 } else { 1. };
    let mix = |n: u8| (n as f32 * shade) as u8;
    ColorU8::from_rgba(mix(c.red()), mix(c.green()), mix(c.blue()), 255).premultiply()
}

fn blend(a: PremultipliedColorU8, b: PremultipliedColorU8, t: f32) -> PremultipliedColorU8 {
    let mix = |x: u8, y: u8| (x as f32 * (1. - t) + y as f32 * t) as u8;
    ColorU8::from_rgba(
        mix(a.red(), b.red()),
        mix(a.green(), b.green()),
        mix(a.blue(), b.blue()),
        255,
    )
    .premultiply()
}

fn segment(p: Vec2, a: Vec2, b: Vec2, r: f32, s: f32) -> f32 {
    let axis = b - a;
    let t = ((p - a).dot(axis) / axis.length_squared()).clamp(0., 1.);
    p.distance(a + axis * t) - (r + (s - r) * t)
}
fn join(a: f32, b: f32) -> f32 {
    let h = (1. - (a - b).abs() / 14.).max(0.);
    a.min(b) - 3.5 * h * h
}
fn leg(dst: &mut Pixmap, src: &Pixmap, chain: &Chain, front: bool, far: bool) {
    let [a, b, c, d] = chain.joints.map(Vec2::from_array);
    let toe = Vec2::from_angle(chain.toe.to_radians());
    let tip = d + toe * 13.;
    let lo = (a.min(b).min(c).min(d) - 38.).max(Vec2::ZERO);
    let hi = (a.max(b).max(c).max(d) + 38.).min(vec2(CELL_WIDTH as f32, 228.));
    let (r, s) = if front { (22., 16.) } else { (31., 19.) };
    let axis = (d - a).normalize();
    for y in lo.y as usize..hi.y as usize {
        for x in lo.x as usize..hi.x as usize {
            let p = vec2(x as f32, y as f32);
            let thigh = segment(p, a, b, r, s);
            let shin = segment(p, b, c, s, 13.);
            let wrist = segment(p, c, d, 13., 11.);
            let foot = segment(p, d, tip, 13., 11.);
            let dist = join(join(thigh, shin), wrist).min(foot);
            if dist > 2.5 {
                continue;
            }
            let pixel = &mut dst.pixels_mut()[y * WIDTH + x];
            let depth = 1. - ((p.distance(d) + 4.) / 92.).min(1.);
            let u = 0.5 + (p - a).dot(-axis.perp()) / 74.;
            let mut color = fur(src, front, depth, u.clamp(0., 1.), far);
            let v = vec2((p - d).dot(toe), (p - d).dot(toe.perp()));
            let toe_line = (3.0..14.0).contains(&v.y)
                && v.x > 0.
                && ((v.x - 5. + (v.y - 10.).powi(2) * 0.08).abs() < 1.2
                    || (v.x - 14. + (v.y - 9.).powi(2) * 0.07).abs() < 1.2);
            let outline = ColorU8::from_rgba(26, 12, 6, 255).premultiply();
            color = blend(
                color,
                outline,
                if toe_line {
                    1.
                } else {
                    (dist + 2.5).clamp(0., 1.)
                },
            );
            let mut alpha = (2.5 - dist).clamp(0., 1.);
            if !far && pixel.alpha() > 245 {
                alpha *= ((p.y - a.y + 13.) / 24.).clamp(0., 1.);
            }
            if pixel.alpha() == 0 {
                *pixel = ColorU8::from_rgba(
                    color.red(),
                    color.green(),
                    color.blue(),
                    (255. * alpha) as u8,
                )
                .premultiply();
            } else {
                *pixel = blend(*pixel, color, alpha);
            }
        }
    }
}

pub fn textures() -> (image::RgbaImage, image::RgbaImage) {
    let parts = image::load_from_memory(include_bytes!("../../assets/nelinka-parts.png"))
        .expect("Neli parts")
        .into_rgba8();
    assemble(&parts, super::poses())
}

pub fn assemble(
    parts: &image::RgbaImage,
    poses: &[Pose; POSES],
) -> (image::RgbaImage, image::RgbaImage) {
    let layer = |x, y, w, h| {
        Pixmap::from_vec(
            image::imageops::crop_imm(parts, x, y, w, h)
                .to_image()
                .into_raw(),
            IntSize::from_wh(w, h).unwrap(),
        )
        .unwrap()
    };
    let body = layer(0, 0, CELL_WIDTH, 228);
    let flap = layer(0, 228, CELL_WIDTH, 228);
    let fur_map = layer(0, 456, 384, 428);
    let mut ground = image::RgbaImage::new(CELL_WIDTH * 4, 2048);
    let mut air = image::RgbaImage::new(CELL_WIDTH * 2, 228);
    for (frame, pose) in poses.iter().enumerate() {
        let [x, y, pitch] = pose.root;
        let atlas = if frame < GROUND_FRAMES {
            &mut ground
        } else {
            &mut air
        };
        let [left, top, _, _] = super::crop(frame);
        let mut dst = Pixmap::new(CELL_WIDTH, 228).unwrap();
        for far in [true, false] {
            if !far {
                let transform =
                    Transform::from_rotate_at(pitch, RUN_PIVOT.x, RUN_PIVOT.y).post_translate(x, y);
                dst.draw_pixmap(
                    0,
                    0,
                    body.as_ref(),
                    &PixmapPaint {
                        quality: FilterQuality::Bilinear,
                        ..Default::default()
                    },
                    transform,
                    None,
                );
                let t = Transform::from_rotate_at(pose.ear, 297., 58.).post_concat(transform);
                dst.draw_pixmap(
                    0,
                    0,
                    flap.as_ref(),
                    &PixmapPaint {
                        quality: FilterQuality::Bilinear,
                        ..Default::default()
                    },
                    t,
                    None,
                );
            }
            for front in [false, true] {
                let chain = &pose.legs[usize::from(far) * 2 + usize::from(front)];
                leg(&mut dst, &fur_map, chain, front, far);
            }
        }
        for (i, pixel) in dst.pixels().iter().enumerate() {
            let p = pixel.demultiply();
            atlas.put_pixel(
                left as u32 + (i % WIDTH) as u32,
                top as u32 + (i / WIDTH) as u32,
                image::Rgba([p.red(), p.green(), p.blue(), p.alpha()]),
            );
        }
    }
    (ground, air)
}

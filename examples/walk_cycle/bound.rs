use super::{CELL_WIDTH, WIDTH, blend, ink};
use tiny_skia::*;
fn torso() -> Pixmap {
    let original = image::open("assets/nelinka-walk.png").unwrap().into_rgba8();
    let mut skin = Pixmap::new(CELL_WIDTH, 228).unwrap();
    for y in 28..181usize {
        for x in 32..400usize {
            let [r, g, b, a] = original.get_pixel(x as u32 + 365, y as u32 + 196).0;
            skin.pixels_mut()[y * WIDTH + x] = ColorU8::from_rgba(r, g, b, a).premultiply();
        }
    }
    // Continue the belly behind the hip and the shoulder.
    for y in 126..181usize {
        for x in 30..308 {
            let fx = x as f32;
            let bottom = if x < 101 {
                140.
            } else if x < 166 {
                168. - (fx - 166.).powi(2) * 0.007
            } else if x < 220 {
                168. + (fx - 166.) * 0.2
            } else {
                180. - (fx - 241.).powi(2) * 0.009
            };
            let index = y * WIDTH + x;
            if y as f32 > bottom || (x < 98 && y > 139) {
                skin.pixels_mut()[index] = PremultipliedColorU8::TRANSPARENT;
            } else if (100..166).contains(&x) && y > 137 {
                let donor = skin.pixels()[y.min(162) * WIDTH + 167 + (165 - x) % 30];
                let weight = ((y - 137) as f32 / 14.).min(1.);
                skin.pixels_mut()[index] = blend(skin.pixels()[index], donor, weight);
            }
            if (226..274).contains(&x) && y >= 145 && y as f32 <= bottom {
                let c = skin.pixels()[(128 + (y % 9)) * WIDTH + 231 + (x % 18)];
                let opacity = ((y - 145) as f32 / 10.).min(1.);
                skin.pixels_mut()[index] = blend(skin.pixels()[index], c, opacity);
            }
        }
    }
    let mut belly = PathBuilder::new();
    belly.move_to(100., 139.);
    belly.quad_to(123., 168., 166., 168.);
    belly.move_to(218., 177.);
    belly.quad_to(266., 188., 291., 154.);
    ink(&mut skin, &belly.finish().unwrap(), 4.);
    skin
}

// The ear is a rigid child of the skull. Paint through the old outline
// once so it doesn't leave a second dark edge as it swings back.
fn ear(body: &mut Pixmap) -> Pixmap {
    let mut p = PathBuilder::new();
    p.move_to(286., 43.);
    p.cubic_to(268., 54., 249., 70., 261., 92.);
    p.cubic_to(271., 113., 282., 125., 294., 122.);
    p.cubic_to(308., 120., 317., 101., 313., 80.);
    p.quad_to(308., 64., 318., 48.);
    p.quad_to(302., 38., 286., 43.);
    p.close();
    let mut mask = Mask::new(CELL_WIDTH, 228).unwrap();
    mask.fill_path(
        &p.finish().unwrap(),
        FillRule::Winding,
        true,
        Transform::identity(),
    );
    let mut layer = Pixmap::new(CELL_WIDTH, 228).unwrap();
    // Extend the underpaint a few pixels past the antialiased edge.
    for y in 40usize..127 {
        for x in 252usize..321 {
            let i = y * WIDTH + x;
            let alpha = mask.data()[i] as f32 / 255.;
            let c = body.pixels()[i];
            let fade = ((y as f32 - 44.) / 16.).clamp(0., 1.);
            let weight = (0..=8)
                .map(|d| mask.data()[i + d - 4].max(mask.data()[i + d * WIDTH - 4 * WIDTH]))
                .max()
                .unwrap() as f32
                / 255.;
            let sample = body.pixels()[(101 + (y - 40) * 2 / 3) * WIDTH + 148 + (x - 252) * 3 / 4];
            let donor = ColorU8::from_rgba(
                (sample.red() as f32 * 0.88) as u8,
                (sample.green() as f32 * 0.82) as u8,
                (sample.blue() as f32 * 0.84) as u8,
                255,
            )
            .premultiply();
            if x > 260 && c.alpha() > 230 {
                body.pixels_mut()[i] = blend(c, donor, weight * fade);
            }
            layer.pixels_mut()[i] =
                ColorU8::from_rgba(c.red(), c.green(), c.blue(), (255. * alpha * fade) as u8)
                    .premultiply();
        }
    }
    layer
}

pub(super) fn parts() -> image::RgbaImage {
    let mut body = torso();
    let flap = ear(&mut body);
    let mut parts = image::RgbaImage::new(CELL_WIDTH, 456 + 428);
    for (i, p) in [body, flap].iter().enumerate() {
        let layer = image::RgbaImage::from_raw(CELL_WIDTH, 228, p.data().to_vec()).unwrap();
        image::imageops::replace(&mut parts, &layer, 0, i as i64 * 228);
    }
    let fur = image::open("assets/nelinka-walk-v3.png")
        .unwrap()
        .into_rgba8();
    for y in 308..=416 {
        for x in 90..=312 {
            let [r, g, b, a] = fur.get_pixel(x, y).0;
            let c = ColorU8::from_rgba(r, g, b, a).premultiply();
            parts.put_pixel(
                x,
                y + 456,
                image::Rgba([c.red(), c.green(), c.blue(), c.alpha()]),
            );
        }
    }
    parts
}

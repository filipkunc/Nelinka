//! Separate reusable cutouts from the registered paintings. The two bottom
//! tiles hold feet, with a little extra fur above each joint for overlap.
use image::RgbaImage;
use nelinka::creature_animation::{CreatureAtlas, CreatureSheet};

pub fn cutouts() {
    let atlas: CreatureAtlas =
        serde_json::from_str(include_str!("../../assets/meadow-creature-walks.json")).unwrap();
    for (name, sheet) in [("duckling", atlas.duckling), ("hedgehog", atlas.hedgehog)] {
        let source = image::open(format!("assets/meadow-{name}-walk.png"))
            .unwrap()
            .into_rgba8();
        let parts = split(&source, sheet, name == "duckling");
        parts.save(format!("assets/{name}-parts.png")).unwrap();
    }
}

fn split(src: &RgbaImage, sheet: CreatureSheet, duck: bool) -> RgbaImage {
    let mut out = RgbaImage::new(384, 840);
    for (row, frame) in (if duck { [6, 7] } else { [0, 6] }).into_iter().enumerate() {
        let [left, top, w, h] = sheet.frames[frame].crop.map(|v| v as u32);
        for y in 0..h {
            for x in 0..w {
                let pixel = *src.get_pixel(left + x, top + y);
                if pixel[3] < 12 {
                    continue;
                }
                let fx = x as f32;
                // Follow the belly contour. The curled hedgehog is a single layer.
                let bottom = if duck {
                    290. - 0.002 * (fx - 180.).powi(2)
                } else {
                    307. - 0.0016 * (fx - 161.).powi(2)
                };
                let limb = if duck {
                    (96..200).contains(&x) || (204..312).contains(&x)
                } else {
                    (48..138).contains(&x) || (213..320).contains(&x)
                };
                let sleeping = !duck && row == 1;
                if sleeping || y as f32 <= bottom || (duck && !limb && y < 296) {
                    out.put_pixel(x, y + row as u32 * 360, pixel);
                }
                let ankle = if duck {
                    y >= 308 || (120..156).contains(&x) || (212..247).contains(&x)
                } else {
                    y >= 299 || (69..122).contains(&x) || (218..273).contains(&x)
                };
                if row == 0 && ankle && limb && y >= 240 && y as f32 > bottom - 14. {
                    out.put_pixel(x, 720 + y - 240, pixel);
                }
            }
        }
    }
    out
}

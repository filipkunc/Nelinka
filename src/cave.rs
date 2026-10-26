//! Upgrade the formerly implicit cave-mouth artwork into ordinary editable scenery.
use crate::{
    document::Level,
    objects::{Object, ObjectKind},
};
use glam::vec2;

pub fn noise(x: i32, y: i32) -> f32 {
    let mut n = (x as u32).wrapping_mul(0x9e3779b9) ^ (y as u32).wrapping_mul(0x85ebca6b);
    n ^= n >> 16;
    n = n.wrapping_mul(0x7feb352d);
    (n >> 16) as f32 / 65535.
}

pub(crate) fn migrate_details(level: &mut Level) -> Result<(), String> {
    let mut details = Vec::new();
    for backdrop in level
        .objects
        .iter()
        .filter(|o| o.kind == ObjectKind::CaveBackdrop)
    {
        let (lo, hi) = backdrop.bounds_at(backdrop.position);
        let layer = level.layer(backdrop.id);
        for (side, x) in [lo.x, hi.x].into_iter().enumerate() {
            let covered = level.objects.iter().any(|other| {
                if other.id == backdrop.id
                    || other.kind != ObjectKind::CaveBackdrop
                    || level.layer(other.id) != layer
                {
                    return false;
                }
                let (a, b) = other.bounds_at(other.position);
                a.y <= lo.y
                    && b.y >= hi.y
                    && if side == 0 {
                        a.x < x && b.x >= x
                    } else {
                        a.x <= x && b.x > x
                    }
            });
            if covered {
                continue;
            }
            let floor = level
                .surfaces
                .iter()
                .filter(|s| !s.one_way)
                .filter_map(|s| {
                    let t = (x - s.a.x) / (s.b.x - s.a.x);
                    let y = s.a.lerp(s.b, t).y;
                    ((0. ..=1.).contains(&t) && y > lo.y + 140. && y < hi.y).then_some((y, s))
                })
                .min_by(|a, b| a.0.total_cmp(&b.0));
            let Some((floor_y, bank)) = floor else {
                continue;
            };
            let mut edge = Object::new(0, ObjectKind::CaveEdge, vec2(x, lo.y));
            edge.size.y = floor_y - lo.y;
            edge.flip_x = side == 1;
            details.push((layer, edge));
            for i in 0..7 {
                let px = x + (i as f32 - 3.) * 24.;
                let t = (px - bank.a.x) / (bank.b.x - bank.a.x);
                if !(0. ..=1.).contains(&t) {
                    continue;
                }
                let root = bank.a.lerp(bank.b, t);
                let seed = noise(i + 71, x as i32);
                let radius = vec2(8. + seed * 9., 5. + seed * 7.);
                let mut rock =
                    Object::new(0, ObjectKind::LooseRock, root - vec2(0., 3. + radius.y));
                rock.size = radius * 2.;
                details.push((layer, rock));
                if i % 2 == 0 {
                    let width = 27. + seed * 13.;
                    let mut tuft = Object::new(0, ObjectKind::GrassTuft, root);
                    tuft.size = vec2(width, width * 198. / 484.);
                    tuft.position.y += 3. - tuft.size.y;
                    details.push((layer, tuft));
                }
            }
            let height = (220. + noise(x as i32, 29) * 35.).min(floor_y - lo.y - 80.);
            let width = height * 510. / 1600.;
            let inward = if side == 0 { 1. } else { -1. };
            let mut vines = Object::new(
                0,
                ObjectKind::HangingVines,
                vec2(x + inward * (26. + width * 0.07), lo.y + 70.),
            );
            vines.size = vec2(width, height);
            vines.flip_x = side == 1;
            details.push((layer, vines));
        }
    }
    if level.objects.len() + details.len() > 1000 {
        return Err("Editable cave scenery migration exceeds the level object limit".into());
    }
    for (layer, mut detail) in details {
        detail.id = level.next_id();
        if layer != -1 {
            level.layers.insert(detail.id, layer);
        }
        level.objects.push(detail);
    }
    Ok(())
}

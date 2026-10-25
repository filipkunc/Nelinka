use super::*;
use nelinka::{
    lighting::{self, LIGHT_RADIUS, Occluder, SHADOW_SAMPLES, SOURCE_RADIUS, ShadowCache},
    objects::ObjectKind,
};

pub(super) fn visible_lamps(level: &Level, view: View) -> Vec<Vec2> {
    let lo = view.world(view.bounds().point());
    let hi = view.world(view.bounds().point() + view.bounds().size());
    level
        .objects
        .iter()
        .filter(|o| o.kind == ObjectKind::MineLamp)
        .map(|o| lighting::lamp_center(o.position))
        .filter(|p| p.clamp(lo, hi).distance_squared(*p) < LIGHT_RADIUS * LIGHT_RADIUS)
        .collect()
}

pub(super) fn draw(
    textures: &mut Vec<Texture2D>,
    caches: &mut Vec<ShadowCache>,
    lamps: &[Vec2],
    terrain: &[Occluder],
    moving: &[Occluder],
    view: View,
) {
    for (slot, &center) in lamps.iter().enumerate() {
        let terrain: Vec<_> = terrain
            .iter()
            .filter(|o| o.near(center, LIGHT_RADIUS))
            .collect();
        let moving: Vec<_> = moving
            .iter()
            .filter(|o| o.near(center, LIGHT_RADIUS))
            .collect();
        if slot == caches.len() {
            caches.push(ShadowCache::default());
        }
        if let Some(map) = caches[slot].update(center, &terrain, &moving) {
            let bytes = map.texture_rgba8();
            if slot == textures.len() {
                textures.push(with(|s| {
                    s.gpu
                        .as_mut()
                        .unwrap()
                        .texture(SHADOW_SAMPLES as u32, 2, &bytes)
                }));
            } else {
                update_texture(&textures[slot], &bytes);
            }
        }
        let p = view.screen(center - Vec2::splat(LIGHT_RADIUS));
        let diameter = LIGHT_RADIUS * 2. * view.zoom;
        // No animated energy variation: movement tests must not be obscured by
        // intentional lamp flicker. Glass glow is kept steady for the same reason.
        draw_light(
            &textures[slot],
            Instance {
                origin: p.to_array(),
                axis_x: [diameter, 0.],
                axis_y: [0., diameter],
                tint: [1., 0.62, 0.24, 0.38],
                bend: [LIGHT_RADIUS, SOURCE_RADIUS, 0., 0.],
                ..Default::default()
            },
        );
    }
}

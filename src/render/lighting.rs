use super::*;
use nelinka::{
    lighting::{self, LIGHT_RADIUS, Occluder},
    objects::ObjectKind,
};

// Light-local resolution: independent of camera zoom and display pixel density.
// Resolve the soft shadow once here, then composite with ordinary bilinear sampling.
const LIGHT_TEXTURE_SIZE: u32 = 256;
// Supersample the silhouette so subpixel motion changes coverage gradually.
const SHADOW_MASK_SIZE: u32 = LIGHT_TEXTURE_SIZE * 2;

pub(super) struct LightTexture {
    mask: Texture2D,
    resolved: Texture2D,
    center: Option<Vec2>,
    casters: Vec<Occluder>,
}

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
    textures: &mut Vec<LightTexture>,
    lamps: &[Vec2],
    terrain: &[Occluder],
    moving: &[Occluder],
    view: View,
) {
    for (slot, &center) in lamps.iter().enumerate() {
        let casters: Vec<_> = terrain
            .iter()
            .chain(moving)
            .filter(|o| o.near(center))
            .cloned()
            .collect();
        if slot == textures.len() {
            textures.push(with(|s| {
                let gpu = s.gpu.as_mut().unwrap();
                LightTexture {
                    mask: gpu.target(SHADOW_MASK_SIZE, SHADOW_MASK_SIZE),
                    resolved: gpu.target(LIGHT_TEXTURE_SIZE, LIGHT_TEXTURE_SIZE),
                    center: None,
                    casters: Vec::new(),
                }
            }));
        }
        let texture = &mut textures[slot];
        if texture.center != Some(center) || texture.casters != casters {
            let scale = SHADOW_MASK_SIZE as f32 / (LIGHT_RADIUS * 2.);
            let commands = capture(|| {
                for triangle in lighting::project(center, &casters) {
                    let [a, b, c] = triangle.map(|p| (p + Vec2::splat(LIGHT_RADIUS)) * scale);
                    draw_triangle(a, b, c, WHITE);
                }
            });
            resolve_light(&texture.mask, &texture.resolved, &commands);
            texture.center = Some(center);
            texture.casters = casters;
        }
        let p = view.screen(center - Vec2::splat(LIGHT_RADIUS));
        let diameter = LIGHT_RADIUS * 2. * view.zoom;
        // No animated energy variation: movement tests must not be obscured by
        // intentional lamp flicker. Glass glow is kept steady for the same reason.
        draw_instance(
            &textures[slot].resolved,
            Instance {
                origin: p.to_array(),
                axis_x: [diameter, 0.],
                axis_y: [0., diameter],
                tint: [1., 0.62, 0.24, 0.38],
                ..Default::default()
            },
            false,
        );
    }
    // Release targets when lamps disappear or leave the view.
    for texture in textures.drain(lamps.len()..) {
        with(|s| {
            let gpu = s.gpu.as_mut().unwrap();
            gpu.release(texture.mask);
            gpu.release(texture.resolved);
        });
    }
}

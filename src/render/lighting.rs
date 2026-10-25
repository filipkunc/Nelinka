use super::*;
use nelinka::{
    lighting::{self, LIGHT_RADIUS, Occluder, SHADOW_SAMPLES, SOURCE_RADIUS, ShadowCache},
    objects::ObjectKind,
};

// Light-local resolution: independent of camera zoom and display pixel density.
// Resolve the soft shadow once here, then composite with ordinary bilinear sampling.
const LIGHT_TEXTURE_SIZE: u32 = 256;

pub(super) struct LightTexture {
    depths: Texture2D,
    bounds_scratch: Vec<[u16; 2]>,
    resolved: Texture2D,
    upload: Vec<u8>,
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
            if slot == textures.len() {
                textures.push(with(|s| {
                    let gpu = s.gpu.as_mut().unwrap();
                    LightTexture {
                        depths: gpu.target(SHADOW_SAMPLES as u32, 2),
                        bounds_scratch: Vec::new(),
                        resolved: gpu.target(LIGHT_TEXTURE_SIZE, LIGHT_TEXTURE_SIZE),
                        upload: Vec::with_capacity(SHADOW_SAMPLES * 8),
                    }
                }));
            }
            let texture = &mut textures[slot];
            map.write_texture_rgba8_with_scratch(&mut texture.upload, &mut texture.bounds_scratch);
            resolve_light(
                &texture.depths,
                &texture.resolved,
                &texture.upload,
                LIGHT_RADIUS,
                SOURCE_RADIUS,
            );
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
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod benchmark {
    use super::*;
    use crate::platform::{
        self,
        gpu::{Gpu, Timer},
    };
    use nelinka::{geometry::Polygon, presentation::RenderPose};

    #[test]
    #[ignore = "requires a hardware GPU with timestamp queries; run in release mode"]
    fn hardware_lighting_cost() {
        use eframe::egui_wgpu::{
            RenderState, RendererOptions, WgpuConfiguration, WgpuSetup, WgpuSetupCreateNew,
        };
        let mut setup = WgpuSetupCreateNew::without_display_handle();
        setup.instance_descriptor.backends = wgpu::Backends::VULKAN;
        setup.power_preference = wgpu::PowerPreference::HighPerformance;
        setup.device_descriptor = std::sync::Arc::new(|_| wgpu::DeviceDescriptor {
            required_features: wgpu::Features::TIMESTAMP_QUERY
                | wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS,
            ..Default::default()
        });
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::VULKAN,
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        });
        let state = pollster::block_on(RenderState::create(
            &WgpuConfiguration {
                wgpu_setup: WgpuSetup::CreateNew(setup),
                ..Default::default()
            },
            &instance,
            None,
            RendererOptions::default(),
        ))
        .unwrap();
        let info = state.adapter.get_info();
        assert_ne!(
            info.device_type,
            wgpu::DeviceType::Cpu,
            "hardware benchmark must not use a software adapter"
        );
        println!(
            "Hardware lighting benchmark: {} ({:?})",
            info.name, info.backend
        );
        let mut gpu = Gpu::new(state);
        gpu.timer = Some(Timer::new(&gpu.state.device));
        let ctx = eframe::egui::Context::default();
        platform::initialize(ctx, gpu);
        let level = Level::from_json(include_str!("../../levels/burrow.json")).unwrap();
        let terrain: Vec<_> = level
            .surfaces
            .iter()
            .map(|s| Occluder::new(Polygon::from_surface(s).points))
            .collect();
        let objects: Vec<_> = level
            .objects
            .iter()
            .flat_map(|o| lighting::object(o, o.position, false, false))
            .collect();
        let lamps: Vec<_> = level
            .objects
            .iter()
            .filter(|o| o.kind == ObjectKind::MineLamp)
            .map(|o| lighting::lamp_center(o.position))
            .collect();
        for scale in [1., 2.] {
            let target = platform::scene_target(vec2(1440., 900.), scale);
            let view = View {
                center: vec2(1550., 630.),
                zoom: 1.4,
                canvas: Some(Rect::new(0., 0., 1440., 900.)),
            };
            for mode in ["empty", "static", "moving"] {
                let mut textures = Vec::new();
                let mut caches = Vec::new();
                let mut cpu = Vec::new();
                let mut gpu_times = Vec::new();
                for frame in 0..350 {
                    let mut moving = objects.clone();
                    moving.push(lighting::puppy(RenderPose {
                        feet: vec2(
                            1550.
                                + if mode == "moving" {
                                    (frame % 100) as f32 * 0.1
                                } else {
                                    0.
                                },
                            720.,
                        ),
                        facing: 1.,
                        grounded: true,
                        landing_age: 1.,
                        ..Default::default()
                    }));
                    let start = std::time::Instant::now();
                    platform::with(|s| {
                        s.commands.clear();
                        s.gpu.as_mut().unwrap().begin_frame();
                    });
                    if mode != "empty" {
                        draw(&mut textures, &mut caches, &lamps, &terrain, &moving, view);
                    }
                    platform::finish(&target);
                    let cpu_ms = start.elapsed().as_secs_f64() * 1000.;
                    let gpu_ms = platform::with(|s| {
                        let gpu = s.gpu.as_ref().unwrap();
                        gpu.timer
                            .as_ref()
                            .unwrap()
                            .milliseconds(&gpu.state.device, &gpu.state.queue)
                    });
                    if frame >= 50 {
                        cpu.push(cpu_ms);
                        gpu_times.push(gpu_ms);
                    }
                }
                cpu.sort_by(f64::total_cmp);
                gpu_times.sort_by(f64::total_cmp);
                println!(
                    "scale {scale}, {mode}: CPU median {:.4} ms, p95 {:.4}; GPU median {:.4} ms, p95 {:.4}",
                    cpu[150], cpu[285], gpu_times[150], gpu_times[285]
                );
                platform::with(|s| {
                    let gpu = s.gpu.as_mut().unwrap();
                    for texture in textures {
                        gpu.release(texture.depths);
                        gpu.release(texture.resolved);
                    }
                });
            }
            platform::with(|s| s.gpu.as_mut().unwrap().release(target));
        }
    }
}

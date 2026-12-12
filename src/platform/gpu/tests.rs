use super::*;
#[test]
fn local_refraction_snapshots_round_outward_and_clip_at_each_dpi() {
    let mut uniforms = [0.; 32];
    for dpi in [1., 1.5, 2.] {
        let size = wgpu::Extent3d {
            width: (800. * dpi) as u32,
            height: (600. * dpi) as u32,
            depth_or_array_layers: 1,
        };
        assert_eq!(
            water_snapshot_region(&uniforms, size, dpi),
            (wgpu::Origin3d::ZERO, size)
        );
        uniforms[28..32].copy_from_slice(&[101.25, 77.75, 224.25, 168.25]);
        let (origin, extent) = water_snapshot_region(&uniforms, size, dpi);
        assert!((origin.x as f32) <= 101.25 * dpi);
        assert!((origin.y as f32) <= 77.75 * dpi);
        assert!(((origin.x + extent.width) as f32) >= 224.25 * dpi);
        assert!(((origin.y + extent.height) as f32) >= 168.25 * dpi);
        assert!(extent.width * extent.height < size.width * size.height / 20);
        uniforms[28..32].copy_from_slice(&[-20., -10., 805., 620.]);
        assert_eq!(
            water_snapshot_region(&uniforms, size, dpi),
            (wgpu::Origin3d::ZERO, size)
        );
        uniforms[28..32].copy_from_slice(&[790., 590., 820., 630.]);
        let (origin, extent) = water_snapshot_region(&uniforms, size, dpi);
        assert_eq!(origin.x + extent.width, size.width);
        assert_eq!(origin.y + extent.height, size.height);
        uniforms = [0.; 32];
    }
}
#[test]
fn frame_uniforms_keep_lights_water_and_thumbnails_distinct() {
    for alignment in [16, 64, 256] {
        let mut stream = UniformStream::new(alignment);
        let mut allocations = Vec::new();
        // Multiple different lights, both water kinds, and enough thumbnails
        // to grow the initial GPU buffer without changing earlier offsets.
        for i in 0..160 {
            let values = match i % 4 {
                0 => vec![512., 512., i as f32, 1.],
                1 => vec![256., 256., i as f32, 1.],
                2 => vec![i as f32; 32],
                _ => vec![152., 120., i as f32, 1.],
            };
            let offset = stream.push(&values) as usize;
            assert_eq!(offset % alignment as usize, 0);
            allocations.push((offset, values));
        }
        assert!(stream.bytes.len() > 4096);
        for (offset, values) in allocations {
            let bytes = bytemuck::cast_slice::<f32, u8>(&values);
            assert_eq!(&stream.bytes[offset..offset + bytes.len()], bytes);
        }
        stream.bytes.clear();
        assert_eq!(stream.push(&[1440., 900., 1., 2.]), 0);
    }
}
#[cfg(not(target_arch = "wasm32"))]
#[test]
#[ignore = "requires a native graphics adapter; run explicitly to validate StagingBelt uploads"]
fn native_staging_preserves_queued_inputs_and_released_targets() {
    use eframe::egui_wgpu::{RenderState, Renderer, RendererOptions};
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter =
        pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
            .unwrap();
    eprintln!("Native batching test: {:?}", adapter.get_info());
    let (device, queue) =
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).unwrap();
    let renderer = Arc::new(egui::mutex::RwLock::new(Renderer::new(
        &device,
        wgpu::TextureFormat::Rgba8Unorm,
        RendererOptions::default(),
    )));
    let mut gpu = Gpu::new(RenderState {
        adapter,
        available_adapters: vec![],
        device,
        queue,
        target_format: wgpu::TextureFormat::Rgba8Unorm,
        renderer,
    });
    let sampled = gpu.target(32, 32);
    let blue = gpu.target(16, 16);
    let thumbnail = gpu.target(152, 120);
    let quad = |texture, size: Vec2, color: [f32; 4]| Command {
        geometry: QUAD.with(Clone::clone),
        texture,
        instance: Instance {
            axis_x: [size.x, 0.],
            axis_y: [0., size.y],
            tint: color,
            ..Default::default()
        },
        water: None,
        shader: Shader::Art,
    };
    for frame in 0..3 {
        gpu.begin_frame();
        let source = gpu.target(64, 64);
        let color = if frame % 2 == 0 {
            [1., 0., 0., 1.]
        } else {
            [0., 1., 0., 1.]
        };
        let mut offscreen = quad(0, vec2(1., 1.), WHITE.array());
        offscreen.instance.origin = [-100., -100.];
        let mut commands = vec![offscreen; 5000];
        commands.push(quad(0, vec2(32., 64.), color));
        gpu.render(&source, &commands, Color::new(0., 0., 0., 1.), 0.);
        gpu.render(
            &sampled,
            &[quad(source.id, sampled.size, WHITE.array())],
            WHITE,
            1.,
        );
        gpu.release(source.clone());
        let another = gpu.target(8, 8);
        assert_ne!(
            another.id, source.id,
            "pending texture IDs cannot be recycled"
        );
        gpu.release(another);
        for i in 0..40 {
            gpu.render(&thumbnail, &[], Color::new(0., 0., 0., 0.), i as f32);
        }
        gpu.render(
            &blue,
            &[quad(0, vec2(8., 16.), [0., 0., 1., 1.])],
            Color::new(0., 0., 0., 1.),
            2.,
        );
        gpu.finish_frame();
        assert!(gpu.capacity > 4096);
        assert!(gpu.frame.size() > 4096);
        // Blocking readback belongs only to this regression test.
        for (target, expected) in [
            (
                &sampled,
                if frame % 2 == 0 {
                    [255, 0, 0, 255]
                } else {
                    [0, 255, 0, 255]
                },
            ),
            (&blue, [0, 0, 255, 255]),
        ] {
            let texture = &gpu.textures[target.id].texture;
            let readback = gpu.state.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Batching test readback"),
                size: 256 * texture.height() as u64,
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            });
            let mut encoder = gpu.state.device.create_command_encoder(&Default::default());
            encoder.copy_texture_to_buffer(
                texture.as_image_copy(),
                wgpu::TexelCopyBufferInfo {
                    buffer: &readback,
                    layout: wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(256),
                        rows_per_image: Some(texture.height()),
                    },
                },
                texture.size(),
            );
            let submission = gpu.state.queue.submit([encoder.finish()]);
            let (tx, rx) = std::sync::mpsc::channel();
            readback
                .slice(..)
                .map_async(wgpu::MapMode::Read, move |r| tx.send(r).unwrap());
            gpu.state
                .device
                .poll(wgpu::PollType::Wait {
                    submission_index: Some(submission),
                    timeout: Some(std::time::Duration::from_secs(30)),
                })
                .unwrap();
            rx.recv().unwrap().unwrap();
            let pixels = readback.slice(..).get_mapped_range();
            for (x, expected) in [
                (texture.width() / 4, expected),
                (texture.width() * 3 / 4, [0, 0, 0, 255]),
            ] {
                let index = (texture.height() / 2 * 256 + x * 4) as usize;
                assert_eq!(
                    &pixels[index..index + 4],
                    &expected,
                    "frame {frame}, target {}",
                    target.id
                );
            }
        }
    }
}

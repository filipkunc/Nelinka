//! wgpu resources stay in the binary. The drawing list and authored geometry are headless.
use bytemuck::{Pod, Zeroable};
use glam::Vec2;
use nelinka::drawing::{DrawList, Instance, Order, Quad, Texture, View};
use std::ops::Range;
use wgpu::util::DeviceExt;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GpuInstance {
    origin: [f32; 2],
    axis_x: [f32; 2],
    axis_y: [f32; 2],
    uv_origin: [f32; 2],
    uv_x: [f32; 2],
    uv_y: [f32; 2],
    region: [f32; 4],
    tint: [f32; 4],
    animation: [f32; 4],
}
impl From<&Instance> for GpuInstance {
    fn from(i: &Instance) -> Self {
        Self {
            origin: i.origin.to_array(),
            axis_x: i.axis_x.to_array(),
            axis_y: i.axis_y.to_array(),
            uv_origin: i.uv_origin.to_array(),
            uv_x: i.uv_x.to_array(),
            uv_y: i.uv_y.to_array(),
            region: i.region,
            tint: i.tint,
            animation: [
                i.sway_amplitude,
                i.sway_phase,
                u8::from(i.mirrored_repeat) as f32,
                i.bend,
            ],
        }
    }
}

pub struct Artwork {
    images: [image::RgbaImage; Texture::COUNT],
}
impl Artwork {
    pub fn load() -> Result<Self, image::ImageError> {
        let decode = |bytes: &[u8]| image::load_from_memory(bytes).map(|i| i.to_rgba8());
        Ok(Self {
            images: [
                decode(include_bytes!("../../assets/meadow-terrain.png"))?,
                decode(include_bytes!("../../assets/meadow-plants.png"))?,
                decode(nelinka::animation::rig::PARTS)?,
                decode(include_bytes!("../../assets/meadow-treat.png"))?,
                decode(include_bytes!("../../assets/meadow-home.png"))?,
                decode(include_bytes!("../../assets/meadow-background.png"))?,
                image::RgbaImage::from_pixel(1, 1, image::Rgba([255; 4])),
            ],
        })
    }
    pub fn sizes(&self) -> [Vec2; Texture::COUNT] {
        std::array::from_fn(|i| {
            Vec2::new(
                self.images[i].width() as f32,
                self.images[i].height() as f32,
            )
        })
    }
}

pub struct Renderer {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    camera: wgpu::Buffer,
    uploads: wgpu::util::StagingBelt,
    bundles: Vec<(Order, wgpu::RenderBundle)>,
    pipeline: wgpu::RenderPipeline,
    camera_bind: wgpu::BindGroup,
    pose_bind: wgpu::BindGroup,
    pose_pipeline: wgpu::RenderPipeline,
    textures: Vec<wgpu::BindGroup>,
    vertex: wgpu::Buffer,
    index: wgpu::Buffer,
    ranges: [Range<u32>; 4],
    dynamic: wgpu::Buffer,
    dynamic_capacity: usize,
    scratch: Vec<GpuInstance>,
    pub instances: usize,
    pub draws: usize,
    pub geometry_bytes: usize,
}

impl Renderer {
    pub async fn new(
        adapter: &wgpu::Adapter,
        format: wgpu::TextureFormat,
        list: &DrawList,
        artwork: &Artwork,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("Nelinka rendering device"),
                ..Default::default()
            })
            .await?;
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Nelinka instanced terrain and foliage"),
            source: wgpu::ShaderSource::Wgsl(
                format!(
                    "{}\n{}",
                    include_str!("../../assets/shaders/scene.wgsl"),
                    nelinka::animation::rig::SHADER
                )
                .into(),
            ),
        });
        let camera_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Camera layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: wgpu::BufferSize::new(32),
                },
                count: None,
            }],
        });
        let texture_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Artwork layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let (pose_layout, pose_bind) = crate::pose_gpu::palette(&device);
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Scene pipeline layout"),
            bind_group_layouts: &[
                Some(&camera_layout),
                Some(&texture_layout),
                Some(&pose_layout),
            ],
            immediate_size: 0,
        });
        let make_pipeline = |entry| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Instanced artwork pipeline"), layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader, entry_point: Some("vs_main"), compilation_options: Default::default(),
                buffers: &[
                    wgpu::VertexBufferLayout { array_stride: 12, step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32] },
                    wgpu::VertexBufferLayout { array_stride: size_of::<GpuInstance>() as u64, step_mode: wgpu::VertexStepMode::Instance,
                        attributes: &wgpu::vertex_attr_array![2 => Float32x2, 3 => Float32x2, 4 => Float32x2, 5 => Float32x2, 6 => Float32x2, 7 => Float32x2, 8 => Float32x4, 9 => Float32x4, 10 => Float32x4] },
                ],
            },
            fragment: Some(wgpu::FragmentState { module: &shader, entry_point: Some(entry), compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState { format, blend: Some(wgpu::BlendState::ALPHA_BLENDING), write_mask: wgpu::ColorWrites::ALL })] }),
            primitive: wgpu::PrimitiveState::default(), depth_stencil: None,
            multisample: wgpu::MultisampleState::default(), multiview_mask: None, cache: None,
        })
        };
        let pipeline = make_pipeline("fs_main");
        let pose_pipeline = make_pipeline("fs_pose");
        let camera = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Camera and time (32 bytes per frame)"),
            size: 32,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let camera_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Camera"),
            layout: &camera_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: camera.as_entire_binding(),
            }],
        });
        let labels = [
            "Terrain atlas",
            "Plant atlas",
            "Puppy parts",
            "Treat",
            "Home",
            "Meadow background",
            "White",
        ];
        let textures: Vec<_> = artwork
            .images
            .iter()
            .zip(labels)
            .enumerate()
            .map(|(slot, (image, label))| {
                upload_texture(
                    &device,
                    &queue,
                    &texture_layout,
                    label,
                    image,
                    slot == Texture::PuppyParts as usize,
                )
            })
            .collect();
        let (vertices, indices, ranges) = unit_meshes();
        let vertex = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Shared solid and faded unit quads"),
            contents: bytemuck::cast_slice(&vertices),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let index = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Shared quad indices"),
            contents: bytemuck::cast_slice(&indices),
            usage: wgpu::BufferUsages::INDEX,
        });
        let mut instances: Vec<GpuInstance> = list.instances().iter().map(Into::into).collect();
        // An empty scene still needs a nonempty binding; no command references the sentinel.
        if instances.is_empty() {
            instances.push(GpuInstance::zeroed());
        }
        let instance = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Persistent terrain and foliage instances"),
            contents: bytemuck::cast_slice(&instances),
            usage: wgpu::BufferUsages::VERTEX,
        });
        debug_assert!(list.batches().windows(2).all(|b| b[0].order <= b[1].order));
        let mut bundles = Vec::new();
        for group in list.batches().chunk_by(|a, b| a.order == b.order) {
            let mut encoder =
                device.create_render_bundle_encoder(&wgpu::RenderBundleEncoderDescriptor {
                    label: Some("Compile terrain snapshot"),
                    color_formats: &[Some(format)],
                    depth_stencil: None,
                    sample_count: 1,
                    multiview: None,
                });
            encoder.set_pipeline(&pipeline);
            encoder.set_bind_group(2, &pose_bind, &[]);
            encoder.set_bind_group(0, &camera_bind, &[]);
            encoder.set_vertex_buffer(0, vertex.slice(..));
            encoder.set_vertex_buffer(1, instance.slice(..));
            encoder.set_index_buffer(index.slice(..), wgpu::IndexFormat::Uint16);
            for batch in group {
                encoder.set_bind_group(1, &textures[batch.texture as usize], &[]);
                encoder.draw_indexed(
                    ranges[mesh_index(batch.quad)].clone(),
                    0,
                    batch.instances.clone(),
                );
            }
            bundles.push((
                group[0].order,
                encoder.finish(&wgpu::RenderBundleDescriptor {
                    label: Some("Cached terrain and instanced foliage"),
                }),
            ));
        }
        let dynamic_capacity = 64;
        let dynamic = dynamic_buffer(&device, dynamic_capacity);
        Ok(Self {
            uploads: wgpu::util::StagingBelt::new(device.clone(), 16384),
            device,
            queue,
            camera,
            bundles,
            pipeline,
            camera_bind,
            pose_bind,
            pose_pipeline,
            textures,
            vertex,
            index,
            ranges,
            dynamic,
            dynamic_capacity,
            scratch: Vec::with_capacity(dynamic_capacity),
            instances: list.instances().len(),
            draws: list.batches().len(),
            geometry_bytes: size_of_val(vertices.as_slice())
                + size_of_val(indices.as_slice())
                + instances.len() * size_of::<GpuInstance>(),
        })
    }

    pub fn render(
        &mut self,
        target: &wgpu::TextureView,
        view: View,
        dynamic: &DrawList,
    ) -> Result<wgpu::SubmissionIndex, wgpu::PollError> {
        // Recycle completed upload chunks without waiting for the GPU. Queue::write_buffer
        // otherwise creates a short-lived Vulkan staging buffer for each small update.
        self.device.poll(wgpu::PollType::Poll)?;
        self.uploads.recall();
        let data = [
            view.center.x,
            view.center.y,
            2. * view.zoom / view.size.x,
            -2. * view.zoom / view.size.y,
            view.time,
            0.,
            0.,
            0.,
        ];
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("Nelinka frame"),
            });
        self.uploads
            .write_buffer(
                &mut encoder,
                &self.camera,
                0,
                wgpu::BufferSize::new(32).unwrap(),
            )
            .copy_from_slice(bytemuck::cast_slice(&data));
        self.scratch.clear();
        self.scratch
            .extend(dynamic.instances().iter().map(GpuInstance::from));
        if self.scratch.len() > self.dynamic_capacity {
            self.dynamic_capacity = self.scratch.len().next_power_of_two();
            self.dynamic = dynamic_buffer(&self.device, self.dynamic_capacity);
        }
        if !self.scratch.is_empty() {
            let bytes = bytemuck::cast_slice(&self.scratch);
            self.uploads
                .write_buffer(
                    &mut encoder,
                    &self.dynamic,
                    0,
                    wgpu::BufferSize::new(bytes.len() as u64).unwrap(),
                )
                .copy_from_slice(bytes);
        }
        self.uploads.finish();
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Scene rendering"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.49,
                            g: 0.66,
                            b: 0.63,
                            a: 1.,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            debug_assert!(
                dynamic
                    .batches()
                    .windows(2)
                    .all(|b| b[0].order <= b[1].order)
            );
            let mut static_index = 0;
            pass.push_debug_group("Ordered terrain and sprites");
            for batch in dynamic.batches() {
                while static_index < self.bundles.len()
                    && self.bundles[static_index].0 <= batch.order
                {
                    pass.execute_bundles([&self.bundles[static_index].1]);
                    static_index += 1;
                }
                // Executing a bundle resets pass state. Restore all bindings for sprites.
                pass.set_pipeline(if batch.quad == Quad::Puppy {
                    &self.pose_pipeline
                } else {
                    &self.pipeline
                });
                pass.set_bind_group(2, &self.pose_bind, &[]);
                pass.set_bind_group(0, &self.camera_bind, &[]);
                pass.set_bind_group(1, &self.textures[batch.texture as usize], &[]);
                pass.set_vertex_buffer(0, self.vertex.slice(..));
                pass.set_vertex_buffer(1, self.dynamic.slice(..));
                pass.set_index_buffer(self.index.slice(..), wgpu::IndexFormat::Uint16);
                pass.draw_indexed(
                    self.ranges[mesh_index(batch.quad)].clone(),
                    0,
                    batch.instances.clone(),
                );
            }
            pass.execute_bundles(
                self.bundles[static_index..]
                    .iter()
                    .map(|(_, bundle)| bundle),
            );
            pass.pop_debug_group();
        }
        let submission = self.queue.submit([encoder.finish()]);
        self.uploads.recall();
        Ok(submission)
    }
}

fn upload_texture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    layout: &wgpu::BindGroupLayout,
    label: &str,
    image: &image::RgbaImage,
    raw_parts: bool,
) -> wgpu::BindGroup {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: image.width(),
            height: image.height(),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: if raw_parts {
            wgpu::TextureFormat::Rgba8Unorm
        } else {
            wgpu::TextureFormat::Rgba8UnormSrgb
        },
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    queue.write_texture(
        texture.as_image_copy(),
        image.as_raw(),
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(image.width() * 4),
            rows_per_image: Some(image.height()),
        },
        texture.size(),
    );
    let view = texture.create_view(&Default::default());
    let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("Linear atlas sampler"),
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        ..Default::default()
    });
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some(label),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&view),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(&sampler),
            },
        ],
    })
}

fn dynamic_buffer(device: &wgpu::Device, capacity: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("Reusable sprite instances"),
        size: (capacity * size_of::<GpuInstance>()) as u64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}
fn mesh_index(quad: Quad) -> usize {
    match quad {
        Quad::Solid => 0,
        Quad::Fade => 1,
        Quad::Puppy => 2,
        Quad::Shadow => 3,
    }
}
/// Fixed geometry for every sprite instance; generated only when the device is created.
fn unit_meshes() -> (Vec<[f32; 3]>, Vec<u16>, [Range<u32>; 4]) {
    let mut vertices = vec![
        [0., 0., 1.],
        [1., 0., 1.],
        [1., 1., 1.],
        [0., 1., 1.],
        [0., 0., 1.],
        [1., 0., 1.],
        [1., 1., 0.],
        [0., 1., 0.],
    ];
    let mut indices = vec![0, 1, 2, 0, 2, 3, 4, 5, 6, 4, 6, 7];
    let base = vertices.len() as u16;
    let (grid, triangles) = nelinka::drawing::sprites::deform_grid();
    vertices.extend(grid.into_iter().map(|uv| [uv.x, uv.y, 1.]));
    indices.extend(triangles.into_iter().map(|i| base + i));
    let puppy_end = indices.len() as u32;
    let base = vertices.len() as u16;
    vertices.push([0.5, 0.5, 1.]);
    for i in 0..32 {
        let angle = i as f32 / 32. * std::f32::consts::TAU;
        vertices.push([0.5 + angle.cos() * 0.5, 0.5 + angle.sin() * 0.5, 1.]);
        indices.extend([base, base + 1 + i, base + 1 + (i + 1) % 32]);
    }
    let end = indices.len() as u32;
    (
        vertices,
        indices,
        [0..6, 6..12, 12..puppy_end, puppy_end..end],
    )
}

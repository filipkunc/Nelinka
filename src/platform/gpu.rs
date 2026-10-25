//! Ordered command submission with reusable upload buffers and explicit water snapshots.
use super::*;
use wgpu::util::DeviceExt;
pub struct GpuTexture {
    pub texture: wgpu::Texture,
    pub bind: wgpu::BindGroup,
    pub egui: egui::TextureId,
}
#[derive(Clone, Copy, Default)]
pub struct FrameStats {
    pub commands: usize,
    pub draws: usize,
    pub water_passes: usize,
    pub cached_meshes: usize,
    pub instance_bytes: usize,
    pub light_updates: usize,
    pub light_texels: usize,
}
pub struct Gpu {
    #[cfg(test)]
    pub timer: Option<Timer>,
    pub stats: FrameStats,
    pub state: eframe::egui_wgpu::RenderState,
    pub textures: Vec<GpuTexture>,
    layout: wgpu::BindGroupLayout,
    pipeline: wgpu::RenderPipeline,
    water_pipeline: wgpu::RenderPipeline,
    light_pipeline: wgpu::RenderPipeline,
    light_frame: wgpu::Buffer,
    light_frame_bind: wgpu::BindGroup,
    pending_lights: Vec<(Texture2D, Command)>,
    pending_depths: Vec<u8>,
    water_layout: wgpu::BindGroupLayout,
    frame: wgpu::Buffer,
    frame_bind: wgpu::BindGroup,
    instances: wgpu::Buffer,
    capacity: usize,
    geometry: HashMap<u64, GpuGeometry>,
    frame_number: u64,
    snapshot: Option<Texture2D>,
    scratch: Vec<Instance>,
    water_uniforms: Vec<(wgpu::Buffer, wgpu::BindGroup)>,
    free: Vec<usize>,
    uploads: wgpu::util::StagingBelt,
    defer_lights: bool,
    light_updates: usize,
    light_texels: usize,
}
struct GpuGeometry {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    count: u32,
    last_frame: u64,
}
impl Gpu {
    pub fn new(state: eframe::egui_wgpu::RenderState) -> Self {
        let device = &state.device;
        let frame_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Frame layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: wgpu::BufferSize::new(16),
                },
                count: None,
            }],
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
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
        let water_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Water parameters"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: wgpu::BufferSize::new(128),
                },
                count: None,
            }],
        });
        let pipeline = make_pipeline(
            device,
            &[Some(&frame_layout), Some(&layout)],
            include_str!("../../assets/shaders/draw.wgsl"),
            "Ordered drawing",
            Some(wgpu::BlendState::ALPHA_BLENDING),
        );
        let light_pipeline = make_pipeline(
            device,
            &[Some(&frame_layout), Some(&layout)],
            include_str!("../../assets/shaders/light.wgsl"),
            "Filtered 2D shadows",
            Some(wgpu::BlendState::ALPHA_BLENDING),
        );
        let water_pipeline = make_pipeline(
            device,
            &[Some(&frame_layout), Some(&layout), Some(&water_layout)],
            include_str!("../../assets/shaders/water.wgsl"),
            "Water reflection and refraction",
            Some(wgpu::BlendState::ALPHA_BLENDING),
        );
        let frame = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Viewport"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let frame_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &frame_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: frame.as_entire_binding(),
            }],
        });
        let light_frame = buffer(device, 16, wgpu::BufferUsages::UNIFORM);
        let light_frame_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Light viewport"),
            layout: &frame_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: light_frame.as_entire_binding(),
            }],
        });
        let capacity = 4096;
        let instances = buffer(device, capacity * 80, wgpu::BufferUsages::VERTEX);
        let uploads = wgpu::util::StagingBelt::new(device.clone(), 1 << 20);
        // WebGL keeps immediate mask submissions: batching regressed the matched
        // SwiftShader run. Explicit command-buffer backends share one submission.
        let defer_lights = state.adapter.get_info().backend != wgpu::Backend::Gl;
        let mut gpu = Self {
            #[cfg(test)]
            timer: None,
            state,
            textures: vec![],
            layout,
            pipeline,
            water_pipeline,
            light_pipeline,
            light_frame,
            light_frame_bind,
            pending_lights: Vec::new(),
            pending_depths: Vec::new(),
            water_layout,
            frame,
            frame_bind,
            instances,
            capacity,
            geometry: HashMap::new(),
            frame_number: 0,
            stats: FrameStats::default(),
            snapshot: None,
            scratch: Vec::new(),
            water_uniforms: Vec::new(),
            free: Vec::new(),
            uploads,
            defer_lights,
            light_updates: 0,
            light_texels: 0,
        };
        gpu.texture(1, 1, &[255; 4]);
        gpu
    }
    pub fn release(&mut self, t: Texture2D) {
        let old = &mut self.textures[t.id];
        self.state.renderer.write().free_texture(&old.egui);
        old.texture.destroy();
        self.free.push(t.id);
    }
    pub fn texture(&mut self, w: u32, h: u32, data: &[u8]) -> Texture2D {
        let t = self.target(w, h);
        self.update_texture(&t, data);
        t
    }
    pub fn update_texture(&self, texture: &Texture2D, data: &[u8]) {
        let gpu = &self.textures[texture.id].texture;
        assert_eq!(data.len(), (gpu.width() * gpu.height() * 4) as usize);
        self.state.queue.write_texture(
            gpu.as_image_copy(),
            data,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(gpu.width() * 4),
                rows_per_image: Some(gpu.height()),
            },
            gpu.size(),
        );
    }
    pub fn target(&mut self, w: u32, h: u32) -> Texture2D {
        let d = &self.state.device;
        let texture = d.create_texture(&wgpu::TextureDescriptor {
            label: Some("Artwork / scene target"),
            size: wgpu::Extent3d {
                width: w.max(1),
                height: h.max(1),
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_DST
                | wgpu::TextureUsages::COPY_SRC
                | wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        let sampler = d.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let bind = d.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Artwork"),
            layout: &self.layout,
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
        });
        let egui =
            self.state
                .renderer
                .write()
                .register_native_texture(d, &view, wgpu::FilterMode::Linear);
        let resource = GpuTexture {
            texture,
            bind,
            egui,
        };
        let id = if let Some(id) = self.free.pop() {
            self.textures[id] = resource;
            id
        } else {
            let id = self.textures.len();
            self.textures.push(resource);
            id
        };
        Texture2D {
            id,
            size: vec2(w as f32, h as f32),
        }
    }
    pub fn begin_frame(&mut self) {
        self.light_updates = 0;
        self.light_texels = 0;
    }
    pub fn resolve_light(&mut self, target: &Texture2D, command: Command, bytes: &[u8]) {
        #[cfg(target_arch = "wasm32")]
        self.update_texture(
            &Texture2D {
                id: command.texture,
                size: Vec2::ZERO,
            },
            bytes,
        );
        self.light_updates += 1;
        self.light_texels += (target.width() * target.height()) as usize;
        if !self.defer_lights {
            #[cfg(not(target_arch = "wasm32"))]
            self.update_texture(
                &Texture2D {
                    id: command.texture,
                    size: Vec2::ZERO,
                },
                bytes,
            );
            self.render_commands(target, &[command], Color::new(1., 1., 1., 0.), 0.);
            return;
        }
        #[cfg(not(target_arch = "wasm32"))]
        self.pending_depths.extend_from_slice(bytes);
        self.pending_lights.push((target.clone(), command));
    }
    pub fn render(&mut self, target: &Texture2D, commands: &[Command], clear: Color, time: f32) {
        self.frame_number += 1;
        self.stats = self.render_commands(target, commands, clear, time);
        self.stats.light_updates = self.light_updates;
        self.stats.light_texels = self.light_texels;
        if !self.defer_lights {
            self.stats.draws += self.light_updates;
        }
    }
    fn render_commands(
        &mut self,
        target: &Texture2D,
        commands: &[Command],
        clear: Color,
        time: f32,
    ) -> FrameStats {
        let mut stats = FrameStats {
            commands: commands.len(),
            instance_bytes: std::mem::size_of::<Instance>()
                * (commands.len() + self.pending_lights.len()),
            ..Default::default()
        };
        self.geometry
            .retain(|_, g| self.frame_number - g.last_frame < 120);
        if self.geometry.len() > 8192 {
            self.geometry
                .retain(|_, g| g.last_frame + 1 >= self.frame_number);
        }
        self.scratch.clear();
        self.scratch.extend(commands.iter().map(|c| c.instance));
        self.scratch
            .extend(self.pending_lights.iter().map(|(_, c)| c.instance));
        for c in commands
            .iter()
            .chain(self.pending_lights.iter().map(|(_, c)| c))
        {
            let g = self
                .geometry
                .entry(c.geometry.key)
                .or_insert_with(|| GpuGeometry {
                    vertices: self.state.device.create_buffer_init(
                        &wgpu::util::BufferInitDescriptor {
                            label: Some("Cached drawing geometry"),
                            contents: bytemuck::cast_slice(&c.geometry.vertices),
                            usage: wgpu::BufferUsages::VERTEX,
                        },
                    ),
                    indices: self.state.device.create_buffer_init(
                        &wgpu::util::BufferInitDescriptor {
                            label: Some("Cached drawing indices"),
                            contents: bytemuck::cast_slice(&c.geometry.indices),
                            usage: wgpu::BufferUsages::INDEX,
                        },
                    ),
                    count: c.geometry.indices.len() as u32,
                    last_frame: self.frame_number,
                });
            g.last_frame = self.frame_number;
        }
        if self.scratch.len() > self.capacity {
            self.capacity = self.scratch.len().next_power_of_two();
            self.instances = buffer(
                &self.state.device,
                self.capacity * 80,
                wgpu::BufferUsages::VERTEX,
            );
        }
        if commands.iter().any(|c| c.water.is_some())
            && self.snapshot.as_ref().is_none_or(|s| {
                self.textures[s.id].texture.size() != self.textures[target.id].texture.size()
            })
        {
            if let Some(old) = self.snapshot.take() {
                self.release(old);
            }
            let size = self.textures[target.id].texture.size();
            self.snapshot = Some(self.target(size.width, size.height));
        }
        let water_count = commands.iter().filter(|c| c.water.is_some()).count();
        while self.water_uniforms.len() < water_count {
            let b = self.state.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Reusable ripple parameters"),
                size: 128,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let bind = self
                .state
                .device
                .create_bind_group(&wgpu::BindGroupDescriptor {
                    label: None,
                    layout: &self.water_layout,
                    entries: &[wgpu::BindGroupEntry {
                        binding: 0,
                        resource: b.as_entire_binding(),
                    }],
                });
            self.water_uniforms.push((b, bind));
        }
        stats.water_passes = water_count;
        stats.cached_meshes = self.geometry.len();
        let snapshot = self.snapshot.as_ref();
        let d = &self.state.device;
        let _ = d.poll(wgpu::PollType::Poll);
        self.uploads.recall();
        let mut encoder = d.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("Nelinka command buffer"),
        });
        #[cfg(test)]
        if let Some(timer) = &self.timer {
            encoder.write_timestamp(&timer.queries, 0);
        }
        let size = [
            target.size.x,
            target.size.y,
            time,
            self.textures[target.id].texture.width() as f32 / target.size.x,
        ];
        upload(
            &self.state.queue,
            &mut self.uploads,
            &mut encoder,
            &self.frame,
            bytemuck::cast_slice(&size),
        );
        if !self.scratch.is_empty() {
            upload(
                &self.state.queue,
                &mut self.uploads,
                &mut encoder,
                &self.instances,
                bytemuck::cast_slice(&self.scratch),
            );
        }
        for (index, values) in commands.iter().filter_map(|c| c.water).enumerate() {
            upload(
                &self.state.queue,
                &mut self.uploads,
                &mut encoder,
                &self.water_uniforms[index].0,
                bytemuck::cast_slice(&values),
            );
        }
        if let Some((target, _)) = self.pending_lights.first() {
            let size = [target.size.x, target.size.y, 0., 1.];
            upload(
                &self.state.queue,
                &mut self.uploads,
                &mut encoder,
                &self.light_frame,
                bytemuck::cast_slice(&size),
            );
        }
        #[cfg(not(target_arch = "wasm32"))]
        if !self.pending_depths.is_empty() {
            let slice = self.uploads.allocate(
                wgpu::BufferSize::new(self.pending_depths.len() as u64).unwrap(),
                wgpu::BufferSize::new(256).unwrap(),
            );
            slice
                .get_mapped_range_mut()
                .copy_from_slice(&self.pending_depths);
            let mut offset = slice.offset();
            for (_, command) in &self.pending_lights {
                let texture = &self.textures[command.texture].texture;
                let bytes_per_row = texture.width() * 4;
                encoder.copy_buffer_to_texture(
                    wgpu::TexelCopyBufferInfo {
                        buffer: slice.buffer(),
                        layout: wgpu::TexelCopyBufferLayout {
                            offset,
                            bytes_per_row: Some(bytes_per_row),
                            rows_per_image: Some(texture.height()),
                        },
                    },
                    texture.as_image_copy(),
                    texture.size(),
                );
                offset += u64::from(bytes_per_row * texture.height());
            }
        }
        self.uploads.finish();
        for (index, (target, command)) in self.pending_lights.iter().enumerate() {
            let g = &self.geometry[&command.geometry.key];
            let view = self.textures[target.id]
                .texture
                .create_view(&Default::default());
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Shadow mask resolve"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 1.,
                            g: 1.,
                            b: 1.,
                            a: 0.,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.light_pipeline);
            pass.set_bind_group(0, &self.light_frame_bind, &[]);
            pass.set_bind_group(1, &self.textures[command.texture].bind, &[]);
            pass.set_vertex_buffer(0, g.vertices.slice(..));
            pass.set_vertex_buffer(1, self.instances.slice(..));
            pass.set_index_buffer(g.indices.slice(..), wgpu::IndexFormat::Uint16);
            let instance = (commands.len() + index) as u32;
            pass.draw_indexed(0..g.count, 0, instance..instance + 1);
            stats.draws += 1;
        }
        let view = self.textures[target.id]
            .texture
            .create_view(&Default::default());
        let mut first = true;
        let mut cursor = 0;
        let mut water_index = 0;
        while cursor < commands.len() || first {
            let water = commands.get(cursor).and_then(|c| c.water);
            let water_bind = water.map(|_| {
                let bind = &self.water_uniforms[water_index].1;
                water_index += 1;
                bind
            });
            if water.is_some() {
                encoder.copy_texture_to_texture(
                    self.textures[target.id].texture.as_image_copy(),
                    self.textures[snapshot.as_ref().unwrap().id]
                        .texture
                        .as_image_copy(),
                    self.textures[target.id].texture.size(),
                );
            }
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some(if water.is_some() {
                    "Water"
                } else {
                    "Ordered artwork"
                }),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: if first {
                            wgpu::LoadOp::Clear(wgpu::Color {
                                r: clear.r as f64,
                                g: clear.g as f64,
                                b: clear.b as f64,
                                a: clear.a as f64,
                            })
                        } else {
                            wgpu::LoadOp::Load
                        },
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            first = false;
            pass.push_debug_group(if water.is_some() {
                "Water reflection and refraction"
            } else {
                "Instanced scene commands"
            });
            pass.set_bind_group(0, &self.frame_bind, &[]);
            pass.set_vertex_buffer(1, self.instances.slice(..));
            if let Some(bind) = water_bind {
                pass.set_pipeline(&self.water_pipeline);
                pass.set_bind_group(1, &self.textures[snapshot.unwrap().id].bind, &[]);
                pass.set_bind_group(2, bind, &[]);
                let g = &self.geometry[&commands[cursor].geometry.key];
                pass.set_vertex_buffer(0, g.vertices.slice(..));
                pass.set_index_buffer(g.indices.slice(..), wgpu::IndexFormat::Uint16);
                stats.draws += 1;
                pass.draw_indexed(0..g.count, 0, cursor as u32..cursor as u32 + 1);
                cursor += 1;
            } else {
                while cursor < commands.len() && commands[cursor].water.is_none() {
                    let start = cursor;
                    let light = commands[cursor].light;
                    pass.set_pipeline(if light {
                        &self.light_pipeline
                    } else {
                        &self.pipeline
                    });
                    let tex = commands[cursor].texture;
                    let key = commands[cursor].geometry.key;
                    cursor += 1;
                    while cursor < commands.len()
                        && commands[cursor].water.is_none()
                        && commands[cursor].light == light
                        && commands[cursor].texture == tex
                        && commands[cursor].geometry.key == key
                    {
                        cursor += 1;
                    }
                    let g = &self.geometry[&key];
                    pass.set_bind_group(1, &self.textures[tex].bind, &[]);
                    pass.set_vertex_buffer(0, g.vertices.slice(..));
                    pass.set_index_buffer(g.indices.slice(..), wgpu::IndexFormat::Uint16);
                    stats.draws += 1;
                    pass.draw_indexed(0..g.count, 0, start as u32..cursor as u32);
                }
            }
            pass.pop_debug_group();
        }
        #[cfg(test)]
        if let Some(timer) = &self.timer {
            encoder.write_timestamp(&timer.queries, 1);
            encoder.resolve_query_set(&timer.queries, 0..2, &timer.resolve, 0);
            encoder.copy_buffer_to_buffer(&timer.resolve, 0, &timer.read, 0, 16);
        }
        self.state.queue.submit([encoder.finish()]);
        self.pending_lights.clear();
        self.pending_depths.clear();
        self.uploads.recall();
        stats
    }
}
fn buffer(d: &wgpu::Device, size: usize, usage: wgpu::BufferUsages) -> wgpu::Buffer {
    d.create_buffer(&wgpu::BufferDescriptor {
        label: Some("Reusable drawing stream"),
        size: size as u64,
        usage: usage | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}
fn make_pipeline(
    d: &wgpu::Device,
    layouts: &[Option<&wgpu::BindGroupLayout>],
    source: &str,
    label: &str,
    blend: Option<wgpu::BlendState>,
) -> wgpu::RenderPipeline {
    let shader = d.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(label),
        source: wgpu::ShaderSource::Wgsl(source.into()),
    });
    let layout = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(label),
        bind_group_layouts: layouts,
        immediate_size: 0,
    });
    d.create_render_pipeline(&wgpu::RenderPipelineDescriptor{label:Some(label),layout:Some(&layout),vertex:wgpu::VertexState{module:&shader,entry_point:Some("vs"),compilation_options:Default::default(),buffers:&[wgpu::VertexBufferLayout{array_stride:32,step_mode:wgpu::VertexStepMode::Vertex,attributes:&wgpu::vertex_attr_array![0=>Float32x2,1=>Float32x2,2=>Float32x4]},wgpu::VertexBufferLayout{array_stride:80,step_mode:wgpu::VertexStepMode::Instance,attributes:&wgpu::vertex_attr_array![3=>Float32x2,4=>Float32x2,5=>Float32x2,6=>Float32x2,7=>Float32x2,8=>Float32x2,9=>Float32x4,10=>Float32x4]}]},fragment:Some(wgpu::FragmentState{module:&shader,entry_point:Some("fs"),compilation_options:Default::default(),targets:&[Some(wgpu::ColorTargetState{format:wgpu::TextureFormat::Rgba8Unorm,blend,write_mask:wgpu::ColorWrites::ALL})]}),primitive:Default::default(),depth_stencil:None,multisample:Default::default(),multiview_mask:None,cache:None})
}

/// Browser writeBuffer copies immediately into the browser-managed upload queue.
/// Native uses a recycled mapped staging pool to avoid a temporary Vulkan buffer per write.
fn upload(
    queue: &wgpu::Queue,
    belt: &mut wgpu::util::StagingBelt,
    encoder: &mut wgpu::CommandEncoder,
    target: &wgpu::Buffer,
    bytes: &[u8],
) {
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (belt, encoder);
        queue.write_buffer(target, 0, bytes);
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = queue;
        belt.write_buffer(
            encoder,
            target,
            0,
            wgpu::BufferSize::new(bytes.len() as u64).unwrap(),
        )
        .copy_from_slice(bytes);
    }
}

/// Opt-in native benchmark instrumentation; absent from production builds.
#[cfg(test)]
pub struct Timer {
    queries: wgpu::QuerySet,
    resolve: wgpu::Buffer,
    read: wgpu::Buffer,
}
#[cfg(test)]
impl Timer {
    pub fn new(device: &wgpu::Device) -> Self {
        Self {
            queries: device.create_query_set(&wgpu::QuerySetDescriptor {
                label: Some("Lighting benchmark"),
                ty: wgpu::QueryType::Timestamp,
                count: 2,
            }),
            resolve: buffer(
                device,
                16,
                wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
            ),
            read: buffer(device, 16, wgpu::BufferUsages::MAP_READ),
        }
    }
    pub fn milliseconds(&self, device: &wgpu::Device, queue: &wgpu::Queue) -> f64 {
        let (send, recv) = std::sync::mpsc::channel();
        self.read.map_async(wgpu::MapMode::Read, .., move |result| {
            send.send(result).unwrap();
        });
        device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        recv.recv().unwrap().unwrap();
        let view = self.read.get_mapped_range(..);
        let times: &[u64] = bytemuck::cast_slice(&view);
        let ms = (times[1] - times[0]) as f64 * queue.get_timestamp_period() as f64 / 1_000_000.;
        drop(view);
        self.read.unmap();
        ms
    }
}

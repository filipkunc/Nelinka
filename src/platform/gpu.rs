//! Ordered command submission with reusable upload buffers and explicit water snapshots.
use super::batching::{GlyphShelf, MeshStream, batch_end, padded_rgba};
use super::*;
use wgpu::util::DeviceExt;
pub struct GpuTexture {
    pub texture: wgpu::Texture,
    pub bind: wgpu::BindGroup,
    view: wgpu::TextureView,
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
    pub stats: FrameStats,
    pub state: eframe::egui_wgpu::RenderState,
    pub textures: Vec<GpuTexture>,
    layout: wgpu::BindGroupLayout,
    pipeline: wgpu::RenderPipeline,
    puppy_pipeline: wgpu::RenderPipeline,
    pose_bind: wgpu::BindGroup,
    water_pipeline: wgpu::RenderPipeline,
    light_pipeline: wgpu::RenderPipeline,
    water_layout: wgpu::BindGroupLayout,
    frame_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    frame: wgpu::Buffer,
    frame_bind: wgpu::BindGroup,
    instances: wgpu::Buffer,
    mesh_vertices: wgpu::Buffer,
    mesh_indices: wgpu::Buffer,
    mesh_stream: MeshStream,
    glyph_pages: Vec<(Texture2D, GlyphShelf)>,
    capacity: usize,
    geometry: HashMap<u64, GpuGeometry>,
    frame_number: u64,
    snapshot: Option<Texture2D>,
    scratch: Vec<Instance>,
    water_bind: wgpu::BindGroup,
    uniforms: UniformStream,
    pending: Vec<QueuedRender>,
    commands: Vec<Command>,
    water_offsets: Vec<Option<u32>>,
    retired: Vec<Texture2D>,
    free: Vec<usize>,
    uploads: wgpu::util::StagingBelt,
    light_updates: usize,
    light_draws: usize,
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
                    has_dynamic_offset: true,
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
                    has_dynamic_offset: true,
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
            "fs",
            Some(wgpu::BlendState::ALPHA_BLENDING),
        );
        let (pose_layout, pose_bind) = crate::pose_gpu::palette(device);
        let puppy_pipeline = make_pipeline(
            device,
            &[Some(&frame_layout), Some(&layout), Some(&pose_layout)],
            &format!(
                "{}\n{}\n{}",
                include_str!("../../assets/shaders/draw.wgsl"),
                nelinka::animation::rig::SHADER,
                "@fragment fn fs_pose(i: Out) -> @location(0) vec4f { return puppy(i.uv,u32(round(i.color.r))); }"
            ),
            "Neli from Blender joints",
            "fs_pose",
            Some(wgpu::BlendState::ALPHA_BLENDING),
        );
        let light_pipeline = make_pipeline(
            device,
            &[Some(&frame_layout), Some(&layout)],
            include_str!("../../assets/shaders/light.wgsl"),
            "Soft projected shadows",
            "fs",
            Some(wgpu::BlendState::ALPHA_BLENDING),
        );
        let water_pipeline = make_pipeline(
            device,
            &[Some(&frame_layout), Some(&layout), Some(&water_layout)],
            include_str!("../../assets/shaders/water.wgsl"),
            "Water reflection and refraction",
            "fs",
            Some(wgpu::BlendState::ALPHA_BLENDING),
        );
        let frame = uniform_buffer(device, 4096);
        let frame_bind = uniform_bind(device, &frame_layout, &frame, 16);
        let water_bind = uniform_bind(device, &water_layout, &frame, 128);
        let uniforms = UniformStream::new(device.limits().min_uniform_buffer_offset_alignment);
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let capacity = 4096;
        let instances = buffer(
            device,
            capacity * std::mem::size_of::<Instance>(),
            wgpu::BufferUsages::VERTEX,
        );
        let mesh_vertices = buffer(device, 65536, wgpu::BufferUsages::VERTEX);
        let mesh_indices = buffer(device, 16384, wgpu::BufferUsages::INDEX);
        let uploads = wgpu::util::StagingBelt::new(device.clone(), 1 << 20);
        let mut gpu = Self {
            state,
            textures: vec![],
            layout,
            pipeline,
            puppy_pipeline,
            pose_bind,
            water_pipeline,
            light_pipeline,
            water_layout,
            frame_layout,
            sampler,
            frame,
            frame_bind,
            instances,
            mesh_vertices,
            mesh_indices,
            mesh_stream: MeshStream::default(),
            glyph_pages: Vec::new(),
            capacity,
            geometry: HashMap::new(),
            frame_number: 0,
            stats: FrameStats::default(),
            snapshot: None,
            scratch: Vec::new(),
            water_bind,
            uniforms,
            pending: Vec::new(),
            commands: Vec::new(),
            water_offsets: Vec::new(),
            retired: Vec::new(),
            free: Vec::new(),
            uploads,
            light_updates: 0,
            light_draws: 0,
            light_texels: 0,
        };
        gpu.texture(1, 1, &[255; 4]);
        gpu
    }
    pub fn release(&mut self, t: Texture2D) {
        // A thumbnail, light, or old-size water snapshot can still be referenced
        // by queued passes. Do not destroy it or recycle its ID before submission.
        self.retired.push(t);
    }
    fn retire_textures(&mut self) {
        for t in self.retired.drain(..) {
            let old = &self.textures[t.id];
            self.state.renderer.write().free_texture(&old.egui);
            old.texture.destroy();
            self.free.push(t.id);
        }
    }
    pub fn texture(&mut self, w: u32, h: u32, data: &[u8]) -> Texture2D {
        let t = self.target(w, h);
        self.update_texture(&t, data);
        t
    }
    /// Glyphs account for most texture-only batch breaks. Keep authored artwork
    /// untouched and pack only font rasterizations into append-only atlas pages.
    pub fn glyph_texture(&mut self, w: u32, h: u32, data: &[u8]) -> (Texture2D, Rect) {
        let size = 512.min(self.state.device.limits().max_texture_dimension_2d);
        if w + 2 > size || h + 2 > size {
            return (
                self.texture(w, h, data),
                Rect::new(0., 0., w as f32, h as f32),
            );
        }
        let mut allocation = None;
        for (texture, shelf) in &mut self.glyph_pages {
            if let Some((x, y)) = shelf.allocate(w, h) {
                allocation = Some((texture.clone(), x, y));
                break;
            }
        }
        let (texture, x, y) = allocation.unwrap_or_else(|| {
            let texture = self.target(size, size);
            let mut shelf = GlyphShelf::new(size);
            let (x, y) = shelf.allocate(w, h).unwrap();
            self.glyph_pages.push((texture.clone(), shelf));
            (texture, x, y)
        });
        let mut destination = self.textures[texture.id].texture.as_image_copy();
        destination.origin = wgpu::Origin3d { x, y, z: 0 };
        self.state.queue.write_texture(
            destination,
            &padded_rgba(w, h, data),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some((w + 2) * 4),
                rows_per_image: Some(h + 2),
            },
            wgpu::Extent3d {
                width: w + 2,
                height: h + 2,
                depth_or_array_layers: 1,
            },
        );
        (
            texture,
            Rect::new((x + 1) as f32, (y + 1) as f32, w as f32, h as f32),
        )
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
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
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
            view,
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
        debug_assert!(self.pending.is_empty());
        self.frame_number += 1;
        self.light_updates = 0;
        self.light_draws = 0;
        self.light_texels = 0;
        self.geometry
            .retain(|_, g| self.frame_number - g.last_frame < 120);
        if self.geometry.len() > 8192 {
            self.geometry
                .retain(|_, g| g.last_frame + 1 >= self.frame_number);
        }
    }
    pub fn resolve_light(
        &mut self,
        mask: &Texture2D,
        target: &Texture2D,
        shadows: &[Command],
        resolve: Command,
    ) {
        self.queue_render(mask, shadows, Color::new(0., 0., 0., 0.), 0., true);
        self.queue_render(target, &[resolve], Color::new(1., 1., 1., 0.), 0., true);
        self.light_updates += 1;
        self.light_texels += (target.width() * target.height()) as usize;
    }
    /// Queue a target; `finish_frame` submits it after all frame inputs exist.
    pub fn render(&mut self, target: &Texture2D, commands: &[Command], clear: Color, time: f32) {
        self.queue_render(target, commands, clear, time, false);
    }
    fn queue_render(
        &mut self,
        target: &Texture2D,
        commands: &[Command],
        clear: Color,
        time: f32,
        lighting: bool,
    ) {
        let needs_snapshot = commands.iter().any(|c| c.water.is_some());
        if needs_snapshot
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
        let pixels_per_point = self.textures[target.id].texture.width() as f32 / target.size.x;
        let viewport = self
            .uniforms
            .push(&[target.size.x, target.size.y, time, pixels_per_point]);
        let start = self.commands.len();
        self.commands.extend_from_slice(commands);
        for command in commands {
            self.mesh_stream.push(command);
        }
        SOFT_LINE.with(|stroke| {
            self.scratch.extend(commands.iter().map(|c| {
                let mut instance = c.instance;
                if Arc::ptr_eq(&c.geometry, stroke) {
                    // At small zooms spread the same ink over a physical pixel
                    // so thin grain doesn't blink on and off as the camera pans.
                    let normal = Vec2::from(instance.axis_y);
                    let radius_px = normal.length() * pixels_per_point;
                    if radius_px > 0. && radius_px < 1. {
                        instance.axis_y = (normal / radius_px).to_array();
                        instance.tint[3] *= radius_px;
                    }
                }
                instance
            }));
        });
        self.water_offsets.extend(
            commands
                .iter()
                .map(|c| c.water.map(|v| self.uniforms.push(&v))),
        );
        self.pending.push(QueuedRender {
            target: target.clone(),
            commands: start..self.commands.len(),
            clear,
            viewport,
            snapshot: needs_snapshot.then(|| self.snapshot.as_ref().unwrap().id),
            lighting,
        });
    }
    /// All passes (including thumbnails) share one upload and submission epoch.
    /// Each viewport, ripple block and instance has a distinct range until submit.
    pub fn finish_frame(&mut self) {
        for (index, c) in self.commands.iter().enumerate() {
            if self.mesh_stream.ranges[index].is_some() {
                continue;
            }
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
        let d = &self.state.device;
        if self.scratch.len() > self.capacity {
            self.capacity = self.scratch.len().next_power_of_two();
            self.instances = buffer(
                d,
                self.capacity * std::mem::size_of::<Instance>(),
                wgpu::BufferUsages::VERTEX,
            );
        }
        if self.uniforms.bytes.len() as u64 > self.frame.size() {
            self.frame = uniform_buffer(d, self.uniforms.bytes.len().next_power_of_two());
            self.frame_bind = uniform_bind(d, &self.frame_layout, &self.frame, 16);
            self.water_bind = uniform_bind(d, &self.water_layout, &self.frame, 128);
        }
        for (buffer, needed, usage) in [
            (
                &mut self.mesh_vertices,
                self.mesh_stream.vertices.len() * std::mem::size_of::<Vertex>(),
                wgpu::BufferUsages::VERTEX,
            ),
            (
                &mut self.mesh_indices,
                self.mesh_stream.indices.len() * std::mem::size_of::<u32>(),
                wgpu::BufferUsages::INDEX,
            ),
        ] {
            if needed as u64 > buffer.size() {
                *buffer = self::buffer(d, needed.next_power_of_two(), usage);
            }
        }
        let _ = d.poll(wgpu::PollType::Poll);
        self.uploads.recall();
        let mut encoder = d.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("Nelinka command buffer"),
        });
        for (target, bytes) in [
            (&self.frame, self.uniforms.bytes.as_slice()),
            (&self.instances, bytemuck::cast_slice(&self.scratch)),
            (
                &self.mesh_vertices,
                bytemuck::cast_slice(&self.mesh_stream.vertices),
            ),
            (
                &self.mesh_indices,
                bytemuck::cast_slice(&self.mesh_stream.indices),
            ),
        ] {
            if !bytes.is_empty() {
                upload(
                    &self.state.queue,
                    &mut self.uploads,
                    &mut encoder,
                    target,
                    bytes,
                );
            }
        }
        self.uploads.finish();
        for render in &self.pending {
            let stats = self.encode_render(&mut encoder, render);
            if render.lighting {
                self.light_draws += stats.draws;
            } else {
                self.stats = stats;
            }
        }
        self.stats.light_updates = self.light_updates;
        self.stats.light_texels = self.light_texels;
        self.stats.draws += self.light_draws;
        self.state.queue.submit([encoder.finish()]);
        self.uploads.recall();
        self.pending.clear();
        self.commands.clear();
        self.mesh_stream.clear();
        self.scratch.clear();
        self.water_offsets.clear();
        self.uniforms.bytes.clear();
        self.retire_textures();
    }
    fn encode_render(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        render: &QueuedRender,
    ) -> FrameStats {
        let commands = &self.commands;
        let end = render.commands.end;
        let target = &self.textures[render.target.id];
        let mut stats = FrameStats {
            commands: render.commands.len(),
            instance_bytes: std::mem::size_of::<Instance>() * render.commands.len(),
            cached_meshes: self.geometry.len(),
            ..Default::default()
        };
        let mut first = true;
        let mut cursor = render.commands.start;
        while cursor < end || first {
            let water = (cursor < end).then(|| self.water_offsets[cursor]).flatten();
            // Clear before a leading water command too: its snapshot must include
            // this render's background, never the target's previous contents.
            let clear_only = first && water.is_some();
            if water.is_some() && !clear_only {
                let (origin, extent) = water_snapshot_region(
                    commands[cursor].water.as_ref().unwrap(),
                    target.texture.size(),
                    target.texture.width() as f32 / render.target.size.x,
                );
                encoder.copy_texture_to_texture(
                    wgpu::TexelCopyTextureInfo {
                        origin,
                        ..target.texture.as_image_copy()
                    },
                    wgpu::TexelCopyTextureInfo {
                        origin,
                        ..self.textures[render.snapshot.unwrap()]
                            .texture
                            .as_image_copy()
                    },
                    extent,
                );
            }
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some(if water.is_some() && !clear_only {
                    "Water"
                } else {
                    "Ordered artwork"
                }),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &target.view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: if first {
                            wgpu::LoadOp::Clear(wgpu::Color {
                                r: render.clear.r as f64,
                                g: render.clear.g as f64,
                                b: render.clear.b as f64,
                                a: render.clear.a as f64,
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
            if clear_only {
                continue;
            }
            pass.set_bind_group(0, &self.frame_bind, &[render.viewport]);
            pass.set_vertex_buffer(1, self.instances.slice(..));
            if let Some(offset) = water {
                pass.set_pipeline(&self.water_pipeline);
                pass.set_bind_group(1, &self.textures[render.snapshot.unwrap()].bind, &[]);
                pass.set_bind_group(2, &self.water_bind, &[offset]);
                let g = &self.geometry[&commands[cursor].geometry.key];
                pass.set_vertex_buffer(0, g.vertices.slice(..));
                pass.set_index_buffer(g.indices.slice(..), wgpu::IndexFormat::Uint16);
                stats.draws += 1;
                stats.water_passes += 1;
                pass.draw_indexed(0..g.count, 0, cursor as u32..cursor as u32 + 1);
                cursor += 1;
            } else {
                // State is local to a pass; no assumptions survive water copies
                // or render-target changes. Geometry includes the entire binding.
                let mut pipeline = None;
                let mut texture = None;
                let mut geometry = None;
                while cursor < end && commands[cursor].water.is_none() {
                    let start = cursor;
                    let shader = commands[cursor].shader;
                    let tex = commands[cursor].texture;
                    let key = commands[cursor].geometry.key;
                    cursor = batch_end(commands, &self.mesh_stream, start, end);
                    if pipeline != Some(shader) {
                        pass.set_pipeline(match shader {
                            Shader::Art => &self.pipeline,
                            Shader::Light => &self.light_pipeline,
                            Shader::Puppy => &self.puppy_pipeline,
                        });
                        if shader == Shader::Puppy {
                            pass.set_bind_group(2, &self.pose_bind, &[]);
                        }
                        pipeline = Some(shader);
                    }
                    if texture != Some(tex) {
                        pass.set_bind_group(1, &self.textures[tex].bind, &[]);
                        texture = Some(tex);
                    }
                    if let Some(range) = &self.mesh_stream.ranges[start] {
                        if geometry != Some(None) {
                            pass.set_vertex_buffer(0, self.mesh_vertices.slice(..));
                            pass.set_index_buffer(
                                self.mesh_indices.slice(..),
                                wgpu::IndexFormat::Uint32,
                            );
                            geometry = Some(None);
                        }
                        let end = self.mesh_stream.ranges[cursor - 1].as_ref().unwrap().end;
                        pass.draw_indexed(range.start..end, 0, start as u32..start as u32 + 1);
                    } else {
                        let g = &self.geometry[&key];
                        if geometry != Some(Some(key)) {
                            pass.set_vertex_buffer(0, g.vertices.slice(..));
                            pass.set_index_buffer(g.indices.slice(..), wgpu::IndexFormat::Uint16);
                            geometry = Some(Some(key));
                        }
                        pass.draw_indexed(0..g.count, 0, start as u32..cursor as u32);
                    }
                    stats.draws += 1;
                }
            }
        }
        stats
    }
}

/// The optional last uniform vector bounds a local refraction snapshot in
/// logical screen coordinates. Pools and whole waterfalls retain full copies.
fn water_snapshot_region(
    uniforms: &[f32; 32],
    size: wgpu::Extent3d,
    dpi: f32,
) -> (wgpu::Origin3d, wgpu::Extent3d) {
    let [left, top, right, bottom] = uniforms[28..32].try_into().unwrap();
    if [left, top, right, bottom].iter().all(|v| v.is_finite()) && right > left && bottom > top {
        let x = (left * dpi).floor().clamp(0., size.width as f32) as u32;
        let y = (top * dpi).floor().clamp(0., size.height as f32) as u32;
        let end_x = (right * dpi).ceil().clamp(0., size.width as f32) as u32;
        let end_y = (bottom * dpi).ceil().clamp(0., size.height as f32) as u32;
        if end_x > x && end_y > y {
            return (
                wgpu::Origin3d { x, y, z: 0 },
                wgpu::Extent3d {
                    width: end_x - x,
                    height: end_y - y,
                    depth_or_array_layers: 1,
                },
            );
        }
    }
    (wgpu::Origin3d::ZERO, size)
}

struct QueuedRender {
    target: Texture2D,
    commands: std::ops::Range<usize>,
    clear: Color,
    viewport: u32,
    snapshot: Option<usize>,
    lighting: bool,
}

/// A frame-wide arena. Bindings expose only their struct size, not the entire
/// arena (which may exceed max_uniform_buffer_binding_size on WebGL2).
struct UniformStream {
    bytes: Vec<u8>,
    alignment: usize,
}
impl UniformStream {
    fn new(alignment: u32) -> Self {
        Self {
            bytes: Vec::new(),
            alignment: alignment as usize,
        }
    }
    fn push(&mut self, values: &[f32]) -> u32 {
        let offset = self.bytes.len().div_ceil(self.alignment) * self.alignment;
        self.bytes.resize(offset, 0);
        self.bytes.extend_from_slice(bytemuck::cast_slice(values));
        u32::try_from(offset).expect("uniform stream exceeds dynamic offset range")
    }
}
fn uniform_buffer(d: &wgpu::Device, size: usize) -> wgpu::Buffer {
    d.create_buffer(&wgpu::BufferDescriptor {
        label: Some("Frame uniforms"),
        size: size as u64,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}
fn uniform_bind(
    d: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    buffer: &wgpu::Buffer,
    size: u64,
) -> wgpu::BindGroup {
    d.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("Frame uniform range"),
        layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                buffer,
                offset: 0,
                size: wgpu::BufferSize::new(size),
            }),
        }],
    })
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
    fragment: &str,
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
    d.create_render_pipeline(&wgpu::RenderPipelineDescriptor{label:Some(label),layout:Some(&layout),vertex:wgpu::VertexState{module:&shader,entry_point:Some("vs"),compilation_options:Default::default(),buffers:&[wgpu::VertexBufferLayout{array_stride:32,step_mode:wgpu::VertexStepMode::Vertex,attributes:&wgpu::vertex_attr_array![0=>Float32x2,1=>Float32x2,2=>Float32x4]},wgpu::VertexBufferLayout{array_stride:80,step_mode:wgpu::VertexStepMode::Instance,attributes:&wgpu::vertex_attr_array![3=>Float32x2,4=>Float32x2,5=>Float32x2,6=>Float32x2,7=>Float32x2,8=>Float32x2,9=>Float32x4,10=>Float32x4]}]},fragment:Some(wgpu::FragmentState{module:&shader,entry_point:Some(fragment),compilation_options:Default::default(),targets:&[Some(wgpu::ColorTargetState{format:wgpu::TextureFormat::Rgba8Unorm,blend,write_mask:wgpu::ColorWrites::ALL})]}),primitive:Default::default(),depth_stencil:None,multisample:Default::default(),multiview_mask:None,cache:None})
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

#[cfg(test)]
mod tests;

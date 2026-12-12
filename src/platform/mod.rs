//! High-level drawing records ordered commands; wgpu owns submission and resources.
pub mod audio;
mod batching;
pub mod gpu;
use eframe::egui;
pub use glam::{Vec2, vec2};
use std::{cell::RefCell, collections::HashMap, sync::Arc};

#[derive(Clone, Copy, Debug, Default)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}
impl Color {
    pub const fn new(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }
    pub fn from_hex(v: u32) -> Self {
        Self::new(
            ((v >> 16) & 255) as f32 / 255.,
            ((v >> 8) & 255) as f32 / 255.,
            (v & 255) as f32 / 255.,
            1.,
        )
    }
    pub fn array(self) -> [f32; 4] {
        [self.r, self.g, self.b, self.a]
    }
}
pub const WHITE: Color = Color::new(1., 1., 1., 1.);
pub const BLUE: Color = Color::new(0., 0.47, 0.95, 1.);
pub const MAGENTA: Color = Color::new(1., 0., 1., 1.);
#[derive(Clone, Copy, Default)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}
impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }
    pub fn point(self) -> Vec2 {
        vec2(self.x, self.y)
    }
    pub fn size(self) -> Vec2 {
        vec2(self.w, self.h)
    }
    pub fn center(self) -> Vec2 {
        self.point() + self.size() * 0.5
    }
    pub fn right(self) -> f32 {
        self.x + self.w
    }
    pub fn bottom(self) -> f32 {
        self.y + self.h
    }
    pub fn contains(self, p: Vec2) -> bool {
        p.x >= self.x && p.y >= self.y && p.x <= self.right() && p.y <= self.bottom()
    }
}
#[derive(Clone, Copy)]
pub enum ImageFormat {
    Png,
}
#[derive(Clone, Copy)]
pub enum FilterMode {
    Linear,
}
#[derive(Clone)]
pub struct Texture2D {
    pub id: usize,
    pub size: Vec2,
}
impl Texture2D {
    pub fn from_file_with_format(bytes: &[u8], _: Option<ImageFormat>) -> Self {
        let img = image::load_from_memory(bytes)
            .expect("embedded artwork")
            .to_rgba8();
        Self::from_rgba8(img.width(), img.height(), img.as_raw())
    }
    pub fn from_rgba8(width: u32, height: u32, pixels: &[u8]) -> Self {
        with(|s| s.gpu.as_mut().unwrap().texture(width, height, pixels))
    }
    pub fn width(&self) -> f32 {
        self.size.x
    }
    pub fn height(&self) -> f32 {
        self.size.y
    }
    pub fn set_filter(&self, _: FilterMode) {}
    pub fn egui_id(&self) -> egui::TextureId {
        with(|s| s.gpu.as_ref().unwrap().textures[self.id].egui)
    }
}
#[derive(Clone)]
pub struct RenderTarget {
    pub texture: Texture2D,
}
pub fn scene_target(size: Vec2, scale: f32) -> Texture2D {
    with(|s| {
        let mut target = s.gpu.as_mut().unwrap().target(
            (size.x * scale).ceil() as u32,
            (size.y * scale).ceil() as u32,
        );
        target.size = size;
        target
    })
}
pub fn render_target(w: u32, h: u32) -> RenderTarget {
    RenderTarget {
        texture: with(|s| s.gpu.as_mut().unwrap().target(w, h)),
    }
}
pub struct Camera2D {
    pub render_target: Option<RenderTarget>,
    pub zoom: Vec2,
}
impl Camera2D {
    pub fn from_display_rect(_: Rect) -> Self {
        Self {
            render_target: None,
            zoom: Vec2::ONE,
        }
    }
}
pub fn set_camera(camera: &Camera2D) {
    with(|s| {
        s.saved_commands = Some(std::mem::take(&mut s.commands));
        s.target = camera.render_target.as_ref().map(|t| t.texture.clone());
    });
}
pub fn set_default_camera() {
    with(|s| {
        if let Some(target) = s.target.take() {
            s.gpu
                .as_mut()
                .unwrap()
                .render(&target, &s.commands, s.clear, s.scene_time);
            s.commands = s.saved_commands.take().unwrap_or_default();
        }
    });
}
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    pub position: [f32; 2],
    pub uv: [f32; 2],
    pub color: [f32; 4],
}
impl Vertex {
    pub fn new(x: f32, y: f32, _z: f32, u: f32, v: f32, c: Color) -> Self {
        Self {
            position: [x, y],
            uv: [u, v],
            color: c.array(),
        }
    }
}
pub struct Mesh {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u16>,
    pub texture: Option<Texture2D>,
}
#[derive(Clone)]
pub struct Geometry {
    /// Reusable unit geometry uses instancing; arbitrary meshes stream in order.
    pub shared: bool,
    pub key: u64,
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u16>,
}
impl Geometry {
    fn mesh(vertices: Vec<Vertex>, indices: Vec<u16>) -> Arc<Self> {
        let mut geometry = Self::new(vertices, indices);
        Arc::get_mut(&mut geometry).unwrap().shared = false;
        geometry
    }
    fn new(vertices: Vec<Vertex>, indices: Vec<u16>) -> Arc<Self> {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        bytemuck::cast_slice::<Vertex, u8>(&vertices).hash(&mut h);
        indices.hash(&mut h);
        Arc::new(Self {
            shared: true,
            key: h.finish(),
            vertices,
            indices,
        })
    }
}
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Instance {
    pub origin: [f32; 2],
    pub axis_x: [f32; 2],
    pub axis_y: [f32; 2],
    pub uv_origin: [f32; 2],
    pub uv_x: [f32; 2],
    pub uv_y: [f32; 2],
    pub tint: [f32; 4],
    pub bend: [f32; 4],
}
impl Default for Instance {
    fn default() -> Self {
        Self {
            origin: [0.; 2],
            axis_x: [1., 0.],
            axis_y: [0., 1.],
            uv_origin: [0.; 2],
            uv_x: [1., 0.],
            uv_y: [0., 1.],
            tint: [1.; 4],
            bend: [0.; 4],
        }
    }
}
thread_local! {static QUAD:Arc<Geometry>=Geometry::new(vec![Vertex::new(0.,0.,0.,0.,0.,WHITE),Vertex::new(1.,0.,0.,1.,0.,WHITE),Vertex::new(1.,1.,0.,1.,1.,WHITE),Vertex::new(0.,1.,0.,0.,1.,WHITE)],vec![0,1,2,0,2,3]);
    static GRID:Arc<Geometry> = {
        let (points,indices) = nelinka::drawing::sprites::deform_grid();
        let vertices = points.into_iter().map(|p| Vertex::new(p.x,p.y,0.,p.x,p.y,WHITE)).collect();
        Geometry::new(vertices,indices)
    };
}
thread_local! {
    static TRIANGLE: Arc<Geometry> = Geometry::new(
        vec![Vertex::new(0., 0., 0., 0., 0., WHITE),
             Vertex::new(1., 0., 0., 1., 0., WHITE),
             Vertex::new(0., 1., 0., 0., 1., WHITE)],
        vec![0, 1, 2],
    );
    // Coverage falls linearly from the stroke center to either side. All
    // segments share this strip, including cached terrain replayed at a new zoom.
    static SOFT_LINE: Arc<Geometry> = Geometry::new(
        [-1., 0., 1.].into_iter().flat_map(|y: f32| {
            let c = Color::new(1., 1., 1., 1. - y.abs());
            [Vertex::new(0., y, 0., 0., 0., c), Vertex::new(1., y, 0., 0., 0., c)]
        }).collect(),
        vec![0, 1, 3, 0, 3, 2, 2, 3, 5, 2, 5, 4],
    );
    // A faint, narrow tail and a short bright head give moving rain a tapered trail.
    static STREAK: Arc<Geometry> = {
        let columns = [(0., 0.25, 0.), (0.28, 0.66, 0.48), (0.88, 1., 1.), (1., 0.46, 0.20)];
        let vertices = columns.into_iter().flat_map(|(x, width, alpha)| {
            [-1., 0., 1.].map(|y: f32| Vertex::new(x, y * width, 0., 0., 0.,
                Color::new(1., 1., 1., alpha * (1. - y.abs()))))
        }).collect();
        let mut indices = Vec::new();
        for col in 0..3 {
            for row in 0..2 {
                let i = col * 3 + row;
                indices.extend([i, i + 3, i + 4, i, i + 4, i + 1]);
            }
        }
        Geometry::new(vertices, indices)
    };
}

pub fn draw_instance(texture: &Texture2D, instance: Instance, deform: bool) {
    record_instance(texture, instance, deform, Shader::Art);
}

pub fn draw_puppy(texture: &Texture2D, mut instance: Instance, pose: usize) {
    // The puppy fragment entry uses this per-instance channel for the pose index.
    instance.tint[0] = pose as f32;
    record_instance(texture, instance, true, Shader::Puppy);
}

fn record_instance(texture: &Texture2D, instance: Instance, deform: bool, shader: Shader) {
    let geometry = if deform {
        GRID.with(Clone::clone)
    } else {
        QUAD.with(Clone::clone)
    };
    with(|s| {
        s.commands.push(Command {
            geometry,
            texture: texture.id,
            instance,
            water: None,
            shader,
        })
    });
}
/// Cache commands in world coordinates, then apply the camera on the GPU.
pub fn capture(f: impl FnOnce()) -> Vec<Command> {
    let saved = with(|s| std::mem::take(&mut s.commands));
    f();
    with(|s| std::mem::replace(&mut s.commands, saved))
}
pub fn replay(commands: &[Command], zoom: f32, offset: Vec2) {
    with(|s| {
        s.commands.extend(commands.iter().cloned().map(|mut c| {
            for a in [&mut c.instance.axis_x, &mut c.instance.axis_y] {
                a[0] *= zoom;
                a[1] *= zoom;
            }
            c.instance.origin[0] = c.instance.origin[0] * zoom + offset.x;
            c.instance.origin[1] = c.instance.origin[1] * zoom + offset.y;
            c.instance.bend[0] *= zoom;
            c.instance.bend[1] *= zoom;
            c.instance.bend[2] *= zoom;
            c
        }))
    });
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Shader {
    Art,
    Light,
    Puppy,
}

#[derive(Clone)]
pub struct Command {
    pub geometry: Arc<Geometry>,
    pub texture: usize,
    pub instance: Instance,
    pub water: Option<[f32; 32]>,
    pub shader: Shader,
}
pub struct State {
    pub ctx: egui::Context,
    pub gpu: Option<gpu::Gpu>,
    pub commands: Vec<Command>,
    saved_commands: Option<Vec<Command>>,
    target: Option<Texture2D>,
    pub clear: Color,
    pub time: f64,
    pub scene_time: f32,
    pub dt: f32,
    pub size: Vec2,
    pub quit: bool,
    pub input: egui::InputState,
    pub font: Option<fontdue::Font>,
    pub glyphs: HashMap<(char, u16), (Texture2D, Rect, fontdue::Metrics)>,
}
thread_local! {static STATE:RefCell<Option<State>>=const{RefCell::new(None)};}
pub fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    STATE.with(|s| f(s.borrow_mut().as_mut().expect("platform initialized")))
}
pub fn initialize(ctx: egui::Context, gpu: gpu::Gpu) {
    STATE.with(|s| {
        *s.borrow_mut() = Some(State {
            input: ctx.input(Clone::clone),
            ctx,
            gpu: Some(gpu),
            commands: vec![],
            saved_commands: None,
            target: None,
            clear: WHITE,
            time: 0.,
            scene_time: 0.,
            dt: 0.,
            size: vec2(1440., 900.),
            quit: false,
            font: None,
            glyphs: HashMap::new(),
        })
    });
}
pub fn begin(ctx: &egui::Context) {
    with(|s| {
        s.gpu.as_mut().unwrap().begin_frame();
        s.ctx = ctx.clone();
        s.input = ctx.input(Clone::clone);
        #[cfg(not(target_arch = "wasm32"))]
        if s.input.pointer.any_pressed() {
            eprintln!(
                "Pointer {:?}, scale {}",
                s.input.pointer.latest_pos(),
                ctx.pixels_per_point()
            );
        }
        s.time = s.input.time;
        s.dt = s.input.stable_dt.min(0.1);
        let r = ctx.content_rect();
        s.size = vec2(r.width(), r.height());
        s.commands.clear();
    });
}
pub fn finish(target: &Texture2D) {
    with(|s| {
        s.gpu
            .as_mut()
            .unwrap()
            .render(target, &s.commands, s.clear, s.scene_time);
        s.gpu.as_mut().unwrap().finish_frame();
    });
}
pub fn clear_background(c: Color) {
    with(|s| s.clear = c);
}
pub fn draw_mesh(mesh: &Mesh) {
    let command = mesh_command(mesh);
    with(|s| s.commands.push(command));
}

fn mesh_command(mesh: &Mesh) -> Command {
    let mut instance = Instance::default();
    let geometry = if mesh.vertices.len() == 3
        && mesh.indices == [0, 1, 2]
        && mesh
            .vertices
            .iter()
            .all(|v| v.color == mesh.vertices[0].color)
    {
        // Moving/clipped cave relief used to create a new pair of GPU buffers
        // for each screen-space triangle every frame. Keep geometry shared;
        // both arbitrary triangle positions and UVs are affine attributes.
        let v = &mesh.vertices;
        let p = Vec2::from(v[0].position);
        let uv = Vec2::from(v[0].uv);
        instance = Instance {
            origin: p.to_array(),
            axis_x: (Vec2::from(v[1].position) - p).to_array(),
            axis_y: (Vec2::from(v[2].position) - p).to_array(),
            uv_origin: uv.to_array(),
            uv_x: (Vec2::from(v[1].uv) - uv).to_array(),
            uv_y: (Vec2::from(v[2].uv) - uv).to_array(),
            tint: v[0].color,
            ..Default::default()
        };
        TRIANGLE.with(Clone::clone)
    } else if mesh.vertices.len() == 4
        && mesh.indices == [0, 1, 2, 0, 2, 3]
        && mesh
            .vertices
            .iter()
            .all(|v| v.color == mesh.vertices[0].color)
    {
        let v = &mesh.vertices;
        let p = Vec2::from(v[0].position);
        let ax = Vec2::from(v[1].position) - p;
        let ay = Vec2::from(v[3].position) - p;
        let uv = Vec2::from(v[0].uv);
        let ux = Vec2::from(v[1].uv) - uv;
        let uy = Vec2::from(v[3].uv) - uv;
        if (p + ax + ay - Vec2::from(v[2].position)).length_squared() < 0.001
            && (uv + ux + uy - Vec2::from(v[2].uv)).length_squared() < 0.000001
        {
            instance = Instance {
                origin: p.to_array(),
                axis_x: ax.to_array(),
                axis_y: ay.to_array(),
                uv_origin: uv.to_array(),
                uv_x: ux.to_array(),
                uv_y: uy.to_array(),
                tint: v[0].color,
                ..Default::default()
            };
            QUAD.with(Clone::clone)
        } else {
            Geometry::mesh(mesh.vertices.clone(), mesh.indices.clone())
        }
    } else {
        Geometry::mesh(mesh.vertices.clone(), mesh.indices.clone())
    };
    Command {
        geometry,
        texture: mesh.texture.as_ref().map_or(0, |t| t.id),
        instance,
        water: None,
        shader: Shader::Art,
    }
}

pub fn draw_water(mesh: &Mesh, uniforms: [f32; 32]) {
    draw_mesh(mesh);
    with(|s| s.commands.last_mut().unwrap().water = Some(uniforms));
}
#[derive(Default)]
pub struct DrawTextureParams {
    pub dest_size: Option<Vec2>,
    pub source: Option<Rect>,
    pub rotation: f32,
    pub flip_x: bool,
    pub flip_y: bool,
    pub pivot: Option<Vec2>,
}
pub fn draw_texture_ex(t: &Texture2D, x: f32, y: f32, color: Color, p: DrawTextureParams) {
    let source = p.source.unwrap_or(Rect::new(0., 0., t.width(), t.height()));
    let size = p.dest_size.unwrap_or(source.size());
    let pivot = p.pivot.unwrap_or(vec2(x, y) + size * 0.5);
    let rotation = glam::Mat2::from_angle(p.rotation);
    let origin = pivot + rotation * (vec2(x, y) - pivot);
    let flip = vec2(
        if p.flip_x { -1. } else { 1. },
        if p.flip_y { -1. } else { 1. },
    );
    let uv_origin = (source.point() + source.size() * (Vec2::ONE - flip) * 0.5) / t.size;
    draw_instance(
        t,
        Instance {
            origin: origin.to_array(),
            axis_x: (rotation * vec2(size.x, 0.)).to_array(),
            axis_y: (rotation * vec2(0., size.y)).to_array(),
            uv_origin: uv_origin.to_array(),
            uv_x: [source.w / t.width() * flip.x, 0.],
            uv_y: [0., source.h / t.height() * flip.y],
            tint: color.array(),
            ..Default::default()
        },
        false,
    );
}

pub fn draw_rectangle(x: f32, y: f32, w: f32, h: f32, c: Color) {
    draw_mesh(&Mesh {
        vertices: vec![
            Vertex::new(x, y, 0., 0., 0., c),
            Vertex::new(x + w, y, 0., 1., 0., c),
            Vertex::new(x + w, y + h, 0., 1., 1., c),
            Vertex::new(x, y + h, 0., 0., 1., c),
        ],
        indices: vec![0, 1, 2, 0, 2, 3],
        texture: None,
    });
}
pub fn draw_triangle(a: Vec2, b: Vec2, c: Vec2, color: Color) {
    draw_mesh(&Mesh {
        vertices: [a, b, c]
            .map(|p| Vertex::new(p.x, p.y, 0., 0., 0., color))
            .to_vec(),
        indices: vec![0, 1, 2],
        texture: None,
    });
}
pub fn draw_line(x: f32, y: f32, x2: f32, y2: f32, w: f32, c: Color) {
    let a = vec2(x, y);
    let b = vec2(x2, y2);
    let n = (b - a).normalize_or_zero().perp() * w * 0.5;
    draw_mesh(&Mesh {
        vertices: [a + n, b + n, b - n, a - n]
            .map(|p| Vertex::new(p.x, p.y, 0., 0., 0., c))
            .to_vec(),
        indices: vec![0, 1, 2, 0, 2, 3],
        texture: None,
    });
}
pub fn draw_soft_line(a: Vec2, b: Vec2, width: f32, color: Color) {
    stroke(SOFT_LINE.with(Clone::clone), a, b, width, color);
}
pub fn draw_streak(a: Vec2, b: Vec2, width: f32, color: Color) {
    stroke(STREAK.with(Clone::clone), a, b, width, color);
}
fn stroke(geometry: Arc<Geometry>, a: Vec2, b: Vec2, width: f32, color: Color) {
    let axis = b - a;
    with(|s| {
        s.commands.push(Command {
            geometry,
            texture: 0,
            instance: Instance {
                origin: a.to_array(),
                axis_x: axis.to_array(),
                axis_y: (axis.normalize_or_zero().perp() * width).to_array(),
                tint: color.array(),
                ..Default::default()
            },
            water: None,
            shader: Shader::Art,
        })
    });
}
pub fn draw_rectangle_lines(x: f32, y: f32, w: f32, h: f32, t: f32, c: Color) {
    draw_line(x, y, x + w, y, t, c);
    draw_line(x + w, y, x + w, y + h, t, c);
    draw_line(x + w, y + h, x, y + h, t, c);
    draw_line(x, y + h, x, y, t, c);
}
thread_local! {static ELLIPSE:Arc<Geometry>={let mut vertices=vec![Vertex::new(0.,0.,0.,0.,0.,WHITE)];for i in 0..32{let a=i as f32*std::f32::consts::TAU/32.;vertices.push(Vertex::new(a.cos(),a.sin(),0.,0.,0.,WHITE));}Geometry::new(vertices,(0..32).flat_map(|i|[0,i+1,(i+1)%32+1]).collect())};}
pub fn draw_ellipse(x: f32, y: f32, rx: f32, ry: f32, rotation: f32, c: Color) {
    let angle = rotation.to_radians();
    let axis = vec2(angle.cos(), angle.sin());
    let instance = Instance {
        origin: [x, y],
        axis_x: (axis * rx).to_array(),
        axis_y: (axis.perp() * ry).to_array(),
        tint: c.array(),
        ..Default::default()
    };
    with(|s| {
        s.commands.push(Command {
            geometry: ELLIPSE.with(Clone::clone),
            texture: 0,
            instance,
            water: None,
            shader: Shader::Art,
        })
    });
}

pub fn draw_circle(x: f32, y: f32, r: f32, c: Color) {
    draw_ellipse(x, y, r, r, 0., c);
}
pub fn draw_circle_lines(x: f32, y: f32, r: f32, t: f32, c: Color) {
    for i in 0..32 {
        let a = i as f32 * std::f32::consts::TAU / 32.;
        let b = (i + 1) as f32 * std::f32::consts::TAU / 32.;
        draw_line(
            x + a.cos() * r,
            y + a.sin() * r,
            x + b.cos() * r,
            y + b.sin() * r,
            t,
            c,
        );
    }
}
pub struct Font;
impl Font {
    pub fn ascii_character_list() -> Vec<char> {
        (' '..='~').collect()
    }
    pub fn populate_font_cache(&self, _: &[char], _: u16) {}
}
pub fn load_ttf_font_from_bytes(bytes: &[u8]) -> Result<Font, &'static str> {
    let f = fontdue::Font::from_bytes(bytes, fontdue::FontSettings::default())?;
    with(|s| s.font = Some(f));
    Ok(Font)
}
pub struct TextParams<'a> {
    pub font: Option<&'a Font>,
    pub font_size: u16,
    pub font_scale: f32,
    pub color: Color,
}
impl Default for TextParams<'_> {
    fn default() -> Self {
        Self {
            font: None,
            font_size: 24,
            font_scale: 1.,
            color: WHITE,
        }
    }
}
pub fn draw_text(text: &str, x: f32, y: f32, size: f32, color: Color) {
    draw_text_ex(
        text,
        x,
        y,
        TextParams {
            font_size: 24,
            font_scale: size / 24.,
            color,
            ..Default::default()
        },
    );
}
pub fn draw_text_ex(text: &str, mut x: f32, y: f32, mut p: TextParams<'_>) {
    let _ = p.font;
    let density = screen_dpi_scale().max(1.);
    p.font_size = (p.font_size as f32 * density).ceil() as u16;
    p.font_scale /= density;
    for ch in text.chars() {
        let (t, source, m) = with(|s| {
            s.glyphs
                .entry((ch, p.font_size))
                .or_insert_with(|| {
                    let (m, bits) = s.font.as_ref().unwrap().rasterize(ch, p.font_size as f32);
                    let data: Vec<u8> = bits.iter().flat_map(|a| [255, 255, 255, *a]).collect();
                    let (t, source) = s.gpu.as_mut().unwrap().glyph_texture(
                        m.width.max(1) as u32,
                        m.height.max(1) as u32,
                        if data.is_empty() { &[0; 4] } else { &data },
                    );
                    (t, source, m)
                })
                .clone()
        });
        if m.width > 0 {
            draw_texture_ex(
                &t,
                x + m.xmin as f32 * p.font_scale,
                y - (m.height as f32 + m.ymin as f32) * p.font_scale,
                p.color,
                DrawTextureParams {
                    dest_size: Some(source.size() * p.font_scale),
                    source: Some(source),
                    ..Default::default()
                },
            );
        }
        x += m.advance_width * p.font_scale;
    }
}
pub fn screen_width() -> f32 {
    with(|s| s.size.x)
}
pub fn screen_height() -> f32 {
    with(|s| s.size.y)
}
pub fn screen_dpi_scale() -> f32 {
    with(|s| s.ctx.pixels_per_point())
}
pub fn get_time() -> f64 {
    with(|s| s.time)
}
pub fn get_frame_time() -> f32 {
    with(|s| s.dt)
}
pub fn mouse_position() -> (f32, f32) {
    with(|s| {
        s.input
            .pointer
            .latest_pos()
            .map_or((-1., -1.), |p| (p.x, p.y))
    })
}
pub fn mouse_wheel() -> (f32, f32) {
    with(|s| {
        let delta = s
            .input
            .events
            .iter()
            .filter_map(|event| {
                if let egui::Event::MouseWheel { delta, unit, .. } = event {
                    Some(wheel_steps(*delta, *unit))
                } else {
                    None
                }
            })
            .fold(egui::Vec2::ZERO, |a, b| a + b);
        (delta.x.clamp(-3., 3.), delta.y.clamp(-3., 3.))
    })
}

fn wheel_steps(delta: egui::Vec2, unit: egui::MouseWheelUnit) -> egui::Vec2 {
    delta
        * match unit {
            egui::MouseWheelUnit::Point => 0.01,
            egui::MouseWheelUnit::Line => 1.,
            egui::MouseWheelUnit::Page => 3.,
        }
}

#[derive(Clone, Copy)]
pub enum MouseButton {
    Left,
    Middle,
    Right,
}
impl MouseButton {
    fn egui(self) -> egui::PointerButton {
        match self {
            Self::Left => egui::PointerButton::Primary,
            Self::Middle => egui::PointerButton::Middle,
            Self::Right => egui::PointerButton::Secondary,
        }
    }
}
pub fn is_mouse_button_down(b: MouseButton) -> bool {
    with(|s| s.input.pointer.button_down(b.egui()))
}
pub fn is_mouse_button_pressed(b: MouseButton) -> bool {
    with(|s| s.input.pointer.button_pressed(b.egui()))
}
pub fn is_mouse_button_released(b: MouseButton) -> bool {
    with(|s| s.input.pointer.button_released(b.egui()))
}
#[derive(Clone, Copy)]
pub enum KeyCode {
    A,
    B,
    C,
    D,
    E,
    G,
    M,
    N,
    O,
    P,
    R,
    S,
    V,
    W,
    Y,
    Z,
    Backspace,
    Delete,
    Down,
    Escape,
    F3,
    F5,
    F6,
    Left,
    LeftBracket,
    LeftControl,
    LeftShift,
    LeftSuper,
    #[cfg(not(target_arch = "wasm32"))]
    PageDown,
    #[cfg(not(target_arch = "wasm32"))]
    PageUp,
    Right,
    RightBracket,
    RightControl,
    RightShift,
    Space,
    Tab,
    Up,
}
impl KeyCode {
    fn egui(self) -> Option<egui::Key> {
        use KeyCode::*;
        Some(match self {
            A => egui::Key::A,
            B => egui::Key::B,
            C => egui::Key::C,
            D => egui::Key::D,
            E => egui::Key::E,
            G => egui::Key::G,
            M => egui::Key::M,
            N => egui::Key::N,
            O => egui::Key::O,
            P => egui::Key::P,
            R => egui::Key::R,
            S => egui::Key::S,
            V => egui::Key::V,
            W => egui::Key::W,
            Y => egui::Key::Y,
            Z => egui::Key::Z,
            Backspace => egui::Key::Backspace,
            Delete => egui::Key::Delete,
            Down => egui::Key::ArrowDown,
            Up => egui::Key::ArrowUp,
            Left => egui::Key::ArrowLeft,
            Right => egui::Key::ArrowRight,
            Escape => egui::Key::Escape,
            F3 => egui::Key::F3,
            F5 => egui::Key::F5,
            F6 => egui::Key::F6,
            LeftBracket => egui::Key::OpenBracket,
            RightBracket => egui::Key::CloseBracket,
            #[cfg(not(target_arch = "wasm32"))]
            PageDown => egui::Key::PageDown,
            #[cfg(not(target_arch = "wasm32"))]
            PageUp => egui::Key::PageUp,
            Space => egui::Key::Space,
            Tab => egui::Key::Tab,
            _ => return None,
        })
    }
}
pub fn is_key_down(k: KeyCode) -> bool {
    with(|s| match k {
        KeyCode::LeftControl | KeyCode::RightControl => s.input.modifiers.ctrl,
        KeyCode::LeftShift | KeyCode::RightShift => s.input.modifiers.shift,
        KeyCode::LeftSuper => s.input.modifiers.mac_cmd,
        _ => k.egui().is_some_and(|k| s.input.key_down(k)),
    })
}
pub fn is_key_pressed(k: KeyCode) -> bool {
    with(|s| {
        k.egui().is_some_and(|expected|s.input.events.iter().any(|event| {
        matches!(event,egui::Event::Key{key,physical_key,pressed:true,..} if matches_key(*key,*physical_key,expected))
    }))
    })
}
#[cfg(not(target_arch = "wasm32"))]
pub fn prevent_quit() {}
#[cfg(not(target_arch = "wasm32"))]
pub fn is_quit_requested() -> bool {
    with(|s| s.input.viewport().close_requested())
}
pub mod ui {
    pub use eframe::egui;
}

pub fn scene_time(time: f32) {
    with(|s| s.scene_time = time);
}

fn matches_key(logical: egui::Key, physical: Option<egui::Key>, expected: egui::Key) -> bool {
    physical.unwrap_or(logical) == expected
        || matches!(
            (logical, expected),
            (egui::Key::OpenCurlyBracket, egui::Key::OpenBracket)
                | (egui::Key::CloseCurlyBracket, egui::Key::CloseBracket)
        )
}
/// Rasterize the union of projected silhouettes, then soften it into a light.
pub fn resolve_light(mask: &Texture2D, target: &Texture2D, shadows: &[Command]) {
    let command = Command {
        geometry: QUAD.with(Clone::clone),
        texture: mask.id,
        instance: Instance {
            axis_x: [target.width(), 0.],
            axis_y: [0., target.height()],
            ..Default::default()
        },
        water: None,
        shader: Shader::Light,
    };
    with(|s| {
        s.gpu
            .as_mut()
            .unwrap()
            .resolve_light(mask, target, shadows, command)
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn moving_triangles_reuse_geometry_and_preserve_interpolation() {
        let mut mesh = Mesh {
            vertices: vec![
                Vertex::new(13., 7., 0., 0.2, 0.8, Color::new(0.4, 0.6, 0.7, 0.3)),
                Vertex::new(-4., 29., 0., 0.9, 0.1, Color::new(0.4, 0.6, 0.7, 0.3)),
                Vertex::new(37., 41., 0., 0.4, 0.6, Color::new(0.4, 0.6, 0.7, 0.3)),
            ],
            indices: vec![0, 1, 2],
            texture: None,
        };
        let original = mesh_command(&mesh);
        for frame in 0..300 {
            for v in &mut mesh.vertices {
                v.position[0] += 0.125;
                v.position[1] -= 0.25;
            }
            let c = mesh_command(&mesh);
            assert!(Arc::ptr_eq(&original.geometry, &c.geometry));
            for weights in [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.], [0.2, 0.3, 0.5]] {
                let expected_p: Vec2 = mesh
                    .vertices
                    .iter()
                    .zip(weights)
                    .map(|(v, w)| Vec2::from(v.position) * w)
                    .sum();
                let expected_uv: Vec2 = mesh
                    .vertices
                    .iter()
                    .zip(weights)
                    .map(|(v, w)| Vec2::from(v.uv) * w)
                    .sum();
                let p = Vec2::from(c.instance.origin)
                    + Vec2::from(c.instance.axis_x) * weights[1]
                    + Vec2::from(c.instance.axis_y) * weights[2];
                let uv = Vec2::from(c.instance.uv_origin)
                    + Vec2::from(c.instance.uv_x) * weights[1]
                    + Vec2::from(c.instance.uv_y) * weights[2];
                assert!((p - expected_p).length() < 0.0001, "frame {frame}");
                assert!((uv - expected_uv).length() < 0.0001);
                assert_eq!(c.instance.tint, mesh.vertices[0].color);
            }
        }
        mesh.vertices[1].color[3] = 0.;
        let gradient = mesh_command(&mesh);
        assert_ne!(gradient.geometry.key, original.geometry.key);
        assert_eq!(gradient.geometry.vertices[1].color[3], 0.);
    }

    #[test]
    fn shifted_layer_shortcuts_keep_the_physical_bracket() {
        assert!(matches_key(
            egui::Key::CloseCurlyBracket,
            Some(egui::Key::CloseBracket),
            egui::Key::CloseBracket
        ));
        assert!(matches_key(
            egui::Key::OpenCurlyBracket,
            None,
            egui::Key::OpenBracket
        ));
        assert!(!matches_key(
            egui::Key::CloseCurlyBracket,
            Some(egui::Key::CloseBracket),
            egui::Key::OpenBracket
        ));
    }
}

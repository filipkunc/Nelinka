//! Backend-independent drawing commands. Recording never accesses a GPU or window.
//!
//! Lists retain allocation on clear and only merge adjacent compatible draws:
//! translucent artwork must keep its authored painter's order.
pub mod contacts;
pub mod playback;
pub mod sprites;
pub mod terrain;

use glam::Vec2;
use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum Texture {
    Terrain,
    Plants,
    PuppyParts,
    Treat,
    Home,
    Background,
    White,
}

impl Texture {
    pub const COUNT: usize = 7;
}

/// Scene order shared by retained and changing draws. The i64 sentinels stay
/// outside every valid authored i32 layer, including its extreme values.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Order(pub i64, pub u8);
impl Order {
    pub const BACKGROUND: Self = Self(i64::MIN, 0);
    pub const OVERLAY: Self = Self(i64::MAX, 0);
    pub fn authored(item: crate::draw_order::DrawItem, level: &crate::document::Level) -> Self {
        let (layer, pass) = item.sort_key(level);
        Self(i64::from(layer), pass)
    }
}

#[derive(Clone, Copy)]
pub struct View {
    pub center: Vec2,
    pub size: Vec2,
    pub zoom: f32,
    pub time: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quad {
    Solid,
    /// Alpha is one at the top edge and zero at the bottom edge.
    Fade,
    /// Persistent 8 x 3 grid for the puppy's cosmetic landing bend.
    Puppy,
    Shadow,
}

/// Affine placement of a shared unit quad. UV coordinates are independent of
/// placement, so an atlas can repeat without tessellating the authored polygon.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Instance {
    pub origin: Vec2,
    pub axis_x: Vec2,
    pub axis_y: Vec2,
    pub uv_origin: Vec2,
    pub uv_x: Vec2,
    pub uv_y: Vec2,
    /// Normalized atlas [x, y, width, height], including the half-pixel inset.
    pub region: [f32; 4],
    pub tint: [f32; 4],
    pub mirrored_repeat: bool,
    /// Cosmetic displacement along axis_x, strongest at the top of the quad.
    pub sway_amplitude: f32,
    pub sway_phase: f32,
    pub bend: f32,
}

impl Default for Instance {
    fn default() -> Self {
        Self {
            origin: Vec2::ZERO,
            axis_x: Vec2::X,
            axis_y: Vec2::Y,
            uv_origin: Vec2::ZERO,
            uv_x: Vec2::X,
            uv_y: Vec2::Y,
            region: [0., 0., 1., 1.],
            tint: [1.; 4],
            mirrored_repeat: false,
            sway_amplitude: 0.,
            sway_phase: 0.,
            bend: 0.,
        }
    }
}

impl Instance {
    pub fn position(&self, unit: Vec2) -> Vec2 {
        self.origin + self.axis_x * unit.x + self.axis_y * unit.y
    }
    pub fn uv(&self, unit: Vec2) -> Vec2 {
        self.uv_origin + self.uv_x * unit.x + self.uv_y * unit.y
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Batch {
    pub order: Order,
    pub texture: Texture,
    pub quad: Quad,
    pub instances: Range<u32>,
}

#[derive(Default)]
pub struct DrawList {
    order: Order,
    instances: Vec<Instance>,
    batches: Vec<Batch>,
}

impl DrawList {
    pub fn clear(&mut self) {
        self.order = Order::default();
        self.instances.clear();
        self.batches.clear();
    }

    /// Set ordering metadata without reordering recorded commands. Scene lists
    /// supplied to a backend's static/dynamic merge must be recorded in order.
    pub fn set_order(&mut self, order: Order) {
        self.order = order;
    }

    pub fn quad(&mut self, texture: Texture, quad: Quad, instance: Instance) {
        let index = u32::try_from(self.instances.len()).expect("Draw list exceeds u32 instances");
        self.instances.push(instance);
        if let Some(last) = self.batches.last_mut()
            && last.texture == texture
            && last.quad == quad
            && last.order == self.order
        {
            last.instances.end = index + 1;
        } else {
            self.batches.push(Batch {
                order: self.order,
                texture,
                quad,
                instances: index..index + 1,
            });
        }
    }

    pub fn instances(&self) -> &[Instance] {
        &self.instances
    }

    pub fn batches(&self) -> &[Batch] {
        &self.batches
    }
}

//! Authored objects and their shared physical/visual geometry. No graphics dependency.
use crate::{
    document::{Material, Surface},
    geometry::Polygon,
};
use glam::{Vec2, vec2};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ObjectKind {
    Hedgehog,
    Frog,
    Bee,
    Mushroom,
    MovingLog,
    SinkingStone,
    LeafLift,
    FlowerBridge,
    Duckling,
    Key,
    Gate,
    Secret,
    Checkpoint,
    Sign,
    Water,
    Stone,
    Waterfall,
    CaveBackdrop,
    MineLamp,
    CaveEdge,
    HangingVines,
    LooseRock,
    GrassTuft,
    DuckTrack,
    LeafShelter,
}
impl ObjectKind {
    pub const ALL: [Self; 25] = [
        Self::Hedgehog,
        Self::Frog,
        Self::Bee,
        Self::Mushroom,
        Self::MovingLog,
        Self::SinkingStone,
        Self::LeafLift,
        Self::FlowerBridge,
        Self::Duckling,
        Self::Key,
        Self::Gate,
        Self::Secret,
        Self::Checkpoint,
        Self::Sign,
        Self::Water,
        Self::Stone,
        Self::Waterfall,
        Self::CaveBackdrop,
        Self::MineLamp,
        Self::CaveEdge,
        Self::HangingVines,
        Self::LooseRock,
        Self::GrassTuft,
        Self::DuckTrack,
        Self::LeafShelter,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Self::Hedgehog => "Hedgehog",
            Self::Frog => "Frog",
            Self::Bee => "Bee",
            Self::Mushroom => "Mushroom",
            Self::MovingLog => "Moving log",
            Self::SinkingStone => "Sinking stone",
            Self::LeafLift => "Leaf lift",
            Self::FlowerBridge => "Flower bridge",
            Self::Duckling => "Duckling",
            Self::Key => "Key",
            Self::Gate => "Gate",
            Self::Secret => "Secret",
            Self::Checkpoint => "Checkpoint",
            Self::Sign => "Sign",
            Self::Water => "Water",
            Self::Stone => "Stone",
            Self::Waterfall => "Waterfall",
            Self::CaveBackdrop => "Cave backdrop",
            Self::MineLamp => "Mine lamp",
            Self::CaveEdge => "Cave rock edge",
            Self::HangingVines => "Hanging vines",
            Self::LooseRock => "Loose rock",
            Self::GrassTuft => "Grass tuft",
            Self::DuckTrack => "Duck track",
            Self::LeafShelter => "Leaf shelter",
        }
    }
    pub fn cave_detail(self) -> bool {
        matches!(
            self,
            Self::CaveEdge | Self::HangingVines | Self::LooseRock | Self::GrassTuft
        )
    }
    pub fn background(self) -> bool {
        self == Self::CaveBackdrop || self.cave_detail()
    }
    pub fn enemy(self) -> bool {
        matches!(self, Self::Hedgehog | Self::Frog | Self::Bee)
    }
    pub fn platform(self) -> bool {
        matches!(
            self,
            Self::Mushroom
                | Self::MovingLog
                | Self::SinkingStone
                | Self::LeafLift
                | Self::Stone
                | Self::FlowerBridge
        )
    }
    pub fn sleep_duration(self) -> f32 {
        match self {
            Self::Frog => 2.2,
            Self::Bee => 1.6,
            _ => 4.,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ObjectHandle {
    Left,
    Right,
    Depth,
    Corner,
    Travel,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Object {
    pub id: u32,
    pub kind: ObjectKind,
    /// Top center for platforms, gates and water; feet for enemies/flags/signs;
    /// center for pickups and the flower bell.
    pub position: Vec2,
    pub size: Vec2,
    /// Patrol half-range, log amplitude, lift travel, or flower step spacing.
    pub travel: Vec2,
    pub period: f32,
    pub speed: f32,
    pub text: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub flip_x: bool,
}
impl Object {
    pub fn new(id: u32, kind: ObjectKind, position: Vec2) -> Self {
        use ObjectKind::*;
        let (size, travel, speed) = match kind {
            Hedgehog => (vec2(44., 29.), vec2(80., 0.), 46.),
            Frog => (vec2(44., 29.), vec2(80., 0.), 130.),
            Bee => (vec2(36., 28.), vec2(80., 0.), 85.),
            Mushroom => (vec2(90., 24.), Vec2::ZERO, 0.),
            MovingLog => (vec2(150., 48.), vec2(70., 0.), 0.),
            LeafLift => (vec2(165., 18.), vec2(0., -288.), 0.),
            SinkingStone | Stone => (vec2(125., 24.), Vec2::ZERO, 0.),
            FlowerBridge => (vec2(110., 18.), vec2(160., -24.), 0.),
            Gate => (vec2(42., 180.), Vec2::ZERO, 0.),
            Water => (vec2(320., 160.), Vec2::ZERO, 0.),
            MineLamp => (vec2(40., 100.), Vec2::ZERO, 0.),
            CaveBackdrop => (vec2(640., 400.), Vec2::ZERO, 0.),
            CaveEdge => (vec2(128., 400.), Vec2::ZERO, 0.),
            HangingVines => (vec2(76.5, 240.), Vec2::ZERO, 0.),
            LooseRock => (vec2(32., 20.), Vec2::ZERO, 0.),
            GrassTuft => (vec2(36., 36. * 198. / 484.), Vec2::ZERO, 0.),
            LeafShelter => (vec2(152., 72.), Vec2::ZERO, 0.),
            DuckTrack => (vec2(18., 11.), Vec2::ZERO, 0.),
            Waterfall => (vec2(96., 240.), Vec2::ZERO, 0.),
            Sign => (vec2(110., 65.), Vec2::ZERO, 0.),
            Checkpoint => (vec2(32., 75.), Vec2::ZERO, 0.),
            _ => (vec2(30., 30.), Vec2::ZERO, 0.),
        };
        Self {
            id,
            kind,
            position,
            size,
            travel,
            period: 6.5,
            speed,
            flip_x: false,
            text: if kind == Sign {
                "E: bark / Space: jump".into()
            } else {
                String::new()
            },
        }
    }
    /// Editing handles share the authored collision dimensions.
    pub fn handles(&self) -> Vec<(ObjectHandle, Vec2)> {
        use ObjectHandle::*;
        let mut handles = vec![];
        if self.kind.cave_detail()
            || (self.kind.platform() && self.kind != ObjectKind::FlowerBridge)
            || matches!(
                self.kind,
                ObjectKind::Water
                    | ObjectKind::Waterfall
                    | ObjectKind::Gate
                    | ObjectKind::CaveBackdrop
                    | ObjectKind::LeafShelter
            )
        {
            let (lo, hi) = self.bounds_at(self.position);
            handles.extend([
                (Left, lo),
                (Right, vec2(hi.x, lo.y)),
                (Depth, vec2(self.position.x, hi.y)),
                (Corner, hi),
            ]);
        }
        if matches!(
            self.kind,
            ObjectKind::LeafLift | ObjectKind::MovingLog | ObjectKind::FlowerBridge
        ) {
            handles.push((Travel, self.position + self.travel));
        }
        handles
    }
    pub fn bounds_at(&self, position: Vec2) -> (Vec2, Vec2) {
        use ObjectKind::*;
        let origin = match self.kind {
            Hedgehog | Frog | Bee | Checkpoint | Sign => {
                position - vec2(self.size.x * 0.5, self.size.y)
            }
            CaveEdge | HangingVines | LooseRock | GrassTuft | MineLamp | CaveBackdrop | Gate
            | LeafShelter | Water | Waterfall | Mushroom | MovingLog | SinkingStone | LeafLift
            | Stone => position - vec2(self.size.x * 0.5, 0.),
            _ => position - self.size * 0.5,
        };
        (origin, origin + self.size)
    }
    pub fn platform_positions(&self, position: Vec2) -> Vec<Vec2> {
        if self.kind == ObjectKind::FlowerBridge {
            (0..3)
                .map(|i| position + vec2(100., 50.) + self.travel * i as f32)
                .collect()
        } else if self.kind.platform() {
            vec![position]
        } else {
            vec![]
        }
    }
    pub fn platform_polygon(&self, position: Vec2) -> Polygon {
        Polygon::from_surface(&Surface {
            id: self.id,
            a: position - vec2(self.size.x * 0.5, 0.),
            b: position + vec2(self.size.x * 0.5, 0.),
            depth: self.size.y,
            material: Material::Wood,
            one_way: true,
        })
    }
    pub fn contains(&self, point: Vec2, tolerance: f32) -> bool {
        let (lo, hi) = self.bounds_at(self.position);
        let inside = |lo: Vec2, hi: Vec2| {
            point.cmpge(lo - Vec2::splat(tolerance)).all()
                && point.cmple(hi + Vec2::splat(tolerance)).all()
        };
        inside(lo, hi)
            || (self.kind == ObjectKind::FlowerBridge
                && self.platform_positions(self.position).iter().any(|p| {
                    let (lo, hi) = self.platform_polygon(*p).bounds();
                    inside(lo, hi)
                }))
    }
    pub fn validate(&self) -> bool {
        let point = |p: Vec2| p.is_finite() && p.abs().max_element() <= 100_000.;
        let (lo, hi) = self.bounds_at(self.position);
        point(lo)
            && point(hi)
            && self.size.is_finite()
            && self.size.cmpge(Vec2::splat(8.)).all()
            && self.size.cmple(Vec2::splat(2048.)).all()
            && self.travel.is_finite()
            && self.travel.abs().max_element() <= 2048.
            && point(self.position - self.travel)
            && point(self.position + self.travel)
            && self.period.is_finite()
            && (1.0..=60.).contains(&self.period)
            && self.speed.is_finite()
            && (0.0..=400.).contains(&self.speed)
            && self.text.len() <= 160
            && self.platform_positions(self.position).iter().all(|p| {
                let (lo, hi) = self.platform_polygon(*p).bounds();
                point(lo) && point(hi)
            })
    }
}

pub const SINK_CYCLE: f32 = 5.4;
pub fn sinking_offset(age: f32) -> f32 {
    if !(0.9..SINK_CYCLE).contains(&age) {
        0.
    } else if age < 2.7 {
        (age - 0.9) / 1.8 * 150.
    } else if age < 4.2 {
        150.
    } else {
        (SINK_CYCLE - age) / 1.2 * 150.
    }
}

#[derive(Clone, Debug)]
pub struct ObjectState {
    pub position: Vec2,
    pub previous: Vec2,
    pub direction: f32,
    pub asleep: f32,
    pub velocity_y: f32,
    /// Frog: 0 waiting, 1 crouching, 2 hopping.
    pub phase: u8,
    pub timer: f32,
    pub clock: f32,
    /// Actual travel along the ground for cosmetic footfall animation.
    pub gait_distance: f32,
    pub previous_gait_distance: f32,
    pub grounded: bool,
    pub ground_angle: f32,
    pub previous_ground_angle: f32,
    pub(crate) ground_y: Option<f32>,
    pub activated: bool,
    pub activated_at: f32,
    pub sinking_at: f32,
    pub spring_at: f32,
}
impl ObjectState {
    pub fn new(object: &Object) -> Self {
        Self {
            position: object.position,
            previous: object.position,
            direction: 1.,
            asleep: 0.,
            velocity_y: 0.,
            phase: 0,
            timer: 0.8,
            clock: 0.,
            gait_distance: 0.,
            previous_gait_distance: 0.,
            grounded: false,
            ground_angle: 0.,
            previous_ground_angle: 0.,
            ground_y: None,
            activated: false,
            activated_at: f32::NEG_INFINITY,
            sinking_at: f32::NEG_INFINITY,
            spring_at: f32::NEG_INFINITY,
        }
    }
    pub fn update(&mut self, object: &Object, time: f32, dt: f32) {
        self.update_motion(object, time, dt, false);
    }
    pub(crate) fn update_motion(&mut self, object: &Object, time: f32, dt: f32, terrain: bool) {
        use ObjectKind::*;
        self.previous = self.position;
        self.previous_gait_distance = self.gait_distance;
        self.asleep = (self.asleep - dt).max(0.);
        if object.kind.enemy() {
            if self.asleep > 0. {
                if object.kind == Frog && (terrain || self.position.y < object.position.y) {
                    self.velocity_y += 900. * dt;
                    self.position.y += self.velocity_y * dt;
                    if !terrain {
                        self.position.y = self.position.y.min(object.position.y);
                    }
                }
                return;
            }
            self.clock += dt;
            if object.kind == Frog {
                self.timer -= dt;
                if self.phase == 0 && self.timer <= 0. {
                    self.phase = 1;
                    self.timer = 0.3;
                } else if self.phase == 1 && self.timer <= 0. {
                    self.phase = 2;
                    self.velocity_y = -300.;
                }
                if self.phase == 2 {
                    self.velocity_y += 900. * dt;
                    self.position.y += self.velocity_y * dt;
                    self.position.x += self.direction * object.speed * dt;
                    if !terrain && self.position.y >= object.position.y {
                        self.position.y = object.position.y;
                        self.velocity_y = 0.;
                        self.phase = 0;
                        self.timer = 0.75;
                    }
                }
            } else {
                self.position.x += self.direction * object.speed * dt;
                if object.kind == Bee {
                    self.position.y = object.position.y + (self.clock * 3.).sin() * 18.;
                }
            }
            let range = object.travel.x.abs();
            if (self.position.x - object.position.x).abs() > range {
                self.position.x = self
                    .position
                    .x
                    .clamp(object.position.x - range, object.position.x + range);
                self.direction *= -1.;
            }
            self.gait_distance += (self.position.x - self.previous.x).abs();
        } else {
            let phase = time * std::f32::consts::TAU / object.period;
            self.position = object.position
                + match object.kind {
                    MovingLog => object.travel * phase.sin(),
                    LeafLift => object.travel * ((1. - phase.cos()) * 0.5),
                    SinkingStone => vec2(0., sinking_offset(time - self.sinking_at)),
                    _ => Vec2::ZERO,
                };
        }
    }
    pub fn calm(&mut self, object: &Object) {
        self.asleep = if object.kind == ObjectKind::Hedgehog && object.speed > 46. {
            3.
        } else {
            object.kind.sleep_duration()
        };
        if object.kind == ObjectKind::Frog {
            self.phase = 0;
            self.timer = 0.65;
        }
    }
    pub fn solid(&self, kind: ObjectKind, time: f32) -> bool {
        match kind {
            ObjectKind::FlowerBridge => self.activated && time - self.activated_at >= 0.6,
            ObjectKind::SinkingStone => sinking_offset(time - self.sinking_at) < 130.,
            _ => kind.platform(),
        }
    }
}

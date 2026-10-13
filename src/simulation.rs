use crate::{
    document::{Level, TILE},
    geometry::Polygon,
    presentation::RenderPose,
};
use glam::{Vec2, vec2};
use std::collections::HashMap;

pub const DT: f32 = 1. / 120.;
pub const HALF: Vec2 = Vec2::new(16., 22.);
const CELL: f32 = TILE * 4.;

#[derive(Clone, Copy, Default)]
pub struct Input {
    pub direction: f32,
    pub jump: bool,
}

pub struct World {
    pub polygons: Vec<Polygon>,
    bins: HashMap<(i32, i32), Vec<usize>>,
    kill_y: f32,
}
impl World {
    pub fn new(level: &Level) -> Self {
        let polygons: Vec<_> = level.surfaces.iter().map(Polygon::from_surface).collect();
        let mut bins: HashMap<_, Vec<_>> = HashMap::new();
        for (i, p) in polygons.iter().enumerate() {
            let (lo, hi) = p.bounds();
            for y in (lo.y / CELL).floor() as i32..=(hi.y / CELL).floor() as i32 {
                for x in (lo.x / CELL).floor() as i32..=(hi.x / CELL).floor() as i32 {
                    bins.entry((x, y)).or_default().push(i);
                }
            }
        }
        let kill_y = polygons
            .iter()
            .map(|p| p.bounds().1.y)
            .fold(level.spawn.y + 600., f32::max)
            + 400.;
        Self {
            polygons,
            bins,
            kill_y,
        }
    }
    fn nearby(&self, center: Vec2) -> Vec<usize> {
        let lo = center - HALF - Vec2::splat(16.);
        let hi = center + HALF + Vec2::splat(16.);
        let mut result = Vec::new();
        for y in (lo.y / CELL).floor() as i32..=(hi.y / CELL).floor() as i32 {
            for x in (lo.x / CELL).floor() as i32..=(hi.x / CELL).floor() as i32 {
                if let Some(bin) = self.bins.get(&(x, y)) {
                    result.extend_from_slice(bin);
                }
            }
        }
        result.sort_unstable();
        result.dedup();
        result
    }
}

pub struct Game {
    /// Owned snapshot. Simulation never mutates the editor document.
    pub level: Level,
    pub world: World,
    pub position: Vec2,
    pub velocity: Vec2,
    pub grounded: bool,
    /// Cosmetic pose follows the supporting surface; collision stays axis-aligned.
    pub ground_angle: f32,
    pub ground_visual_y: f32,
    pub facing: f32,
    /// Grounded travel only: the walk phase pauses in the air and against walls.
    pub distance: f32,
    pub collected: Vec<bool>,
    pub won: bool,
    pub time: f32,
    pub landing_age: f32,
    /// Monotonic event counter so presentation can reset even after many steps.
    pub respawn_count: u64,
    previous_pose: RenderPose,
    spawn: Vec2,
    was_jump: bool,
    coyote: f32,
    jump_buffer: f32,
}
impl Game {
    pub fn new(level: &Level, start: Option<Vec2>) -> Self {
        let spawn = start.unwrap_or(level.spawn) - vec2(0., HALF.y);
        let mut game = Self {
            level: level.clone(),
            world: World::new(level),
            position: spawn,
            velocity: Vec2::ZERO,
            grounded: false,
            ground_angle: 0.,
            ground_visual_y: spawn.y + HALF.y,
            facing: 1.,
            distance: 0.,
            collected: vec![false; level.treats.len()],
            won: false,
            time: 0.,
            landing_age: 10.,
            respawn_count: 0,
            previous_pose: RenderPose::default(),
            spawn,
            was_jump: false,
            coyote: 0.,
            jump_buffer: 0.,
        };
        game.previous_pose = RenderPose::capture(&game);
        game
    }
    pub fn restart(&mut self) {
        let feet = self.spawn + vec2(0., HALF.y);
        *self = Self::new(&self.level, Some(feet));
    }
    pub fn respawn(&mut self) {
        self.respawn_count += 1;
        self.position = self.spawn;
        self.velocity = Vec2::ZERO;
        self.grounded = false;
        self.coyote = 0.;
        self.jump_buffer = 0.;
        self.distance = 0.;
        self.ground_angle = 0.;
        self.ground_visual_y = self.feet().y;
        self.landing_age = 10.;
        self.previous_pose = RenderPose::capture(self);
    }
    /// Render one fixed step behind simulation, filling every display frame.
    pub fn render_pose(&self, alpha: f32) -> RenderPose {
        self.previous_pose
            .interpolate(RenderPose::capture(self), alpha)
    }
    pub fn feet(&self) -> Vec2 {
        self.position + vec2(0., HALF.y)
    }
    pub fn step(&mut self, input: Input) {
        self.previous_pose = RenderPose::capture(self);
        if self.won {
            return;
        }
        self.time += DT;
        self.landing_age += DT;
        let previously_grounded = self.grounded;
        self.coyote = if self.grounded {
            0.11
        } else {
            (self.coyote - DT).max(0.)
        };
        self.jump_buffer = if input.jump && !self.was_jump {
            0.13
        } else {
            (self.jump_buffer - DT).max(0.)
        };
        if !input.jump && self.was_jump && self.velocity.y < -200. {
            self.velocity.y *= 0.5;
        }
        self.was_jump = input.jump;
        let mut jumped = false;
        if self.jump_buffer > 0. && self.coyote > 0. {
            self.velocity.y = -590.;
            self.coyote = 0.;
            self.jump_buffer = 0.;
            jumped = true;
        }
        let direction = input.direction.clamp(-1., 1.);
        if direction != 0. {
            self.facing = direction.signum();
        }
        let accel = if self.grounded { 2200. } else { 1450. };
        self.velocity.x += (direction * 285. - self.velocity.x).clamp(-accel * DT, accel * DT);
        self.velocity.y = (self.velocity.y + 1550. * DT).min(950.);
        let delta = self.velocity * DT;
        let steps = (delta.abs().max_element() / 3.).ceil().max(1.) as usize;
        let old_position = self.position;
        let mut supported = previously_grounded && !jumped;
        let mut ground_index = None;
        for _ in 0..steps {
            let before = self.position;
            self.position += self.velocity * DT / steps as f32;
            let candidates = self.world.nearby(self.position);
            self.grounded = false;
            ground_index = None;

            // Resolve walkable top surfaces vertically BEFORE side faces. A SAT
            // normal push on a 45-degree floor halves horizontal travel and lets
            // the side of the next tile catch the character at a joined seam.
            if self.velocity.y >= 0. {
                let mut floor: Option<(f32, usize)> = None;
                for &index in &candidates {
                    let poly = &self.world.polygons[index];
                    let Some(y) = poly.support_y(self.position.x, HALF.x) else {
                        continue;
                    };
                    let old_y = poly.support_y(before.x, HALF.x).unwrap_or_else(|| {
                        poly.surface(before.x.clamp(poly.points[0].x, poly.points[1].x))
                            .unwrap()
                    });
                    let from_above = before.y + HALF.y <= old_y + 0.05;
                    let reach = if supported { 9. } else { 0. };
                    if from_above
                        && self.feet().y + reach >= y
                        && floor.is_none_or(|(best, _)| y < best)
                    {
                        floor = Some((y, index));
                    }
                }
                if let Some((y, index)) = floor {
                    self.position.y = y - HALF.y;
                    self.velocity.y = 0.;
                    self.grounded = true;
                    ground_index = Some(index);
                }
            }

            // Remaining penetrations are walls, ceilings, or a spawn inside a
            // solid. One-way surfaces have already been handled from above.
            for _ in 0..4 {
                let mut contact = false;
                for &index in &candidates {
                    let poly = &self.world.polygons[index];
                    if poly.one_way {
                        continue;
                    }
                    if let Some(push) = poly.separation(self.position, HALF) {
                        let normal = push.normalize_or_zero();
                        if normal.y < -0.5 {
                            self.position.y += push.y / (normal.y * normal.y) - 0.001;
                            self.grounded = true;
                            ground_index = Some(index);
                            self.velocity.y = self.velocity.y.min(0.);
                        } else {
                            self.position += push + normal * 0.001;
                            if normal.y > 0.5 {
                                self.velocity.y = self.velocity.y.max(0.);
                            } else {
                                self.velocity.x = 0.;
                            }
                        }
                        contact = true;
                    }
                }
                if !contact {
                    break;
                }
            }
            supported = self.grounded;
        }
        self.ground_visual_y = self.feet().y;
        let mut angle = 0.;
        if let Some(index) = ground_index {
            let poly = &self.world.polygons[index];
            let edge = poly.points[1] - poly.points[0];
            angle = edge.y.atan2(edge.x);
            self.ground_visual_y = poly
                .surface(self.position.x.clamp(poly.points[0].x, poly.points[1].x))
                .unwrap();
        }
        self.ground_angle += (angle - self.ground_angle) * (1. - (-18. * DT).exp());
        if !previously_grounded && self.grounded {
            self.landing_age = 0.;
        }
        if previously_grounded && self.grounded && !jumped {
            self.distance += (self.position.x - old_position.x).abs();
        }
        for (i, treat) in self.level.treats.iter().enumerate() {
            if self.position.distance(treat.position) < 38. {
                self.collected[i] = true;
            }
        }
        if self.position.distance(self.level.exit - vec2(0., 24.)) < 48.
            && self.collected.iter().all(|v| *v)
        {
            self.won = true;
        }
        if self.position.y > self.world.kill_y {
            self.respawn();
        }
    }
}

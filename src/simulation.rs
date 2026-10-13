use crate::{
    document::{Level, TILE},
    geometry::Polygon,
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
        let polygons: Vec<_> = level
            .tiles
            .iter()
            .map(Polygon::tile)
            .chain(level.platforms.iter().map(Polygon::platform))
            .collect();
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
    pub facing: f32,
    pub distance: f32,
    pub collected: Vec<bool>,
    pub won: bool,
    pub time: f32,
    pub landing_age: f32,
    pub landed_platform: Option<u32>,
    spawn: Vec2,
    was_jump: bool,
    coyote: f32,
    jump_buffer: f32,
}
impl Game {
    pub fn new(level: &Level, start: Option<Vec2>) -> Self {
        let spawn = start.unwrap_or(level.spawn) - vec2(0., HALF.y);
        Self {
            level: level.clone(),
            world: World::new(level),
            position: spawn,
            velocity: Vec2::ZERO,
            grounded: false,
            facing: 1.,
            distance: 0.,
            collected: vec![false; level.treats.len()],
            won: false,
            time: 0.,
            landing_age: 10.,
            landed_platform: None,
            spawn,
            was_jump: false,
            coyote: 0.,
            jump_buffer: 0.,
        }
    }
    pub fn restart(&mut self) {
        let feet = self.spawn + vec2(0., HALF.y);
        *self = Self::new(&self.level, Some(feet));
    }
    pub fn respawn(&mut self) {
        self.position = self.spawn;
        self.velocity = Vec2::ZERO;
        self.grounded = false;
        self.coyote = 0.;
        self.jump_buffer = 0.;
    }
    pub fn feet(&self) -> Vec2 {
        self.position + vec2(0., HALF.y)
    }
    pub fn step(&mut self, input: Input) {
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
        self.grounded = false;
        let mut ground_index = None;
        for _ in 0..steps {
            let before = self.position;
            self.position += self.velocity * DT / steps as f32;
            let candidates = self.world.nearby(self.position);
            for _ in 0..4 {
                let mut contact = false;
                for &index in &candidates {
                    let poly = &self.world.polygons[index];
                    if poly.one_way {
                        if self.velocity.y < 0. {
                            continue;
                        }
                        let x = self.position.x.clamp(poly.points[0].x, poly.points[1].x);
                        if self.position.x + HALF.x <= poly.points[0].x
                            || self.position.x - HALF.x >= poly.points[1].x
                        {
                            continue;
                        }
                        let y = poly.surface(x).unwrap();
                        let previous_x = before.x.clamp(poly.points[0].x, poly.points[1].x);
                        let previous_y = poly.surface(previous_x).unwrap();
                        if before.y + HALF.y <= previous_y + 3. && self.feet().y >= y {
                            self.position.y = y - HALF.y;
                            self.velocity.y = 0.;
                            self.grounded = true;
                            ground_index = Some(index);
                        }
                        continue;
                    }
                    if let Some(push) = poly.separation(self.position, HALF) {
                        let normal = push.normalize_or_zero();
                        self.position += push + normal * 0.001;
                        if normal.y < -0.5 {
                            self.grounded = true;
                            ground_index = Some(index);
                            self.velocity.y = self.velocity.y.min(0.);
                        } else if normal.y > 0.5 {
                            self.velocity.y = self.velocity.y.max(0.);
                        } else {
                            self.velocity.x = 0.;
                        }
                        contact = true;
                    }
                }
                if !contact {
                    break;
                }
            }
        }
        // Follow descending slopes instead of briefly becoming airborne at every seam.
        if previously_grounded && !jumped && self.velocity.y >= 0. {
            let feet = self.feet();
            let mut best_gap = 9.;
            let mut snap = None;
            for i in self.world.nearby(self.position) {
                let poly = &self.world.polygons[i];
                let samples = if poly.one_way {
                    [feet.x; 3]
                } else {
                    [feet.x - HALF.x + 0.1, feet.x, feet.x + HALF.x - 0.1]
                };
                for x in samples {
                    if let Some(y) = poly.surface(x) {
                        let gap = y - feet.y;
                        if gap >= -0.05 && gap < best_gap {
                            best_gap = gap;
                            snap = Some((y, i));
                        }
                    }
                }
            }
            if let Some((y, i)) = snap {
                self.position.y = y - HALF.y;
                self.velocity.y = 0.;
                self.grounded = true;
                ground_index = Some(i);
            }
        }
        if !previously_grounded && self.grounded {
            self.landing_age = 0.;
            self.landed_platform = ground_index
                .and_then(|i| i.checked_sub(self.level.tiles.len()))
                .and_then(|i| self.level.platforms.get(i))
                .map(|p| p.id);
        }
        self.distance += (self.position.x - old_position.x).abs();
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

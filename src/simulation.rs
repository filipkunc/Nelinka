use crate::{
    document::{Level, Material, Season, TILE},
    geometry::Polygon,
    objects::{ObjectKind, ObjectState, SINK_CYCLE},
    presentation::RenderPose,
};
use glam::{Vec2, vec2};
use std::collections::{HashMap, VecDeque};

pub const DT: f32 = 1. / 120.;
pub const HALF: Vec2 = Vec2::new(16., 22.);
const CELL: f32 = TILE * 4.;

#[derive(Clone, Copy, Default)]
pub struct Input {
    pub direction: f32,
    pub jump: bool,
    pub bark: bool,
}

/// Runtime contact information; authored materials and save schemas stay unchanged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GroundMaterial {
    Grass,
    Soil,
    Wood,
    Stone,
}
impl From<Material> for GroundMaterial {
    fn from(material: Material) -> Self {
        match material {
            Material::Grass => Self::Grass,
            Material::Soil => Self::Soil,
            Material::Wood => Self::Wood,
            Material::Rock => Self::Stone,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RespawnCause {
    Fall,
    Enemy,
    Water,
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
    pub ground_material: Option<GroundMaterial>,
    pub respawn_cause: RespawnCause,
    /// Cosmetic pose follows the supporting surface; collision stays axis-aligned.
    pub ground_angle: f32,
    pub ground_visual_y: f32,
    pub facing: f32,
    /// Grounded travel only: the walk phase pauses in the air and against walls.
    pub distance: f32,
    /// Recent cosmetic impressions in powder, recorded at fixed-step foot contacts.
    pub snow_pawprints: VecDeque<(Vec2, f32)>,
    pub collected: Vec<bool>,
    pub objects: Vec<ObjectState>,
    pub bark: f32,
    pub invincible: f32,
    pub checkpoint: Option<u32>,
    initial_spawn: Vec2,
    riding: Option<(usize, usize)>,
    bark_cooldown: f32,
    was_bark: bool,
    pub won: bool,
    pub time: f32,
    pub landing_age: f32,
    /// Monotonic event counter so presentation can reset even after many steps.
    pub respawn_count: u64,
    previous_pose: RenderPose,
    spawn: Vec2,
    was_jump: bool,
    was_fall: bool,
    drop_timer: f32,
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
            ground_material: None,
            respawn_cause: RespawnCause::Fall,
            ground_angle: 0.,
            ground_visual_y: spawn.y + HALF.y,
            facing: 1.,
            distance: 0.,
            snow_pawprints: VecDeque::new(),
            collected: vec![false; level.treats.len()],
            objects: level.objects.iter().map(ObjectState::new).collect(),
            bark: 0.,
            invincible: 0.,
            checkpoint: None,
            initial_spawn: spawn,
            riding: None,
            bark_cooldown: 0.,
            was_bark: false,
            won: false,
            time: 0.,
            landing_age: 10.,
            respawn_count: 0,
            previous_pose: RenderPose::default(),
            spawn,
            was_jump: false,
            was_fall: false,
            drop_timer: 0.,
            coyote: 0.,
            jump_buffer: 0.,
        };
        for (object, state) in game.level.objects.iter().zip(&mut game.objects) {
            state.place_on_terrain(object, &game.world.polygons);
        }
        game.previous_pose = RenderPose::capture(&game);
        game
    }
    pub fn restore_progress(
        &mut self,
        progress: &crate::campaign::RunProgress,
    ) -> Result<(), String> {
        if !progress.validate(&self.level) {
            return Err("Progress does not match this level".into());
        }
        self.restart();
        for (t, collected) in self.level.treats.iter().zip(&mut self.collected) {
            *collected = progress.collected.contains(&t.id);
        }
        for (o, state) in self.level.objects.iter().zip(&mut self.objects) {
            state.activated = progress.activated.contains(&o.id);
            if state.activated {
                state.activated_at = -1.;
            }
        }
        if !self.has_key() {
            for (o, s) in self.level.objects.iter().zip(&mut self.objects) {
                if o.kind == ObjectKind::Gate {
                    s.activated = false;
                }
            }
        }
        self.checkpoint = progress.checkpoint;
        if let Some(id) = progress.checkpoint {
            self.spawn = self
                .level
                .objects
                .iter()
                .find(|o| o.id == id)
                .unwrap()
                .position
                - vec2(0., HALF.y);
        }
        self.respawn();
        self.respawn_count = 0;
        self.previous_pose = RenderPose::capture(self);
        Ok(())
    }
    pub fn restart(&mut self) {
        let feet = self.initial_spawn + vec2(0., HALF.y);
        *self = Self::new(&self.level, Some(feet));
    }
    pub fn respawn(&mut self) {
        self.respawn_count += 1;
        self.respawn_cause = RespawnCause::Fall;
        self.ground_material = None;
        self.invincible = 2.;
        self.riding = None;
        self.bark = 0.;
        for (object, state) in self.level.objects.iter().zip(&mut self.objects) {
            if object.kind == ObjectKind::SinkingStone {
                state.sinking_at = f32::NEG_INFINITY;
                state.position = object.position;
                state.previous = object.position;
            }
        }
        self.position = self.spawn;
        self.velocity = Vec2::ZERO;
        self.grounded = false;
        self.drop_timer = 0.;
        self.was_fall = false;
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
    pub fn has_key(&self) -> bool {
        self.level
            .objects
            .iter()
            .zip(&self.objects)
            .any(|(o, s)| o.kind == ObjectKind::Key && s.activated)
    }
    pub fn rescued(&self) -> (usize, usize) {
        let ducks: Vec<_> = self
            .level
            .objects
            .iter()
            .zip(&self.objects)
            .filter(|(o, _)| o.kind == ObjectKind::Duckling)
            .collect();
        (
            ducks.iter().filter(|(_, s)| s.activated).count(),
            ducks.len(),
        )
    }
    pub fn objectives_complete(&self) -> bool {
        let (rescued, total) = self.rescued();
        // Rescue levels follow the original game: treats and secrets are optional.
        // Existing terrain-only levels retain the collect-all-treats objective.
        if total > 0 {
            rescued == total
        } else {
            self.collected.iter().all(|v| *v)
        }
    }
    fn interact(&mut self) {
        use ObjectKind::*;
        let mut hurt = None;
        for (object, state) in self.level.objects.iter().zip(&mut self.objects) {
            let near = self.position.distance(state.position) < 48.;
            match object.kind {
                Duckling | Key | Secret if near => state.activated = true,
                Checkpoint if near && self.grounded => {
                    if self.checkpoint != Some(object.id) {
                        self.checkpoint = Some(object.id);
                        self.spawn = object.position - vec2(0., HALF.y);
                    }
                }
                FlowerBridge
                    if self.bark > 0.
                        && self.position.distance(object.position) < 145.
                        && !state.activated =>
                {
                    state.activated = true;
                    state.activated_at = self.time;
                }
                kind if kind.enemy() => {
                    let d = self.position - (state.position - vec2(0., 20.));
                    if self.bark > 0. && d.x.abs() < 155. && d.y.abs() < 90. {
                        state.calm(object);
                    }
                    let (lo, hi) = object.bounds_at(state.position);
                    if state.asleep == 0.
                        && self.invincible == 0.
                        && overlaps(self.position, HALF, lo, hi)
                    {
                        hurt.get_or_insert(RespawnCause::Enemy);
                    }
                }
                Water => {
                    let (lo, hi) = object.bounds_at(object.position);
                    if overlaps(self.position, HALF, lo + vec2(0., 12.), hi) {
                        hurt = Some(RespawnCause::Water);
                    }
                }
                _ => {}
            }
        }
        if let Some(cause) = hurt {
            self.respawn();
            self.respawn_cause = cause;
        }
    }
    pub fn step(&mut self, input: Input) {
        self.step_with_fall(input, false);
    }
    /// Advance the simulation, optionally dropping through the one-way surface
    /// underfoot. Kept separate so existing keyboard-independent callers stay simple.
    pub fn step_with_fall(&mut self, input: Input, fall: bool) {
        self.previous_pose = RenderPose::capture(self);
        if self.won {
            return;
        }
        self.time += DT;
        self.bark = (self.bark - DT).max(0.);
        self.bark_cooldown = (self.bark_cooldown - DT).max(0.);
        self.invincible = (self.invincible - DT).max(0.);
        if input.bark && !self.was_bark && self.bark_cooldown == 0. {
            self.bark = 0.35;
            self.bark_cooldown = 0.6;
        }
        self.was_bark = input.bark;
        for (object, state) in self.level.objects.iter().zip(&mut self.objects) {
            state.update_on_terrain(object, &self.world.polygons, self.time, DT);
        }
        if self.grounded
            && let Some((index, _)) = self.riding
        {
            let state = &self.objects[index];
            if state.solid(self.level.objects[index].kind, self.time) {
                self.position += state.position - state.previous;
            }
        }
        // Shared polygons are also consumed by the renderer and editor picking.
        let platforms: Vec<_> = self
            .level
            .objects
            .iter()
            .zip(&self.objects)
            .enumerate()
            .filter(|(_, (o, s))| s.solid(o.kind, self.time))
            .flat_map(|(i, (o, s))| {
                o.platform_positions(s.position)
                    .into_iter()
                    .enumerate()
                    .map(move |(part, p)| (i, part, o.platform_polygon(p)))
            })
            .collect();
        self.landing_age += DT;
        self.drop_timer = (self.drop_timer - DT).max(0.);
        let fall_pressed = fall && !self.was_fall;
        self.was_fall = fall;
        let on_one_way_surface = self.world.nearby(self.position).into_iter().any(|i| {
            let poly = &self.world.polygons[i];
            poly.one_way
                && poly
                    .support_y(self.position.x, HALF.x)
                    .is_some_and(|y| (self.feet().y - y).abs() <= 4.)
        });
        let on_one_way_platform = platforms.iter().any(|(_, _, poly)| {
            poly.one_way
                && poly
                    .support_y(self.position.x, HALF.x)
                    .is_some_and(|y| (self.feet().y - y).abs() <= 4.)
        });
        let dropped = fall_pressed && self.grounded && (on_one_way_surface || on_one_way_platform);
        if dropped {
            self.drop_timer = 0.22;
            self.grounded = false;
            self.riding = None;
            self.coyote = 0.;
            self.jump_buffer = 0.;
        }
        let previously_grounded = self.grounded;
        self.coyote = if self.grounded {
            0.11
        } else {
            (self.coyote - DT).max(0.)
        };
        self.jump_buffer = if dropped {
            0.
        } else if input.jump && !self.was_jump {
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
        let mut object_ground = None;
        for _ in 0..steps {
            let before = self.position;
            self.position += self.velocity * DT / steps as f32;
            let candidates = self.world.nearby(self.position);
            self.grounded = false;
            self.ground_material = None;
            ground_index = None;
            object_ground = None;

            // Resolve walkable top surfaces vertically BEFORE side faces. A SAT
            // normal push on a 45-degree floor halves horizontal travel and lets
            // the side of the next tile catch the character at a joined seam.
            if self.velocity.y >= 0. {
                let mut floor: Option<(f32, usize)> = None;
                for &index in &candidates {
                    let poly = &self.world.polygons[index];
                    if self.drop_timer > 0. && poly.one_way {
                        continue;
                    }
                    let Some(y) = poly.support_y(self.position.x, HALF.x) else {
                        continue;
                    };
                    let old_y = poly.support_y(before.x, HALF.x).unwrap_or_else(|| {
                        poly.surface(before.x.clamp(poly.points[0].x, poly.points[1].x))
                            .unwrap()
                    });
                    let from_above = before.y + HALF.y <= old_y + 0.05;
                    // Overlapping one-way ends can have a small lip. A grounded
                    // walker can step onto it as the leading foot enters the end.
                    // Keep the strict landing test in midair and under the span.
                    let dx = self.position.x - before.x;
                    let entry_x = if dx > 0. {
                        poly.points[0].x
                    } else {
                        poly.points[1].x
                    };
                    let step_onto_end = supported
                        && poly.one_way
                        && dx != 0.
                        && (self.position.x - entry_x).abs() <= HALF.x
                        && before.y + HALF.y <= old_y + 4.;
                    let reach = if supported { 9. } else { 0. };
                    if (from_above || step_onto_end)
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
                    self.ground_material = Some(self.level.surfaces[index].material.into());
                }
            }

            if self.velocity.y >= 0. {
                for (index, part, poly) in &platforms {
                    if self.drop_timer > 0. && poly.one_way {
                        continue;
                    }
                    let Some(y) = poly.support_y(self.position.x, HALF.x) else {
                        continue;
                    };
                    let movement = self.objects[*index].position - self.objects[*index].previous;
                    let old_y = y - movement.y;
                    let was_riding = self.riding == Some((*index, *part)) && supported;
                    if (before.y + HALF.y <= old_y + 0.1 || was_riding)
                        && self.feet().y + if was_riding { 9. } else { 0. } >= y
                        && (!self.grounded || y < self.feet().y)
                    {
                        self.position.y = y - HALF.y;
                        self.velocity.y = 0.;
                        self.grounded = true;
                        ground_index = None;
                        object_ground = Some((*index, *part));
                        self.ground_material = Some(match self.level.objects[*index].kind {
                            ObjectKind::MovingLog => GroundMaterial::Wood,
                            ObjectKind::Stone | ObjectKind::SinkingStone => GroundMaterial::Stone,
                            _ => GroundMaterial::Grass,
                        });
                    }
                }
            }

            // Gates are solid authored rectangles until a key opens them.
            let has_key = self.has_key();
            for (o, state) in self.level.objects.iter().zip(&mut self.objects) {
                if o.kind != ObjectKind::Gate || state.activated {
                    continue;
                }
                let (lo, hi) = o.bounds_at(o.position);
                if overlaps(self.position, HALF + Vec2::splat(1.), lo, hi) && has_key {
                    state.activated = true;
                } else {
                    let mut poly = o.platform_polygon(o.position);
                    poly.one_way = false;
                    if let Some(push) = poly.separation(self.position, HALF) {
                        self.position += push + push.normalize_or_zero() * 0.001;
                        if push.x.abs() > push.y.abs() {
                            self.velocity.x = 0.;
                        } else {
                            self.velocity.y = 0.;
                            if push.y < 0. {
                                self.grounded = true;
                                self.ground_material = Some(GroundMaterial::Wood);
                            }
                        }
                    }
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
                            self.ground_material = Some(self.level.surfaces[index].material.into());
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
        self.riding = object_ground;
        if let Some((index, _)) = object_ground {
            let kind = self.level.objects[index].kind;
            let state = &mut self.objects[index];
            if kind == ObjectKind::SinkingStone && self.time - state.sinking_at >= SINK_CYCLE {
                state.sinking_at = self.time;
            }
            if kind == ObjectKind::Mushroom {
                self.velocity.y = -1030.;
                self.grounded = false;
                self.coyote = 0.;
                self.jump_buffer = 0.;
                self.riding = None;
                state.spring_at = self.time;
            }
        }
        if !self.grounded {
            self.ground_material = None;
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
            let stride = crate::animation::WALK_STRIDE / 4.;
            let previous_step = (self.distance / stride) as u32;
            self.distance += (self.position.x - old_position.x).abs();
            let step = (self.distance / stride) as u32;
            if self.level.season == Season::Winter
                && step != previous_step
                && ground_index.is_some_and(|i| self.level.surfaces[i].material == Material::Grass)
            {
                if self.snow_pawprints.len() == 96 {
                    self.snow_pawprints.pop_front();
                }
                let y = self.ground_visual_y + if step.is_multiple_of(2) { 5. } else { 10. };
                self.snow_pawprints
                    .push_back((vec2(self.position.x, y), self.facing));
            }
        }
        for (i, treat) in self.level.treats.iter().enumerate() {
            if self.position.distance(treat.position) < 38. {
                self.collected[i] = true;
            }
        }
        self.interact();
        if self.position.distance(self.level.exit - vec2(0., 24.)) < 48.
            && self.objectives_complete()
        {
            self.won = true;
        }
        if self.position.y > self.world.kill_y {
            self.respawn();
        }
    }
}

fn overlaps(center: Vec2, half: Vec2, lo: Vec2, hi: Vec2) -> bool {
    (center + half).cmpgt(lo).all() && (center - half).cmplt(hi).all()
}

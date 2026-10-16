//! Creature foot contact uses the same top edges as player collision. Authored
//! anchors and patrol ranges stay unchanged; all grounding belongs to runtime state.
use crate::{
    geometry::Polygon,
    objects::{Object, ObjectKind, ObjectState},
};
use glam::{Vec2, vec2};

pub fn foot_offset(kind: ObjectKind) -> Option<f32> {
    match kind {
        ObjectKind::Hedgehog | ObjectKind::Frog => Some(0.),
        // Ducklings retain their existing center/rescue anchor.
        ObjectKind::Duckling => Some(19.),
        _ => None,
    }
}

/// Nearest exposed top edge at the feet. A lower platform buried inside solid
/// terrain is not a usable support; one-way limbs do not hide the ground below.
fn contact(polygons: &[Polygon], feet: Vec2, reach: f32) -> Option<(f32, f32)> {
    polygons
        .iter()
        .filter_map(|p| {
            let y = p.surface(feet.x)?;
            if (y - feet.y).abs() > reach {
                return None;
            }
            let edge = p.points[1] - p.points[0];
            let buried = polygons
                .iter()
                .any(|other| !other.one_way && other.contains(vec2(feet.x, y - 0.1)));
            (!buried).then_some((y, edge.y.atan2(edge.x)))
        })
        .min_by(|a, b| (a.0 - feet.y).abs().total_cmp(&(b.0 - feet.y).abs()))
}

/// Move upward through the connected solid overlap, without jumping to a
/// separate overhead platform. Every pass strictly decreases y.
fn unbury(polygons: &[Polygon], mut feet: Vec2) -> Vec2 {
    loop {
        let next = polygons
            .iter()
            .filter(|p| !p.one_way && p.contains(feet - vec2(0., 0.1)))
            .filter_map(|p| p.surface(feet.x))
            .filter(|&y| y < feet.y - 0.01)
            .min_by(f32::total_cmp);
        let Some(y) = next else {
            return feet;
        };
        feet.y = y;
    }
}

/// Keep the creature's body out of tall solid walls before its center reaches
/// the buried edge. Connected walkable slopes can rise across the footprint.
fn clears_wall(polygons: &[Polygon], x: f32, y: f32, angle: f32, half_width: f32) -> bool {
    [-half_width, half_width].into_iter().all(|dx| {
        let foot = vec2(x + dx, y + angle.tan() * dx);
        !polygons.iter().any(|p| {
            !p.one_way
                && p.contains(foot - vec2(0., 0.1))
                && p.surface(foot.x)
                    .is_some_and(|top| foot.y - top > dx.abs() * 1.74 + 0.5)
        })
    })
}

impl ObjectState {
    /// Resolve a nearby or buried authored placement for editor previews and play.
    /// Separate overhead platforms do not pull creatures off their lower floor.
    pub fn place_on_terrain(&mut self, object: &Object, polygons: &[Polygon]) {
        let Some(offset) = foot_offset(object.kind) else {
            return;
        };
        let feet = unbury(polygons, self.position + vec2(0., offset));
        if let Some((y, angle)) = contact(polygons, feet, 48.) {
            self.position.y = y - offset;
            self.previous = self.position;
            self.ground_y = Some(y);
            self.grounded = true;
            self.ground_angle = angle;
            self.previous_ground_angle = angle;
        }
    }

    pub fn update_on_terrain(&mut self, object: &Object, polygons: &[Polygon], time: f32, dt: f32) {
        let (Some(offset), Some(old_y)) = (foot_offset(object.kind), self.ground_y) else {
            self.update(object, time, dt);
            return;
        };
        let was_grounded = self.grounded;
        self.previous_ground_angle = self.ground_angle;
        let distance = self.gait_distance;
        self.update_motion(object, time, dt, true);
        let travel = (self.position.x - self.previous.x).abs();
        // Follow the existing edge and adjoining slopes, not a nearby overhead
        // branch while a frog hops. Turn at a ledge or an unwalkable step.
        let next = contact(polygons, vec2(self.position.x, old_y), travel * 1.74 + 0.5).filter(
            |&(y, angle)| clears_wall(polygons, self.position.x, y, angle, object.size.x * 0.5),
        );
        let (y, angle) = if let Some(next) = next {
            next
        } else {
            // The patrol-range clamp may already have reversed this frame.
            self.direction = if self.position.x >= self.previous.x {
                -1.
            } else {
                1.
            };
            self.position.x = self.previous.x;
            contact(polygons, vec2(self.position.x, old_y), 0.5).unwrap_or((old_y, 0.))
        };
        self.ground_y = Some(y);
        if object.kind != ObjectKind::Frog
            || (was_grounded && self.phase != 2)
            || self.position.y + offset >= y
        {
            self.position.y = y - offset;
            self.velocity_y = 0.;
            self.grounded = true;
            if self.phase == 2 {
                self.phase = 0;
                self.timer = 0.75;
            }
        } else {
            self.grounded = false;
        }
        // Measure along the slope, with no footfall animation while airborne.
        self.gait_distance = distance
            + if was_grounded && self.grounded {
                self.position.distance(self.previous)
            } else {
                0.
            };
        let target = if self.grounded { angle } else { 0. };
        self.ground_angle += (target - self.ground_angle) * (1. - (-18. * dt).exp());
    }
}

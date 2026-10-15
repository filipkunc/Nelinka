use crate::objects::ObjectHandle;
use crate::{
    document::{Level, MAX_DEPTH, Material, Surface},
    geometry::Polygon,
    objects::{Object, ObjectKind},
};
use glam::{Vec2, vec2};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Selection {
    Surface(u32),
    Treat(u32),
    Object(u32),
    Spawn,
    Exit,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Select,
    Shape(Material),
    Erase,
    RampUp,
    RampDown,
    Treat,
    Object(ObjectKind),
    Spawn,
    Exit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SurfaceHandle {
    Start,
    End,
    Thickness,
}

/// Creation presets all produce the same shape and expose the same handles.
pub fn make_surface(tool: Tool, id: u32, start: Vec2, end: Vec2) -> Option<Surface> {
    let click = start.distance(end) < 8.;
    let lo = start.min(end);
    let size = if click {
        vec2(128., 64.)
    } else {
        (end - start).abs()
    };
    let width = size.x.clamp(32., 8192.);
    let depth = size.y.clamp(8., MAX_DEPTH);
    let (material, a, b, depth, one_way) = match tool {
        Tool::Shape(material) => (
            material,
            lo,
            lo + vec2(width, 0.),
            if click && material == Material::Wood {
                24.
            } else {
                depth
            },
            material == Material::Wood,
        ),
        Tool::RampUp => (
            Material::Grass,
            lo + vec2(0., width * 0.5),
            lo + vec2(width, 0.),
            depth,
            false,
        ),
        Tool::RampDown => (
            Material::Grass,
            lo,
            lo + vec2(width, width * 0.5),
            depth,
            false,
        ),
        _ => return None,
    };
    Some(Surface {
        id,
        a,
        b,
        depth,
        material,
        one_way,
    })
}

pub struct Editor {
    pub level: Level,
    pub selection: Option<Selection>,
    pub tool: Tool,
    pub camera: Vec2,
    pub zoom: f32,
    pub snap: bool,
    undo: Vec<Level>,
    redo: Vec<Level>,
    before: Option<Level>,
    saved: Level,
}
impl Editor {
    pub fn new(level: Level) -> Self {
        Self {
            saved: level.clone(),
            level,
            selection: None,
            tool: Tool::Select,
            camera: Vec2::ZERO,
            zoom: 1.4,
            snap: true,
            undo: vec![],
            redo: vec![],
            before: None,
        }
    }
    pub fn begin(&mut self) {
        if self.before.is_none() {
            self.before = Some(self.level.clone());
        }
    }
    pub fn commit(&mut self) -> Result<(), String> {
        if let Some(before) = self.before.take() {
            if let Err(e) = self.level.validate() {
                self.level = before;
                self.selection = None;
                return Err(e);
            }
            if before != self.level {
                self.undo.push(before);
                if self.undo.len() > 100 {
                    self.undo.remove(0);
                }
                self.redo.clear();
            }
        }
        Ok(())
    }
    pub fn cancel(&mut self) {
        if let Some(before) = self.before.take() {
            self.level = before;
            self.selection = None;
        }
    }
    pub fn undo(&mut self) {
        self.cancel();
        if let Some(l) = self.undo.pop() {
            self.redo.push(std::mem::replace(&mut self.level, l));
            self.selection = None;
        }
    }
    pub fn redo(&mut self) {
        self.cancel();
        if let Some(l) = self.redo.pop() {
            self.undo.push(std::mem::replace(&mut self.level, l));
            self.selection = None;
        }
    }
    pub fn dirty(&self) -> bool {
        self.level != self.saved
    }
    pub fn mark_saved(&mut self) {
        self.saved = self.level.clone();
    }
    pub fn snapped(&self, p: Vec2) -> Vec2 {
        if self.snap {
            (p / 16.).round() * 16.
        } else {
            p
        }
    }
    pub fn handle_at(&self, p: Vec2, tolerance: f32) -> Option<SurfaceHandle> {
        let Selection::Surface(id) = self.selection? else {
            return None;
        };
        let surface = self.level.surfaces.iter().find(|s| s.id == id)?;
        surface
            .handles()
            .iter()
            .position(|h| h.distance(p) <= tolerance)
            .map(|i| {
                [
                    SurfaceHandle::Start,
                    SurfaceHandle::End,
                    SurfaceHandle::Thickness,
                ][i]
            })
    }
    pub fn resize_surface(&mut self, original: &Surface, handle: SurfaceHandle, delta: Vec2) {
        let Some(s) = self.level.surfaces.iter_mut().find(|s| s.id == original.id) else {
            return;
        };
        *s = original.clone();
        match handle {
            SurfaceHandle::Thickness => s.depth = (original.depth + delta.y).clamp(8., MAX_DEPTH),
            SurfaceHandle::Start => {
                s.a = original.a + delta;
                s.a.x = s.a.x.clamp(s.b.x - 8192., s.b.x - 32.);
                s.a.y = s.a.y.clamp(
                    s.b.y - (s.b.x - s.a.x) * 1.74,
                    s.b.y + (s.b.x - s.a.x) * 1.74,
                );
            }
            SurfaceHandle::End => {
                s.b = original.b + delta;
                s.b.x = s.b.x.clamp(s.a.x + 32., s.a.x + 8192.);
                s.b.y = s.b.y.clamp(
                    s.a.y - (s.b.x - s.a.x) * 1.74,
                    s.a.y + (s.b.x - s.a.x) * 1.74,
                );
            }
        }
    }
    pub fn object_handle_at(&self, p: Vec2, tolerance: f32) -> Option<ObjectHandle> {
        let Selection::Object(id) = self.selection? else {
            return None;
        };
        self.level
            .objects
            .iter()
            .find(|o| o.id == id)?
            .handles()
            .into_iter()
            .rev()
            .find(|(_, h)| h.distance(p) <= tolerance)
            .map(|(h, _)| h)
    }
    pub fn resize_object(&mut self, original: &Object, handle: ObjectHandle, delta: Vec2) {
        let Some(o) = self.level.objects.iter_mut().find(|o| o.id == original.id) else {
            return;
        };
        *o = original.clone();
        use ObjectHandle::*;
        match handle {
            Left => {
                o.size.x = (original.size.x - delta.x).clamp(8., 2048.);
                o.position.x += (original.size.x - o.size.x) * 0.5;
            }
            Right | Corner => {
                o.size.x = (original.size.x + delta.x).clamp(8., 2048.);
                o.position.x += (o.size.x - original.size.x) * 0.5;
                if handle == Corner {
                    o.size.y = (original.size.y + delta.y).clamp(8., 2048.);
                }
            }
            Depth => o.size.y = (original.size.y + delta.y).clamp(8., 2048.),
            Travel => {
                o.travel = (original.travel + delta).clamp(Vec2::splat(-2048.), Vec2::splat(2048.))
            }
        }
    }
    pub fn pick(&self, p: Vec2, tolerance: f32) -> Option<Selection> {
        if self.handle_at(p, tolerance).is_some() || self.object_handle_at(p, tolerance).is_some() {
            return self.selection;
        }

        if p.distance(self.level.spawn) < 20. {
            return Some(Selection::Spawn);
        }
        if p.distance(self.level.exit) < 20. {
            return Some(Selection::Exit);
        }
        for t in self.level.treats.iter().rev() {
            if p.distance(t.position) < 13. + tolerance {
                return Some(Selection::Treat(t.id));
            }
        }
        for object in self.level.objects.iter().rev() {
            if object.contains(p, tolerance) {
                return Some(Selection::Object(object.id));
            }
        }
        for platform in self.level.surfaces.iter().rev() {
            let poly = Polygon::from_surface(platform);
            let close = poly
                .points
                .iter()
                .zip(poly.points.iter().cycle().skip(1))
                .any(|(a, b)| {
                    let edge = *b - *a;
                    let t = ((p - *a).dot(edge) / edge.length_squared()).clamp(0., 1.);
                    p.distance(a.lerp(*b, t)) <= tolerance
                });
            if poly.contains(p) || close {
                return Some(Selection::Surface(platform.id));
            }
        }
        None
    }

    /// Caller owns the stroke transaction, so sweeping several objects is one undo.
    pub fn erase_at(&mut self, p: Vec2, tolerance: f32) {
        let hit = self.pick(p, tolerance);
        match hit {
            Some(Selection::Surface(id)) => self.level.surfaces.retain(|item| item.id != id),
            Some(Selection::Treat(id)) => self.level.treats.retain(|item| item.id != id),
            Some(Selection::Object(id)) => self.level.objects.retain(|item| item.id != id),
            _ => {}
        }
        if matches!(
            hit,
            Some(Selection::Surface(_) | Selection::Treat(_) | Selection::Object(_))
        ) && self.selection == hit
        {
            self.selection = None;
        }
    }

    pub fn delete_selection(&mut self) {
        self.begin();
        match self.selection {
            Some(Selection::Surface(id)) => self.level.surfaces.retain(|p| p.id != id),
            Some(Selection::Treat(id)) => self.level.treats.retain(|p| p.id != id),
            Some(Selection::Object(id)) => self.level.objects.retain(|p| p.id != id),
            _ => {}
        }
        self.selection = None;
        let _ = self.commit();
    }
    pub fn place_object(&mut self, kind: ObjectKind, position: Vec2) {
        self.begin();
        let id = self.level.next_id();
        self.level.objects.push(Object::new(id, kind, position));
        self.selection = Some(Selection::Object(id));
        let _ = self.commit();
    }
    pub fn duplicate_selection(&mut self) {
        self.begin();
        let id = self.level.next_id();
        match self.selection {
            Some(Selection::Surface(old)) => {
                if let Some(p) = self.level.surfaces.iter().find(|p| p.id == old) {
                    let mut p = p.clone();
                    p.id = id;
                    p.a += Vec2::splat(32.);
                    p.b += Vec2::splat(32.);
                    self.level.surfaces.push(p);
                    self.selection = Some(Selection::Surface(id));
                }
            }
            Some(Selection::Object(old)) => {
                if let Some(object) = self.level.objects.iter().find(|o| o.id == old) {
                    let mut object = object.clone();
                    object.id = id;
                    object.position += Vec2::splat(32.);
                    self.level.objects.push(object);
                    self.selection = Some(Selection::Object(id));
                }
            }
            Some(Selection::Treat(old)) => {
                if let Some(p) = self.level.treats.iter().find(|p| p.id == old) {
                    let mut p = p.clone();
                    p.id = id;
                    p.position += Vec2::splat(32.);
                    self.level.treats.push(p);
                    self.selection = Some(Selection::Treat(id));
                }
            }
            _ => {}
        }
        let _ = self.commit();
    }
}

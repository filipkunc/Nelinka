use crate::document::{Level, TileKind};
use glam::Vec2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Selection {
    Platform(u32),
    Treat(u32),
    Spawn,
    Exit,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Select,
    Tile(TileKind),
    Erase,
    Platform,
    Treat,
    Spawn,
    Exit,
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
            camera: Vec2::new(750., 300.),
            zoom: 0.75,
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
    pub fn delete_selection(&mut self) {
        self.begin();
        match self.selection {
            Some(Selection::Platform(id)) => self.level.platforms.retain(|p| p.id != id),
            Some(Selection::Treat(id)) => self.level.treats.retain(|p| p.id != id),
            _ => {}
        }
        self.selection = None;
        let _ = self.commit();
    }
    pub fn duplicate_selection(&mut self) {
        self.begin();
        let id = self.level.next_id();
        match self.selection {
            Some(Selection::Platform(old)) => {
                if let Some(p) = self.level.platforms.iter().find(|p| p.id == old) {
                    let mut p = p.clone();
                    p.id = id;
                    p.a += Vec2::splat(32.);
                    p.b += Vec2::splat(32.);
                    self.level.platforms.push(p);
                    self.selection = Some(Selection::Platform(id));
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

//! In-memory document tabs, independent of files, windows and graphics.
use crate::{document::Level, editor::Editor};
use glam::vec2;
use serde::Serialize;

struct Tab {
    id: u64,
    source: String,
    editor: Option<Editor>,
}
pub struct DocumentTabs {
    tabs: Vec<Tab>,
    active: usize,
    next_id: u64,
}
#[derive(Serialize)]
pub struct TabInfo<'a> {
    pub id: u64,
    pub source: &'a str,
    pub name: &'a str,
    pub dirty: bool,
    pub active: bool,
}
impl Default for DocumentTabs {
    fn default() -> Self {
        Self {
            tabs: vec![Tab {
                id: 0,
                source: String::new(),
                editor: None,
            }],
            active: 0,
            next_id: 1,
        }
    }
}
impl DocumentTabs {
    pub fn source(&self) -> &str {
        &self.tabs[self.active].source
    }
    pub fn info<'a>(&'a self, active: &'a Editor) -> Vec<TabInfo<'a>> {
        self.tabs
            .iter()
            .enumerate()
            .map(|(i, tab)| {
                let editor = if i == self.active {
                    active
                } else {
                    tab.editor.as_ref().expect("Parked editor")
                };
                TabInfo {
                    id: tab.id,
                    source: &tab.source,
                    name: &editor.level.name,
                    dirty: editor.dirty(),
                    active: i == self.active,
                }
            })
            .collect()
    }
    pub fn switch(&mut self, active: &mut Editor, id: u64) -> Result<(), String> {
        let index = self
            .tabs
            .iter()
            .position(|t| t.id == id)
            .ok_or("Tab no longer exists")?;
        if index != self.active {
            let next = self.tabs[index].editor.take().expect("Parked editor");
            self.tabs[self.active].editor = Some(std::mem::replace(active, next));
            self.active = index;
        }
        Ok(())
    }
    pub fn open(
        &mut self,
        active: &mut Editor,
        level: Level,
        source: String,
    ) -> Result<(), String> {
        if !source.is_empty()
            && let Some(tab) = self.tabs.iter().find(|t| t.source == source)
        {
            return self.switch(active, tab.id);
        }
        if self.tabs.len() >= 100 {
            return Err("Close a tab before opening more (100 tab limit)".into());
        }
        let mut editor = Editor::new(level);
        editor.camera = editor.level.spawn + vec2(100., -80.);
        let id = self.next_id;
        self.next_id += 1;
        self.tabs.push(Tab {
            id,
            source,
            editor: Some(editor),
        });
        self.switch(active, id)
    }
    pub fn bind(&mut self, source: String) -> Result<(), String> {
        if !source.is_empty()
            && self
                .tabs
                .iter()
                .enumerate()
                .any(|(i, t)| i != self.active && t.source == source)
        {
            return Err("That level is already open in another tab".into());
        }
        self.tabs[self.active].source = source;
        Ok(())
    }
    /// The caller asks about unsaved work before requesting discard.
    pub fn close(&mut self, active: &mut Editor, id: u64, discard: bool) -> Result<(), String> {
        if self.tabs.len() == 1 {
            return Err("Keep at least one level open".into());
        }
        let index = self
            .tabs
            .iter()
            .position(|t| t.id == id)
            .ok_or("Tab no longer exists")?;
        let editor = if index == self.active {
            &*active
        } else {
            self.tabs[index].editor.as_ref().expect("Parked editor")
        };
        if editor.dirty() && !discard {
            return Err("Save or export this level before closing, or discard its edits".into());
        }
        if index == self.active {
            let next = if index == 0 { 1 } else { index - 1 };
            self.switch(active, self.tabs[next].id)?;
        }
        self.tabs.remove(index);
        if self.active > index {
            self.active -= 1;
        }
        Ok(())
    }
}

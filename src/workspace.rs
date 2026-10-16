//! Native level workspace. Documents, file operations and tab history stay headless.
use crate::{document::Level, editor::Editor};
use glam::vec2;
use std::{
    fs,
    io::Write,
    path::{Component, Path, PathBuf},
};

pub struct LevelTab {
    pub path: Option<PathBuf>,
    // The active editor lives in App; parked editors retain their entire history.
    editor: Option<Editor>,
    disk_text: Option<String>,
}
pub struct Workspace {
    pub root: PathBuf,
    pub tabs: Vec<LevelTab>,
    pub active: usize,
}
#[derive(Clone)]
pub struct Entry {
    pub path: PathBuf,
    pub children: Option<Vec<Entry>>,
}
impl Workspace {
    pub fn new(root: PathBuf, path: Option<PathBuf>) -> Self {
        let disk_text = path.as_ref().and_then(|p| fs::read_to_string(p).ok());
        Self {
            root,
            tabs: vec![LevelTab {
                path,
                editor: None,
                disk_text,
            }],
            active: 0,
        }
    }
    pub fn editor<'a>(&'a self, active: &'a Editor, index: usize) -> &'a Editor {
        if index == self.active {
            active
        } else {
            self.tabs[index].editor.as_ref().expect("Parked tab")
        }
    }
    pub fn dirty(&self, active: &Editor, index: usize) -> bool {
        self.tabs[index].path.is_none() || self.editor(active, index).dirty()
    }
    pub fn switch(&mut self, active: &mut Editor, index: usize) {
        if index == self.active || index >= self.tabs.len() {
            return;
        }
        let next = self.tabs[index].editor.take().expect("Parked tab");
        self.tabs[self.active].editor = Some(std::mem::replace(active, next));
        self.active = index;
    }
    pub fn add(&mut self, active: &mut Editor, level: Level) {
        let mut editor = Editor::new(level);
        editor.camera = editor.level.spawn + vec2(100., -80.);
        self.tabs.push(LevelTab {
            path: None,
            editor: Some(editor),
            disk_text: None,
        });
        self.switch(active, self.tabs.len() - 1);
    }
    pub fn open(&mut self, active: &mut Editor, path: &Path) -> Result<(), String> {
        let path = path.canonicalize().map_err(|e| e.to_string())?;
        if let Some(i) = self
            .tabs
            .iter()
            .position(|tab| tab.path.as_ref() == Some(&path))
        {
            self.switch(active, i);
            return Ok(());
        }
        let text = read_level(&path)?;
        let level = Level::from_json(&text)?;
        self.add(active, level);
        self.tabs[self.active].path = Some(path);
        self.tabs[self.active].disk_text = Some(text);
        Ok(())
    }
    /// UI obtains Save/Discard/Cancel before calling this for a dirty tab.
    pub fn close(&mut self, active: &mut Editor, index: usize) {
        if index >= self.tabs.len() {
            return;
        }
        if self.tabs.len() == 1 {
            self.add(active, new_level());
        } else if index == self.active {
            self.switch(active, if index == 0 { 1 } else { index - 1 });
        }
        self.tabs.remove(index);
        if self.active > index {
            self.active -= 1;
        }
    }
    pub fn save(&mut self, active: &mut Editor) -> Result<(), String> {
        let tab = &mut self.tabs[self.active];
        let path = tab.path.as_ref().ok_or("Choose a filename with Save As")?;
        let disk = fs::read_to_string(path).map_err(|e| {
            format!(
                "Could not read {}: {e}. Use Save As to preserve your edits.",
                path.display()
            )
        })?;
        if Some(&disk) != tab.disk_text.as_ref() {
            return Err(
                "File changed outside the editor. Use Save As to preserve both versions.".into(),
            );
        }
        let text = active.level.to_json()?;
        write_atomic(path, &text, true)?;
        tab.disk_text = Some(text);
        active.mark_saved();
        Ok(())
    }
    pub fn save_as(&mut self, active: &mut Editor, relative: &str) -> Result<(), String> {
        let path = self.destination(relative, false)?;
        let text = active.level.to_json()?;
        write_atomic(&path, &text, false)?;
        let tab = &mut self.tabs[self.active];
        tab.path = Some(path);
        tab.disk_text = Some(text);
        active.mark_saved();
        Ok(())
    }
    pub fn duplicate(
        &mut self,
        active: &mut Editor,
        source: &Path,
        relative: &str,
    ) -> Result<(), String> {
        let source = source.canonicalize().map_err(|e| e.to_string())?;
        let mut level = if let Some(i) = self
            .tabs
            .iter()
            .position(|tab| tab.path.as_ref() == Some(&source))
        {
            self.editor(active, i).level.clone()
        } else {
            Level::from_json(&read_level(&source)?)?
        };
        let path = self.destination(relative, false)?;
        level.name = path.file_stem().unwrap().to_string_lossy().into_owned();
        write_atomic(&path, &level.to_json()?, false)?;
        self.open(active, &path)
    }
    pub fn rename(&mut self, source: &Path, relative: &str) -> Result<(), String> {
        let source = self.member(source)?;
        let target = self.destination(relative, source.is_dir())?;
        if target.exists() {
            return Err("That name already exists".into());
        }
        fs::rename(&source, &target).map_err(|e| e.to_string())?;
        for tab in &mut self.tabs {
            if let Some(path) = &tab.path
                && let Ok(tail) = path.strip_prefix(&source)
            {
                tab.path = Some(if tail.as_os_str().is_empty() {
                    target.clone()
                } else {
                    target.join(tail)
                });
            }
        }
        Ok(())
    }
    pub fn create_folder(&self, relative: &str) -> Result<(), String> {
        fs::create_dir(self.destination(relative, true)?).map_err(|e| e.to_string())
    }
    /// Reversible removal: files stay inside the workspace's .trash directory.
    /// Open tabs are closed separately by the UI after its dirty-document prompt.
    pub fn trash(&self, source: &Path) -> Result<PathBuf, String> {
        let source = self.member(source)?;
        if !source.is_file() {
            return Err("Only level files can be moved to trash".into());
        }
        let trash = self.root.join(".trash");
        if trash.is_symlink() {
            return Err("Trash must not be a symbolic link".into());
        }
        fs::create_dir_all(&trash).map_err(|e| e.to_string())?;
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|e| e.to_string())?
            .as_nanos();
        let target = trash.join(format!(
            "{stamp}-{}",
            source.file_name().unwrap().to_string_lossy()
        ));
        fs::rename(source, &target).map_err(|e| e.to_string())?;
        Ok(target)
    }
    pub fn tree(&self) -> Result<Vec<Entry>, String> {
        fn scan(root: &Path, depth: usize, remaining: &mut usize) -> Result<Vec<Entry>, String> {
            if depth > 16 || *remaining == 0 {
                return Ok(vec![]);
            }
            let mut entries = vec![];
            for entry in fs::read_dir(root).map_err(|e| e.to_string())? {
                let entry = entry.map_err(|e| e.to_string())?;
                let name = entry.file_name();
                let name = name.to_string_lossy();
                let kind = entry.file_type().map_err(|e| e.to_string())?;
                if name.starts_with('.') || kind.is_symlink() || name == "campaign.json" {
                    continue;
                }
                let path = entry.path();
                if kind.is_dir() || path.extension().is_some_and(|e| e == "json") {
                    if *remaining == 0 {
                        break;
                    }
                    *remaining -= 1;
                    let children = if kind.is_dir() {
                        Some(scan(&path, depth + 1, remaining)?)
                    } else {
                        None
                    };
                    entries.push(Entry { path, children });
                }
            }
            entries.sort_by(|a, b| {
                b.children
                    .is_some()
                    .cmp(&a.children.is_some())
                    .then_with(|| a.path.cmp(&b.path))
            });
            Ok(entries)
        }
        scan(&self.root, 0, &mut 2048)
    }
    fn member(&self, path: &Path) -> Result<PathBuf, String> {
        let path = path.canonicalize().map_err(|e| e.to_string())?;
        if !path.starts_with(&self.root) || path == self.root {
            return Err("Choose a file or folder inside this workspace".into());
        }
        Ok(path)
    }
    fn destination(&self, relative: &str, folder: bool) -> Result<PathBuf, String> {
        let relative = Path::new(relative.trim());
        if relative.as_os_str().is_empty()
            || relative
                .components()
                .any(|c| !matches!(c, Component::Normal(_)))
        {
            return Err("Enter a relative name inside the workspace, without ..".into());
        }
        if relative
            .components()
            .any(|c| c.as_os_str().to_string_lossy().starts_with('.'))
        {
            return Err("Names must not start with a dot".into());
        }
        let mut path = self.root.join(relative);
        if !folder && path.extension().is_none() {
            path.set_extension("json");
        }
        if !folder && path.extension().is_none_or(|e| e != "json") {
            return Err("Level filenames must end in .json".into());
        }
        let parent = path
            .parent()
            .unwrap()
            .canonicalize()
            .map_err(|e| e.to_string())?;
        if !parent.starts_with(&self.root) {
            return Err("Destination must stay inside the workspace".into());
        }
        Ok(parent.join(path.file_name().unwrap()))
    }
}
pub fn new_level() -> Level {
    let mut level = Level::demo();
    level.name = "Untitled".into();
    level.objects.clear();
    level.treats.clear();
    level.surfaces.truncate(1);
    level.exit = level.spawn + vec2(400., 0.);
    level
}
fn read_level(path: &Path) -> Result<String, String> {
    if fs::metadata(path).map_err(|e| e.to_string())?.len() > 4_000_000 {
        return Err("Level exceeds 4 MB".into());
    }
    fs::read_to_string(path).map_err(|e| e.to_string())
}
fn write_atomic(path: &Path, text: &str, replace: bool) -> Result<(), String> {
    let temp = path.with_extension(format!("{}.tmp", std::process::id()));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp)
        .map_err(|e| e.to_string())?;
    let result = (|| -> std::io::Result<()> {
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        if replace {
            fs::rename(&temp, path)
        } else {
            // Atomic no-clobber publication, including a name created since the dialog opened.
            fs::hard_link(&temp, path)
        }
    })();
    drop(file);
    let _ = fs::remove_file(temp);
    result.map_err(|e| e.to_string())
}

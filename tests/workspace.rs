#![cfg(not(target_arch = "wasm32"))]
use glam::vec2;
use nelinka::{
    document::Level,
    editor::Editor,
    simulation::{Game, Input},
    workspace::{Workspace, new_level},
};
use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicUsize, Ordering},
};
static NEXT: AtomicUsize = AtomicUsize::new(0);
struct Fixture {
    root: PathBuf,
}
impl Fixture {
    fn new() -> Self {
        let root = std::env::temp_dir().join(format!(
            "nelinka-workspace-test-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&root).unwrap();
        Self {
            root: root.canonicalize().unwrap(),
        }
    }
    fn file(&self, name: &str) -> PathBuf {
        let path = self.root.join(name);
        fs::write(&path, new_level().to_json().unwrap()).unwrap();
        path
    }
    fn workspace(&self) -> (Workspace, Editor) {
        (
            Workspace::new(self.root.clone(), None),
            Editor::new(new_level()),
        )
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}
#[test]
fn tabs_preserve_independent_undo_camera_selection_and_playtest_snapshots() {
    let f = Fixture::new();
    let (mut w, mut e) = f.workspace();
    e.begin();
    e.level.name = "First edit".into();
    e.commit().unwrap();
    e.camera = vec2(900., 500.);
    e.zoom = 2.3;
    e.selection = Some(nelinka::editor::Selection::Spawn);
    w.add(&mut e, new_level());
    e.begin();
    e.level.name = "Second edit".into();
    e.commit().unwrap();
    let mut g = Game::new(&e.level, None);
    g.step(Input::default());
    w.switch(&mut e, 0);
    assert_eq!(e.level.name, "First edit");
    assert_eq!(e.camera, vec2(900., 500.));
    assert_eq!(e.zoom, 2.3);
    assert_eq!(e.selection, Some(nelinka::editor::Selection::Spawn));
    e.undo();
    assert_eq!(e.level.name, "Untitled");
    e.redo();
    assert_eq!(e.level.name, "First edit");
    w.switch(&mut e, 1);
    assert_eq!(e.level.name, "Second edit");
    e.undo();
    assert_eq!(e.level.name, "Untitled");
    assert_eq!(g.level.name, "Second edit");
    w.close(&mut e, 1);
    assert_eq!(e.level.name, "First edit");
    w.close(&mut e, 0);
    assert_eq!(w.tabs.len(), 1);
    assert_eq!(e.level.name, "Untitled");
}
#[test]
fn open_reuses_existing_tab_and_invalid_files_leave_it_untouched() {
    let f = Fixture::new();
    let file = f.file("one.json");
    let (mut w, mut e) = f.workspace();
    w.open(&mut e, &file).unwrap();
    e.begin();
    e.level.name = "Unsaved".into();
    e.commit().unwrap();
    w.switch(&mut e, 0);
    w.open(&mut e, &file).unwrap();
    assert_eq!(w.tabs.len(), 2);
    assert_eq!(e.level.name, "Unsaved");
    let bad = f.root.join("bad.json");
    fs::write(&bad, "{\"version\":999}").unwrap();
    assert!(w.open(&mut e, &bad).is_err());
    assert_eq!(e.level.name, "Unsaved");
    assert_eq!(w.tabs.len(), 2);
}
#[test]
fn save_targets_active_file_and_protects_external_changes_and_existing_names() {
    let f = Fixture::new();
    let file = f.file("one.json");
    let (mut w, mut e) = f.workspace();
    w.open(&mut e, &file).unwrap();
    e.begin();
    e.level.name = "Saved".into();
    e.commit().unwrap();
    w.save(&mut e).unwrap();
    assert!(!w.dirty(&e, w.active));
    assert_eq!(
        Level::from_json(&fs::read_to_string(&file).unwrap())
            .unwrap()
            .name,
        "Saved"
    );
    let external = new_level().to_json().unwrap();
    fs::write(&file, &external).unwrap();
    e.begin();
    e.level.name = "Local edit".into();
    e.commit().unwrap();
    assert!(w.save(&mut e).is_err());
    assert_eq!(fs::read_to_string(&file).unwrap(), external);
    assert!(w.save_as(&mut e, "one.json").is_err());
    assert!(e.dirty());
    w.save_as(&mut e, "copy").unwrap();
    assert!(!e.dirty());
    assert_eq!(
        w.tabs[w.active].path.as_ref().unwrap(),
        &f.root.join("copy.json")
    );
    assert!(w.save_as(&mut e, "../escape.json").is_err());
    assert!(w.save_as(&mut e, ".trash/hidden.json").is_err());
}
#[test]
fn folder_rename_updates_open_tabs_duplicate_uses_edits_and_trash_is_recoverable() {
    let f = Fixture::new();
    fs::create_dir(f.root.join("chapter")).unwrap();
    let file = f.file("chapter/one.json");
    let (mut w, mut e) = f.workspace();
    w.open(&mut e, &file).unwrap();
    e.begin();
    e.level.exit.x = 777.;
    e.commit().unwrap();
    w.rename(&f.root.join("chapter"), "forest").unwrap();
    assert_eq!(
        w.tabs[w.active].path.as_ref().unwrap(),
        &f.root.join("forest/one.json")
    );
    assert!(e.dirty());
    w.duplicate(&mut e, &f.root.join("forest/one.json"), "forest/two.json")
        .unwrap();
    assert_eq!(e.level.exit.x, 777.);
    assert_eq!(e.level.name, "two");
    assert!(
        w.rename(&f.root.join("forest/one.json"), "forest/two.json")
            .is_err()
    );
    let trash = w.trash(&f.root.join("forest/two.json")).unwrap();
    assert!(trash.exists());
    assert!(!f.root.join("forest/two.json").exists());
    let tree = w.tree().unwrap();
    assert_eq!(tree.len(), 1);
    assert_eq!(tree[0].children.as_ref().unwrap().len(), 1);
    w.switch(&mut e, 1);
    w.save(&mut e).unwrap();
    assert_eq!(
        Level::from_json(&fs::read_to_string(f.root.join("forest/one.json")).unwrap())
            .unwrap()
            .exit
            .x,
        777.
    );
}
#[cfg(unix)]
#[test]
fn explorer_and_destinations_do_not_follow_symlinks_outside_workspace() {
    let f = Fixture::new();
    let outside = Fixture::new();
    let (mut w, mut e) = f.workspace();
    std::os::unix::fs::symlink(&outside.root, f.root.join("link")).unwrap();
    assert!(w.tree().unwrap().is_empty());
    assert!(w.save_as(&mut e, "link/escape.json").is_err());
    assert!(w.trash(&outside.file("other.json")).is_err());
}

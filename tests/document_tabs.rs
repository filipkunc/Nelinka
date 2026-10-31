use glam::vec2;
use nelinka::{document::Level, document_tabs::DocumentTabs, editor::Editor};
#[test]
fn tabs_preserve_unsaved_documents_camera_and_independent_undo() {
    let mut editor = Editor::new(Level::demo());
    let mut tabs = DocumentTabs::default();
    editor.begin();
    editor.level.name = "First edited".into();
    editor.commit().unwrap();
    editor.camera = vec2(123., 456.);
    tabs.open(&mut editor, Level::demo(), "second".into())
        .unwrap();
    editor.begin();
    editor.level.name = "Second edited".into();
    editor.commit().unwrap();
    tabs.switch(&mut editor, 0).unwrap();
    assert_eq!(editor.level.name, "First edited");
    assert_eq!(editor.camera, vec2(123., 456.));
    editor.undo();
    assert_eq!(editor.level.name, Level::demo().name);
    // Opening the same source focuses its existing unsaved tab.
    tabs.open(&mut editor, Level::demo(), "second".into())
        .unwrap();
    assert_eq!(tabs.info(&editor).len(), 2);
    assert_eq!(editor.level.name, "Second edited");
    editor.undo();
    assert_eq!(editor.level.name, Level::demo().name);
    editor.redo();
    assert_eq!(editor.level.name, "Second edited");
    assert!(tabs.close(&mut editor, 1, false).is_err());
    tabs.close(&mut editor, 1, true).unwrap();
    assert_eq!(tabs.info(&editor).len(), 1);
    assert!(tabs.close(&mut editor, 0, true).is_err());
}
#[test]
fn sources_cannot_bind_two_tabs_to_one_saved_document() {
    let mut editor = Editor::new(Level::demo());
    let mut tabs = DocumentTabs::default();
    tabs.bind("library:a".into()).unwrap();
    tabs.open(&mut editor, Level::demo(), "chapter:b".into())
        .unwrap();
    assert!(tabs.bind("library:a".into()).is_err());
    assert!(tabs.switch(&mut editor, 100).is_err());
}

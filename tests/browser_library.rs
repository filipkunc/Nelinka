use nelinka::{browser_library::BrowserLibrary, document::Level};
#[test]
fn saves_and_reorders_chapters_without_changing_library_originals() {
    let mut library = BrowserLibrary::default();
    let source = library.save("", Level::demo()).unwrap();
    library.add_chapter(&source).unwrap();
    library.add_chapter(&source).unwrap();
    let chapter = library.view().chapters[0].source.clone();
    library.move_chapter(&chapter, false).unwrap();
    let mut edited = library.level(&chapter).unwrap().clone();
    edited.name = "Edited chapter".into();
    library.save(&chapter, edited).unwrap();
    assert_eq!(library.campaign.levels[1].name, "Edited chapter");
    assert_eq!(library.level(&source).unwrap(), &Level::demo());
    let restored = BrowserLibrary::from_json(&library.to_json().unwrap()).unwrap();
    assert_eq!(restored.level(&source).unwrap(), &Level::demo());
    assert_eq!(
        restored.export_campaign().unwrap().levels[1].name,
        "Edited chapter"
    );
}
#[test]
fn old_library_format_migrates_levels_and_rejects_invalid_documents() {
    let mut library = BrowserLibrary::default();
    library.save("", Level::demo()).unwrap();
    let mut value: serde_json::Value = serde_json::from_str(&library.to_json().unwrap()).unwrap();
    value["levels"][0]["id"] = "previous-uuid".into();
    value["levels"][0]["level"]["version"] = 7.into();
    let migrated = BrowserLibrary::from_json(&value.to_string()).unwrap();
    assert_eq!(
        migrated.level("library:previous-uuid").unwrap().version,
        nelinka::document::VERSION
    );
    value["levels"][0]["level"]["version"] = 999.into();
    assert!(BrowserLibrary::from_json(&value.to_string()).is_err());
    for malformed in ["null", "[]", "42", "{}"] {
        assert!(BrowserLibrary::from_json(malformed).is_err());
    }
    assert!(library.export_campaign().is_err());
    assert!(library.import_campaign("{}").is_err());
    assert!(library.rename_campaign("").is_err());
}

#[test]
fn builtin_customization_is_a_complete_independent_campaign_and_protects_drafts() {
    use nelinka::campaign;
    let originals: Vec<_> = (0..campaign::COUNT)
        .map(|i| campaign::level(i).unwrap())
        .collect();
    let mut library = BrowserLibrary::default();
    let saved = library.save("", Level::demo()).unwrap();
    library.customize_builtin(false).unwrap();
    let sources: Vec<_> = library
        .view()
        .chapters
        .into_iter()
        .map(|c| c.source)
        .collect();
    let fork = library.export_campaign().unwrap();
    assert_eq!(fork.levels.len(), campaign::COUNT);
    for (i, chapter) in campaign::chapters().iter().enumerate() {
        let mut expected = originals[i].clone();
        expected.name = chapter.title.clone();
        assert_eq!(fork.levels[i], expected);
    }
    let mut edit = library.level(&sources[0]).unwrap().clone();
    edit.exit.x += 16.;
    library.save(&sources[0], edit.clone()).unwrap();
    let before = library.to_json().unwrap();
    assert!(library.customize_builtin(false).is_err());
    assert_eq!(library.to_json().unwrap(), before);
    assert_eq!(library.export_campaign().unwrap().levels[0], edit);
    for (i, original) in originals.iter().enumerate() {
        assert_eq!(&campaign::level(i).unwrap(), original);
    }
    library.customize_builtin(true).unwrap();
    assert!(sources.iter().all(|source| library.level(source).is_err()));
    assert_eq!(library.level(&saved).unwrap(), &Level::demo());
    let restored = BrowserLibrary::from_json(&library.to_json().unwrap()).unwrap();
    assert_eq!(
        restored.export_campaign().unwrap().levels.len(),
        campaign::COUNT
    );
}

use nelinka::{
    campaign,
    objects::ObjectKind,
    simulation::{Game, Input},
};

// Walk and jump through authored waypoints using only the public player inputs.
// Coordinates are feet positions on landing surfaces, not teleports.
fn route(index: usize, points: &[(f32, f32)]) {
    let level = nelinka::document::Level::from_json(
        [
            include_str!("../old_levels/koruny.json"),
            include_str!("../old_levels/rokle.json"),
            include_str!("../old_levels/navrat.json"),
        ][index - 2],
    )
    .unwrap();
    let mut g = Game::new(&level, None);
    let mut tick = 0usize;
    for &(x, y) in points {
        let mut reached = false;
        for t in 0..2400 {
            if g.won || g.grounded && (g.feet().x - x).abs() < 12. && (g.feet().y - y).abs() < 20. {
                reached = true;
                break;
            }
            g.step_with_fall(
                Input {
                    direction: ((x - g.position.x) / 18.).clamp(-1., 1.),
                    jump: y < g.feet().y + 30. && t % 100 < 90,
                    bark: tick.is_multiple_of(2),
                },
                y > g.feet().y + 60. && t % 100 == 0,
            );
            tick += 1;
            assert_eq!(
                g.respawn_count,
                0,
                "{} waypoint ({x},{y}), feet {:?}",
                level.name,
                g.feet()
            );
        }
        assert!(
            reached,
            "{} waypoint ({x},{y}), feet {:?}",
            level.name,
            g.feet()
        );
        for _ in 0..2 {
            g.step(Input::default());
        }
    }
    assert!(
        g.won,
        "{} did not finish: {:?}, rescued {:?}, key {}",
        level.name,
        g.feet(),
        g.rescued(),
        g.has_key()
    );
    assert_eq!(g.rescued(), (3, 3));
    assert!(g.has_key());
    assert_eq!(g.respawn_count, 0);
    assert!(
        g.objects
            .iter()
            .zip(&level.objects)
            .any(|(s, o)| o.kind == ObjectKind::Secret && s.activated)
    );
    assert_eq!(g.level, level);
}
#[test]
fn canopy_route() {
    route(
        2,
        &[
            (360., 396.),
            (520., 257.),
            (720., 175.),
            (976., 73.),
            (1000., 480.),
            (1480., 400.),
            (1552., 400.),
            (1696., 416.),
            (1904., 391.),
            (2104., 400.),
            (2350., 369.),
            (2580., 336.),
            (2760., 406.),
            (2920., 288.),
            (3144., 202.),
            (3360., 192.),
            (3560., 192.),
        ],
    );
}
#[test]
fn gorge_route() {
    route(
        3,
        &[
            (400., 400.),
            (544., 291.),
            (588., 283.),
            (700., 220.),
            (760., 211.),
            (960., 480.),
            (1360., 400.),
            (1524., 386.),
            (1668., 370.),
            (1812., 354.),
            (1960., 352.),
            (2100., 336.),
            (2288., 304.),
            (2560., 400.),
            (2784., 392.),
            (3008., 368.),
            (3168., 344.),
            (3376., 336.),
            (3568., 128.),
            (3832., 102.),
            (4016., 154.),
            (4144., 128.),
            (4384., 128.),
        ],
    );
}
#[test]
fn finale_route() {
    route(
        4,
        &[
            (360., 376.),
            (400., 282.),
            (464., 219.),
            (532., 210.),
            (624., 131.),
            (720., 115.),
            (864., 67.),
            (928., 78.),
            (1080., 237.),
            (1184., 223.),
            (1712., 448.),
            (1776., 448.),
            (1960., 416.),
            (2160., 400.),
            (2352., 384.),
            (2496., 371.),
            (2720., 320.),
            (3040., 416.),
            (3220., 402.),
            (3372., 386.),
            (3524., 370.),
            (3556., 370.),
            (3704., 336.),
            (3740., 336.),
            (3936., 323.),
            (4208., 132.),
            (4304., 117.),
            (4448., 67.),
            (4592., 145.),
            (4872., 145.),
            (4928., 156.),
            (5072., 160.),
            (5120., 160.),
            (5216., 160.),
        ],
    );
}

#[test]
fn campaign_manifest_matches_documents_and_old_saves_migrate_safely() {
    let chapters = campaign::chapters();
    assert_eq!(chapters.len(), campaign::COUNT);
    for (i, chapter) in chapters.iter().enumerate() {
        let disk = std::fs::read_to_string(format!("levels/{}.json", chapter.id)).unwrap();
        assert_eq!(
            campaign::level(i).unwrap(),
            nelinka::document::Level::from_json(&disk).unwrap()
        );
    }
    let mut old = campaign::Progress {
        version: 1,
        current: 4,
        completed: [true; campaign::COUNT],
        ..Default::default()
    };
    // A valid old pickup ID must never activate an unrelated new object.
    let legacy =
        nelinka::document::Level::from_json(include_str!("../old_levels/paseka.json")).unwrap();
    old.runs[0].activated.push(
        legacy
            .objects
            .iter()
            .find(|o| o.kind == ObjectKind::Duckling)
            .unwrap()
            .id,
    );
    assert_eq!(
        campaign::Progress::from_json(&legacy_json(&old)).unwrap(),
        campaign::Progress::default()
    );
    old.runs[0].activated.push(u32::MAX);
    assert!(campaign::Progress::from_json(&legacy_json(&old)).is_err());
    old.version = 99;
    assert!(campaign::Progress::from_json(&legacy_json(&old)).is_err());
}

#[test]
fn previous_campaign_preserves_unchanged_chapters_and_resets_replacements() {
    let mut old = campaign::Progress {
        version: 2,
        current: 3,
        completed: [true; campaign::COUNT],
        ..Default::default()
    };
    let first = campaign::level(0).unwrap();
    old.runs[0].collected.push(first.treats[0].id);
    let previous =
        nelinka::document::Level::from_json(include_str!("../old_levels/koruny.json")).unwrap();
    old.runs[2].collected.push(previous.treats[0].id);
    let migrated = campaign::Progress::from_json(&legacy_json(&old)).unwrap();
    assert_eq!(migrated.version, 5);
    assert_eq!(migrated.current, 3);
    assert_eq!(migrated.completed, [true, true, false, false, false]);
    assert_eq!(migrated.runs[0], old.runs[0]);
    assert_eq!(migrated.runs[2], campaign::RunProgress::default());
    old.runs[2].collected.push(u32::MAX);
    assert!(campaign::Progress::from_json(&legacy_json(&old)).is_err());
}

fn legacy_json(progress: &campaign::Progress) -> String {
    let mut value = serde_json::to_value(progress).unwrap();
    for field in ["completed", "best_treats", "secrets", "runs"] {
        value[field].as_array_mut().unwrap().truncate(5);
    }
    value.to_string()
}

#[test]
fn five_chapter_saves_preserve_all_authored_chapters() {
    let mut old = campaign::Progress {
        version: 3,
        current: 4,
        completed: [true; campaign::COUNT],
        ..Default::default()
    };
    let level = campaign::level(4).unwrap();
    if let Some(treat) = level.treats.first() {
        old.runs[4].collected.push(treat.id);
    }
    let migrated = campaign::Progress::from_json(&legacy_json(&old)).unwrap();
    assert_eq!(migrated.version, 5);
    assert_eq!(migrated.current, 4);
    assert_eq!(&migrated.runs[..5], &old.runs[..5]);
    assert_eq!(migrated.completed, [true; campaign::COUNT]);
    assert_eq!(
        campaign::Progress::from_json(&serde_json::to_string(&migrated).unwrap()).unwrap(),
        migrated
    );
}

#[test]
fn removing_burrow_preserves_progress_and_redirects_to_finale() {
    let progress = campaign::Progress {
        completed: [true; campaign::COUNT],
        ..Default::default()
    };
    let mut value = serde_json::to_value(&progress).unwrap();
    value["version"] = serde_json::json!(4);
    for (field, extra) in [
        ("completed", serde_json::json!(true)),
        ("best_treats", serde_json::json!(0)),
        ("secrets", serde_json::json!(false)),
        (
            "runs",
            serde_json::to_value(campaign::RunProgress::default()).unwrap(),
        ),
    ] {
        value[field].as_array_mut().unwrap().push(extra);
    }
    for current in 0..6 {
        value["current"] = serde_json::json!(current);
        let migrated = campaign::Progress::from_json(&value.to_string()).unwrap();
        assert_eq!(migrated.current, current.min(4));
        assert_eq!(migrated.version, 5);
        assert_eq!(migrated.completed, progress.completed);
        assert_eq!(migrated.runs, progress.runs);
    }
    value["runs"][5]["checkpoint"] = serde_json::json!(u32::MAX);
    assert!(campaign::Progress::from_json(&value.to_string()).is_err());
}

#[test]
fn reworked_finale_drops_retired_rescue_and_gate_references() {
    let mut progress = campaign::Progress {
        version: 3,
        ..Default::default()
    };
    progress.runs[4].activated = vec![10, 31];
    progress.completed[4] = true;
    let migrated = campaign::Progress::from_json(&legacy_json(&progress)).unwrap();
    assert!(migrated.runs[4].activated.is_empty());
    assert!(migrated.completed[4]);
    progress.runs[4].activated.push(u32::MAX);
    assert!(campaign::Progress::from_json(&legacy_json(&progress)).is_err());
}

#[test]
fn skoky_campaign_export_update_preserves_existing_progress() {
    // IDs and score from the built-in chapter before the 2026-11-01 authored update.
    let mut previous = campaign::Progress {
        current: 2,
        ..Default::default()
    };
    previous.completed[2] = true;
    previous.best_treats[2] = 16;
    previous.runs[2] = campaign::RunProgress {
        checkpoint: Some(40),
        activated: vec![3, 38, 61, 62],
        collected: vec![
            19, 20, 21, 22, 23, 24, 25, 26, 27, 54, 55, 56, 57, 58, 59, 60,
        ],
    };
    let restored =
        campaign::Progress::from_json(&serde_json::to_string(&previous).unwrap()).unwrap();
    assert_eq!(restored, previous);
    let level = campaign::level(2).unwrap();
    let mut game = Game::new(&level, None);
    game.restore_progress(&restored.runs[2]).unwrap();
    assert_eq!(game.checkpoint, Some(40));
    assert_eq!(game.rescued(), (1, 1));
    assert!(game.has_key());
    assert_eq!(game.collected.iter().filter(|&&value| value).count(), 16);
    let added = level.treats.iter().position(|t| t.id == 69).unwrap();
    assert!(!game.collected[added]);
    assert_eq!(game.level, level);
}

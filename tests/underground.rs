use glam::{Vec2, vec2};
use nelinka::{
    document::{Level, Material, VERSION},
    draw_order::{DrawItem, draw_order},
    editor::{Editor, Selection, Tool, make_surface},
    objects::{Object, ObjectKind},
    simulation::{Game, Input},
};

fn burrow() -> Level {
    Level::from_json(include_str!("../levels/burrow.json")).unwrap()
}

#[test]
fn old_documents_migrate_but_cannot_claim_new_types() {
    let level = Level::demo();
    let mut value = serde_json::to_value(&level).unwrap();
    value["version"] = 5.into();
    assert_eq!(Level::from_json(&value.to_string()).unwrap(), level);
    value["surfaces"][0]["material"] = "rock".into();
    assert!(Level::from_json(&value.to_string()).is_err());
    value["version"] = VERSION.into();
    assert_eq!(
        Level::from_json(&value.to_string()).unwrap().surfaces[0].material,
        Material::Rock
    );
    let mut value = serde_json::to_value(burrow()).unwrap();
    value["surfaces"] = serde_json::json!([]);
    value["version"] = 5.into();
    assert!(Level::from_json(&value.to_string()).is_err());
}

#[test]
fn cave_backdrop_is_editable_scenery_with_consistent_order() {
    let level = burrow();
    assert_eq!(Level::from_json(&level.to_json().unwrap()).unwrap(), level);
    assert_eq!(draw_order(&level)[0], DrawItem::Object(0));
    let mut editor = Editor::new(level.clone());
    editor.selection = Some(Selection::Surface(level.surfaces[0].id));
    editor.reorder_selection(false);
    assert_eq!(draw_order(&editor.level)[0], DrawItem::Surface(0));
    editor.undo();
    assert_eq!(editor.level, level);
    let mut without = level.clone();
    without.objects.remove(0);
    let mut a = Game::new(&level, Some(vec2(1100., 720.)));
    let mut b = Game::new(&without, Some(vec2(1100., 720.)));
    for _ in 0..240 {
        let input = Input {
            direction: 1.,
            jump: true,
            ..Input::default()
        };
        a.step(input);
        b.step(input);
        assert_eq!(a.position, b.position);
    }
    let backdrop = Object::new(100, ObjectKind::CaveBackdrop, Vec2::ZERO);
    assert_eq!(backdrop.handles().len(), 4);
    assert!(!backdrop.kind.platform());
}

#[test]
fn cave_details_place_resize_flip_and_undo_independently() {
    use nelinka::{editor::place_default, objects::ObjectHandle};
    let mut editor = Editor::new(Level::demo());
    for kind in [
        ObjectKind::CaveEdge,
        ObjectKind::HangingVines,
        ObjectKind::LooseRock,
        ObjectKind::GrassTuft,
    ] {
        let before = editor.level.clone();
        editor.begin();
        editor.selection = place_default(&mut editor.level, Tool::Object(kind), vec2(6000., 320.));
        editor.commit().unwrap();
        let placed = editor.level.clone();
        assert_eq!(placed.surfaces, before.surfaces);
        assert_eq!(placed.objects.len(), before.objects.len() + 1);
        assert_eq!(placed.objects[..before.objects.len()], before.objects);
        let object = placed.objects.last().unwrap();
        assert_eq!(
            editor.pick(object.position + vec2(0., 4.), 0.),
            Some(Selection::Object(object.id))
        );
        assert_eq!(object.handles().len(), 4);
        editor.begin();
        editor.resize_object(object, ObjectHandle::Corner, vec2(32., 48.));
        editor.level.objects.last_mut().unwrap().flip_x = true;
        editor.commit().unwrap();
        let edited = editor.level.clone();
        assert_eq!(
            edited.objects.last().unwrap().size,
            object.size + vec2(32., 48.)
        );
        assert_eq!(
            Level::from_json(&edited.to_json().unwrap()).unwrap(),
            edited
        );
        editor.undo();
        assert_eq!(editor.level, placed);
        editor.undo();
        assert_eq!(editor.level, before);
        editor.redo();
        assert_eq!(editor.level, placed);
        editor.redo();
        assert_eq!(editor.level, edited);
        editor.selection = Some(Selection::Object(object.id));
        editor.delete_selection();
        assert_eq!(editor.level, before);
        editor.undo();
        assert_eq!(editor.level, edited);
    }
}

#[test]
fn legacy_caves_become_editable_details_without_changing_authored_geometry_or_physics() {
    let raw: serde_json::Value =
        serde_json::from_str(include_str!("../levels/burrow.json")).unwrap();
    let mut original_value = raw.clone();
    original_value["version"] = VERSION.into();
    let original: Level = serde_json::from_value(original_value).unwrap();
    let migrated = Level::from_json(&raw.to_string()).unwrap();
    assert_eq!(migrated.surfaces, original.surfaces);
    assert_eq!(migrated.treats, original.treats);
    assert_eq!(migrated.objects[..original.objects.len()], original.objects);
    for kind in [
        ObjectKind::CaveEdge,
        ObjectKind::HangingVines,
        ObjectKind::LooseRock,
        ObjectKind::GrassTuft,
    ] {
        assert!(migrated.objects.iter().any(|o| o.kind == kind));
    }
    assert_eq!(
        Level::from_json(&migrated.to_json().unwrap()).unwrap(),
        migrated
    );
    let mut a = Game::new(&original, Some(vec2(1100., 720.)));
    let mut b = Game::new(&migrated, Some(vec2(1100., 720.)));
    for _ in 0..240 {
        let input = Input {
            direction: 1.,
            jump: true,
            ..Input::default()
        };
        a.step(input);
        b.step(input);
        assert_eq!(a.position, b.position);
    }
    assert_eq!(b.level, migrated);
    let mut falsely_old = serde_json::to_value(&migrated).unwrap();
    falsely_old["version"] = 7.into();
    assert!(Level::from_json(&falsely_old.to_string()).is_err());
}

#[test]
fn adjacent_legacy_backdrops_only_migrate_exposed_mouths_and_keep_their_layer() {
    let mut old = Level::demo();
    old.objects.clear();
    old.surfaces[0].a.x = -400.;
    for x in [0., 640.] {
        let mut backdrop = Object::new(old.next_id(), ObjectKind::CaveBackdrop, vec2(x, 0.));
        backdrop.size.y = 800.;
        old.layers.insert(backdrop.id, -7);
        old.objects.push(backdrop);
    }
    let mut json = serde_json::to_value(&old).unwrap();
    json["version"] = 7.into();
    let migrated = Level::from_json(&json.to_string()).unwrap();
    let edges: Vec<_> = migrated
        .objects
        .iter()
        .filter(|o| o.kind == ObjectKind::CaveEdge)
        .collect();
    // Both exposed ends have ground; the shared edge at 320 must stay undecorated.
    assert_eq!(edges.len(), 2);
    assert_eq!(edges[0].position.x, -320.);
    assert_eq!(edges[1].position.x, 960.);
    assert!(
        migrated
            .objects
            .iter()
            .filter(|o| o.kind.cave_detail())
            .all(|o| migrated.layer(o.id) == -7)
    );
    let fresh = Level::from_json(&old.to_json().unwrap()).unwrap();
    assert_eq!(
        fresh, old,
        "New backdrops must never add automatic decorations"
    );
}

#[test]
fn rock_roof_stops_jumps_and_rock_painting_is_solid() {
    let mut level = burrow();
    let roof = make_surface(
        Tool::Shape(Material::Rock),
        100,
        vec2(1100., 570.),
        vec2(1450., 600.),
    )
    .unwrap();
    assert!(!roof.one_way);
    level.surfaces.push(roof);
    let mut game = Game::new(&level, Some(vec2(1250., 720.)));
    for _ in 0..240 {
        game.step(Input {
            jump: true,
            ..Input::default()
        });
        assert!(
            game.position.y - nelinka::simulation::HALF.y >= 599.9,
            "Dog crossed the solid ceiling"
        );
    }
    assert_eq!(game.respawn_count, 0);
}

#[test]
fn burrow_can_be_explored_and_completed_without_mutating_the_level() {
    let level = burrow();
    let mut game = Game::new(&level, None);
    // First cross the low tunnel, then visit the optional raised secret shelf.
    for (x, y, jump) in [
        (1480., 720., false),
        (1780., 620., true),
        (1750., 530., true),
        (1810., 620., false),
        (2100., 620., true),
        (2160., 720., false),
        (2450., 567.25, false),
        (2610., 460., true),
        (3200., 320., false),
    ] {
        let mut reached = false;
        for tick in 0..3000 {
            if game.won
                || game.grounded
                    && (game.feet().x - x).abs() < 12.
                    && (game.feet().y - y).abs() < 22.
            {
                reached = true;
                break;
            }
            game.step_with_fall(
                Input {
                    direction: ((x - game.position.x) / 18.).clamp(-1., 1.),
                    jump: jump && tick % 120 < 90,
                    bark: tick % 2 == 0,
                },
                !jump && game.feet().y < y - 60.,
            );
            assert_eq!(game.respawn_count, 0);
        }
        assert!(
            reached,
            "Could not reach ({x}, {y}), feet {:?}",
            game.feet()
        );
    }
    assert!(game.won);
    assert_eq!(game.rescued(), (3, 3));
    assert!(game.has_key());
    assert!(
        game.objects
            .iter()
            .zip(&level.objects)
            .any(|(s, o)| o.kind == ObjectKind::Secret && s.activated)
    );
    assert_eq!(game.level, level);
}

#[test]
fn mine_lamps_migrate_safely_and_do_not_affect_movement() {
    let level = burrow();
    let mut old = level.clone();
    old.objects.retain(|o| o.kind != ObjectKind::MineLamp);
    let mut json = serde_json::to_value(&old).unwrap();
    json["version"] = 6.into();
    json["objects"] = serde_json::to_value(
        old.objects
            .iter()
            .filter(|o| !o.kind.cave_detail())
            .collect::<Vec<_>>(),
    )
    .unwrap();
    let migrated = Level::from_json(&json.to_string()).unwrap();
    assert_eq!(migrated.surfaces, old.surfaces);
    assert_eq!(
        migrated
            .objects
            .iter()
            .filter(|o| !o.kind.cave_detail())
            .collect::<Vec<_>>(),
        old.objects
            .iter()
            .filter(|o| !o.kind.cave_detail())
            .collect::<Vec<_>>()
    );
    json["objects"] = serde_json::to_value(&level.objects).unwrap();
    assert!(Level::from_json(&json.to_string()).is_err());
    let mut lit = Game::new(&level, Some(vec2(1100., 720.)));
    let mut unlit = Game::new(&old, Some(vec2(1100., 720.)));
    for _ in 0..360 {
        let input = Input {
            direction: 1.,
            jump: true,
            ..Input::default()
        };
        lit.step(input);
        unlit.step(input);
        assert_eq!(lit.position, unlit.position);
    }
    let mut editor = Editor::new(old.clone());
    editor.place_object(ObjectKind::MineLamp, vec2(1500., 352.));
    let saved = editor.level.to_json().unwrap();
    assert!(
        Level::from_json(&saved)
            .unwrap()
            .objects
            .iter()
            .any(|o| o.kind == ObjectKind::MineLamp)
    );
    editor.undo();
    assert_eq!(editor.level, old);
}

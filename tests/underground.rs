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
        (2450., 588.75, false),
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
    assert_eq!(Level::from_json(&json.to_string()).unwrap(), old);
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

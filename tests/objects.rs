use glam::{Vec2, vec2};
use nelinka::{document::*, editor::*, objects::*, simulation::*};
fn level() -> Level {
    Level {
        version: VERSION,
        season: Season::Meadow,
        layers: Default::default(),
        name: "Object mechanics".into(),
        spawn: vec2(100., 400.),
        exit: vec2(2000., 400.),
        surfaces: vec![Surface {
            id: 0,
            a: vec2(-400., 400.),
            b: vec2(2500., 400.),
            depth: 200.,
            material: Material::Grass,
            one_way: false,
        }],
        treats: vec![],
        objects: vec![],
    }
}
fn add(level: &mut Level, kind: ObjectKind, position: Vec2) -> usize {
    let index = level.objects.len();
    level
        .objects
        .push(Object::new(level.next_id(), kind, position));
    index
}
fn advance(g: &mut Game, seconds: f32, input: Input) {
    for _ in 0..(seconds / DT).ceil() as usize {
        g.step(input);
    }
}
#[test]
fn all_types_roundtrip_and_old_levels_migrate_without_id_changes() {
    let mut l = level();
    for kind in ObjectKind::ALL {
        add(&mut l, kind, vec2(600., 350.));
    }
    assert_eq!(Level::from_json(&l.to_json().unwrap()).unwrap(), l);
    let old = include_str!("../old_levels/meadow.json");
    let migrated = Level::from_json(old).unwrap();
    assert_eq!(migrated.version, VERSION);
    assert!(migrated.objects.is_empty());
    assert_eq!(migrated, Level::demo());
    let mut value: serde_json::Value = serde_json::from_str(old).unwrap();
    value["objects"] = serde_json::json!([]);
    assert!(Level::from_json(&value.to_string()).is_err());
    let tour = Level::from_json(include_str!("../levels/objects-tour.json")).unwrap();
    let burrow = Level::from_json(include_str!("../levels/burrow.json")).unwrap();
    let winter = Level::from_json(include_str!("../levels/stopy-ve-snehu.json")).unwrap();
    let autumn = Level::from_json(include_str!("../levels/podzimni-prehanka.json")).unwrap();
    for kind in ObjectKind::ALL {
        assert!(
            tour.objects
                .iter()
                .chain(&burrow.objects)
                .chain(&winter.objects)
                .chain(&autumn.objects)
                .any(|o| o.kind == kind)
        );
    }
}
#[test]
fn invalid_object_imports_are_rejected() {
    let mut l = level();
    add(&mut l, ObjectKind::Bee, vec2(400., 350.));
    let valid = l.clone();
    l.objects[0].id = 0;
    assert!(l.validate().is_err());
    l = valid.clone();
    l.objects[0].period = 0.;
    assert!(l.validate().is_err());
    l = valid.clone();
    l.objects[0].speed = f32::NAN;
    assert!(l.validate().is_err());
    l = valid.clone();
    l.objects[0].size.x = -3.;
    assert!(l.validate().is_err());
    l = valid.clone();
    l.objects[0].travel.y = f32::INFINITY;
    assert!(l.validate().is_err());
    l = valid.clone();
    l.objects[0].text = "x".repeat(161);
    assert!(l.validate().is_err());
    let json = valid.to_json().unwrap().replace("\"bee\"", "\"dragon\"");
    assert!(Level::from_json(&json).is_err());
    let json = valid
        .to_json()
        .unwrap()
        .replace("\"speed\": 85.0", "\"speed\": 85.0, \"surprise\": true");
    assert!(Level::from_json(&json).is_err());
}
#[test]
fn object_editing_transactions_and_snapshot_remain_independent() {
    let mut e = Editor::new(level());
    let before = e.level.clone();
    e.place_object(ObjectKind::FlowerBridge, vec2(600., 300.));
    let placed = e.level.clone();
    let id = placed.objects[0].id;
    let petal = placed.objects[0].platform_positions(vec2(600., 300.))[2];
    assert_eq!(e.pick(petal, 1.), Some(Selection::Object(id)));
    e.begin();
    e.level.objects[0].position += vec2(20., 0.);
    e.level.objects[0].position += vec2(40., 0.);
    e.commit().unwrap();
    e.undo();
    assert_eq!(e.level, placed);
    e.redo();
    e.selection = Some(Selection::Object(id));
    e.duplicate_selection();
    assert_ne!(e.level.objects[0].id, e.level.objects[1].id);
    let snapshot = e.level.clone();
    let mut g = Game::new(&e.level, None);
    advance(
        &mut g,
        3.,
        Input {
            bark: true,
            ..Input::default()
        },
    );
    g.respawn();
    g.restart();
    assert_eq!(g.level, snapshot);
    assert_eq!(e.level, snapshot);
    e.begin();
    e.erase_at(e.level.objects[1].position, 1.);
    e.erase_at(e.level.objects[0].position, 1.);
    e.commit().unwrap();
    assert!(e.level.objects.is_empty());
    e.undo();
    assert_eq!(e.level, snapshot);
    e.undo();
    e.undo();
    e.undo();
    assert_eq!(e.level, before);
}
#[test]
fn enemies_patrol_hop_bob_and_calm_for_the_original_durations() {
    for kind in [ObjectKind::Hedgehog, ObjectKind::Frog, ObjectKind::Bee] {
        let o = Object::new(1, kind, vec2(300., 400.));
        let mut s = ObjectState::new(&o);
        let mut min_y = 400.;
        let mut crouched = false;
        for i in 0..1200 {
            s.update(&o, i as f32 * DT, DT);
            min_y = f32::min(min_y, s.position.y);
            crouched |= s.phase == 1;
            assert!((s.position.x - 300.).abs() <= 80.01);
        }
        if kind == ObjectKind::Frog {
            assert!(min_y < 355.);
            assert!(crouched);
        }
        if kind == ObjectKind::Bee {
            assert!(min_y < 383.);
        }
        s.calm(&o);
        assert_eq!(s.asleep, kind.sleep_duration());
        let x = s.position.x;
        for i in 0..60 {
            s.update(&o, i as f32 * DT, DT);
        }
        assert_eq!(s.position.x, x);
        assert!(s.asleep > 0.);
    }
}
#[test]
fn bark_prevents_contact_respawn_but_holding_does_not_repeat_it() {
    let mut l = level();
    add(&mut l, ObjectKind::Hedgehog, vec2(100., 400.));
    let mut g = Game::new(&l, None);
    g.step(Input::default());
    assert_eq!(g.respawn_count, 1);
    assert!(g.invincible > 1.9);
    let mut g = Game::new(&l, None);
    g.step(Input {
        bark: true,
        ..Input::default()
    });
    assert_eq!(g.respawn_count, 0);
    assert!(g.objects[0].asleep > 3.9);
    advance(
        &mut g,
        1.,
        Input {
            bark: true,
            ..Input::default()
        },
    );
    assert_eq!(g.bark, 0.);
    g.step(Input::default());
    g.step(Input {
        bark: true,
        ..Input::default()
    });
    assert!(g.bark > 0.);
}
#[test]
fn checkpoints_preserve_rescues_keys_secrets_and_treats_restart_clears_them() {
    let mut l = level();
    for kind in [
        ObjectKind::Checkpoint,
        ObjectKind::Duckling,
        ObjectKind::Key,
        ObjectKind::Secret,
    ] {
        add(&mut l, kind, vec2(500., 400.));
    }
    add(&mut l, ObjectKind::SinkingStone, vec2(900., 350.));
    l.treats.push(Treat {
        id: 100,
        position: vec2(500., 378.),
    });
    let mut g = Game::new(&l, None);
    g.position = vec2(500., 378.);
    g.step(Input::default());
    assert_eq!(g.checkpoint, Some(l.objects[0].id));
    assert_eq!(g.rescued(), (1, 1));
    assert!(g.has_key());
    assert!(g.objects[3].activated);
    assert!(g.collected[0]);
    g.objects[4].sinking_at = g.time;
    g.respawn();
    assert_eq!(g.feet(), vec2(500., 400.));
    assert!(g.objects[4].sinking_at.is_infinite());
    assert_eq!(g.rescued(), (1, 1));
    assert_eq!(g.level, l);
    g.restart();
    assert_eq!(g.feet(), l.spawn);
    assert_eq!(g.checkpoint, None);
    assert!(!g.has_key());
    assert_eq!(g.rescued(), (0, 1));
    assert!(!g.collected[0]);
}
#[test]
fn closed_gate_blocks_both_sides_and_key_opens_it() {
    let mut l = level();
    let gate = add(&mut l, ObjectKind::Gate, vec2(300., 220.));
    let key = add(&mut l, ObjectKind::Key, vec2(700., 300.));
    let mut g = Game::new(&l, None);
    advance(
        &mut g,
        1.5,
        Input {
            direction: 1.,
            ..Input::default()
        },
    );
    assert!(g.position.x < 264.);
    assert!(!g.objects[gate].activated);
    g.objects[key].activated = true;
    advance(
        &mut g,
        0.8,
        Input {
            direction: 1.,
            ..Input::default()
        },
    );
    assert!(g.position.x > 350.);
    assert!(g.objects[gate].activated);
    let mut g = Game::new(&l, Some(vec2(450., 400.)));
    advance(
        &mut g,
        1.,
        Input {
            direction: -1.,
            ..Input::default()
        },
    );
    assert!(g.position.x > 336.);
}
#[test]
fn mushroom_launches_and_water_recovers_at_checkpoint() {
    let mut l = level();
    add(&mut l, ObjectKind::Mushroom, vec2(100., 380.));
    let mut g = Game::new(&l, Some(vec2(100., 330.)));
    for _ in 0..120 {
        g.step(Input::default());
        if g.objects[0].spring_at.is_finite() {
            break;
        }
    }
    assert!(g.velocity.y < -1000.);
    assert!(!g.grounded);
    assert!(g.objects[0].spring_at.is_finite());
    let mut l = level();
    add(&mut l, ObjectKind::Water, vec2(600., 350.));
    let mut g = Game::new(&l, None);
    g.position = vec2(600., 378.);
    g.step(Input::default());
    assert_eq!(g.respawn_count, 1);
    assert_eq!(g.feet(), l.spawn);
}
#[test]
fn platforms_carry_in_both_directions_and_jumping_releases_rider() {
    for kind in [ObjectKind::MovingLog, ObjectKind::LeafLift] {
        let mut l = level();
        l.surfaces.clear();
        add(&mut l, kind, vec2(300., 350.));
        let mut g = Game::new(&l, Some(vec2(300., 340.)));
        advance(&mut g, 0.25, Input::default());
        assert!(g.grounded, "{kind:?}");
        let relative = g.feet() - g.objects[0].position;
        let mut min_y = g.feet().y;
        let mut max_x = g.feet().x;
        for _ in 0..900 {
            g.step(Input::default());
            assert!(g.grounded, "{kind:?} lost support at {}", g.time);
            assert!((g.feet() - g.objects[0].position - relative).length() < 0.2);
            min_y = f32::min(min_y, g.feet().y);
            max_x = f32::max(max_x, g.feet().x);
        }
        if kind == ObjectKind::LeafLift {
            assert!(min_y < 80.);
        } else {
            assert!(max_x > 360.);
        }
        g.step(Input {
            jump: true,
            ..Input::default()
        });
        assert!(!g.grounded);
        assert!(g.velocity.y < 0.);
    }
}
#[test]
fn sinking_stones_warn_descend_and_return_and_flower_bridge_needs_bark() {
    assert_eq!(sinking_offset(0.8), 0.);
    assert!((sinking_offset(1.8) - 75.).abs() < 0.01);
    assert_eq!(sinking_offset(3.), 150.);
    assert!((sinking_offset(4.8) - 75.).abs() < 0.01);
    assert_eq!(sinking_offset(5.5), 0.);
    let mut l = level();
    l.surfaces.clear();
    add(&mut l, ObjectKind::SinkingStone, vec2(100., 400.));
    let mut g = Game::new(&l, None);
    g.step(Input::default());
    assert!(g.objects[0].sinking_at.is_finite());
    advance(&mut g, 1.5, Input::default());
    assert!(g.feet().y > 440.);
    assert!(g.grounded);
    let mut l = level();
    add(&mut l, ObjectKind::FlowerBridge, vec2(160., 350.));
    let mut g = Game::new(&l, None);
    assert!(!g.objects[0].solid(ObjectKind::FlowerBridge, g.time));
    g.step(Input {
        bark: true,
        ..Input::default()
    });
    assert!(g.objects[0].activated);
    assert!(!g.objects[0].solid(ObjectKind::FlowerBridge, g.time));
    advance(&mut g, 0.7, Input::default());
    assert!(g.objects[0].solid(ObjectKind::FlowerBridge, g.time));
    g.respawn();
    assert!(g.objects[0].activated);
    g.restart();
    assert!(!g.objects[0].activated);
}
#[test]
fn rescue_levels_make_treats_optional_but_preserve_old_completion() {
    let mut l = level();
    l.exit = l.spawn;
    l.treats.push(Treat {
        id: 10,
        position: vec2(1000., 200.),
    });
    let mut g = Game::new(&l, None);
    g.step(Input::default());
    assert!(!g.won);
    add(&mut l, ObjectKind::Duckling, vec2(100., 380.));
    let mut g = Game::new(&l, None);
    g.step(Input::default());
    assert!(g.won);
    assert!(!g.collected[0]);
}

#[test]
fn tour_can_be_completed_using_movement_jump_and_bark() {
    let l = Level::from_json(include_str!("../levels/objects-tour.json")).unwrap();
    let mut g = Game::new(&l, None);
    fn travel(g: &mut Game, target: f32, jump: bool) {
        let mut launched = jump && !g.grounded;
        for tick in 0..1800 {
            let d = target - g.position.x;
            let pressed = jump && !launched;
            if pressed && g.grounded {
                launched = true;
            }
            g.step(Input {
                direction: if d.abs() < 5. { 0. } else { d.signum() },
                jump: pressed || (launched && !g.grounded),
                bark: tick % 90 == 0,
            });
            if g.won || ((g.position.x - target).abs() < 8. && g.grounded && (!jump || launched)) {
                return;
            }
        }
        panic!(
            "Could not reach {target}: feet {:?}, respawns {}",
            g.feet(),
            g.respawn_count
        );
    }
    travel(&mut g, 1000., false);
    travel(&mut g, 1150., true);
    travel(&mut g, 1310., true);
    travel(&mut g, 1460., true);
    // Step onto the mushroom and steer its high bounce onto the branch.
    let mushroom = l
        .objects
        .iter()
        .position(|o| o.kind == ObjectKind::Mushroom)
        .unwrap();
    for tick in 0..240 {
        g.step(Input {
            direction: 1.,
            jump: true,
            bark: tick % 90 == 0,
        });
        if g.objects[mushroom].spring_at.is_finite() {
            break;
        }
    }
    assert!(g.objects[mushroom].spring_at.is_finite());
    travel(&mut g, 1790., true);
    travel(&mut g, 1850., false);
    assert!(g.has_key());
    assert_eq!(g.rescued(), (2, 3));
    travel(&mut g, 2120., false);
    g.step(Input::default());
    g.step(Input {
        bark: true,
        ..Input::default()
    });
    advance(&mut g, 0.7, Input::default());
    travel(&mut g, 2240., true);
    travel(&mut g, 2390., true);
    travel(&mut g, 2540., true);
    travel(&mut g, 2700., true);
    travel(&mut g, 2820., false);
    travel(&mut g, 3140., false);
    assert!(g.won);
    assert_eq!(g.rescued(), (3, 3));
    assert_eq!(g.respawn_count, 0);
    assert_eq!(g.level, l);
}

#[test]
fn v3_migration_thickens_only_default_logs_and_preserves_ids() {
    let mut l = level();
    add(&mut l, ObjectKind::MovingLog, vec2(450., 300.));
    add(&mut l, ObjectKind::MovingLog, vec2(750., 300.));
    l.objects[1].size.y = 64.;
    let mut old = serde_json::to_value(&l).unwrap();
    old["version"] = 3.into();
    old["objects"][0]["size"][1] = 24.into();
    assert_eq!(Level::from_json(&old.to_string()).unwrap(), l);
    old["objects"][0]["kind"] = "waterfall".into();
    assert!(Level::from_json(&old.to_string()).is_err());
}

#[test]
fn object_handles_resize_from_original_and_commit_once_or_cancel() {
    let mut l = level();
    add(&mut l, ObjectKind::Water, vec2(500., 250.));
    let original = l.objects[0].clone();
    let mut editor = Editor::new(l.clone());
    editor.selection = Some(Selection::Object(original.id));
    let corner = original.bounds_at(original.position).1;
    assert_eq!(
        editor.object_handle_at(corner, 5.),
        Some(ObjectHandle::Corner)
    );
    assert_eq!(editor.pick(corner, 5.), editor.selection);
    editor.begin();
    for i in 1..=10 {
        editor.resize_object(&original, ObjectHandle::Corner, vec2(8., 4.) * i as f32);
    }
    assert_eq!(editor.level.objects[0].size, original.size + vec2(80., 40.));
    assert_eq!(
        editor.level.objects[0]
            .bounds_at(editor.level.objects[0].position)
            .0,
        original.bounds_at(original.position).0
    );
    editor.commit().unwrap();
    editor.undo();
    assert_eq!(editor.level, l);
    editor.redo();
    let resized = editor.level.clone();
    editor.begin();
    editor.resize_object(&original, ObjectHandle::Left, vec2(5000., 0.));
    assert_eq!(editor.level.objects[0].size.x, 8.);
    editor.cancel();
    assert_eq!(editor.level, resized);
}

#[test]
fn lift_travel_handle_is_pickable_outside_body_and_undoable() {
    let mut l = level();
    add(&mut l, ObjectKind::LeafLift, vec2(500., 300.));
    let original = l.objects[0].clone();
    let mut editor = Editor::new(l.clone());
    editor.selection = Some(Selection::Object(original.id));
    let end = original.position + original.travel;
    assert_eq!(editor.object_handle_at(end, 5.), Some(ObjectHandle::Travel));
    assert_eq!(editor.pick(end, 5.), editor.selection);
    editor.begin();
    editor.resize_object(&original, ObjectHandle::Travel, vec2(100., 80.));
    assert_eq!(
        editor.level.objects[0].travel,
        original.travel + vec2(100., 80.)
    );
    assert_eq!(editor.level.objects[0].position, original.position);
    editor.commit().unwrap();
    editor.undo();
    assert_eq!(editor.level, l);
}

#[test]
fn waterfall_is_scenery_and_does_not_respawn_or_support_the_dog() {
    let mut l = level();
    add(&mut l, ObjectKind::Waterfall, vec2(100., 200.));
    let original = l.clone();
    let mut game = Game::new(&l, None);
    advance(&mut game, 2., Input::default());
    assert_eq!(game.respawn_count, 0);
    assert!((game.feet().y - 400.).abs() < 1.);
    assert_eq!(l, original);
}

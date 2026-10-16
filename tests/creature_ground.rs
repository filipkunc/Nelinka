use glam::{Vec2, vec2};
use nelinka::{
    creature_ground::foot_offset,
    document::{Level, Material, Surface},
    geometry::Polygon,
    objects::{Object, ObjectKind, ObjectState},
    simulation::{DT, Game, Input},
};

fn slope(a: Vec2, b: Vec2, wood: bool) -> Surface {
    Surface {
        id: 1000,
        a,
        b,
        depth: 24.,
        material: if wood {
            Material::Wood
        } else {
            Material::Grass
        },
        one_way: wood,
    }
}

#[test]
fn ground_creatures_follow_uphill_and_downhill_edges_in_both_directions() {
    for rise in [-600., -100., 100., 600.] {
        for wood in [false, true] {
            let polygon =
                Polygon::from_surface(&slope(vec2(0., 200.), vec2(400., 200. + rise), wood));
            for kind in [ObjectKind::Hedgehog, ObjectKind::Frog, ObjectKind::Duckling] {
                let offset = foot_offset(kind).unwrap();
                let object =
                    Object::new(1, kind, vec2(200., polygon.surface(200.).unwrap() - offset));
                let mut state = ObjectState::new(&object);
                state.place_on_terrain(&object, std::slice::from_ref(&polygon));
                let mut left = false;
                let mut right = false;
                let mut airborne = false;
                let mut landings = 0;
                for i in 0..2400 {
                    let was_grounded = state.grounded;
                    state.update_on_terrain(
                        &object,
                        std::slice::from_ref(&polygon),
                        i as f32 * DT,
                        DT,
                    );
                    let y = polygon.surface(state.position.x).unwrap();
                    if state.grounded {
                        assert!((state.position.y + offset - y).abs() < 0.001);
                        landings += usize::from(!was_grounded);
                    } else {
                        airborne = true;
                        assert!(state.position.y < y);
                    }
                    left |= state.position.x < 190.;
                    right |= state.position.x > 210.;
                }
                if kind != ObjectKind::Duckling {
                    assert!(left && right);
                }
                if kind == ObjectKind::Frog {
                    assert!(airborne && landings > 5);
                }
                if kind != ObjectKind::Frog {
                    assert!((state.ground_angle - (rise / 400.).atan()).abs() < 0.001);
                }
            }
        }
    }
}

#[test]
fn patrol_crosses_joined_slopes_but_turns_at_a_ledge_without_counting_blocked_travel() {
    let polygons = [
        Polygon::from_surface(&slope(vec2(0., 200.), vec2(100., 150.), true)),
        Polygon::from_surface(&slope(vec2(100., 150.), vec2(200., 200.), true)),
    ];
    let mut object = Object::new(1, ObjectKind::Hedgehog, vec2(50., 175.));
    object.travel.x = 500.;
    let mut state = ObjectState::new(&object);
    state.place_on_terrain(&object, &polygons);
    let mut far_side = false;
    let mut turned = false;
    for i in 0..1800 {
        let before = state.clone();
        state.update_on_terrain(&object, &polygons, i as f32 * DT, DT);
        assert!(state.position.x >= 0. && state.position.x <= 200.);
        far_side |= state.position.x > 180.;
        turned |= before.direction != state.direction;
        assert!(
            (state.gait_distance - before.gait_distance - state.position.distance(before.position))
                .abs()
                < 0.001
        );
    }
    assert!(far_side && turned);
}

#[test]
fn calming_an_airborne_frog_lands_on_its_branch_not_the_authored_flat_height() {
    let polygons = [Polygon::from_surface(&slope(
        vec2(0., 300.),
        vec2(400., 100.),
        true,
    ))];
    let object = Object::new(1, ObjectKind::Frog, vec2(200., 200.));
    let mut state = ObjectState::new(&object);
    state.place_on_terrain(&object, &polygons);
    for i in 0..160 {
        state.update_on_terrain(&object, &polygons, i as f32 * DT, DT);
    }
    assert!(!state.grounded);
    let x = state.position.x;
    state.calm(&object);
    for i in 160..340 {
        state.update_on_terrain(&object, &polygons, i as f32 * DT, DT);
    }
    assert!(state.grounded && state.asleep > 0.);
    assert_eq!(state.position.x, x);
    assert!((state.position.y - polygons[0].surface(x).unwrap()).abs() < 0.001);
    assert!((state.position.y - object.position.y).abs() > 5.);
}

#[test]
fn ground_binding_ignores_flying_creatures_and_preserves_documents_on_restart() {
    let mut level = Level::demo();
    let surface = slope(vec2(0., 300.), vec2(400., 200.), true);
    level.surfaces.push(surface);
    level.objects = vec![
        Object::new(1001, ObjectKind::Frog, vec2(200., 250.)),
        Object::new(1002, ObjectKind::Bee, vec2(200., 250.)),
    ];
    let original = level.clone();
    let mut game = Game::new(&level, Some(vec2(-100., 448.)));
    let mut bee = ObjectState::new(&level.objects[1]);
    assert!(game.objects[0].grounded);
    assert!(!game.objects[1].grounded);
    for i in 0..180 {
        game.step(Input::default());
        bee.update(&level.objects[1], (i + 1) as f32 * DT, DT);
        assert_eq!(game.objects[1].position, bee.position);
    }
    game.restart();
    assert_eq!(game.level, original);
    assert_eq!(level, original);
    assert_eq!(game.objects[0].position, original.objects[0].position);
    assert!(game.objects[0].grounded);
    assert_ne!(game.objects[0].ground_angle, 0.);
}

#[test]
fn editor_picks_and_erases_at_the_grounded_preview_without_rewriting_the_anchor() {
    use nelinka::editor::{Editor, Selection};
    let mut level = Level::demo();
    level.surfaces = vec![slope(vec2(0., 300.), vec2(400., 100.), true)];
    level.objects = vec![Object::new(1001, ObjectKind::Frog, vec2(200., 240.))];
    let before = level.clone();
    let mut editor = Editor::new(level);
    assert_eq!(
        editor.pick(vec2(200., 180.), 0.),
        Some(Selection::Object(1001))
    );
    assert_eq!(editor.level, before);
    editor.begin();
    editor.erase_at(vec2(200., 180.), 0.);
    editor.commit().unwrap();
    assert!(editor.level.objects.is_empty());
    editor.undo();
    assert_eq!(editor.level, before);
}

#[test]
fn a_patrol_limit_just_beyond_the_ledge_does_not_trap_the_creature() {
    let polygons = [Polygon::from_surface(&slope(
        vec2(0., 200.),
        vec2(199.8, 200.),
        true,
    ))];
    let mut object = Object::new(1, ObjectKind::Hedgehog, vec2(100., 200.));
    object.travel.x = 100.;
    let mut state = ObjectState::new(&object);
    state.place_on_terrain(&object, &polygons);
    let mut reached_edge = false;
    let mut returned = false;
    for i in 0..600 {
        state.update_on_terrain(&object, &polygons, i as f32 * DT, DT);
        reached_edge |= state.position.x > 199.;
        returned |= reached_edge && state.position.x < 100.;
    }
    assert!(returned);
}

fn overlap_terrain() -> Vec<Surface> {
    let mut floor = slope(vec2(-400., 448.), vec2(800., 448.), false);
    floor.depth = 500.;
    let mut hill = slope(vec2(160., 220.), vec2(340., 160.), false);
    hill.id = 1001;
    hill.depth = 400.;
    vec![floor, hill]
}

#[test]
fn buried_creatures_use_the_exposed_overlap_in_editor_play_and_restart() {
    use nelinka::editor::{Editor, Selection};
    for kind in [ObjectKind::Hedgehog, ObjectKind::Frog, ObjectKind::Duckling] {
        for reversed in [false, true] {
            let mut level = Level::demo();
            level.surfaces = overlap_terrain();
            if reversed {
                level.surfaces.reverse();
            }
            level.objects = vec![Object::new(
                1002,
                kind,
                vec2(250., 448. - foot_offset(kind).unwrap()),
            )];
            let original = level.clone();
            let feet = vec2(250., 190.);
            let position = feet - vec2(0., foot_offset(kind).unwrap());
            let editor = Editor::new(level.clone());
            assert_eq!(
                editor.pick(feet - vec2(0., 10.), 0.),
                Some(Selection::Object(1002))
            );
            let mut game = Game::new(&level, None);
            assert_eq!(game.objects[0].position, position);
            for _ in 0..600 {
                game.step(Input::default());
                let state = &game.objects[0];
                let top = 220. - (state.position.x - 160.) / 3.;
                assert!(state.position.y + foot_offset(kind).unwrap() <= top + 0.001);
            }
            game.restart();
            assert_eq!(game.objects[0].position, position);
            assert_eq!(game.level, original);
            assert_eq!(editor.level, original);
        }
    }
}

#[test]
fn ground_patrol_turns_before_its_body_enters_an_overlapping_bank() {
    let polygons: Vec<_> = overlap_terrain()
        .iter()
        .map(Polygon::from_surface)
        .collect();
    for (x, direction) in [(60., 1.), (440., -1.)] {
        let mut object = Object::new(1, ObjectKind::Hedgehog, vec2(x, 448.));
        object.travel.x = 500.;
        let mut state = ObjectState::new(&object);
        state.direction = direction;
        state.place_on_terrain(&object, &polygons);
        let mut turned = false;
        for i in 0..600 {
            state.update_on_terrain(&object, &polygons, i as f32 * DT, DT);
            if direction > 0. {
                assert!(state.position.x + object.size.x * 0.5 <= 160.);
            } else {
                assert!(state.position.x - object.size.x * 0.5 >= 340.);
            }
            assert_eq!(state.position.y, 448.);
            turned |= state.direction != direction;
        }
        assert!(turned);
    }
}

#[test]
fn stacked_solids_unbury_fully_but_overhead_gaps_and_one_way_trunks_do_not() {
    let mut surfaces = overlap_terrain();
    let mut upper = slope(vec2(160., 100.), vec2(340., 100.), false);
    upper.depth = 150.;
    surfaces.push(upper.clone());
    let object = Object::new(1, ObjectKind::Hedgehog, vec2(250., 448.));
    let polygons: Vec<_> = surfaces.iter().map(Polygon::from_surface).collect();
    let mut state = ObjectState::new(&object);
    state.place_on_terrain(&object, &polygons);
    assert_eq!(state.position.y, 100.);

    let mut trunk = slope(vec2(220., 96.), vec2(284., 96.), true);
    trunk.depth = 352.;
    let polygons = [
        Polygon::from_surface(&surfaces[0]),
        Polygon::from_surface(&upper),
        Polygon::from_surface(&trunk),
    ];
    let mut state = ObjectState::new(&object);
    state.place_on_terrain(&object, &polygons);
    assert_eq!(state.position, object.position);
    assert_eq!(state.ground_angle, 0.);
}

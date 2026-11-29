use glam::{Vec2, vec2};
use nelinka::{document::*, editor::*, geometry::*, simulation::*};

// Grid-shaped fixtures exercise joined collision faces; the editor has only surfaces.
#[derive(Clone, Copy)]
enum FixtureKind {
    Grass,
    Soil,
    Rise,
    Fall,
}
trait FixtureCells {
    fn paint(&mut self, x: i32, y: i32, kind: Option<FixtureKind>);
}
impl FixtureCells for Level {
    fn paint(&mut self, x: i32, y: i32, kind: Option<FixtureKind>) {
        let o = vec2(x as f32, y as f32) * TILE;
        self.surfaces.retain(|s| s.a.min(s.b) != o);
        if let Some(kind) = kind {
            let (a, b) = match kind {
                FixtureKind::Rise => (o + vec2(0., TILE), o + vec2(TILE, 0.)),
                FixtureKind::Fall => (o, o + vec2(TILE, TILE)),
                _ => (o, o + vec2(TILE, 0.)),
            };
            self.surfaces.push(Surface {
                id: self.next_id(),
                a,
                b,
                depth: TILE,
                material: if matches!(kind, FixtureKind::Soil) {
                    Material::Soil
                } else {
                    Material::Grass
                },
                one_way: false,
            });
        }
    }
}

fn flat() -> Level {
    let mut level = Level::demo();
    level.surfaces.clear();
    level.treats.clear();
    level.spawn = vec2(100., 320.);
    level.exit = vec2(2000., 320.);
    for x in -5..30 {
        level.paint(x, 5, Some(FixtureKind::Grass));
    }
    level
}
fn advance(game: &mut Game, frames: usize, input: Input) {
    for _ in 0..frames {
        game.step(input);
    }
}

#[test]
fn completion_fixture_wins_and_keeps_the_authored_document() {
    let mut level = Level::demo();
    level.exit = level.spawn;
    level.treats = vec![Treat {
        id: 100,
        position: level.spawn - vec2(0., 22.),
    }];
    let mut game = Game::new(&level, None);
    advance(&mut game, 60, Input::default());
    assert!(game.won);
    assert_eq!(game.collected, vec![true]);
    assert_eq!(game.level, level);
    game.restart();
    assert!(!game.won);
    assert_eq!(game.collected, vec![false]);
}

#[test]
fn versioned_roundtrip_and_validation() {
    let l = Level::demo();
    let json = l.to_json().unwrap();
    assert_eq!(json, Level::from_json(&json).unwrap().to_json().unwrap());
    let mut bad = l.clone();
    bad.version = 99;
    assert!(bad.validate().is_err());
    bad = l.clone();
    bad.surfaces.push(bad.surfaces[0].clone());
    assert!(bad.validate().is_err());
    bad = l.clone();
    bad.surfaces[0].a.x = f32::NAN;
    assert!(bad.validate().is_err());
    bad = l;
    bad.surfaces[0].b.x = bad.surfaces[0].a.x;
    assert!(bad.validate().is_err());
}
#[test]
fn whole_stroke_is_one_undo_and_play_is_isolated() {
    let mut e = Editor::new(flat());
    let original = e.level.clone();
    e.begin();
    for x in 0..10 {
        e.level.paint(x, 3, Some(FixtureKind::Soil));
    }
    e.commit().unwrap();
    let edited = e.level.clone();
    let camera = e.camera;
    let mut game = Game::new(&e.level, None);
    advance(
        &mut game,
        300,
        Input {
            direction: 1.,
            jump: true,
            bark: false,
        },
    );
    assert_eq!(e.level, edited);
    assert_eq!(e.camera, camera);
    e.undo();
    assert_eq!(e.level, original);
    e.redo();
    assert_eq!(e.level, edited);
}
#[test]
fn invalid_edit_rolls_back_without_destroying_history() {
    let mut e = Editor::new(Level::demo());
    let original = e.level.clone();
    e.begin();
    e.level.surfaces[0].b = e.level.surfaces[0].a;
    assert!(e.commit().is_err());
    assert_eq!(e.level, original);
    assert!(!e.dirty());
}
#[test]
fn slope_geometry_and_uv_repetition_share_endpoints() {
    let p = Polygon::from_surface(&Surface {
        id: 0,
        a: vec2(0., 64.),
        b: vec2(64., 0.),
        depth: 64.,
        material: Material::Grass,
        one_way: false,
    });
    assert_eq!(p.surface(32.), Some(32.));
    assert!(p.contains(vec2(48., 48.)));
    assert!(!p.contains(vec2(8., 8.)));
    let surface = Surface {
        id: 1,
        a: Vec2::ZERO,
        b: vec2(250., -80.),
        depth: 240.,
        material: Material::Wood,
        one_way: true,
    };
    let pieces = texture_pieces(
        &Polygon::from_surface(&surface).points,
        surface.a,
        surface.b - surface.a,
        vec2(64., 128.),
    );
    assert!(pieces.len() > 3);
    assert!(
        pieces
            .iter()
            .flat_map(|p| &p.uv)
            .all(|uv| uv.min_element() >= 0. && uv.max_element() <= 1.)
    );
}
#[test]
fn floor_walls_and_ceiling_are_solid() {
    let mut l = flat();
    for y in 1..5 {
        l.paint(5, y, Some(FixtureKind::Soil));
    }
    let mut g = Game::new(&l, None);
    advance(
        &mut g,
        240,
        Input {
            direction: 1.,
            jump: false,
            bark: false,
        },
    );
    assert!(g.grounded);
    assert!(g.position.x <= 320. - HALF.x + 0.01);
    assert!((g.feet().y - 320.).abs() < 0.02);
    l.paint(1, 3, Some(FixtureKind::Soil));
    let mut g = Game::new(&l, None);
    advance(&mut g, 5, Input::default());
    let mut min_y = g.position.y;
    for _ in 0..40 {
        g.step(Input {
            direction: 0.,
            jump: true,
            bark: false,
        });
        min_y = min_y.min(g.position.y);
    }
    assert!(min_y - HALF.y >= 256. - 0.01, "ceiling penetrated: {min_y}");
}
#[test]
fn jumps_have_variable_height_and_no_air_jump() {
    let l = flat();
    let mut high = Game::new(&l, None);
    let mut low = Game::new(&l, None);
    advance(&mut high, 10, Input::default());
    advance(&mut low, 10, Input::default());
    let mut high_y = high.position.y;
    let mut low_y = low.position.y;
    for i in 0..90 {
        high.step(Input {
            direction: 0.,
            jump: true,
            bark: false,
        });
        low.step(Input {
            direction: 0.,
            jump: i < 4,
            bark: false,
        });
        high_y = high_y.min(high.position.y);
        low_y = low_y.min(low.position.y);
    }
    assert!(high_y + 40. < low_y);
    assert!(high.position.y > high_y + 30.);
}
#[test]
fn walk_up_and_down_joined_slopes() {
    let mut l = flat();
    l.paint(4, 4, Some(FixtureKind::Rise));
    l.paint(5, 4, Some(FixtureKind::Grass));
    l.paint(6, 4, Some(FixtureKind::Fall));
    let mut g = Game::new(&l, None);
    let mut top = 1000.0_f32;
    for _ in 0..210 {
        g.step(Input {
            direction: 1.,
            jump: false,
            bark: false,
        });
        top = top.min(g.feet().y);
    }
    assert!(g.position.x > 500., "stuck at {:?}", g.position);
    assert!(top < 257.);
    assert!((g.feet().y - 320.).abs() < 1.);
}
#[test]
fn one_way_platform_allows_jump_through_then_landing() {
    let mut l = flat();
    l.surfaces.push(Surface {
        id: 1,
        a: vec2(40., 245.),
        b: vec2(220., 220.),
        depth: 24.,
        material: Material::Wood,
        one_way: true,
    });
    let mut g = Game::new(&l, None);
    advance(&mut g, 10, Input::default());
    let mut min = 320.0_f32;
    for _ in 0..120 {
        g.step(Input {
            direction: 0.,
            jump: true,
            bark: false,
        });
        min = min.min(g.feet().y);
    }
    assert!(min < 220.);
    assert!(g.grounded);
    assert!((g.feet().y - (245. - 60. / 180. * 25.)).abs() < 0.1);
}
#[test]
fn replay_is_repeatable_and_restart_restores_snapshot() {
    let l = Level::demo();
    let mut a = Game::new(&l, None);
    let mut b = Game::new(&l, None);
    for i in 0..1000 {
        let input = Input {
            direction: 1.,
            jump: i % 90 < 35,
            bark: false,
        };
        a.step(input);
        b.step(input);
    }
    assert_eq!(a.position, b.position);
    assert_eq!(a.collected, b.collected);
    a.restart();
    assert_eq!(a.level, l);
    assert!(a.collected.iter().all(|v| !*v));
}

#[test]
fn gait_tracks_ground_travel_and_pauses_in_air_and_at_walls() {
    let mut level = flat();
    let mut game = Game::new(&level, None);
    advance(&mut game, 10, Input::default());
    let start = game.position.x;
    advance(
        &mut game,
        30,
        Input {
            direction: 1.,
            jump: false,
            bark: false,
        },
    );
    assert!((game.distance - (game.position.x - start)).abs() < 0.01);
    game.step(Input {
        direction: 1.,
        jump: true,
        bark: false,
    });
    assert!(!game.grounded);
    let phase = game.distance;
    advance(
        &mut game,
        15,
        Input {
            direction: 1.,
            jump: true,
            bark: false,
        },
    );
    assert!(!game.grounded);
    assert_eq!(
        game.distance, phase,
        "air travel must not skip walking poses"
    );
    game.respawn();
    assert_eq!(game.distance, 0.);

    for y in 0..5 {
        level.paint(4, y, Some(FixtureKind::Soil));
    }
    let mut game = Game::new(&level, None);
    advance(
        &mut game,
        120,
        Input {
            direction: 1.,
            jump: false,
            bark: false,
        },
    );
    let phase = game.distance;
    advance(
        &mut game,
        60,
        Input {
            direction: 1.,
            jump: false,
            bark: false,
        },
    );
    assert!(
        (game.distance - phase).abs() < 0.01,
        "pushing a wall must not walk in place"
    );
}

#[test]
fn walk_sheet_uses_a_fixed_canvas_and_wraps_on_the_same_pose() {
    use nelinka::animation::{WALK_STRIDE, walk_pose};
    let first = walk_pose(0.);
    for i in 0..8 {
        let pose = walk_pose(i as f32 * WALK_STRIDE / 8.);
        assert_eq!(
            pose.size, first.size,
            "pose bounds must not resize the puppy"
        );
        assert_eq!(pose.crop[2..], first.crop[2..]);
        assert_eq!(
            pose.crop,
            walk_pose(i as f32 * WALK_STRIDE / 8. + WALK_STRIDE).crop
        );
    }
    assert_eq!(walk_pose(WALK_STRIDE).crop, first.crop);
    assert_ne!(walk_pose(WALK_STRIDE - 0.01).crop, first.crop);
}

#[test]
fn slopes_keep_speed_and_contact_across_seams_in_both_directions() {
    for gentle in [false, true] {
        let mut level = if gentle { Level::demo() } else { flat() };
        level.treats.clear();
        level.exit = vec2(2000., 0.);
        if !gentle {
            // Two joined 45-degree cells on each side, including buried soil faces.
            for (x, y, kind) in [
                (4, 4, FixtureKind::Rise),
                (5, 3, FixtureKind::Rise),
                (5, 4, FixtureKind::Soil),
                (6, 3, FixtureKind::Grass),
                (6, 4, FixtureKind::Soil),
                (7, 3, FixtureKind::Fall),
                (7, 4, FixtureKind::Soil),
                (8, 4, FixtureKind::Fall),
            ] {
                level.paint(x, y, Some(kind));
            }
        }
        let (left, right, floor) = if gentle {
            (180., 740., 448.)
        } else {
            (190., 630., 320.)
        };
        for direction in [1., -1.] {
            let mut game = Game::new(
                &level,
                Some(vec2(if direction > 0. { left } else { right }, floor)),
            );
            advance(&mut game, 10, Input::default());
            let steps = ((right - left) / 285. / DT).ceil() as usize + 6;
            for i in 0..steps {
                let before = game.position;
                game.step(Input {
                    direction,
                    jump: false,
                    bark: false,
                });
                assert!(
                    game.grounded,
                    "lost ground at {:?}, gentle={gentle}, direction={direction}",
                    game.feet()
                );
                if i > 20 {
                    let speed = (game.position.x - before.x) / DT;
                    assert!(
                        (speed - direction * 285.).abs() < 0.5,
                        "slope changed speed to {speed} at {:?}, gentle={gentle}, direction={direction}",
                        game.feet()
                    );
                    assert!(
                        (game.position.y - before.y).abs() <= 285. * DT + 0.05,
                        "vertical seam snap"
                    );
                }
            }
        }
    }
}

#[test]
fn platform_eraser_picks_thin_slopes_and_undoes_a_whole_stroke() {
    let mut editor = Editor::new(flat());
    editor.level.surfaces = vec![
        Surface {
            id: 40,
            a: vec2(400., 200.),
            b: vec2(600., 150.),
            depth: 8.,
            material: Material::Wood,
            one_way: true,
        },
        Surface {
            id: 41,
            a: vec2(650., 200.),
            b: vec2(800., 200.),
            depth: 20.,
            material: Material::Grass,
            one_way: false,
        },
    ];
    let original = editor.level.clone();
    assert_eq!(
        editor.pick(vec2(500., 173.), 8.),
        Some(Selection::Surface(40))
    );
    editor.selection = Some(Selection::Surface(40));
    editor.begin();
    editor.erase_at(vec2(500., 175.), 8.);
    editor.erase_at(vec2(700., 210.), 8.);
    editor.commit().unwrap();
    assert!(editor.level.surfaces.is_empty());
    assert!(editor.selection.is_none());
    editor.undo();
    assert_eq!(editor.level, original);
    editor.redo();
    assert!(editor.level.surfaces.is_empty());
}

#[test]
fn texture_density_is_isotropic_across_thickness_angle_and_repeats() {
    fn area(points: &[Vec2]) -> f32 {
        points
            .iter()
            .zip(points.iter().cycle().skip(1))
            .map(|(a, b)| a.perp_dot(*b))
            .sum::<f32>()
            .abs()
            * 0.5
    }
    let repeat = vec2(256., 512.); // 512x1024 source pixels, both axes at 2 px / world unit
    for depth in [8., 26., 240., 1088.] {
        for slope in [-0.5, 0., 0.5] {
            let s = Surface {
                id: 0,
                a: vec2(-90., -170.),
                b: vec2(680., -170. + 770. * slope),
                depth,
                material: Material::Wood,
                one_way: false,
            };
            let polygon = Polygon::from_surface(&s);
            for tangent in [Vec2::X, (s.b - s.a).normalize()] {
                let pieces = texture_pieces(&polygon.points, Vec2::ZERO, tangent, repeat);
                let total: f32 = pieces.iter().map(|p| area(&p.points)).sum();
                assert!(
                    (total - area(&polygon.points)).abs() < area(&polygon.points) * 0.0001 + 0.1
                );
                for piece in pieces {
                    for i in 0..piece.points.len() {
                        let j = (i + 1) % piece.points.len();
                        let world = piece.points[i].distance(piece.points[j]);
                        let texels = ((piece.uv[i] - piece.uv[j]) * vec2(512., 1024.)).length();
                        assert!(
                            (texels - world * 2.).abs() < 0.002,
                            "distorted material at depth {depth}, slope {slope}: {texels} / {world}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn thickness_handle_resizes_all_materials_and_undo_restores_geometry() {
    for material in [Material::Grass, Material::Soil, Material::Wood] {
        let mut editor = Editor::new(Level::demo());
        let original = Surface {
            id: 100,
            a: vec2(100., 100.),
            b: vec2(300., 40.),
            depth: 32.,
            material,
            one_way: false,
        };
        editor.level.surfaces.push(original.clone());
        editor.selection = Some(Selection::Surface(100));
        assert_eq!(
            editor.handle_at(original.handles()[2], 8.),
            Some(SurfaceHandle::Thickness)
        );
        editor.begin();
        editor.resize_surface(&original, SurfaceHandle::Thickness, vec2(70., 160.));
        editor.commit().unwrap();
        let changed = editor.level.surfaces.last().unwrap();
        assert_eq!(changed.a, original.a);
        assert_eq!(changed.b, original.b);
        assert_eq!(changed.depth, 192.);
        editor.undo();
        assert_eq!(editor.level.surfaces.last(), Some(&original));
        editor.redo();
        assert_eq!(editor.level.surfaces.last().unwrap().depth, 192.);
    }
}

#[test]
fn overlapping_terrain_exposes_only_the_outer_grass_edge() {
    let ground = Surface {
        id: 0,
        a: vec2(0., 100.),
        b: vec2(400., 100.),
        depth: 200.,
        material: Material::Grass,
        one_way: false,
    };
    let hill = Surface {
        id: 1,
        a: vec2(100., 50.),
        b: vec2(300., 50.),
        depth: 100.,
        material: Material::Grass,
        one_way: false,
    };
    let polygons = vec![Polygon::from_surface(&ground), Polygon::from_surface(&hill)];
    assert_eq!(
        exposed_top(0, &polygons),
        vec![
            (vec2(0., 100.), vec2(100., 100.)),
            (vec2(300., 100.), vec2(400., 100.))
        ]
    );
    assert_eq!(exposed_top(1, &polygons), vec![(hill.a, hill.b)]);
}

#[test]
fn level_format_has_one_terrain_collection_and_rejects_the_prototype() {
    let level = Level::demo();
    let json = level.to_json().unwrap();
    let value: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(value["version"], VERSION);
    assert!(value.get("surfaces").is_some());
    assert!(value.get("tiles").is_none());
    assert!(value.get("platforms").is_none());
    let mut old = value;
    old["version"] = serde_json::json!(1);
    assert!(Level::from_json(&old.to_string()).is_err());
    assert_eq!(
        Level::from_json(include_str!("../old_levels/meadow.json")).unwrap(),
        level
    );
}

#[test]
fn down_drops_through_one_way_branches_and_lands_on_the_next_platform() {
    let mut level = flat();
    level.spawn = vec2(100., 230.);
    level.surfaces.push(Surface {
        id: 100,
        a: vec2(40., 240.),
        b: vec2(220., 215.),
        depth: 24.,
        material: Material::Wood,
        one_way: true,
    });
    level.surfaces.push(Surface {
        id: 101,
        a: vec2(40., 284.),
        b: vec2(220., 284.),
        depth: 24.,
        material: Material::Wood,
        one_way: true,
    });
    let mut game = Game::new(&level, None);
    advance(&mut game, 30, Input::default());
    assert!(
        game.grounded,
        "position {:?}, ground {:?}",
        game.position, game.ground_angle
    );
    assert!((game.feet().y - 231.66667).abs() < 1.);

    for _ in 0..120 {
        game.step_with_fall(Input::default(), true);
    }
    assert!(game.grounded);
    assert!((game.feet().y - 284.).abs() < 0.1);

    game.step_with_fall(Input::default(), false);
    game.step_with_fall(Input::default(), true);
    for _ in 0..120 {
        game.step_with_fall(Input::default(), false);
    }
    assert!(game.grounded);
    assert!((game.feet().y - 320.).abs() < 0.1);
}

#[test]
fn a_one_way_lip_does_not_catch_airborne_feet_or_lift_a_walker_under_a_span() {
    let mut level = flat();
    level.surfaces.push(Surface {
        id: 100,
        a: vec2(100., 240.),
        b: vec2(420., 240.),
        depth: 16.,
        material: Material::Wood,
        one_way: true,
    });
    let right = Input {
        direction: 1.,
        ..Default::default()
    };
    // Already below the endpoint, airborne and descending.
    let mut game = Game::new(&level, Some(vec2(98., 242.)));
    advance(&mut game, 90, right);
    assert!((game.feet().y - 320.).abs() < 0.1);

    let ledge = level.surfaces.last_mut().unwrap();
    ledge.a.y = 317.;
    ledge.b.y = 317.;
    // Standing just below a long one-way top doesn't snap us up midspan.
    let mut game = Game::new(&level, Some(vec2(150., 320.)));
    advance(&mut game, 60, right);
    assert!((game.feet().y - 320.).abs() < 0.1);
}

#[test]
fn down_does_not_drop_through_solid_ground_or_jumped_up_through_platforms() {
    let level = flat();
    let mut game = Game::new(&level, None);
    advance(&mut game, 2, Input::default());
    for _ in 0..30 {
        game.step_with_fall(Input::default(), true);
    }
    assert!(game.grounded);
    assert!((game.feet().y - 320.).abs() < 0.1);

    let mut level = flat();
    level.surfaces.push(Surface {
        id: 100,
        a: vec2(40., 240.),
        b: vec2(220., 240.),
        depth: 24.,
        material: Material::Wood,
        one_way: true,
    });
    let mut game = Game::new(&level, Some(vec2(100., 320.)));
    for _ in 0..40 {
        game.step_with_fall(
            Input {
                jump: true,
                ..Default::default()
            },
            false,
        );
    }
    assert!(game.feet().y < 240.);
    for _ in 0..100 {
        game.step_with_fall(Input::default(), false);
    }
    assert!(game.grounded);
    assert!((game.feet().y - 240.).abs() < 0.1);
}

#[test]
fn explicit_top_only_grass_allows_a_lower_path_but_solid_overlap_stays_solid() {
    let mut level = flat();
    level.surfaces.clear();
    level.spawn = vec2(120., 240.);
    level.surfaces.push(Surface {
        id: 100,
        a: vec2(40., 240.),
        b: vec2(120., 240.),
        depth: 100.,
        material: Material::Grass,
        one_way: false,
    });
    level.surfaces.push(Surface {
        id: 102,
        a: vec2(120., 240.),
        b: vec2(220., 240.),
        depth: 100.,
        material: Material::Grass,
        one_way: false,
    });
    level.surfaces.push(Surface {
        id: 101,
        a: vec2(40., 300.),
        b: vec2(320., 300.),
        depth: 300.,
        material: Material::Grass,
        one_way: false,
    });
    let mut solid_game = Game::new(&level, None);
    advance(&mut solid_game, 3, Input::default());
    for _ in 0..90 {
        solid_game.step_with_fall(Input::default(), true);
    }
    assert!(solid_game.grounded);
    assert!((solid_game.feet().y - 240.).abs() < 0.1);

    level.surfaces[0].one_way = true;
    level.surfaces[1].one_way = true;
    let mut game = Game::new(&level, None);
    advance(&mut game, 3, Input::default());
    assert!(game.grounded);
    assert!((game.feet().y - 240.).abs() < 0.1);

    game.step_with_fall(Input::default(), true);
    for _ in 0..90 {
        game.step_with_fall(Input::default(), false);
    }
    assert!(game.grounded, "feet {:?}", game.feet());
    assert!((game.feet().y - 300.).abs() < 0.1, "feet {:?}", game.feet());
    for _ in 0..60 {
        game.step(Input {
            direction: 1.,
            ..Default::default()
        });
    }
    assert!(game.position.x > 145., "position {:?}", game.position);
    assert!(game.grounded, "feet {:?}", game.feet());
    for _ in 0..90 {
        game.step_with_fall(Input::default(), true);
    }
    assert!(game.grounded);
    assert!((game.feet().y - 300.).abs() < 0.1);
}

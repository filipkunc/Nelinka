use glam::{Vec2, vec2};
use nelinka::{document::*, editor::*, geometry::*, simulation::*};

fn flat() -> Level {
    let mut level = Level::demo();
    level.tiles.clear();
    level.platforms.clear();
    level.treats.clear();
    level.spawn = vec2(100., 320.);
    level.exit = vec2(2000., 320.);
    for x in -5..30 {
        level.paint(x, 5, Some(TileKind::Grass));
    }
    level
}
fn advance(game: &mut Game, frames: usize, input: Input) {
    for _ in 0..frames {
        game.step(input);
    }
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
    bad.tiles.push(bad.tiles[0].clone());
    assert!(bad.validate().is_err());
    bad = l.clone();
    bad.platforms[0].a.x = f32::NAN;
    assert!(bad.validate().is_err());
    bad = l;
    bad.platforms[0].b.x = bad.platforms[0].a.x;
    assert!(bad.validate().is_err());
}
#[test]
fn whole_stroke_is_one_undo_and_play_is_isolated() {
    let mut e = Editor::new(flat());
    let original = e.level.clone();
    e.begin();
    for x in 0..10 {
        e.level.paint(x, 3, Some(TileKind::Soil));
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
    e.level.platforms[0].b = e.level.platforms[0].a;
    assert!(e.commit().is_err());
    assert_eq!(e.level, original);
    assert!(!e.dirty());
}
#[test]
fn slope_geometry_and_uv_repetition_share_endpoints() {
    let p = Polygon::tile(&Tile {
        x: 0,
        y: 0,
        kind: TileKind::Rise,
    });
    assert_eq!(p.surface(32.), Some(32.));
    assert!(p.contains(vec2(48., 48.)));
    assert!(!p.contains(vec2(8., 8.)));
    let quads = strip_quads(Vec2::ZERO, vec2(250., -80.), 24., 64.);
    assert!(quads.len() > 3);
    assert!((quads.last().unwrap().0[1] - vec2(250., -80.)).length() < 0.001);
    assert!(quads.iter().all(|q| q.1 <= 1.00001));
}
#[test]
fn floor_walls_and_ceiling_are_solid() {
    let mut l = flat();
    for y in 1..5 {
        l.paint(5, y, Some(TileKind::Soil));
    }
    let mut g = Game::new(&l, None);
    advance(
        &mut g,
        240,
        Input {
            direction: 1.,
            jump: false,
        },
    );
    assert!(g.grounded);
    assert!(g.position.x <= 320. - HALF.x + 0.01);
    assert!((g.feet().y - 320.).abs() < 0.02);
    l.paint(1, 3, Some(TileKind::Soil));
    let mut g = Game::new(&l, None);
    advance(&mut g, 5, Input::default());
    let mut min_y = g.position.y;
    for _ in 0..40 {
        g.step(Input {
            direction: 0.,
            jump: true,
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
        });
        low.step(Input {
            direction: 0.,
            jump: i < 4,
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
    l.paint(4, 4, Some(TileKind::Rise));
    l.paint(5, 4, Some(TileKind::Grass));
    l.paint(6, 4, Some(TileKind::Fall));
    let mut g = Game::new(&l, None);
    let mut top = 1000.0_f32;
    for _ in 0..210 {
        g.step(Input {
            direction: 1.,
            jump: false,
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
    l.platforms.push(Platform {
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

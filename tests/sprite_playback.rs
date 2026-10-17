use glam::{Vec2, vec2};
use nelinka::{
    document::{Level, Material, Surface, Treat},
    drawing::{
        DrawList, Order, Quad, Texture, View,
        playback::Playback,
        sprites::{Sprites, puppy_instance},
        terrain::{self, Atlas},
    },
    presentation::RenderPose,
    simulation::{DT, Game, Input},
};

fn fixture() -> Level {
    let mut level = Level::demo();
    level.surfaces = vec![Surface {
        id: 1,
        a: vec2(-100., 448.),
        b: vec2(900., 448.),
        depth: 100.,
        material: Material::Grass,
        one_way: false,
    }];
    level.spawn = vec2(100., 448.);
    level.exit = vec2(600., 448.);
    level.treats = vec![Treat {
        id: 2,
        position: vec2(300., 426.),
    }];
    level
}
fn view(time: f32) -> View {
    View {
        center: vec2(400., 350.),
        size: vec2(1280., 720.),
        zoom: 1.,
        time,
    }
}
fn sizes() -> [Vec2; Texture::COUNT] {
    [vec2(1536., 1024.); Texture::COUNT]
}

#[test]
fn puppy_keeps_feet_registration_when_flipped_sloped_and_squashed() {
    for facing in [-1., 1.] {
        for angle in [-0.45, 0., 0.45] {
            let pose = RenderPose {
                feet: vec2(370., 420.),
                grounded: true,
                facing,
                ground_angle: angle,
                landing_age: 0.11,
                ..Default::default()
            };
            let (texture, instance) = puppy_instance(pose);
            assert_eq!(texture, Texture::Walk);
            assert!(instance.position(vec2(0.5, 1.)).distance(pose.feet) < 0.001);
            assert!((instance.axis_x.length() - 96. * 1.2).abs() < 0.001);
            assert!((instance.axis_y.length() - 57. * 0.8).abs() < 0.001);
            assert!((instance.bend - 1.6).abs() < 0.001);
            assert_eq!(instance.region, [0., 200., 384., 228.]);
        }
    }
    let (texture, up) = puppy_instance(RenderPose {
        velocity: vec2(0., -100.),
        facing: 1.,
        landing_age: 1.,
        ..Default::default()
    });
    let (_, down) = puppy_instance(RenderPose {
        velocity: vec2(0., 100.),
        facing: -1.,
        landing_age: 1.,
        ..Default::default()
    });
    assert_eq!(texture, Texture::Actions);
    assert_eq!(up.region, [661., 168., 553., 372.]);
    assert_eq!(down.region, [22., 779., 602., 272.]);
    assert_eq!(up.bend, 0.);
}

#[test]
fn sprites_follow_extreme_authored_layers_and_hide_collected_treats() {
    let mut level = fixture();
    level.layers.insert(2, i32::MIN);
    level.layers.insert(1, i32::MAX);
    let original = level.clone();
    let sprites = Sprites::new(&level, sizes());
    let terrain = terrain::compile(&level, &Atlas::embedded(), sizes()[0], sizes()[1]).unwrap();
    let mut list = DrawList::default();
    sprites.record(&mut list, view(0.), None);
    assert!(list.batches().windows(2).all(|b| b[0].order <= b[1].order));
    assert_eq!(list.batches()[0].order, Order::BACKGROUND);
    let treat = list
        .batches()
        .iter()
        .find(|b| b.texture == Texture::Treat)
        .unwrap();
    assert!(treat.order < terrain.batches()[0].order);
    assert!(terrain.batches().last().unwrap().order < Order::OVERLAY);
    let mut game = Game::new(&level, Some(vec2(300., 448.)));
    game.step(Input::default());
    assert!(game.collected[0]);
    sprites.record(&mut list, view(0.1), Some((&game, game.render_pose(1.))));
    assert!(!list.batches().iter().any(|b| b.texture == Texture::Treat));
    assert!(list.batches().iter().any(|b| b.quad == Quad::Puppy));
    sprites.record(&mut list, view(0.), None);
    assert!(list.batches().iter().any(|b| b.texture == Texture::Treat));
    assert_eq!(level, original);
}

#[test]
fn playback_matches_fixed_step_simulation_and_freezes_without_time_debt() {
    let level = fixture();
    let original = level.clone();
    let mut play = Playback::new(&level, 720.).unwrap();
    let mut reference = Game::new(&level, None);
    let input = Input {
        direction: 1.,
        jump: false,
        bark: false,
    };
    for _ in 0..45 {
        play.advance(1. / 60., input, false, 720.);
        reference.step(input);
        reference.step(input);
    }
    assert_eq!(play.game.position, reference.position);
    assert_eq!(play.game.time, reference.time);
    play.paused = true;
    let pose = play.pose();
    let camera = play.camera.center;
    play.advance(100., input, false, 720.);
    assert_eq!(play.pose().position, pose.position);
    assert_eq!(play.pose().time, pose.time);
    assert_eq!(play.camera.center, camera);
    play.paused = false;
    play.advance(DT, input, false, 720.);
    reference.step(input);
    assert_eq!(play.game.position, reference.position);
    for _ in 0..200 {
        play.advance(1. / 60., input, false, 720.);
    }
    assert!(play.game.won);
    assert!(play.game.collected[0]);
    let time = play.game.time;
    play.advance(1., input, false, 720.);
    assert_eq!(play.game.time, time);
    play.restart(720.);
    assert!(!play.game.won);
    assert!(!play.game.collected[0]);
    assert_eq!(play.game.level, original);
    assert_eq!(level, original);
    assert_eq!(play.game.time, 0.);
}

#[test]
fn unported_objects_cannot_become_invisible_playtest_hazards() {
    let level = nelinka::campaign::level(0).unwrap();
    assert!(Playback::new(&level, 720.).is_err());
}

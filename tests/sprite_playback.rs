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
    let mut sizes = [vec2(1536., 1024.); Texture::COUNT];
    sizes[Texture::PuppyParts as usize] = vec2(nelinka::animation::CELL_WIDTH as f32, 884.);
    sizes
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
            let (index, instance) = puppy_instance(pose);
            assert_eq!(index, 0);
            assert!(instance.position(vec2(0.5, 1.)).distance(pose.feet) < 0.001);
            assert!((instance.axis_x.length() - 114. * 1.2).abs() < 0.001);
            assert!((instance.axis_y.length() - 57. * 0.8).abs() < 0.001);
            assert!((instance.bend - 1.6).abs() < 0.001);
            assert_eq!(instance.region, [0., 0., 456., 228.]);
        }
    }
    let (rise, up) = puppy_instance(RenderPose {
        velocity: vec2(0., -100.),
        facing: 1.,
        landing_age: 1.,
        ..Default::default()
    });
    let (fall, down) = puppy_instance(RenderPose {
        velocity: vec2(0., 100.),
        facing: -1.,
        landing_age: 1.,
        ..Default::default()
    });
    assert_eq!(rise, nelinka::animation::GROUND_FRAMES);
    assert_eq!(fall, rise + 1);
    assert_eq!(up.region, [0., 0., 456., 228.]);
    assert_eq!(down.region, up.region);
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

#[test]
#[cfg(feature = "desktop")]
fn walk_atlas_has_eight_distinct_fore_and_hind_poses_on_one_baseline() {
    use nelinka::animation::{WALK_FRAMES, WALK_STRIDE, walk_pose};
    let atlas = image::load_from_memory(include_bytes!("../assets/nelinka-walk-v4.png"))
        .unwrap()
        .into_rgba8();
    let mut tracks = [
        std::collections::HashSet::new(),
        std::collections::HashSet::new(),
    ];
    for frame in 0..WALK_FRAMES {
        let pose = walk_pose(frame as f32 * WALK_STRIDE / WALK_FRAMES as f32);
        assert_eq!(pose.frame, frame);
        let [x, y, w, h] = pose.crop.map(|n| n as u32);
        for (track, start) in tracks.iter_mut().zip([0, w / 2]) {
            // Compare only the last 40 pixels of paw silhouettes, ignoring
            // colour and body motion. At least one paw in each pair is down.
            let feet =
                image::imageops::crop_imm(&atlas, x + start, y + h - 40, w / 2, 40).to_image();
            let mask: Vec<_> = feet.pixels().map(|p| p[3] > 128).collect();
            let bottom = mask.iter().rposition(|&a| a).unwrap() / (w / 2) as usize;
            assert_eq!(bottom, 36, "planted paws should reach row 224 in the cell");
            assert!(
                track.insert(mask),
                "repeated paw silhouette in frame {frame}"
            );
        }
    }
}

#[test]
#[cfg(feature = "desktop")]
fn rigged_bound_has_one_flight_phase_and_returns_to_contact() {
    use nelinka::animation::{RUN_FRAMES, RUN_STRIDE, ground_pose};
    let atlas = image::load_from_memory(include_bytes!("../assets/nelinka-walk-v4.png"))
        .unwrap()
        .into_rgba8();
    for frame in 0..RUN_FRAMES {
        let distance = frame as f32 * RUN_STRIDE / RUN_FRAMES as f32;
        let run = ground_pose(distance, 285.);
        assert_eq!(run.crop, ground_pose(distance, -285.).crop);
        assert_eq!(run.frame, frame);
        assert_ne!(run.crop, ground_pose(distance, 71.25).crop);
        let [x, y, w, _] = run.crop.map(|n| n as u32);
        let bottom = (0..228)
            .rev()
            .find(|row| (x..x + w).any(|px| atlas.get_pixel(px, y + row)[3] > 128))
            .unwrap();
        let contact = bottom >= 221;
        assert_eq!(contact, !(7..18).contains(&frame), "frame {frame}");
        assert!(bottom <= 224, "paw below the floor at frame {frame}");
        // In the landing poses the hind feet are left of x=200. Check
        // the painted soles, including the far paw, before weight shifts.
        let planted = |left, right| {
            (left..right)
                .any(|px: u32| (221..225).any(|row| atlas.get_pixel(x + px, y + row)[3] > 128))
        };
        match frame + 1 {
            19..=22 => {
                assert!(planted(200, w), "missing front support");
                assert!(!planted(0, 200), "hind paws landed too early");
                if frame + 1 == 21 {
                    assert!(
                        planted(230, 250) && planted(263, 283),
                        "both front paws should bear weight"
                    );
                }
            }
            23 => assert!(planted(0, 200), "missing hind landing"),
            _ => {}
        }
        if frame == 10 {
            assert!(bottom < 190, "the paired push should lift all four paws");
        }
        let next = ground_pose(distance + RUN_STRIDE, 285.);
        assert_eq!(run.crop, next.crop);
    }
}

#[test]
#[cfg(feature = "desktop")]
fn shipped_bones_rebuild_the_review_sheet_and_two_air_poses() {
    use nelinka::animation::{CELL_WIDTH, RUN_PIVOT, paint, poses};
    let (ground, air) = paint::textures();
    let review = image::load_from_memory(include_bytes!("../assets/nelinka-walk-v4.png"))
        .unwrap()
        .into_rgba8();
    assert!(
        ground == review,
        "Regenerate the review sheet and parts together"
    );
    assert_eq!(air.dimensions(), (CELL_WIDTH * 2, 228));
    assert!(
        image::imageops::crop_imm(&air, 0, 0, CELL_WIDTH, 228).to_image()
            != image::imageops::crop_imm(&air, CELL_WIDTH, 0, CELL_WIDTH, 228).to_image()
    );
    for pose in poses() {
        for (i, leg) in pose.legs.iter().enumerate() {
            let root = if i % 2 == 0 {
                vec2(132., 139.)
            } else {
                RUN_PIVOT
            };
            assert!(
                pose.body_point(root)
                    .distance(Vec2::from_array(leg.joints[0]))
                    < 0.001
            );
        }
    }
}

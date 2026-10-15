use glam::vec2;
use nelinka::{
    camera::FollowCamera,
    document::Level,
    simulation::{DT, Game, Input},
};

fn pit_start() -> Game {
    Game::new(&Level::demo(), Some(vec2(710., 448.)))
}

#[test]
fn releasing_horizontal_input_during_a_fall_does_not_slide_the_dog_back() {
    for fps in [30., 60., 144.] {
        let mut game = pit_start();
        let mut camera = FollowCamera::default();
        camera.reset(&game.render_pose(1.), 90., 360.);
        let screen_x = game.position.x - camera.center.x;
        let mut accumulator = 0.;
        let mut falling_at_rest = 0;
        for frame in 0..(fps * 1.5) as usize {
            let elapsed = 1. / fps;
            let input = Input {
                direction: if (frame as f32) < fps * 0.45 { 1. } else { 0. },
                jump: false,
                bark: false,
            };
            accumulator += elapsed;
            let before = game.position;
            while accumulator >= DT {
                game.step(input);
                accumulator -= DT;
            }
            camera.update(&game.render_pose(1.), 90., 360., elapsed);
            assert!(game.position.x >= before.x - 0.001);
            assert!(
                ((game.position.x - camera.center.x) - screen_x).abs() < 0.002,
                "camera must not introduce backward screen movement at {fps} fps"
            );
            if game.velocity.x == 0. && game.velocity.y > 100. {
                falling_at_rest += 1;
            }
            assert_eq!(game.respawn_count, 0);
        }
        assert!(
            falling_at_rest > 10,
            "fixture must include a stopped horizontal fall"
        );
    }
}

#[test]
fn pit_respawn_resets_the_view_in_the_same_render_frame() {
    let mut game = pit_start();
    let mut camera = FollowCamera::default();
    camera.reset(&game.render_pose(1.), 90., 360.);
    let snapshot = game.level.clone();
    let mut saw_respawn = false;
    for frame in 0..240 {
        let previous_count = game.respawn_count;
        let input = Input {
            direction: if frame < 27 { 1. } else { 0. },
            jump: false,
            bark: false,
        };
        // Several simulation steps may follow the respawn before presentation.
        for _ in 0..4 {
            game.step(input);
        }
        let old_center = camera.center;
        camera.update(&game.render_pose(1.), 90., 360., DT * 4.);
        if game.respawn_count != previous_count {
            assert!((old_center.y - game.position.y).abs() > 800.);
            assert_eq!(camera.center, game.position + vec2(90., -60.));
            assert_eq!(game.level, snapshot);
            saw_respawn = true;
            break;
        }
    }
    assert!(saw_respawn);
}

#[test]
fn turning_still_eases_the_look_ahead_and_restart_resets_it() {
    let mut game = pit_start();
    let mut camera = FollowCamera::default();
    camera.reset(&game.render_pose(1.), 90., 360.);
    let old_center = camera.center;
    game.facing = -1.;
    camera.update(&game.render_pose(1.), 90., 360., 1. / 60.);
    assert!((camera.center.x - old_center.x).abs() < 20.);
    assert!(camera.center.x > game.position.x - 90.);
    for _ in 0..120 {
        camera.update(&game.render_pose(1.), 90., 360., 1. / 60.);
    }
    assert!((camera.center.x - (game.position.x - 90.)).abs() < 0.1);
    game.restart();
    camera.reset(&game.render_pose(1.), 90., 360.);
    assert_eq!(camera.center, game.position + vec2(90., -60.));
}

#[test]
fn fast_falls_remain_visible_in_short_and_zoomed_viewports() {
    for height in [120., 200., 330., 520.] {
        for fps in [30., 60., 144.] {
            let mut game = pit_start();
            let mut camera = FollowCamera::default();
            camera.reset(&game.render_pose(1.), 90., height);
            let elapsed = 1. / fps;
            // A long uninterrupted fall, including acceleration to terminal speed.
            for _ in 0..(fps * 4.) as usize {
                game.velocity.y = (game.velocity.y + 1550. * elapsed).min(950.);
                game.position.y += game.velocity.y * elapsed;
                let previous_y = camera.center.y;
                camera.update(&game.render_pose(1.), 90., height, elapsed);
                assert!(
                    camera.center.y >= previous_y,
                    "camera must not reverse during a fall"
                );
                let screen_feet = game.feet().y - camera.center.y;
                assert!(
                    screen_feet <= height * 0.5 - 15.9,
                    "feet must stay inside the viewport at height {height} and {fps} fps"
                );
            }
        }
    }
}

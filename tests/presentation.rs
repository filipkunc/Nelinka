use glam::vec2;
use nelinka::{
    camera::FollowCamera,
    document::Level,
    simulation::{DT, Game, Input},
};

#[test]
fn high_refresh_fall_advances_on_every_frame_without_screen_backsteps() {
    for fps in [144., 165., 240., 360.] {
        let mut game = Game::new(&Level::demo(), Some(vec2(860., 550.)));
        game.velocity.y = 950.;
        for _ in 0..4 {
            game.step(Input::default());
        }
        let mut camera = FollowCamera::default();
        let mut raw_camera = FollowCamera::default();
        let mut previous = game.render_pose(0.);
        camera.reset(&previous, 90., 360.);
        raw_camera.reset(&game.render_pose(1.), 90., 360.);
        let mut screen_y = previous.position.y - camera.center.y;
        let mut raw_screen_y = game.position.y - raw_camera.center.y;
        let mut raw_backsteps = 0;
        let mut accumulator = 0.;
        for _ in 0..(fps * 0.6) as usize {
            let elapsed = 1. / fps;
            accumulator += elapsed;
            while accumulator >= DT {
                game.step(Input::default());
                accumulator -= DT;
            }
            let pose = game.render_pose(accumulator / DT);
            camera.update(&pose, 90., 360., elapsed);
            let next_screen_y = pose.position.y - camera.center.y;
            let travel = pose.position.y - previous.position.y;
            assert!(
                (travel - 950. * elapsed).abs() < 0.002,
                "{fps} Hz must advance continuously: traveled {travel}"
            );
            assert!(
                next_screen_y >= screen_y - 0.002,
                "{fps} Hz displayed a backward step: {screen_y} -> {next_screen_y}"
            );
            previous = pose;
            screen_y = next_screen_y;

            // Reproduce the old path: a live camera with an uninterpolated dog.
            raw_camera.update(&game.render_pose(1.), 90., 360., elapsed);
            let next_raw_y = game.position.y - raw_camera.center.y;
            if next_raw_y < raw_screen_y - 0.01 {
                raw_backsteps += 1;
            }
            raw_screen_y = next_raw_y;
            assert_eq!(game.respawn_count, 0);
        }
        assert!(raw_backsteps > 0, "fixture must catch the original bug");
        eprintln!("{fps} Hz: old path {raw_backsteps} backward frames; interpolated path 0");
    }
}

#[test]
fn interpolation_never_sweeps_across_respawn_or_restart() {
    let mut game = Game::new(&Level::demo(), Some(vec2(860., 550.)));
    for _ in 0..100 {
        game.step(Input::default());
    }
    let fallen_y = game.position.y;
    game.respawn();
    assert!(fallen_y - game.position.y > 400.);
    for alpha in [0., 0.25, 0.5, 0.75, 1.] {
        assert_eq!(game.render_pose(alpha).position, game.position);
        assert_eq!(game.render_pose(alpha).feet, game.feet());
    }
    game.step(Input::default());
    game.restart();
    assert_eq!(game.render_pose(0.).position, game.position);
    assert_eq!(game.render_pose(0.5).position, game.position);
}

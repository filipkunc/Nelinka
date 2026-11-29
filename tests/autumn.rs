use nelinka::{
    document::{Level, Season},
    objects::ObjectKind,
    simulation::{Game, Input, RespawnCause},
};

fn autumn() -> Level {
    Level::from_json(include_str!("../levels/podzimni-prehanka.json")).unwrap()
}

#[test]
fn autumn_round_trips_and_version_nine_keeps_its_winter_art() {
    let level = autumn();
    assert_eq!(level.season, Season::Autumn);
    assert_eq!(Level::from_json(&level.to_json().unwrap()).unwrap(), level);
    let winter = Level::from_json(include_str!("../levels/stopy-ve-snehu.json")).unwrap();
    let mut old = serde_json::to_value(&winter).unwrap();
    old["version"] = 9.into();
    assert_eq!(Level::from_json(&old.to_string()).unwrap(), winter);
    old["season"] = "autumn".into();
    assert!(Level::from_json(&old.to_string()).is_err());
    old["season"] = "winter".into();
    old["objects"] = serde_json::json!([level
        .objects
        .iter()
        .find(|o| o.kind == ObjectKind::LeafShelter)
        .unwrap()]);
    assert!(Level::from_json(&old.to_string()).is_err());
}

fn cross_to(game: &mut Game, x: f32, hold_jump: usize) {
    let direction = (x - game.position.x).signum();
    for tick in 0..900 {
        game.step(Input {
            direction,
            jump: tick < hold_jump,
            bark: false,
        });
        assert_eq!(game.respawn_count, 0, "fell on the way to {x}");
        if (game.position.x - x) * direction >= 0. || game.won {
            return;
        }
    }
    panic!("stalled on the way to {x} at {:?}", game.feet());
}

fn rescue_duckling(level: &Level) -> Game {
    let mut game = Game::new(level, None);
    cross_to(&mut game, 393., 0);
    for (x, y) in [(593., 487.), (800., 478.), (1007., 489.)] {
        cross_to(&mut game, x, 17);
        assert!(
            game.grounded && (game.feet().y - y).abs() < 2.,
            "missed stone at {:?}",
            game.feet()
        );
    }
    cross_to(&mut game, 1374., 17);
    assert_eq!(game.rescued(), (1, 1));
    assert!(!game.collected[0]);
    game
}

#[test]
fn the_high_branch_leads_back_to_the_biscuit_and_home() {
    let level = autumn();
    let mut game = rescue_duckling(&level);
    cross_to(&mut game, 1292., 0);
    cross_to(&mut game, 1050., 60);
    assert!(
        game.grounded && game.feet().y < 350.,
        "missed limb at {:?}",
        game.feet()
    );
    cross_to(&mut game, level.exit.x, 0);
    assert!(game.won && game.collected[0]);
    assert_eq!(game.level, level);
}

#[test]
fn the_stones_also_support_the_return_trip() {
    let level = autumn();
    let mut game = rescue_duckling(&level);
    cross_to(&mut game, 1195., 0);
    for x in [991., 786., 581., 370.] {
        cross_to(&mut game, x, 17);
        assert!(
            game.grounded,
            "missed the return landing at {:?}",
            game.feet()
        );
    }
    cross_to(&mut game, level.exit.x, 0);
    assert!(game.won && !game.collected[0]);
}

#[test]
fn walking_into_the_stream_returns_to_the_dry_bank() {
    let level = autumn();
    let mut game = Game::new(&level, None);
    for _ in 0..360 {
        game.step(Input {
            direction: 1.,
            ..Default::default()
        });
        if game.respawn_count > 0 {
            assert_eq!(game.respawn_cause, RespawnCause::Water);
            assert!((game.feet().x - level.spawn.x).abs() < 1.);
            return;
        }
    }
    panic!("the stream should catch a missed crossing");
}

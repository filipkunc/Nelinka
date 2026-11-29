use nelinka::{
    document::{Level, Season},
    objects::ObjectKind,
    simulation::{Game, Input},
};

fn winter() -> Level {
    Level::from_json(include_str!("../levels/stopy-ve-snehu.json")).unwrap()
}

#[test]
fn winter_survives_export_and_older_levels_keep_their_original_appearance() {
    let level = winter();
    assert_eq!(level.season, Season::Winter);
    assert_eq!(Level::from_json(&level.to_json().unwrap()).unwrap(), level);
    let mut old = serde_json::to_value(Level::demo()).unwrap();
    old["version"] = 8.into();
    assert_eq!(Level::from_json(&old.to_string()).unwrap(), Level::demo());
    old["season"] = "winter".into();
    assert!(Level::from_json(&old.to_string()).is_err());
    old.as_object_mut().unwrap().remove("season");
    let track = level
        .objects
        .iter()
        .find(|o| o.kind == ObjectKind::DuckTrack)
        .unwrap();
    old["objects"] = serde_json::json!([track]);
    assert!(Level::from_json(&old.to_string()).is_err());
}

fn walk_to(game: &mut Game, x: f32, jump_at: Option<f32>) {
    let mut jumping = 0;
    let mut jumped = false;
    for _ in 0..1500 {
        if (game.position.x - x).abs() < 4. || game.won {
            return;
        }
        if !jumped && jump_at.is_some_and(|start| game.position.x >= start) {
            jumping = 60;
            jumped = true;
        }
        game.step(Input {
            direction: (x - game.position.x).signum(),
            jump: jumping > 0,
            bark: false,
        });
        jumping -= 1;
        assert_eq!(game.respawn_count, 0);
    }
    panic!("Could not reach {x} from {:?}", game.feet());
}

#[test]
fn the_tracks_lead_to_a_walkable_rescue_and_home() {
    let level = winter();
    let mut game = Game::new(&level, None);
    walk_to(&mut game, level.exit.x, None);
    assert!(!game.won);
    let duck = level
        .objects
        .iter()
        .find(|o| o.kind == ObjectKind::Duckling)
        .unwrap();
    for track in level
        .objects
        .iter()
        .filter(|o| o.kind == ObjectKind::DuckTrack)
    {
        walk_to(&mut game, track.position.x, None);
        assert!((game.ground_visual_y - track.position.y).abs() < 24.);
    }
    walk_to(&mut game, duck.position.x, None);
    assert_eq!(game.rescued(), (1, 1));
    assert!(!game.won);
    assert!(!game.snow_pawprints.is_empty());
    walk_to(&mut game, level.exit.x, None);
    assert!(game.won);
    assert_eq!(game.level, level);
    game.restart();
    assert!(game.snow_pawprints.is_empty());
}

#[test]
fn the_upper_crossing_supports_the_return_trip_and_an_intentional_drop() {
    let level = winter();
    let mut game = Game::new(&level, None);
    walk_to(&mut game, level.treats[0].position.x, Some(490.));
    assert!(game.collected[0]);
    walk_to(&mut game, 1750., None);
    // Walk across both overlapping joints in reverse, including the crest
    // above the middle post. Every tick should still be supported by the deck.
    for _ in 0..500 {
        game.step(Input {
            direction: -1.,
            ..Default::default()
        });
        assert!(
            game.grounded && game.feet().y < 450.,
            "lost the deck at {:?}",
            game.feet()
        );
        if game.position.x <= 700. {
            break;
        }
    }
    assert!(game.position.x <= 700.);
    assert_eq!(game.rescued(), (0, 1));
    walk_to(&mut game, 1090., None);
    game.step_with_fall(Input::default(), true);
    for _ in 0..120 {
        game.step(Input::default());
    }
    assert!(
        game.grounded && game.feet().y > 570.,
        "Down should reach the hollow"
    );
}

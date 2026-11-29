use glam::vec2;
use nelinka::{document::*, objects::*, simulation::*, sound_cues::*};

fn level() -> Level {
    Level {
        version: VERSION,
        season: Default::default(),
        layers: Default::default(),
        name: "Sound checks".into(),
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
fn tick(g: &mut Game, cues: &mut SoundCues, input: Input) -> Vec<SoundCue> {
    g.step(input);
    cues.update(g)
}
#[test]
fn real_jump_land_walk_and_held_bark_emit_once_without_changing_gameplay() {
    let level = level();
    let mut g = Game::new(&level, None);
    let mut cues = SoundCues::new(&g);
    tick(&mut g, &mut cues, Input::default());
    let mut events = vec![];
    for _ in 0..180 {
        events.extend(tick(
            &mut g,
            &mut cues,
            Input {
                bark: true,
                jump: true,
                direction: 1.,
            },
        ));
    }
    for cue in [
        SoundCue::Bark,
        SoundCue::Jump,
        SoundCue::Land(GroundMaterial::Grass),
    ] {
        assert_eq!(events.iter().filter(|c| **c == cue).count(), 1, "{cue:?}");
    }
    assert!(events.contains(&SoundCue::Step(GroundMaterial::Grass)));
    let mut reference = Game::new(&level, None);
    reference.step(Input::default());
    for _ in 0..180 {
        reference.step(Input {
            bark: true,
            jump: true,
            direction: 1.,
        });
    }
    assert_eq!(g.position, reference.position);
    assert_eq!(g.level, level);
    assert!(
        cues.update(&g).is_empty(),
        "Repeated presentation frames stay silent"
    );
    g.restart();
    assert!(
        cues.update(&g).is_empty(),
        "Restart does not replay stale cues"
    );
}
#[test]
fn pickups_checkpoint_win_and_restored_progress_are_edge_triggered() {
    let mut l = level();
    l.exit = l.spawn;
    l.treats.push(Treat {
        id: 1,
        position: l.spawn - vec2(0., 22.),
    });
    for kind in [
        ObjectKind::Duckling,
        ObjectKind::Key,
        ObjectKind::Checkpoint,
    ] {
        l.objects
            .push(Object::new(l.next_id(), kind, l.spawn - vec2(0., 22.)));
    }
    let mut g = Game::new(&l, None);
    let mut cues = SoundCues::new(&g);
    let events = tick(&mut g, &mut cues, Input::default());
    for cue in [
        SoundCue::Treat,
        SoundCue::Rescue,
        SoundCue::Key,
        SoundCue::Checkpoint,
        SoundCue::Win,
    ] {
        assert!(events.contains(&cue), "{cue:?}");
    }
    assert!(tick(&mut g, &mut cues, Input::default()).is_empty());
    let mut restored = SoundCues::new(&g);
    assert!(
        restored.update(&g).is_empty(),
        "Resuming does not replay collected rewards"
    );
}
#[test]
fn spring_and_water_have_their_own_cues() {
    let mut l = level();
    l.spawn = vec2(300., 240.);
    l.objects
        .push(Object::new(1, ObjectKind::Mushroom, vec2(300., 350.)));
    let mut g = Game::new(&l, None);
    let mut cues = SoundCues::new(&g);
    let mut events = vec![];
    for _ in 0..100 {
        events.extend(tick(&mut g, &mut cues, Input::default()));
    }
    assert!(events.contains(&SoundCue::Spring));
    assert!(!events.contains(&SoundCue::Jump));
    l.objects = vec![Object::new(1, ObjectKind::Water, vec2(300., 350.))];
    let mut g = Game::new(&l, None);
    let mut cues = SoundCues::new(&g);
    for _ in 0..100 {
        if tick(&mut g, &mut cues, Input::default()).contains(&SoundCue::Splash) {
            return;
        }
    }
    panic!("Falling into water should splash");
}

#[test]
fn footsteps_follow_the_supporting_surface_and_shared_stride() {
    for material in [
        Material::Grass,
        Material::Soil,
        Material::Wood,
        Material::Rock,
    ] {
        let mut l = level();
        l.surfaces[0].material = material;
        let expected = GroundMaterial::from(material);
        let mut g = Game::new(&l, None);
        let mut cues = SoundCues::new(&g);
        tick(&mut g, &mut cues, Input::default());
        let mut steps = 0;
        for _ in 0..120 {
            for cue in tick(
                &mut g,
                &mut cues,
                Input {
                    direction: 1.,
                    ..Input::default()
                },
            ) {
                if let SoundCue::Step(contact) = cue {
                    assert_eq!(contact, expected);
                    steps += 1;
                }
            }
        }
        assert_eq!(
            steps,
            (g.distance / (nelinka::animation::WALK_STRIDE / 4.)).floor() as usize
        );
        assert!(steps > 0);
        // Coast to a stop before checking silence.
        for _ in 0..60 {
            tick(&mut g, &mut cues, Input::default());
        }
        for _ in 0..60 {
            assert!(
                !tick(&mut g, &mut cues, Input::default())
                    .iter()
                    .any(|c| matches!(c, SoundCue::Step(_)))
            );
        }
    }
}

#[test]
fn footsteps_change_material_at_a_join_and_ignore_overhead_branches() {
    let mut l = level();
    l.surfaces[0].b.x = 200.;
    l.surfaces.push(Surface {
        id: 1,
        a: vec2(200., 400.),
        b: vec2(1000., 400.),
        depth: 200.,
        material: Material::Wood,
        one_way: false,
    });
    l.surfaces.push(Surface {
        id: 2,
        a: vec2(0., 300.),
        b: vec2(1000., 300.),
        depth: 20.,
        material: Material::Soil,
        one_way: true,
    });
    let mut g = Game::new(&l, None);
    let mut cues = SoundCues::new(&g);
    let mut materials = Vec::new();
    for _ in 0..160 {
        for cue in tick(
            &mut g,
            &mut cues,
            Input {
                direction: 1.,
                ..Input::default()
            },
        ) {
            if let SoundCue::Step(material) = cue {
                materials.push(material);
            }
        }
    }
    assert_eq!(materials.first(), Some(&GroundMaterial::Grass));
    assert_eq!(materials.last(), Some(&GroundMaterial::Wood));
    assert!(!materials.contains(&GroundMaterial::Soil));
}

#[test]
fn object_landings_use_the_object_material_instead_of_terrain_below() {
    for (kind, expected) in [
        (ObjectKind::MovingLog, GroundMaterial::Wood),
        (ObjectKind::Stone, GroundMaterial::Stone),
        (ObjectKind::SinkingStone, GroundMaterial::Stone),
        (ObjectKind::LeafLift, GroundMaterial::Grass),
        (ObjectKind::Gate, GroundMaterial::Wood),
    ] {
        let mut l = level();
        l.spawn = vec2(300., 180.);
        let mut object = Object::new(1, kind, vec2(300., 300.));
        object.travel = vec2(0., 0.);
        l.objects.push(object);
        let mut g = Game::new(&l, None);
        let mut cues = SoundCues::new(&g);
        let mut landing = None;
        for _ in 0..100 {
            for cue in tick(&mut g, &mut cues, Input::default()) {
                if let SoundCue::Land(material) = cue {
                    landing = Some(material);
                }
            }
            if landing.is_some() {
                break;
            }
        }
        assert_eq!(landing, Some(expected), "{kind:?}");
        assert_eq!(g.ground_material, Some(expected));
    }
}

#[test]
fn riding_a_log_does_not_make_footsteps_and_jumping_clears_material() {
    let mut l = level();
    l.spawn = vec2(300., 300.);
    l.objects
        .push(Object::new(1, ObjectKind::MovingLog, vec2(300., 300.)));
    let mut g = Game::new(&l, None);
    let mut cues = SoundCues::new(&g);
    for _ in 0..240 {
        assert!(
            !tick(&mut g, &mut cues, Input::default())
                .iter()
                .any(|c| matches!(c, SoundCue::Step(_)))
        );
    }
    assert_eq!(g.ground_material, Some(GroundMaterial::Wood));
    tick(
        &mut g,
        &mut cues,
        Input {
            jump: true,
            ..Input::default()
        },
    );
    assert!(!g.grounded);
    assert_eq!(g.ground_material, None);
}

#[test]
fn enemy_respawn_near_water_is_not_a_splash() {
    let mut l = level();
    l.spawn = vec2(300., 400.);
    // Nearby surface satisfies the old proximity heuristic but is below the feet.
    l.objects
        .push(Object::new(1, ObjectKind::Water, vec2(300., 440.)));
    l.objects
        .push(Object::new(2, ObjectKind::Hedgehog, vec2(300., 400.)));
    let mut g = Game::new(&l, None);
    let mut cues = SoundCues::new(&g);
    let events = tick(&mut g, &mut cues, Input::default());
    assert_eq!(g.respawn_cause, RespawnCause::Enemy);
    assert!(events.contains(&SoundCue::Respawn));
    assert!(!events.contains(&SoundCue::Splash));
}

#[test]
fn entering_water_from_the_side_splashes_once_and_reset_stays_silent() {
    let mut l = level();
    // Deep side entry is deliberately far from the water's top edge.
    l.objects
        .push(Object::new(1, ObjectKind::Water, vec2(400., 250.)));
    let mut g = Game::new(&l, None);
    let mut cues = SoundCues::new(&g);
    let mut splash = false;
    for _ in 0..120 {
        let events = tick(
            &mut g,
            &mut cues,
            Input {
                direction: 1.,
                ..Input::default()
            },
        );
        if events.contains(&SoundCue::Splash) {
            assert_eq!(events.iter().filter(|c| **c == SoundCue::Splash).count(), 1);
            assert_eq!(g.respawn_cause, RespawnCause::Water);
            assert!(cues.update(&g).is_empty());
            assert!(SoundCues::new(&g).update(&g).is_empty());
            splash = true;
            break;
        }
    }
    assert!(splash);
}

#[test]
fn wildlife_is_local_varied_in_timing_and_bounded_in_crowds() {
    use nelinka::creature_sound::CreatureSounds;
    let mut l = level();
    for (id, kind) in [ObjectKind::Bee, ObjectKind::Hedgehog, ObjectKind::Frog]
        .into_iter()
        .enumerate()
    {
        l.objects
            .push(Object::new(id as u32 + 1, kind, vec2(200., 400.)));
    }
    let mut g = Game::new(&l, None);
    let mut sounds = CreatureSounds::new(&g);
    assert!(sounds.update(&g).is_empty());
    g.objects[2].phase = 1;
    g.time = 1.;
    sounds.update(&g);
    // Recreate in crouch so all three voices are ready for this observation.
    let mut sounds = CreatureSounds::new(&g);
    g.objects[2].phase = 2;
    g.time = 2.;
    let voices = sounds.update(&g);
    assert_eq!(voices.len(), 3);
    assert!(voices.iter().all(|v| v.gain > 0. && v.gain < 1.));
    assert!(sounds.update(&g).is_empty());
    g.time += 0.01;
    assert!(sounds.update(&g).is_empty(), "No per-tick chatter");
    g.position.x = 10000.;
    g.time += 10.;
    assert!(sounds.update(&g).is_empty(), "Distant creatures are silent");
    g.position = l.spawn;
    g.objects[2].phase = 1;
    for state in &mut g.objects {
        state.asleep = 1.;
    }
    g.time += 10.;
    assert!(sounds.update(&g).is_empty(), "Calmed creatures stay quiet");
    for state in &mut g.objects {
        state.asleep = 0.;
    }
    g.objects[2].phase = 2;
    g.time += 10.;
    assert_eq!(sounds.update(&g).len(), 3);
    g.restart();
    assert!(sounds.update(&g).is_empty());
    assert_eq!(g.level, l);

    l.objects = (1..101)
        .map(|id| Object::new(id, ObjectKind::Bee, vec2(200., 400.)))
        .collect();
    let mut g = Game::new(&l, None);
    let mut sounds = CreatureSounds::new(&g);
    g.time = 2.;
    assert_eq!(
        sounds.update(&g).len(),
        1,
        "Crowds share a bounded voice budget"
    );
}

#[test]
fn frog_croaks_match_real_takeoffs_without_repeating_in_flight() {
    use nelinka::creature_sound::CreatureSounds;
    let mut l = level();
    let mut frog = Object::new(1, ObjectKind::Frog, vec2(200., 400.));
    frog.speed = 0.;
    l.objects.push(frog);
    let mut g = Game::new(&l, None);
    let mut sounds = CreatureSounds::new(&g);
    let mut calls = 0;
    let mut last_call = -10.;
    for _ in 0..1800 {
        let previous = g.objects[0].phase;
        g.step(Input::default());
        let voices = sounds.update(&g);
        for voice in voices {
            assert_eq!(voice.cue, SoundCue::FrogCroak);
            assert_eq!((previous, g.objects[0].phase), (1, 2));
            assert!(g.time - last_call >= 4.8);
            last_call = g.time;
            calls += 1;
        }
        assert!(
            sounds.update(&g).is_empty(),
            "Same presentation frame stays silent"
        );
    }
    assert!(
        calls >= 3,
        "Occasional calls continue across multiple jumps"
    );
    // Restoring mid-hop cannot invent a takeoff.
    g.objects[0].phase = 2;
    let mut sounds = CreatureSounds::new(&g);
    g.time += 10.;
    assert!(sounds.update(&g).is_empty());
}

#[test]
fn grass_rustle_requires_hedgehog_movement_and_stops_when_calmed() {
    use nelinka::creature_sound::CreatureSounds;
    let mut l = level();
    l.objects
        .push(Object::new(1, ObjectKind::Hedgehog, vec2(200., 400.)));
    let mut g = Game::new(&l, None);
    let mut sounds = CreatureSounds::new(&g);
    g.time = 2.;
    assert!(
        sounds
            .update(&g)
            .iter()
            .all(|v| v.cue != SoundCue::HedgehogRustle)
    );
    g.time = 2.1;
    g.objects[0].gait_distance = 15.;
    assert!(
        sounds
            .update(&g)
            .iter()
            .any(|v| v.cue == SoundCue::HedgehogRustle)
    );
    g.time = 3.;
    assert!(
        sounds
            .update(&g)
            .iter()
            .all(|v| v.cue != SoundCue::HedgehogRustle)
    );
    g.objects[0].asleep = 1.;
    g.objects[0].gait_distance = 30.;
    g.time = 4.;
    assert!(sounds.update(&g).is_empty());
}

#[test]
fn waterfall_volume_follows_full_sheet_distance_and_does_not_stack() {
    use nelinka::creature_sound::waterfall_gain;
    let mut l = level();
    let mut fall = Object::new(1, ObjectKind::Waterfall, vec2(400., 0.));
    fall.size = vec2(100., 1000.);
    l.objects.push(fall.clone());
    let mut g = Game::new(&l, None);
    g.position = vec2(400., 990.);
    assert_eq!(waterfall_gain(&g), 1., "The foot is as audible as the top");
    g.position.x = 850.;
    assert_eq!(waterfall_gain(&g), 0.25);
    g.position.x = 1250.;
    assert_eq!(waterfall_gain(&g), 0.);
    fall.id = 2;
    l.objects.push(fall);
    let mut g = Game::new(&l, None);
    g.position = vec2(400., 500.);
    assert_eq!(waterfall_gain(&g), 1.);
    g.won = true;
    assert_eq!(waterfall_gain(&g), 0.);
}

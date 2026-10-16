use glam::vec2;
use nelinka::{document::*, objects::*, simulation::*, sound_cues::*};

fn level() -> Level {
    Level {
        version: VERSION,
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
    for cue in [SoundCue::Bark, SoundCue::Jump, SoundCue::Land] {
        assert_eq!(events.iter().filter(|c| **c == cue).count(), 1, "{cue:?}");
    }
    assert!(events.contains(&SoundCue::Step));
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

use glam::{Vec2, vec2};
use nelinka::{
    objects::{Object, ObjectKind},
    presentation::RenderPose,
    waterfall::{Contact, Spray},
};

fn waterfall() -> Object {
    let mut object = Object::new(7, ObjectKind::Waterfall, vec2(300., 100.));
    object.size = vec2(100., 400.);
    object
}

fn pose(x: f32, time: f32) -> RenderPose {
    RenderPose {
        feet: vec2(x, 450.),
        facing: 1.,
        grounded: true,
        time,
        ..Default::default()
    }
}

#[test]
fn contact_uses_visible_back_and_authored_sheet_including_partial_entry() {
    let object = waterfall();
    // The art reaches water before the narrower collision box does.
    assert!(Contact::new(&object, pose(215., 0.)).is_some());
    assert!(Contact::new(&object, pose(200., 0.)).is_none());
    assert!(Contact::new(&object, pose(400., 0.)).is_none());
    let mut below = pose(300., 0.);
    below.feet.y = 560.;
    assert!(Contact::new(&object, below).is_none());
    let mut above = below;
    above.feet.y = 90.;
    assert!(Contact::new(&object, above).is_none());
    let mut pool = object.clone();
    pool.kind = ObjectKind::Water;
    assert!(Contact::new(&pool, pose(300., 0.)).is_none());
    let mut sloped = pose(300., 0.);
    sloped.ground_angle = 0.4;
    let contact = Contact::new(&object, sloped).unwrap();
    assert!(contact.center.x > 305.);
    for x in [contact.left, contact.center.x, contact.right] {
        let crest = contact.crest(x);
        assert!(crest.x >= 250. && crest.x <= 350.);
        assert!(crest.y >= 100. && crest.y <= 500.);
    }
    // A tiny fall clips the entire response to its authored bounds.
    let mut small = object;
    small.position.y = 420.;
    small.size = vec2(8., 6.);
    let contact = Contact::new(&small, pose(300., 0.)).unwrap();
    assert!(contact.strength < 1.);
    for x in [0., 300., 1000.] {
        let crest = contact.crest(x);
        assert!(crest.x >= 296. && crest.x <= 304.);
        assert!(crest.y >= 420. && crest.y <= 426.);
    }
}

fn crossing(fps: u32) -> Spray {
    let mut spray = Spray::default();
    for frame in 0..=fps {
        let time = frame as f32 / fps as f32;
        let mut pose = pose(180. + time * 240., time);
        pose.velocity = vec2(240., 0.);
        spray.update(&[waterfall()], Some(pose));
    }
    spray
}

#[test]
fn spray_follows_motion_and_keeps_the_same_density_at_different_refresh_rates() {
    let slow = crossing(30);
    let fast = crossing(144);
    assert!(!slow.drops.is_empty());
    assert_eq!(slow.drops.len(), fast.drops.len());
    for (a, b) in slow.drops.iter().zip(&fast.drops) {
        assert!((a.origin - b.origin).length() < 0.001);
        assert!((a.velocity - b.velocity).length() < 0.001);
        assert_eq!(a.started, b.started);
        assert!(a.origin.x >= 250. && a.origin.x <= 350.);
    }
    assert!(slow.drops.iter().map(|d| d.velocity.x).sum::<f32>() > 0.);
    assert!(slow.drops.iter().all(|d| d.position(1.).is_finite()));
}

#[test]
fn detached_drops_expire_and_playtest_restart_respawn_and_stop_clear_spray() {
    let mut spray = crossing(60);
    for i in 1..=60 {
        spray.update(&[waterfall()], Some(pose(450., 1. + i as f32 / 60.)));
    }
    assert!(spray.drops.is_empty());
    for next in [
        None,
        Some(pose(300., 0.)),
        Some(RenderPose {
            respawn_count: 1,
            ..pose(300., 1.01)
        }),
    ] {
        let mut spray = crossing(60);
        spray.update(&[waterfall()], next);
        assert!(spray.drops.is_empty());
    }
}

#[test]
fn stationary_shower_is_bounded_and_does_not_emit_twice_for_the_same_frame() {
    let objects = vec![waterfall(); 20];
    let original = objects.clone();
    let mut spray = Spray::default();
    for i in 0..120 {
        spray.update(&objects, Some(pose(300., i as f32 / 60.)));
    }
    assert_eq!(spray.drops.len(), Spray::CAPACITY);
    let times: Vec<_> = spray.drops.iter().map(|d| d.started).collect();
    spray.update(&objects, Some(pose(300., 119. / 60.)));
    assert_eq!(
        times,
        spray.drops.iter().map(|d| d.started).collect::<Vec<_>>()
    );
    assert_eq!(objects, original);
    let mut airborne = pose(300., 2.);
    airborne.grounded = false;
    airborne.velocity = Vec2::new(-150., -200.);
    spray.update(&objects, Some(airborne));
    assert!(spray.drops.iter().any(|d| d.velocity.x < 0.));
}

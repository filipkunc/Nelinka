use glam::{Vec2, vec2};
use nelinka::{
    document::Level,
    lighting::{self, Occluder},
    objects::{Object, ObjectKind},
    presentation::RenderPose,
};

#[test]
fn area_source_has_lit_core_shadow_and_partial_penumbra() {
    let caster = Occluder::rectangle(vec2(-10., -20.), vec2(10., 20.));
    let light = vec2(-100., 0.);
    assert_eq!(lighting::visibility(light, vec2(100., 0.), &[&caster]), 0.);
    assert_eq!(lighting::visibility(light, vec2(100., 90.), &[&caster]), 1.);
    let partial = lighting::visibility(light, vec2(100., 44.), &[&caster]);
    assert!(
        partial > 0. && partial < 1.,
        "Expected soft edge, got {partial}"
    );
    assert_eq!(lighting::visibility(light, vec2(-50., 0.), &[&caster]), 1.);
    // Receivers are illuminated without self-shadowing their entire interior.
    assert_eq!(lighting::visibility(light, Vec2::ZERO, &[&caster]), 1.);
}

#[test]
fn puppy_shadow_follows_the_render_pose_and_other_lights_can_fill_it() {
    let pose = RenderPose {
        feet: vec2(0., 100.),
        facing: 1.,
        grounded: true,
        landing_age: 1.,
        ..Default::default()
    };
    let puppy = lighting::puppy(pose);
    let receiver = vec2(0., 150.);
    assert_eq!(lighting::visibility(Vec2::ZERO, receiver, &[&puppy]), 0.);
    let moved = lighting::puppy(RenderPose {
        feet: vec2(150., 100.),
        ..pose
    });
    assert_eq!(lighting::visibility(Vec2::ZERO, receiver, &[&moved]), 1.);
    assert_eq!(
        lighting::visibility(vec2(200., 100.), receiver, &[&puppy]),
        1.
    );
    let turned = lighting::puppy(RenderPose {
        facing: -1.,
        ..pose
    });
    assert_ne!(turned.points, puppy.points);
}

#[test]
fn terrain_and_objects_cast_but_removed_or_transparent_scenery_does_not() {
    for kind in [
        ObjectKind::CaveBackdrop,
        ObjectKind::MineLamp,
        ObjectKind::Water,
        ObjectKind::Waterfall,
    ] {
        let object = Object::new(0, kind, Vec2::ZERO);
        assert!(lighting::object(&object, object.position, false, true).is_empty());
    }
    for kind in [
        ObjectKind::Duckling,
        ObjectKind::Key,
        ObjectKind::Secret,
        ObjectKind::Gate,
    ] {
        let object = Object::new(0, kind, Vec2::ZERO);
        assert!(!lighting::object(&object, object.position, false, true).is_empty());
        assert!(lighting::object(&object, object.position, true, true).is_empty());
    }
    let object = Object::new(0, ObjectKind::MovingLog, Vec2::ZERO);
    let a = lighting::object(&object, Vec2::ZERO, false, true);
    let b = lighting::object(&object, vec2(100., 50.), false, true);
    assert_eq!(b[0].lo - a[0].lo, vec2(100., 50.));
    let wall = Occluder::rectangle(vec2(-50., 100.), vec2(50., 120.));
    assert_eq!(
        lighting::visibility(Vec2::ZERO, vec2(0., 300.), &[&wall]),
        0.
    );
}

#[test]
fn light_falls_off_and_stays_finite_at_the_emitter_and_radius() {
    assert_eq!(lighting::illumination(Vec2::ZERO, Vec2::ZERO, &[]), 1.);
    assert_eq!(
        lighting::illumination(Vec2::ZERO, vec2(lighting::LIGHT_RADIUS, 0.), &[]),
        0.
    );
    assert!(
        lighting::illumination(Vec2::ZERO, vec2(100., 0.), &[])
            > lighting::illumination(Vec2::ZERO, vec2(200., 0.), &[])
    );
}

#[test]
#[ignore = "release-only lighting cost probe; timings depend on the machine"]
fn burrow_lighting_cost() {
    let level = Level::from_json(include_str!("../levels/burrow.json")).unwrap();
    let mut blockers: Vec<_> = level
        .surfaces
        .iter()
        .map(|s| Occluder::new(nelinka::geometry::Polygon::from_surface(s).points))
        .collect();
    for object in &level.objects {
        blockers.extend(lighting::object(object, object.position, false, false));
    }
    blockers.push(lighting::puppy(RenderPose {
        feet: vec2(1550., 720.),
        facing: 1.,
        grounded: true,
        landing_age: 1.,
        ..Default::default()
    }));
    let lamps: Vec<_> = level
        .objects
        .iter()
        .filter(|o| o.kind == ObjectKind::MineLamp)
        .map(|o| lighting::lamp_center(o.position))
        .collect();
    let start = std::time::Instant::now();
    let frames = 20;
    for _ in 0..frames {
        for &center in &lamps {
            let near: Vec<_> = blockers
                .iter()
                .filter(|o| o.near(center, lighting::LIGHT_RADIUS))
                .collect();
            std::hint::black_box(lighting::ShadowMap::new(center, &near).rgba8());
        }
    }
    println!(
        "Three complete burrow shadow maps: {:.3} ms/frame (shadow map CPU only)",
        start.elapsed().as_secs_f64() * 1000. / frames as f64
    );
}

#[test]
fn filtered_shadow_motion_has_no_large_brightness_steps() {
    let center = vec2(-100., 0.);
    let mut before: Option<Vec<f32>> = None;
    let mut max_step = 0_f32;
    for frame in 0..81 {
        let offset = vec2(0., frame as f32 * 0.1);
        let caster = Occluder::rectangle(vec2(-10., -20.) + offset, vec2(10., 20.) + offset);
        let map = lighting::ShadowMap::new(center, &[&caster]);
        let values: Vec<_> = (0..160)
            .map(|i| map.visibility(vec2(200., i as f32 - 80.)))
            .collect();
        if let Some(previous) = before {
            for (a, b) in previous.iter().zip(&values) {
                max_step = max_step.max((a - b).abs());
            }
        }
        before = Some(values);
    }
    assert!(
        max_step < 0.07,
        "Subpixel motion brightness jump: {max_step}"
    );
}

#[test]
fn shadow_map_wrap_and_packed_depths_are_continuous() {
    let caster = Occluder::rectangle(vec2(80., -20.), vec2(100., 20.));
    let map = lighting::ShadowMap::new(Vec2::ZERO, &[&caster]);
    assert!((map.visibility(vec2(200., -0.001)) - map.visibility(vec2(200., 0.001))).abs() < 0.001);
    let bytes = map.rgba8();
    for (pair, packed) in map.depths.iter().zip(bytes.chunks_exact(4)) {
        for (depth, encoded) in pair.iter().zip(packed.chunks_exact(2)) {
            let decoded = u16::from_be_bytes([encoded[0], encoded[1]]) as f32 / 65535.
                * lighting::SHADOW_RANGE;
            assert!((decoded - depth).abs() < 0.006);
        }
    }
}

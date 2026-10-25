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
    for (pair, packed) in map.depths.iter().zip(bytes.as_chunks::<4>().0) {
        for (depth, encoded) in pair.iter().zip(packed.as_chunks::<2>().0) {
            let decoded = u16::from_be_bytes([encoded[0], encoded[1]]) as f32 / 65535.
                * lighting::SHADOW_RANGE;
            assert!((decoded - depth).abs() < 0.006);
        }
    }
}

#[test]
fn cached_maps_match_full_rebuilds_after_geometry_and_light_changes() {
    use lighting::{ShadowCache, ShadowMap};
    let mut cache = ShadowCache::default();
    let mut terrain = Occluder::rectangle(vec2(-150., 100.), vec2(150., 130.));
    let mut moving = Occluder::rectangle(vec2(20., 30.), vec2(60., 70.));
    let mut center = Vec2::ZERO;
    for step in 0..7 {
        match step {
            1 => moving = Occluder::rectangle(vec2(-20., 30.), vec2(20., 70.)),
            2 => terrain = Occluder::rectangle(vec2(-150., 80.), vec2(150., 130.)),
            3 => center = vec2(-80., 10.),
            _ => {}
        }
        let fixed: Vec<_> = if step == 5 { vec![] } else { vec![&terrain] };
        let dynamic: Vec<_> = if step == 4 { vec![] } else { vec![&moving] };
        let all: Vec<_> = fixed.iter().chain(&dynamic).copied().collect();
        let expected = ShadowMap::new(center, &all).rgba8();
        assert_eq!(
            cache.update(center, &fixed, &dynamic).unwrap().rgba8(),
            expected
        );
        assert!(
            cache.update(center, &fixed, &dynamic).is_none(),
            "Unchanged geometry must not rebuild/upload"
        );
    }
    let overlapping = Occluder::rectangle(vec2(-20., 30.), vec2(20., 110.));
    for casters in [
        vec![&moving, &overlapping],
        vec![&overlapping, &moving],
        vec![&moving],
    ] {
        let expected = ShadowMap::new(center, &casters);
        assert_eq!(
            cache.update(center, &[], &casters).unwrap().depths,
            expected.depths
        );
    }
    let mut empty = ShadowCache::default();
    assert!(empty.update(Vec2::ZERO, &[], &[]).is_some());
    assert!(empty.update(Vec2::ZERO, &[], &[]).is_none());
}

#[test]
fn filter_bounds_cover_every_interpolated_tap_including_wrap() {
    use lighting::{LIGHT_RADIUS, SHADOW_RANGE, SHADOW_SAMPLES, SOURCE_RADIUS, ShadowMap};
    let caster = Occluder::rectangle(vec2(40., -40.), vec2(70., 40.));
    let enclosing = Occluder::rectangle(vec2(-80., -90.), vec2(80., 90.));
    for blockers in [
        vec![],
        vec![&caster],
        vec![&enclosing],
        vec![&caster, &enclosing],
    ] {
        let map = ShadowMap::new(Vec2::ZERO, &blockers);
        let bounds = map.filter_bounds();
        assert_eq!(bounds.len(), SHADOW_SAMPLES);
        let bytes = map.texture_rgba8();
        assert_eq!(bytes.len(), SHADOW_SAMPLES * 8);
        assert_eq!(&bytes[..SHADOW_SAMPLES * 4], map.rgba8());
        let decode = |row: usize, index: usize| {
            let p = &bytes[(row * SHADOW_SAMPLES + index) * 4..];
            [
                u16::from_be_bytes([p[0], p[1]]) as f32 / 65535. * SHADOW_RANGE,
                u16::from_be_bytes([p[2], p[3]]) as f32 / 65535. * SHADOW_RANGE,
            ]
        };
        let width =
            (SOURCE_RADIUS / LIGHT_RADIUS * SHADOW_SAMPLES as f32 / std::f32::consts::TAU).max(1.);
        for (index, expected) in bounds.iter().enumerate() {
            let [low, high] = decode(1, index);
            assert!((low - expected[0]).abs() < 0.006);
            assert!((high - expected[1]).abs() < 0.006);
            for fraction in [0., 0.499, 0.999] {
                for tap in -16..=16 {
                    let base = (index as f32 + fraction + tap as f32 / 16. * width).floor() as i32;
                    for neighbor in [base, base + 1] {
                        let [front, back] =
                            decode(0, neighbor.rem_euclid(SHADOW_SAMPLES as i32) as usize);
                        assert!(front <= back);
                        assert!(
                            low <= back && high >= back,
                            "Unsafe shortcut at {index}: {low} <= {back} <= {high}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
#[ignore = "release-only lighting cache cost probe; timings depend on the machine"]
fn cached_burrow_lighting_cost() {
    use lighting::{LIGHT_RADIUS, ShadowCache};
    let level = Level::from_json(include_str!("../levels/burrow.json")).unwrap();
    let terrain: Vec<_> = level
        .surfaces
        .iter()
        .map(|s| Occluder::new(nelinka::geometry::Polygon::from_surface(s).points))
        .collect();
    let objects: Vec<_> = level
        .objects
        .iter()
        .flat_map(|o| lighting::object(o, o.position, false, false))
        .collect();
    let lamps: Vec<_> = level
        .objects
        .iter()
        .filter(|o| o.kind == ObjectKind::MineLamp)
        .map(|o| lighting::lamp_center(o.position))
        .collect();
    for moving in [false, true] {
        let mut caches: Vec<_> = lamps.iter().map(|_| ShadowCache::default()).collect();
        let start = std::time::Instant::now();
        let mut update_time = std::time::Duration::ZERO;
        let mut pack_time = std::time::Duration::ZERO;
        let frames = 300;
        let mut upload = Vec::new();
        let mut scratch = Vec::new();
        for frame in 0..frames {
            let dog = lighting::puppy(RenderPose {
                feet: vec2(1550. + if moving { frame as f32 * 0.1 } else { 0. }, 720.),
                facing: 1.,
                grounded: true,
                landing_age: 1.,
                ..Default::default()
            });
            for (&center, cache) in lamps.iter().zip(&mut caches) {
                let fixed: Vec<_> = terrain
                    .iter()
                    .filter(|o| o.near(center, LIGHT_RADIUS))
                    .collect();
                let dynamic: Vec<_> = objects
                    .iter()
                    .chain(std::iter::once(&dog))
                    .filter(|o| o.near(center, LIGHT_RADIUS))
                    .collect();
                let update_start = std::time::Instant::now();
                let map = cache.update(center, &fixed, &dynamic);
                update_time += update_start.elapsed();
                if let Some(map) = map {
                    let pack_start = std::time::Instant::now();
                    map.write_texture_rgba8_with_scratch(
                        std::hint::black_box(&mut upload),
                        &mut scratch,
                    );
                    pack_time += pack_start.elapsed();
                }
            }
        }
        println!(
            "Three cached burrow lights (moving={moving}): {:.3} ms/frame (update {:.3}, packing/bounds {:.3}; CPU only)",
            start.elapsed().as_secs_f64() * 1000. / frames as f64,
            update_time.as_secs_f64() * 1000. / frames as f64,
            pack_time.as_secs_f64() * 1000. / frames as f64,
        );
    }
}

#[test]
fn packed_block_bounds_match_reference_across_blocks_and_wrap() {
    use lighting::{SHADOW_RANGE, SHADOW_SAMPLES, ShadowMap};
    let mut seed = 17_u32;
    let mut bytes = Vec::new();
    let mut scratch = Vec::new();
    for mode in 0..4 {
        let map = ShadowMap {
            depths: (0..SHADOW_SAMPLES)
                .map(|i| {
                    seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                    let depth = match mode {
                        0 => 0.,
                        1 => i as f32 / SHADOW_SAMPLES as f32 * SHADOW_RANGE,
                        2 => (SHADOW_SAMPLES - i) as f32 / SHADOW_SAMPLES as f32 * SHADOW_RANGE,
                        _ => seed as f32 / u32::MAX as f32 * SHADOW_RANGE,
                    };
                    [depth * 0.5, depth]
                })
                .collect(),
        };
        map.write_texture_rgba8_with_scratch(&mut bytes, &mut scratch);
        let reference = ShadowMap {
            depths: map.filter_bounds(),
        }
        .rgba8();
        assert_eq!(&bytes[SHADOW_SAMPLES * 4..], reference);
    }
}

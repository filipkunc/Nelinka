use glam::{Vec2, vec2};
use nelinka::{
    geometry::Polygon,
    lighting::{self, LIGHT_RADIUS, Occluder},
    objects::{Object, ObjectKind},
    presentation::RenderPose,
};

fn shadowed(light: Vec2, point: Vec2, casters: &[Occluder]) -> bool {
    let p = point - light;
    lighting::project(light, casters).iter().any(|&[a, b, c]| {
        let cross = [
            (b - a).perp_dot(p - a),
            (c - b).perp_dot(p - b),
            (a - c).perp_dot(p - c),
        ];
        cross.iter().all(|&v| v >= -0.001) || cross.iter().all(|&v| v <= 0.001)
    })
}

#[test]
fn projection_casts_away_from_light_and_leaves_its_own_caster_lit() {
    let caster = Occluder::rectangle(vec2(-10., -20.), vec2(10., 20.));
    let light = vec2(-100., 0.);
    assert!(shadowed(
        light,
        vec2(100., 0.),
        std::slice::from_ref(&caster)
    ));
    for point in [vec2(100., 90.), vec2(-50., 0.), Vec2::ZERO] {
        assert!(!shadowed(light, point, std::slice::from_ref(&caster)));
    }
    // Reversing the light reverses the shadow.
    assert!(!shadowed(
        vec2(100., 0.),
        vec2(150., 0.),
        std::slice::from_ref(&caster)
    ));
    assert!(shadowed(vec2(100., 0.), vec2(-150., 0.), &[caster]));
}

#[test]
fn puppy_shadow_follows_pose_and_other_lights_can_fill_it() {
    let pose = RenderPose {
        feet: vec2(0., 100.),
        facing: 1.,
        grounded: true,
        landing_age: 1.,
        ..Default::default()
    };
    let puppy = lighting::puppy(pose);
    let receiver = vec2(0., 150.);
    assert!(shadowed(Vec2::ZERO, receiver, std::slice::from_ref(&puppy)));
    assert!(!shadowed(vec2(200., 100.), receiver, &[puppy]));
    let moved = lighting::puppy(RenderPose {
        feet: vec2(150., 100.),
        ..pose
    });
    assert!(!shadowed(Vec2::ZERO, receiver, &[moved]));
    for facing in [-1., 1.] {
        let puppy = lighting::puppy(RenderPose {
            facing,
            ground_angle: 0.4,
            ..pose
        });
        // The extrusion relies on convex proxies, including reflected poses.
        let p = &puppy.points;
        let turns: Vec<_> = (0..p.len())
            .map(|i| {
                (p[(i + 1) % p.len()] - p[i]).perp_dot(p[(i + 2) % p.len()] - p[(i + 1) % p.len()])
            })
            .collect();
        assert!(turns.iter().all(|&v| v > 0.) || turns.iter().all(|&v| v < 0.));
        assert!(shadowed(Vec2::ZERO, receiver, &[puppy]));
    }
}

#[test]
fn terrain_and_objects_cast_but_removed_or_transparent_scenery_does_not() {
    for kind in [
        ObjectKind::CaveBackdrop,
        ObjectKind::CaveEdge,
        ObjectKind::HangingVines,
        ObjectKind::LooseRock,
        ObjectKind::GrassTuft,
        ObjectKind::MineLamp,
        ObjectKind::Water,
        ObjectKind::Waterfall,
        ObjectKind::Key,
        ObjectKind::Secret,
    ] {
        let object = Object::new(0, kind, Vec2::ZERO);
        assert!(lighting::object(&object, object.position, false, true).is_empty());
    }
    for kind in [ObjectKind::Duckling, ObjectKind::Gate] {
        let object = Object::new(0, kind, Vec2::ZERO);
        assert!(!lighting::object(&object, object.position, false, true).is_empty());
        assert!(lighting::object(&object, object.position, true, true).is_empty());
    }
    let object = Object::new(0, ObjectKind::MovingLog, Vec2::ZERO);
    let a = lighting::object(&object, Vec2::ZERO, false, true);
    let b = lighting::object(&object, vec2(100., 50.), false, true);
    assert_eq!(a[0].points, object.platform_polygon(Vec2::ZERO).points);
    assert_eq!(b[0].lo - a[0].lo, vec2(100., 50.));
    let wall = Occluder::rectangle(vec2(-50., 100.), vec2(50., 120.));
    assert!(shadowed(Vec2::ZERO, vec2(0., 300.), &[wall]));
}

#[test]
fn projection_handles_winding_near_lights_and_degenerate_edges() {
    let caster = Occluder::rectangle(vec2(-100., -50.), vec2(100., 50.));
    for light in [Vec2::ZERO, caster.lo, caster.hi, vec2(100., 0.)] {
        assert!(lighting::project(light, std::slice::from_ref(&caster)).is_empty());
    }
    for light in [vec2(-100.01, 0.), vec2(0., -50.01), vec2(-100.01, -50.01)] {
        let triangles = lighting::project(light, std::slice::from_ref(&caster));
        assert!(!triangles.is_empty());
        for p in triangles.iter().flatten() {
            assert!(p.is_finite());
            assert!(p.abs().max_element() <= LIGHT_RADIUS + 0.01);
        }
    }
    assert!(lighting::project(Vec2::ZERO, &[Occluder::new(vec![Vec2::X; 3])]).is_empty());
    assert!(lighting::project(Vec2::ZERO, &[Occluder::new(vec![])]).is_empty());
    let mut reverse = caster.clone();
    reverse.points.reverse();
    // Duplicate endpoints must also be harmless.
    reverse.points.push(reverse.points[0]);
    let light = vec2(-150., -80.);
    for y in (-250..250).step_by(29) {
        for x in (-250..250).step_by(31) {
            let p = light + vec2(x as f32, y as f32);
            assert_eq!(
                shadowed(light, p, std::slice::from_ref(&caster)),
                shadowed(light, p, std::slice::from_ref(&reverse))
            );
        }
    }
}

#[test]
fn projected_terrain_matches_segment_intersections() {
    let level = nelinka::document::Level::from_json(include_str!("../levels/burrow.json")).unwrap();
    for surface in &level.surfaces {
        let polygon = Polygon::from_surface(surface);
        let caster = Occluder::new(polygon.points.clone());
        for light in [caster.lo - vec2(30., 50.), caster.hi + vec2(30., 50.)] {
            for y in (-300..300).step_by(43) {
                for x in (-300..300).step_by(47) {
                    let target = light + vec2(x as f32, y as f32);
                    if polygon.contains(target) {
                        continue;
                    }
                    // Independent reference: does the light-to-receiver segment
                    // cross an authored edge before reaching the receiver?
                    let ray = target - light;
                    let blocked = polygon
                        .points
                        .iter()
                        .zip(polygon.points.iter().cycle().skip(1))
                        .any(|(a, b)| {
                            let edge = *b - *a;
                            let cross = ray.perp_dot(edge);
                            if cross.abs() < 0.001 {
                                return false;
                            }
                            let t = (*a - light).perp_dot(edge) / cross;
                            let u = (*a - light).perp_dot(ray) / cross;
                            (0. ..1.).contains(&t) && (0. ..=1.).contains(&u)
                        });
                    assert_eq!(
                        shadowed(light, target, std::slice::from_ref(&caster)),
                        blocked,
                        "surface {}, light {light:?}, target {target:?}",
                        surface.id
                    );
                }
            }
        }
    }
}

fn check_outline(caster: &Occluder) {
    let p = &caster.points;
    assert!((3..=16).contains(&p.len()));
    let mut winding = 0.;
    for i in 0..p.len() {
        let a = p[i];
        let b = p[(i + 1) % p.len()];
        let c = p[(i + 2) % p.len()];
        let turn = (b - a).perp_dot(c - b);
        assert!(turn.is_finite() && turn.abs() > 0.00001);
        if i == 0 {
            winding = turn.signum();
        }
        assert!(turn * winding > 0.);
    }
}

#[test]
fn shadow_tracks_the_painted_stride_and_airborne_frames() {
    use nelinka::animation::*;
    for index in 0..POSES {
        let running = index >= WALK_FRAMES;
        let (frame, stride, count) = if running {
            (index - WALK_FRAMES, RUN_STRIDE, RUN_FRAMES)
        } else {
            (index, WALK_STRIDE, WALK_FRAMES)
        };
        let pose = RenderPose {
            feet: vec2(210., 305.),
            grounded: index < GROUND_FRAMES,
            facing: 1.,
            landing_age: 1.,
            distance: (frame as f32 + 0.5) * stride / count as f32,
            velocity: vec2(
                if running { 285. } else { 60. },
                if index == GROUND_FRAMES { -100. } else { 0. },
            ),
            ..Default::default()
        };
        assert_eq!(pose_index(pose), index);
        let caster = lighting::puppy(pose);
        check_outline(&caster);
        let mirrored = lighting::puppy(RenderPose {
            facing: -1.,
            ..pose
        });
        check_outline(&mirrored);
        for (&a, &b) in caster.points.iter().zip(&mirrored.points) {
            assert!((a.x + b.x - 2. * pose.feet.x).abs() < 0.001 && (a.y - b.y).abs() < 0.001);
        }
        // In the extended bound all four paws leave the ground.
        if index == WALK_FRAMES + 10 {
            assert!(caster.hi.y < pose.feet.y - 4.);
        }
        if index == 0 {
            assert!((caster.hi.y - pose.feet.y).abs() < 1.);
        }
    }
}

#[test]
fn animal_outlines_follow_registered_feet_and_flips() {
    use nelinka::creature_animation::{CreatureAtlas, CreaturePose};
    let atlas: CreatureAtlas =
        serde_json::from_str(include_str!("../assets/meadow-creature-walks.json")).unwrap();
    for (kind, sheet) in [
        (ObjectKind::Hedgehog, &atlas.hedgehog),
        (ObjectKind::Duckling, &atlas.duckling),
    ] {
        for frame in 0..8 {
            for flip in [false, true] {
                let pose = CreaturePose {
                    frame,
                    flip,
                    offset: Vec2::ZERO,
                    stretch: Vec2::ONE,
                };
                let a = lighting::creature(kind, pose, sheet, Vec2::ZERO, 0.3);
                let b = lighting::creature(
                    kind,
                    CreaturePose {
                        offset: vec2(10., 0.),
                        ..pose
                    },
                    sheet,
                    Vec2::ZERO,
                    0.3,
                );
                check_outline(&a);
                assert!((b.lo - a.lo - Vec2::from_angle(0.3) * 10.).length() < 0.001);
            }
        }
    }
    for frame in 0..4 {
        check_outline(&lighting::painted(
            frame,
            Vec2::ZERO,
            vec2(55., 40.),
            true,
            0.2,
        ));
    }
}

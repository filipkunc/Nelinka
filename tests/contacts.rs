use glam::{Vec2, vec2};
use nelinka::{
    animation::{RUN_FRAMES, RUN_STRIDE},
    creature_animation::{Clip, CreatureAtlas, CreaturePose},
    drawing::contacts,
    presentation::RenderPose,
};

#[test]
fn bound_shadows_leave_the_ground_and_return_front_paws_first() {
    let pose = |frame: usize| RenderPose {
        feet: vec2(200., 400.),
        velocity: vec2(285., 0.),
        facing: 1.,
        landing_age: 1.,
        grounded: true,
        distance: (frame as f32 - 0.5) * RUN_STRIDE / RUN_FRAMES as f32,
        ..Default::default()
    };
    for frame in 10..=16 {
        assert_eq!(contacts::puppy(pose(frame)).count(), 0);
    }
    for (frame, side) in [(3, -1.), (20, 1.)] {
        let p = pose(frame);
        let planted: Vec<_> = contacts::puppy(p).collect();
        assert_eq!(planted.len(), 2);
        let mirrored = RenderPose {
            ground_angle: 0.45,
            facing: -1.,
            ..p
        };
        let axis = Vec2::from_angle(mirrored.ground_angle);
        for (a, b) in planted.iter().zip(contacts::puppy(mirrored)) {
            let delta = a.position(Vec2::splat(0.5)) - p.feet;
            assert!(delta.x * side > 0. && a.tint[3] > 0.15);
            assert!((b.position(Vec2::splat(0.5)) - p.feet + axis * delta.x).length() < 0.001);
        }
        assert_eq!(
            contacts::puppy(RenderPose {
                grounded: false,
                ..p
            })
            .count(),
            0
        );
    }
}

#[test]
fn creature_contacts_follow_the_waddle_and_skip_curled_poses() {
    let sheets: CreatureAtlas =
        serde_json::from_str(include_str!("../assets/meadow-creature-walks.json")).unwrap();
    let duck: Clip = serde_json::from_str(include_str!("../src/animation/duckling.json")).unwrap();
    let hedgehog: Clip =
        serde_json::from_str(include_str!("../src/animation/hedgehog.json")).unwrap();
    let pose = CreaturePose {
        frame: 0,
        offset: Vec2::ZERO,
        flip: false,
        stretch: Vec2::ONE,
    };
    let shadows = |pose| contacts::creature(pose, &sheets.duckling, &duck, Vec2::ZERO, 0.);
    let planted: Vec<_> = shadows(pose).collect();
    assert_eq!(planted.len(), 2);
    let raised: Vec<_> = shadows(CreaturePose { frame: 1, ..pose }).collect();
    assert!(raised[0].tint[3] < planted[0].tint[3]);
    for (a, b) in planted.iter().zip(shadows(CreaturePose {
        offset: vec2(8., 0.),
        ..pose
    })) {
        assert!((b.origin.x - a.origin.x - 8.).abs() < 0.001);
    }
    for (frame, count) in [(0, 4), (6, 0), (7, 0)] {
        assert_eq!(
            contacts::creature(
                CreaturePose { frame, ..pose },
                &sheets.hedgehog,
                &hedgehog,
                Vec2::ZERO,
                0.
            )
            .count(),
            count
        );
    }
}

#[test]
fn landing_grid_keeps_the_baseline_and_bends_the_top() {
    use nelinka::drawing::sprites::{bent_point, deform_grid, puppy_instance};
    let (vertices, indices) = deform_grid();
    assert_eq!((vertices.len(), indices.len()), (45, 64 * 3));
    let pose = RenderPose {
        grounded: true,
        facing: 1.,
        ..Default::default()
    };
    let (_, start) = puppy_instance(pose);
    let (_, peak) = puppy_instance(RenderPose {
        landing_age: 0.11,
        ..pose
    });
    let (_, end) = puppy_instance(RenderPose {
        landing_age: 0.22,
        ..pose
    });
    for &uv in &vertices {
        assert_eq!(bent_point(&start, uv), bent_point(&end, uv));
        if uv.y == 1. {
            assert_eq!(bent_point(&peak, uv).y, pose.feet.y);
        }
    }
    assert!(bent_point(&peak, vertices[4]).y > bent_point(&peak, vertices[0]).y);
    let mut area = 0.;
    for triangle in indices.chunks_exact(3) {
        let [a, b, c] = [0, 1, 2].map(|i| vertices[triangle[i] as usize]);
        let twice = (b - a).perp_dot(c - a);
        assert!(twice > 0.);
        area += twice * 0.5;
    }
    assert_eq!(area, 1.);
}

use glam::{Vec2, vec2};
use nelinka::{
    creature_animation::{
        CreatureAtlas, DUCKLING_CYCLE, HEDGEHOG_STRIDE, duckling_pose, hedgehog_pose,
    },
    objects::{Object, ObjectKind, ObjectState},
};

#[test]
fn hedgehog_gait_tracks_travel_through_turns_and_freezes_during_sleep() {
    let mut object = Object::new(1, ObjectKind::Hedgehog, Vec2::ZERO);
    object.travel.x = 8.;
    object.speed = 32.;
    let mut state = ObjectState::new(&object);
    for i in 0..16 {
        state.update(&object, i as f32 * 0.125, 0.125);
    }
    assert!(state.gait_distance > 40.);
    assert!(state.position.x.abs() <= 8.);
    let distance = state.gait_distance;
    let position = state.position;
    state.calm(&object);
    for i in 0..8 {
        state.update(&object, 2. + i as f32 * 0.125, 0.125);
        let pose = hedgehog_pose(
            state.gait_distance,
            true,
            state.asleep > 0.,
            state.direction,
            state.clock,
        );
        assert!((6..8).contains(&pose.frame));
    }
    assert_eq!(state.gait_distance, distance);
    assert_eq!(state.position, position);
    object.speed = 0.;
    state.asleep = 0.;
    state.update(&object, 3., 0.125);
    assert_eq!(state.gait_distance, distance);
}

#[test]
fn hedgehog_footfall_phase_is_continuous_when_direction_changes() {
    for distance in [0., 3., 8., 19., 27.] {
        let right = hedgehog_pose(distance, true, false, 1., 0.);
        let left = hedgehog_pose(distance, true, false, -1., 0.);
        assert_eq!(left.frame, right.frame);
        assert!(left.flip && !right.flip);
        assert_eq!(
            right.frame,
            hedgehog_pose(distance + HEDGEHOG_STRIDE, true, false, 1., 0.).frame
        );
        assert_eq!(hedgehog_pose(distance, false, false, 1., 2.).frame, 0);
    }
}

#[test]
fn duckling_stays_near_rescue_anchor_and_pauses_to_blink() {
    let mut seen = [false; 8];
    let mut previous = duckling_pose(0., 0);
    for i in 0..=4800 {
        let pose = duckling_pose(i as f32 * 0.001, 0);
        assert!(pose.offset.x.abs() <= 10.001);
        assert_eq!(pose.offset.y, 0.);
        assert!(pose.offset.distance(previous.offset) < 0.04);
        seen[pose.frame] = true;
        if pose.frame >= 6 {
            assert!((pose.offset.x.abs() - 10.).abs() < 0.001);
        }
        previous = pose;
    }
    assert!(seen.into_iter().all(|frame| frame));
    assert!(
        duckling_pose(0., 0)
            .offset
            .distance(duckling_pose(DUCKLING_CYCLE, 0).offset)
            < 0.001
    );
    assert_eq!(duckling_pose(0.6, 0).offset, vec2(0., 0.));
    assert!(duckling_pose(3., 0).flip);
}

#[test]
fn creature_frames_use_fixed_scale_and_registered_feet_inside_each_png() {
    let atlas: CreatureAtlas =
        serde_json::from_str(include_str!("../assets/meadow-creature-walks.json")).unwrap();
    for (sheet, png) in [
        (
            &atlas.hedgehog,
            include_bytes!("../assets/meadow-hedgehog-walk.png").as_slice(),
        ),
        (
            &atlas.duckling,
            include_bytes!("../assets/meadow-duckling-walk.png").as_slice(),
        ),
    ] {
        // PNG IHDR dimensions; tests remain independent of a graphics/image backend.
        let width = u32::from_be_bytes(png[16..20].try_into().unwrap()) as f32;
        let height = u32::from_be_bytes(png[20..24].try_into().unwrap()) as f32;
        assert!(sheet.scale > 0. && sheet.scale < 1.);
        for frame in &sheet.frames {
            let [x, y, w, h] = frame.crop;
            assert!(x >= 0. && y >= 0. && x + w <= width && y + h <= height);
            assert_eq!([w, h], [sheet.frames[0].crop[2], sheet.frames[0].crop[3]]);
            assert_eq!(frame.anchor, sheet.frames[0].anchor);
            assert!(frame.anchor[0] > 0. && frame.anchor[0] < w);
            assert!(frame.anchor[1] > 0. && frame.anchor[1] < h);
        }
    }
}

#[test]
fn blender_layers_fit_shared_skins_and_follow_the_same_flip_and_slope() {
    use nelinka::creature_animation::Clip;
    let atlas: CreatureAtlas =
        serde_json::from_str(include_str!("../assets/meadow-creature-walks.json")).unwrap();
    for (sheet, json, counts) in [
        (
            atlas.duckling,
            include_str!("../src/animation/duckling.json"),
            [3; 8],
        ),
        (
            atlas.hedgehog,
            include_str!("../src/animation/hedgehog.json"),
            [5, 5, 5, 5, 5, 5, 1, 1],
        ),
    ] {
        let clip: Clip = serde_json::from_str(json).unwrap();
        for (frame, layers) in clip.iter().enumerate() {
            assert_eq!(layers.len(), counts[frame]);
            for layer in layers {
                let [x, y, w, h] = layer.crop;
                assert!(x >= 0. && y >= 0. && w > 0. && h > 0. && x + w <= 384. && y + h <= 840.);
                assert!((layer.axis.length() - 1.).abs() < 1e-5);
                for joint in layer.joints {
                    let v = vec2(layer.axis.x, -layer.axis.y).rotate(joint - layer.origin);
                    assert!(v.min_element() >= 0. && v.x <= w && v.y <= h);
                }
            }
            let mut pose = hedgehog_pose(0., true, false, 1., 0.);
            pose.frame = frame;
            let anchor = glam::Vec2::from_array(sheet.frames[frame].anchor);
            let p = anchor + vec2(23., -2.);
            let right = pose.map(p, &sheet, 0.);
            pose.flip = true;
            assert_eq!(pose.map(anchor, &sheet, 0.3), glam::Vec2::ZERO);
            assert!(
                pose.map(p, &sheet, 0.3)
                    .distance(glam::Vec2::from_angle(0.3).rotate(vec2(-right.x, right.y)))
                    < 1e-5
            );
        }
    }
}

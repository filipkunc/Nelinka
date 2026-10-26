use glam::{Vec2, vec2};
use nelinka::{
    objects::{Object, ObjectKind},
    vines::generate,
};

#[test]
fn vine_patterns_are_stable_and_mirror_without_changing_the_authored_object() {
    let mut object = Object::new(37, ObjectKind::HangingVines, vec2(820., 310.));
    let shape = generate(object.id, object.size, object.flip_x);
    object.position += vec2(213., -57.);
    assert_eq!(generate(object.id, object.size, object.flip_x), shape);
    let saved = serde_json::to_string(&object).unwrap();
    let loaded: Object = serde_json::from_str(&saved).unwrap();
    assert_eq!(generate(loaded.id, loaded.size, loaded.flip_x), shape);
    let mirrored = generate(object.id, object.size, true);
    for (a, b) in shape.iter().zip(&mirrored) {
        assert_eq!(a.color, b.color);
        assert_eq!(a.uv, b.uv);
        for (a, b) in a.points.iter().zip(b.points) {
            assert_eq!(vec2(-a.x, a.y), b);
        }
    }
    assert_eq!(shape.len(), mirrored.len());
    assert_ne!(shape, generate(object.id + 1, object.size, false));
    assert_eq!(serde_json::to_string(&object).unwrap(), saved);
}

#[test]
fn resizing_grows_foliage_and_geometry_stays_bounded_at_extreme_aspect_ratios() {
    let base = generate(0, vec2(76.5, 240.), false);
    assert!(generate(0, vec2(76.5, 480.), false).len() > base.len());
    assert!(generate(0, vec2(153., 240.), false).len() > base.len());
    for id in [0, 37, u32::MAX] {
        for size in [
            vec2(8., 8.),
            vec2(8., 2048.),
            vec2(2048., 8.),
            vec2(2048., 2048.),
            vec2(76.5, 240.),
        ] {
            for flip in [false, true] {
                let shape = generate(id, size, flip);
                assert!(!shape.is_empty());
                assert!(
                    shape.len() < 22_000,
                    "Work must remain bounded for large scenery"
                );
                for triangle in shape {
                    if let Some(uv) = triangle.uv {
                        for uv in uv {
                            assert!(uv.is_finite());
                            assert!(uv.cmpge(Vec2::ZERO).all() && uv.cmple(Vec2::ONE).all());
                        }
                    }
                    assert!(
                        triangle
                            .color
                            .iter()
                            .all(|v| v.is_finite() && (0. ..=1.).contains(v))
                    );
                    for p in triangle.points {
                        assert!(p.is_finite());
                        assert!(p.cmpge(vec2(-size.x * 0.5, 0.)).all());
                        assert!(p.cmple(vec2(size.x * 0.5, size.y)).all());
                    }
                }
            }
        }
    }
    assert!(generate(0, Vec2::ZERO, false).is_empty());
    assert!(generate(0, vec2(f32::NAN, 20.), false).is_empty());
}

use glam::{Vec2, vec2};
use nelinka::{
    document::{Level, Material, Surface},
    drawing::{
        DrawList, Instance, Quad, Texture,
        terrain::{self, Atlas},
    },
    geometry::{Polygon, texture_pieces},
};

fn compile(level: &Level) -> DrawList {
    terrain::compile(
        level,
        &Atlas::embedded(),
        vec2(1536., 1024.),
        vec2(1536., 1024.),
    )
    .unwrap()
}

#[test]
fn batching_preserves_transparent_order_and_clear_discards_old_commands() {
    let mut list = DrawList::default();
    let mut draw = |texture, quad, x| {
        list.quad(
            texture,
            quad,
            Instance {
                origin: vec2(x, 0.),
                ..Default::default()
            },
        )
    };
    draw(Texture::Plants, Quad::Solid, 1.);
    draw(Texture::Plants, Quad::Solid, 2.);
    draw(Texture::Terrain, Quad::Solid, 3.);
    draw(Texture::Plants, Quad::Solid, 4.);
    draw(Texture::Plants, Quad::Fade, 5.);
    assert_eq!(list.batches().len(), 4);
    assert_eq!(list.batches()[0].instances, 0..2);
    assert_eq!(list.batches()[2].instances, 3..4);
    assert_eq!(
        list.instances()
            .iter()
            .map(|i| i.origin.x)
            .collect::<Vec<_>>(),
        vec![1., 2., 3., 4., 5.]
    );
    list.clear();
    assert!(list.instances().is_empty());
    assert!(list.batches().is_empty());
    list.quad(Texture::Terrain, Quad::Solid, Instance::default());
    assert_eq!(list.batches()[0].instances, 0..1);
}

#[test]
fn terrain_instances_match_collision_corners_and_legacy_texture_pieces() {
    for (material, a, b, depth) in [
        (Material::Rock, vec2(-700., 400.), vec2(900., -100.), 100.),
        (Material::Soil, vec2(-700., 400.), vec2(900., -100.), 100.),
        (Material::Wood, vec2(-100., 200.), vec2(500., 350.), 28.),
        (Material::Wood, vec2(100., -300.), vec2(180., -300.), 600.),
    ] {
        let mut level = Level::demo();
        level.surfaces = vec![Surface {
            id: 100,
            a,
            b,
            depth,
            material,
            one_way: false,
        }];
        let list = compile(&level);
        assert_eq!(
            list.instances().len(),
            1,
            "Repeating textures must not tessellate terrain"
        );
        let instance = list.instances()[0];
        let polygon = Polygon::from_surface(&level.surfaces[0]);
        for (unit, world) in [Vec2::ZERO, Vec2::X, Vec2::ONE, Vec2::Y]
            .into_iter()
            .zip(&polygon.points)
        {
            assert!(instance.position(unit).distance(*world) < 0.001);
        }
        let tangent = if material == Material::Wood {
            if depth > (b.x - a.x) * 1.5 {
                Vec2::Y
            } else {
                b - a
            }
        } else {
            Vec2::X
        };
        let origin = if material == Material::Wood {
            a
        } else {
            Vec2::ZERO
        };
        let pieces = texture_pieces(&polygon.points, origin, tangent, vec2(256., 512.));
        assert!(pieces.len() > 1);
        for piece in pieces {
            for (world, expected_uv) in piece.points.iter().zip(piece.uv) {
                let unit_x = (world.x - a.x) / (b.x - a.x);
                let unit_y = (world.y - a.y - (b.y - a.y) * unit_x) / depth;
                let uv = instance.uv(vec2(unit_x, unit_y));
                let mirror = |x: f32| 1. - (1. - x.rem_euclid(2.)).abs();
                let actual_uv = vec2(mirror(uv.x), mirror(uv.y));
                assert!(
                    actual_uv.distance(expected_uv) < 0.001,
                    "{actual_uv:?} != {expected_uv:?}"
                );
            }
        }
    }
}

#[test]
fn grass_occlusion_layers_and_snapshot_replacement_follow_authoring() {
    let mut level = Level::demo();
    level.surfaces = vec![
        Surface {
            id: 100,
            a: vec2(0., 400.),
            b: vec2(400., 400.),
            depth: 100.,
            material: Material::Grass,
            one_way: false,
        },
        Surface {
            id: 101,
            a: vec2(0., 360.),
            b: vec2(400., 360.),
            depth: 100.,
            material: Material::Grass,
            one_way: false,
        },
    ];
    let before = level.clone();
    let first = compile(&level);
    assert_eq!(level, before);
    let caps = |list: &DrawList| {
        list.batches()
            .iter()
            .filter(|b| b.quad == Quad::Fade)
            .map(|b| b.instances.len())
            .sum::<usize>()
    };
    assert_eq!(caps(&first), 1);
    level.layers.insert(100, 1);
    let next = compile(&level);
    assert_eq!(
        caps(&next),
        2,
        "The back bank must not hide foreground grass"
    );
    assert_eq!(
        caps(&first),
        1,
        "Existing snapshots must own their drawing data"
    );
    level.surfaces[0].a.x = 500.;
    assert!(
        terrain::compile(
            &level,
            &Atlas::embedded(),
            Vec2::splat(1536.),
            Vec2::splat(1536.)
        )
        .is_err()
    );
}

#[test]
fn foliage_is_instanced_and_all_campaigns_compile_without_mutating_documents() {
    for i in 0..nelinka::campaign::COUNT {
        let level = nelinka::campaign::level(i).unwrap();
        let original = level.clone();
        let list = compile(&level);
        assert_eq!(level, original);
        let plants: usize = list
            .batches()
            .iter()
            .filter(|b| b.texture == Texture::Plants)
            .map(|b| b.instances.len())
            .sum();
        assert!(plants > 0);
        assert!(list.batches().len() < list.instances().len());
        assert!(
            list.instances()
                .iter()
                .all(|i| i.origin.is_finite() && i.uv_origin.is_finite())
        );
    }
}

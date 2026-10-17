//! Sprite registration and instance recording, independent of graphics APIs.
use super::{DrawList, Instance, Order, Quad, Texture, View};
use crate::{
    animation::walk_pose,
    document::Level,
    draw_order::{DrawItem, draw_order},
    presentation::RenderPose,
    simulation::Game,
};
use glam::{Vec2, vec2};
use serde::Deserialize;

#[derive(Deserialize)]
struct FinishAtlas {
    treat: [f32; 4],
    home: [f32; 4],
}

pub struct Sprites {
    sizes: [Vec2; Texture::COUNT],
    atlas: FinishAtlas,
    treats: Vec<(usize, Order, Vec2)>,
    exit: Vec2,
    spawn: Vec2,
}

impl Sprites {
    pub fn new(level: &Level, sizes: [Vec2; Texture::COUNT]) -> Self {
        Self {
            sizes,
            atlas: serde_json::from_str(include_str!("../../assets/meadow-finish.json"))
                .expect("Embedded sprite registration"),
            treats: draw_order(level)
                .into_iter()
                .filter_map(|item| match item {
                    DrawItem::Treat(i) => {
                        Some((i, Order::authored(item, level), level.treats[i].position))
                    }
                    _ => None,
                })
                .collect(),
            exit: level.exit,
            spawn: level.spawn,
        }
    }

    /// Reuse the caller's storage; only instance data changes, never mesh geometry.
    pub fn record(&self, list: &mut DrawList, view: View, game: Option<(&Game, RenderPose)>) {
        list.clear();
        list.set_order(Order::BACKGROUND);
        let size = self.sizes[Texture::Background as usize];
        let height = view.size.y.max(620.) + 100.;
        let width = height * size.x / size.y;
        let offset = view.center.x * view.zoom * 0.18;
        let first = (offset / width).floor() as i32 - 1;
        for i in first..=first + (view.size.x / width).ceil() as i32 + 2 {
            let screen = vec2(
                i as f32 * width - offset,
                -100. - ((view.center.y - 300.) * view.zoom * 0.1).clamp(-120., 160.),
            );
            list.quad(
                Texture::Background,
                Quad::Solid,
                Instance {
                    origin: view.center + (screen - view.size * 0.5) / view.zoom,
                    axis_x: vec2(width / view.zoom, 0.),
                    axis_y: vec2(0., height / view.zoom),
                    uv_origin: if i.rem_euclid(2) == 1 {
                        Vec2::X
                    } else {
                        Vec2::ZERO
                    },
                    uv_x: if i.rem_euclid(2) == 1 {
                        -Vec2::X
                    } else {
                        Vec2::X
                    },
                    ..Default::default()
                },
            );
        }
        for &(index, order, authored) in &self.treats {
            if game.is_some_and(|(g, _)| g.collected[index]) {
                continue;
            }
            let position = authored
                + vec2(
                    0.,
                    game.map_or(0., |(_, p)| (p.time * 3. + index as f32).sin() * 4.),
                );
            let crop = self.atlas.treat;
            let size = vec2(34., 34. * crop[3] / crop[2]);
            let angle = (view.time * 1.7 + position.x * 0.02).sin() * 0.06;
            let x = vec2(angle.cos(), angle.sin()) * size.x;
            let y = vec2(-angle.sin(), angle.cos()) * size.y;
            list.set_order(order);
            list.quad(
                Texture::Treat,
                Quad::Solid,
                Instance {
                    origin: position - (x + y) * 0.5,
                    axis_x: x,
                    axis_y: y,
                    region: self.region(Texture::Treat, crop),
                    ..Default::default()
                },
            );
        }
        list.set_order(Order::OVERLAY);
        let crop = self.atlas.home;
        let size = vec2(150., 150. * crop[3] / crop[2]);
        list.quad(
            Texture::Home,
            Quad::Solid,
            Instance {
                origin: self.exit - vec2(size.x * 0.44, size.y - 3.),
                axis_x: vec2(size.x, 0.),
                axis_y: vec2(0., size.y),
                region: self.region(Texture::Home, crop),
                ..Default::default()
            },
        );
        let pose = game.map_or(
            RenderPose {
                feet: self.spawn,
                grounded: true,
                facing: 1.,
                landing_age: 1.,
                ..Default::default()
            },
            |(_, p)| p,
        );
        list.quad(
            Texture::White,
            Quad::Shadow,
            Instance {
                origin: pose.feet + vec2(-38., -3.),
                axis_x: vec2(76., 0.),
                axis_y: vec2(0., 10.),
                tint: [0.1, 0.15, 0.1, 0.15],
                ..Default::default()
            },
        );
        let (texture, mut puppy) = puppy_instance(pose);
        puppy.region = self.region(texture, puppy.region);
        list.quad(texture, Quad::Puppy, puppy);
    }

    fn region(&self, texture: Texture, [x, y, w, h]: [f32; 4]) -> [f32; 4] {
        let size = self.sizes[texture as usize];
        [x / size.x, y / size.y, w / size.x, h / size.y]
    }
}

/// Region is in source pixels; `Sprites` normalizes it against decoded artwork.
pub fn puppy_instance(pose: RenderPose) -> (Texture, Instance) {
    let walk = walk_pose(pose.distance);
    let (texture, crop, size) = if pose.grounded {
        (Texture::Walk, walk.crop, Vec2::from_array(walk.size))
    } else {
        let crop = if pose.velocity.y < -30. {
            [661., 168., 553., 372.]
        } else {
            [22., 779., 602., 272.]
        };
        (Texture::Actions, crop, vec2(crop[2], crop[3]) * 0.16)
    };
    let squash = if pose.landing_age < 0.22 {
        (pose.landing_age / 0.22 * std::f32::consts::PI).sin() * 0.20
    } else {
        0.
    };
    let x = vec2(pose.ground_angle.cos(), pose.ground_angle.sin())
        * size.x
        * (1. + squash)
        * pose.facing;
    let y = vec2(-pose.ground_angle.sin(), pose.ground_angle.cos()) * size.y * (1. - squash);
    (
        texture,
        Instance {
            origin: pose.feet - x * 0.5 - y,
            axis_x: x,
            axis_y: y,
            region: crop,
            bend: squash * 8.,
            ..Default::default()
        },
    )
}

//! Painted objects and registered creature animation; original source art is retained.
mod cave;
mod gate;
mod sleep;
use crate::platform::*;
use crate::render::{View, label};
use nelinka::{
    creature_animation::{
        Clip, CreatureAtlas, CreaturePose, CreatureSheet, duckling_pose, hedgehog_pose,
    },
    document::Season,
    objects::{Object, ObjectKind, ObjectState},
};
use serde::Deserialize;

#[derive(Deserialize)]
struct Atlas {
    sprites: [[f32; 4]; 16],
}
#[derive(Deserialize)]
struct FinishAtlas {
    treat: [f32; 4],
    home: [f32; 4],
}
struct Animal {
    texture: Texture2D,
    sheet: CreatureSheet,
    clip: Clip,
}
pub struct ObjectArt {
    pub show_bones: bool,
    hedgehog: Animal,
    duckling: Animal,
    painted: Texture2D,
    active_checkpoint: Texture2D,
    wood: Texture2D,
    atlas: Atlas,
    treat: Texture2D,
    home: Texture2D,
    finish_atlas: FinishAtlas,
}
impl ObjectArt {
    pub fn new(wood: Texture2D) -> Self {
        let hedgehog = Texture2D::from_file_with_format(
            include_bytes!("../assets/hedgehog-parts.png"),
            Some(ImageFormat::Png),
        );
        let duckling = Texture2D::from_file_with_format(
            include_bytes!("../assets/duckling-parts.png"),
            Some(ImageFormat::Png),
        );
        let painted = Texture2D::from_file_with_format(
            include_bytes!("../assets/meadow-objects-v2.png"),
            Some(ImageFormat::Png),
        );
        let atlas: Atlas = serde_json::from_str(include_str!("../assets/meadow-objects-v2.json"))
            .expect("Embedded object atlas");
        let [x, y, w, h] = atlas.sprites[14].map(|v| v as u32);
        let mut flag = image::load_from_memory(include_bytes!("../assets/meadow-objects-v2.png"))
            .expect("Embedded object artwork")
            .crop_imm(x, y, w, h)
            .to_rgba8();
        // Recolor the pale leaf emblem inside its atlas-local bounds. Its warm
        // pigment has more red than blue, unlike the surrounding teal cloth.
        // Blend edge pixels to preserve the painted outline and leaf veins.
        // This is a runtime variant: the source artwork stays unchanged.
        for (x, y, pixel) in flag.enumerate_pixels_mut() {
            let [r, g, b, _] = pixel.0;
            if (106..190).contains(&x) && (60..140).contains(&y) && r > b && g > b {
                let coverage = ((f32::from(r) - f32::from(b)) / 16.).clamp(0., 1.);
                let shade = f32::from(g);
                let gold = [
                    (shade * 1.35).min(255.),
                    (shade * 1.05).min(255.),
                    shade * 0.24,
                ];
                for (channel, target) in pixel.0[..3].iter_mut().zip(gold) {
                    *channel = (f32::from(*channel) * (1. - coverage) + target * coverage) as u8;
                }
            }
        }
        let active_checkpoint = Texture2D::from_rgba8(w, h, flag.as_raw());
        let treat = Texture2D::from_file_with_format(
            include_bytes!("../assets/meadow-treat.png"),
            Some(ImageFormat::Png),
        );
        let home = Texture2D::from_file_with_format(
            include_bytes!("../assets/meadow-home.png"),
            Some(ImageFormat::Png),
        );
        treat.set_filter(FilterMode::Linear);
        home.set_filter(FilterMode::Linear);
        hedgehog.set_filter(FilterMode::Linear);
        duckling.set_filter(FilterMode::Linear);
        painted.set_filter(FilterMode::Linear);
        let atlas_creatures: CreatureAtlas =
            serde_json::from_str(include_str!("../assets/meadow-creature-walks.json"))
                .expect("Creature scales and anchors");
        Self {
            show_bones: false,
            hedgehog: Animal {
                texture: hedgehog,
                sheet: atlas_creatures.hedgehog,
                clip: serde_json::from_str(include_str!("animation/hedgehog.json"))
                    .expect("Hedgehog poses"),
            },
            duckling: Animal {
                texture: duckling,
                sheet: atlas_creatures.duckling,
                clip: serde_json::from_str(include_str!("animation/duckling.json"))
                    .expect("Duckling poses"),
            },
            painted,
            active_checkpoint,
            wood,
            treat,
            home,
            finish_atlas: serde_json::from_str(include_str!("../assets/meadow-finish.json"))
                .expect("Embedded finish sprite bounds"),
            atlas,
        }
    }
    fn creature(
        &self,
        animal: &Animal,
        pose: CreaturePose,
        feet: Vec2,
        view: View,
        angle: f32,
        grounded: bool,
    ) {
        if grounded {
            for shadow in
                nelinka::drawing::contacts::creature(pose, &animal.sheet, &animal.clip, feet, angle)
            {
                crate::render::contact_shadow(view, shadow);
            }
        }
        let screen = |p| view.screen(feet + pose.map(p, &animal.sheet, angle));
        let texture = &animal.texture;
        let size = vec2(texture.width(), texture.height());
        let layers = &animal.clip[pose.frame];
        for layer in layers {
            let [x, y, w, h] = layer.crop;
            let p = layer.origin;
            let origin = screen(p);
            draw_instance(
                texture,
                Instance {
                    origin: origin.to_array(),
                    axis_x: (screen(p + layer.axis * w) - origin).to_array(),
                    axis_y: (screen(p + layer.axis.perp() * h) - origin).to_array(),
                    uv_origin: (vec2(x, y) / size).to_array(),
                    uv_x: [w / size.x, 0.],
                    uv_y: [0., h / size.y],
                    tint: if layer.far {
                        [0.74, 0.70, 0.65, 1.]
                    } else {
                        [1.; 4]
                    },
                    ..Default::default()
                },
                false,
            );
        }
        if self.show_bones {
            for layer in layers {
                crate::render::bone_chain(&layer.joints.map(screen), layer.far);
            }
        }
    }
    pub fn treat(&self, position: Vec2, view: View, time: f32) {
        let [x, y, w, h] = self.finish_atlas.treat;
        let size = vec2(34., 34. * h / w) * view.zoom;
        let p = view.screen(position) - size * 0.5;
        draw_texture_ex(
            &self.treat,
            p.x,
            p.y,
            WHITE,
            DrawTextureParams {
                source: Some(Rect::new(x, y, w, h)),
                dest_size: Some(size),
                rotation: (time * 1.7 + position.x * 0.02).sin() * 0.06,
                ..Default::default()
            },
        );
    }
    pub fn home(
        &self,
        position: Vec2,
        view: View,
        (scenery, season): (&crate::scenery::Scenery, Season),
    ) {
        let [x, y, w, h] = self.finish_atlas.home;
        let size = vec2(150., 150. * h / w);
        let (texture, source) = if season == Season::Winter {
            (&scenery.winter().home, None)
        } else {
            (&self.home, Some(Rect::new(x, y, w, h)))
        };
        // The entrance sits at the existing finish anchor; art adds no solid walls.
        let p = view.screen(position - vec2(size.x * 0.44, size.y - 3.));
        draw_texture_ex(
            texture,
            p.x,
            p.y,
            WHITE,
            DrawTextureParams {
                source,
                dest_size: Some(size * view.zoom),
                ..Default::default()
            },
        );
    }
    /// A small mesh lets wings, pennants and leaves move without changing collision.
    fn sprite(&self, index: usize, rect: Rect, view: View, flip: bool, sway: f32) {
        Self::sprite_on_slope(self.atlas_region(index), rect, view, flip, sway, 0.);
    }
    fn atlas_region(&self, index: usize) -> (&Texture2D, [f32; 4]) {
        (&self.painted, self.atlas.sprites[index])
    }
    fn sprite_on_slope(
        (texture, [sx, sy, sw, sh]): (&Texture2D, [f32; 4]),
        rect: Rect,
        view: View,
        flip: bool,
        sway: f32,
        angle: f32,
    ) {
        let tangent = vec2(angle.cos(), angle.sin());
        let normal = tangent.perp();
        let feet = vec2(rect.x + rect.w * 0.5, rect.bottom());
        let ax = tangent * rect.w * view.zoom;
        let ay = normal * rect.h * view.zoom;
        let origin = view.screen(feet) - ax * 0.5 - ay;
        let bend = (tangent * 0.3 + normal) * sway * view.zoom;
        draw_instance(
            texture,
            Instance {
                origin: origin.to_array(),
                axis_x: ax.to_array(),
                axis_y: ay.to_array(),
                uv_origin: [
                    (sx + 0.5 + if flip { sw - 1. } else { 0. }) / texture.width(),
                    (sy + 0.5) / texture.height(),
                ],
                uv_x: [
                    (sw - 1.) / texture.width() * if flip { -1. } else { 1. },
                    0.,
                ],
                uv_y: [0., (sh - 1.) / texture.height()],
                bend: [bend.x, bend.y, 0., 0.],
                ..Default::default()
            },
            true,
        );
    }
    fn centered(&self, index: usize, center: Vec2, size: Vec2, view: View, sway: f32) {
        self.sprite(
            index,
            Rect::new(
                center.x - size.x * 0.5,
                center.y - size.y * 0.5,
                size.x,
                size.y,
            ),
            view,
            false,
            sway,
        );
    }
    fn stem(&self, tip: Vec2, base: Vec2, view: View, time: f32) {
        let mut before = view.screen(base);
        for i in 1..=16 {
            let t = i as f32 / 16.;
            let mut p = base.lerp(tip, t);
            p.x +=
                (t * std::f32::consts::PI).sin() * (10. + (time * 1.5 + tip.x * 0.01).sin() * 2.);
            let p = view.screen(p);
            draw_line(
                before.x,
                before.y,
                p.x,
                p.y,
                4. * view.zoom,
                Color::from_hex(0x4e6940),
            );
            draw_line(
                before.x + view.zoom,
                before.y,
                p.x + view.zoom,
                p.y,
                view.zoom,
                Color::from_hex(0x9eac69),
            );
            before = p;
        }
    }
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &self,
        o: &Object,
        state: Option<&ObjectState>,
        view: View,
        time: f32,
        (scenery, season): (&crate::scenery::Scenery, Season),
        ground_angle: f32,
        mut shadows: Option<&mut Vec<nelinka::lighting::Occluder>>,
    ) {
        use ObjectKind::*;
        use nelinka::lighting;
        let pos = state.map_or(o.position, |s| s.position);
        let p = view.screen(pos);
        let z = view.zoom;
        let activated = state.is_some_and(|s| s.activated);
        let sleeping = state.is_some_and(|s| s.asleep > 0.);
        let flip = state.is_some_and(|s| s.direction < 0.);
        let wind = (time * 1.7 + pos.x * 0.017).sin();
        // Register animal shadows beside their draw calls to share the exact
        // evaluated pose. Other objects use their level geometry.
        if !o.kind.enemy()
            && o.kind != Duckling
            && let Some(out) = shadows.as_deref_mut()
        {
            out.extend(lighting::object(o, pos, activated, state.is_some()));
        }
        match o.kind {
            LeafShelter => draw_prop(scenery.leaf_shelter(), o, pos, view, season),
            Stone if season == Season::Autumn => {
                draw_prop(&scenery.autumn().stone, o, pos, view, season)
            }
            LooseRock if season == Season::Winter => {
                draw_prop(&scenery.winter().stone, o, pos, view, season)
            }
            GrassTuft if season == Season::Autumn => {
                draw_prop(&scenery.autumn().reeds, o, pos, view, season)
            }
            GrassTuft if season == Season::Winter => scenery.winter_detail(
                crate::scenery::WinterDetail::Stems,
                pos + vec2(0., o.size.y * 0.5),
                o.size,
                o.flip_x,
                view,
            ),
            DuckTrack => scenery.winter_detail(
                crate::scenery::WinterDetail::DuckTrack {
                    left_foot: o.id.is_multiple_of(2),
                },
                pos,
                o.size,
                o.flip_x,
                view,
            ),
            MineLamp => cave::lamp(o, view, time),
            CaveEdge | HangingVines | LooseRock | GrassTuft => cave::detail(o, scenery, view),
            CaveBackdrop => {
                // A cosmetic rear wall, using the retained earth grain at a
                // darker depth. World-aligned mirrored repeats join adjacent panels.
                let (lo, hi) = o.bounds_at(pos);
                let visible_lo = lo.max(view.world(view.bounds().point()));
                let visible_hi = hi.min(view.world(view.bounds().point() + view.bounds().size()));
                if visible_hi.cmpgt(visible_lo).all() {
                    let points = [
                        visible_lo,
                        vec2(visible_hi.x, visible_lo.y),
                        visible_hi,
                        vec2(visible_lo.x, visible_hi.y),
                    ];
                    for piece in nelinka::geometry::texture_pieces(
                        &points,
                        Vec2::ZERO,
                        Vec2::X,
                        vec2(256., 512.),
                    ) {
                        let vertices = piece
                            .points
                            .iter()
                            .zip(&piece.uv)
                            .map(|(world, uv)| {
                                let p = view.screen(*world);
                                Vertex::new(
                                    p.x,
                                    p.y,
                                    0.,
                                    (512.5 + uv.x * 511.) / self.wood.width(),
                                    (0.5 + uv.y * 1023.) / self.wood.height(),
                                    Color::new(0.16, 0.23, 0.30, 1.),
                                )
                            })
                            .collect();
                        let indices = (1..piece.points.len() - 1)
                            .flat_map(|i| [0, i as u16, i as u16 + 1])
                            .collect();
                        draw_mesh(&Mesh {
                            vertices,
                            indices,
                            texture: Some(self.wood.clone()),
                        });
                    }
                }
                cave::relief(o, view);
            }
            Hedgehog => {
                let pose = hedgehog_pose(
                    state.map_or(0., |s| s.gait_distance),
                    state.is_some() && o.speed > 0. && o.travel.x.abs() > 0.,
                    sleeping,
                    state.map_or(1., |s| s.direction),
                    time,
                );
                self.creature(
                    &self.hedgehog,
                    pose,
                    pos,
                    view,
                    ground_angle,
                    state.is_none_or(|s| s.grounded),
                );
                if let Some(out) = shadows {
                    out.push(lighting::creature(
                        Hedgehog,
                        pose,
                        &self.hedgehog.sheet,
                        pos,
                        ground_angle,
                    ));
                }
            }
            Frog => {
                let hopping = state.is_some_and(|s| s.phase == 2 && !sleeping);
                let crouch = state.is_some_and(|s| s.phase == 1 && !sleeping);
                let size = if hopping {
                    vec2(70., 43.)
                } else {
                    vec2(53., if crouch { 33. } else { 45. })
                };
                let frame = usize::from(hopping);
                if let Some(out) = shadows {
                    out.push(lighting::painted(frame, pos, size, flip, ground_angle));
                }
                Self::sprite_on_slope(
                    self.atlas_region(frame),
                    Rect::new(pos.x - size.x * 0.5, pos.y - size.y, size.x, size.y),
                    view,
                    flip,
                    if sleeping { wind * 0.4 } else { 0. },
                    ground_angle,
                );
                if sleeping {
                    self.closed_eye(
                        0,
                        Rect::new(pos.x - size.x * 0.5, pos.y - size.y, size.x, size.y),
                        view,
                        flip,
                        wind * 0.4,
                        ground_angle,
                    );
                }
            }
            Bee => {
                // Preserve body registration; flutter the wing mesh rather than
                // alternate differently cropped silhouettes every frame.
                let size = if sleeping {
                    vec2(62., 41.)
                } else {
                    vec2(59., 61.)
                };
                let frame = if sleeping { 3 } else { 2 };
                if let Some(out) = shadows {
                    out.push(lighting::painted(frame, pos, size, flip, 0.));
                }
                self.sprite(
                    frame,
                    Rect::new(pos.x - size.x * 0.5, pos.y - size.y, size.x, size.y),
                    view,
                    flip,
                    if sleeping {
                        0.
                    } else {
                        (time * 36.).sin() * 4.
                    },
                );
                if sleeping {
                    self.closed_eye(
                        3,
                        Rect::new(pos.x - size.x * 0.5, pos.y - size.y, size.x, size.y),
                        view,
                        flip,
                        0.,
                        0.,
                    );
                }
            }
            Duckling if !activated => {
                let pose = duckling_pose(time, o.id);
                let feet = pos + vec2(0., 19.);
                self.creature(
                    &self.duckling,
                    pose,
                    feet,
                    view,
                    ground_angle,
                    state.is_none_or(|s| s.grounded),
                );
                if let Some(out) = shadows {
                    out.push(lighting::creature(
                        Duckling,
                        pose,
                        &self.duckling.sheet,
                        feet,
                        ground_angle,
                    ));
                }
            }
            Mushroom => {
                let age = state.map_or(10., |s| time - s.spring_at);
                let squash = if (0. ..0.5).contains(&age) {
                    (age * 18.).sin() * (1. - age * 2.) * 0.12
                } else {
                    0.
                };
                let width = o.size.x * (1. + squash * 0.3);
                let height = o.size.x * 0.65 * (1. - squash);
                self.sprite(
                    5,
                    Rect::new(
                        pos.x - width * 0.5,
                        pos.y + o.size.x * 0.65 - height,
                        width,
                        height,
                    ),
                    view,
                    false,
                    0.,
                );
            }
            MovingLog | SinkingStone | Stone | LeafLift | FlowerBridge => {
                let flower = o.kind == FlowerBridge;
                if flower {
                    self.centered(10, pos + vec2(0., 11.), vec2(74., 68.), view, wind * 0.8);
                    if !activated && state.is_some() {
                        label(
                            "E",
                            p.x - 5. * z,
                            p.y - 38. * z,
                            16. * z,
                            Color::from_hex(0x665d40),
                        );
                    }
                }
                for platform in o.platform_positions(pos) {
                    let leaf = o.kind == LeafLift || flower;
                    if leaf {
                        let base = vec2(
                            platform.x,
                            if flower {
                                o.position.y + 90. + (o.travel.y * 2.).max(0.)
                            } else {
                                o.position.y.max((o.position + o.travel).y) + 27.
                            },
                        );
                        self.stem(platform + vec2(0., 12.), base, view, time);
                    }
                    if flower && !activated && state.is_some() {
                        self.centered(11, platform + vec2(0., 12.), vec2(24., 34.), view, wind);
                        continue;
                    }
                    let bloom = if flower {
                        state.map_or(1., |s| ((time - s.activated_at) / 0.6).clamp(0.08, 1.))
                    } else {
                        1.
                    };
                    let index = match o.kind {
                        MovingLog => 6,
                        SinkingStone | Stone => 7,
                        LeafLift => 8,
                        _ => 9,
                    };
                    let height = if leaf {
                        o.size.y.max(24.)
                    } else {
                        o.size.y.max(30.)
                    };
                    // Upper walking rim is registered to the authored platform Y.
                    // Tiny moss/leaf contours are cosmetic, like terrain grass caps.
                    let warning_age = state.map_or(10., |s| time - s.sinking_at);
                    let wobble = if o.kind == SinkingStone && (0. ..0.9).contains(&warning_age) {
                        (warning_age * 65.).sin() * (1.5 + warning_age * 3.)
                    } else {
                        0.
                    };
                    let mut rect = Rect::new(
                        platform.x - o.size.x * bloom * 0.5 + wobble,
                        platform.y - 2. + wobble.abs() * 0.25,
                        o.size.x * bloom,
                        height * bloom,
                    );
                    if o.kind == MovingLog {
                        // The leafy top occupies 29% of the log sprite above its deck.
                        let bottom = rect.bottom();
                        rect.h /= 0.71;
                        rect.y = bottom - rect.h;
                    }
                    let winter_texture = match (season, o.kind) {
                        (Season::Winter, MovingLog) => Some(&scenery.winter().log),
                        (Season::Winter, Stone | SinkingStone) => Some(&scenery.winter().stone),
                        _ => None,
                    };
                    let region = winter_texture.map_or_else(
                        || self.atlas_region(index),
                        |texture| (texture, [0., 0., texture.width(), texture.height()]),
                    );
                    Self::sprite_on_slope(
                        region,
                        rect,
                        view,
                        winter_texture.is_some() && o.flip_x,
                        if leaf { wind * 0.65 } else { wobble * 0.6 },
                        0.,
                    );
                    if o.kind == SinkingStone
                        && let Some(s) = state
                    {
                        let age = time - s.sinking_at;
                        if (0. ..0.9).contains(&age) {
                            // Falling grains and a pulsing moss rim signal instability.
                            let alpha = (age * 24.).sin().abs() * 0.35;
                            let a = view.screen(platform - vec2(o.size.x * 0.43, 0.));
                            draw_line(
                                a.x,
                                a.y,
                                a.x + o.size.x * 0.86 * z,
                                a.y,
                                z,
                                Color::new(0.9, 0.82, 0.54, alpha),
                            );
                            for i in 0..5 {
                                let t = (age * 2. + i as f32 * 0.21).fract();
                                let q = view.screen(
                                    platform + vec2((i as f32 / 4. - 0.5) * o.size.x, 8. + t * 18.),
                                );
                                draw_circle(
                                    q.x,
                                    q.y,
                                    1.4 * z,
                                    Color::new(0.68, 0.65, 0.46, (1. - t) * 0.7),
                                );
                            }
                        }
                    }
                }
            }
            Key | Secret if !activated => {
                let (index, size) = if o.kind == Key {
                    (12, vec2(36., 18.))
                } else {
                    (13, vec2(29., 29.))
                };
                self.centered(index, pos + vec2(0., wind * 2.), size, view, 0.);
                let q = view.screen(pos + vec2(12., -12.));
                let sparkle = (time * 2.7 + pos.x).sin().max(0.);
                draw_line(
                    q.x - 3. * z,
                    q.y,
                    q.x + 3. * z,
                    q.y,
                    z,
                    Color::new(0.93, 0.86, 0.61, sparkle * 0.75),
                );
                draw_line(
                    q.x,
                    q.y - 3. * z,
                    q.x,
                    q.y + 3. * z,
                    z,
                    Color::new(0.93, 0.86, 0.61, sparkle * 0.75),
                );
            }
            Gate => self.gate(o, pos, view, activated),
            Checkpoint => {
                let rect = Rect::new(pos.x - 7., pos.y - 76., 74., 76.);
                if activated {
                    let texture = &self.active_checkpoint;
                    draw_instance(
                        texture,
                        Instance {
                            origin: view.screen(vec2(rect.x, rect.y)).to_array(),
                            axis_x: [rect.w * view.zoom, 0.],
                            axis_y: [0., rect.h * view.zoom],
                            uv_origin: [0.5 / texture.width(), 0.5 / texture.height()],
                            uv_x: [1. - 1. / texture.width(), 0.],
                            uv_y: [0., 1. - 1. / texture.height()],
                            bend: [wind * 0.36 * view.zoom, wind * 1.2 * view.zoom, 0., 0.],
                            ..Default::default()
                        },
                        true,
                    );
                } else {
                    self.sprite(14, rect, view, false, wind * 1.2);
                }
            }
            Sign => {
                self.sprite(
                    15,
                    Rect::new(pos.x - o.size.x * 0.5, pos.y - o.size.y, o.size.x, o.size.y),
                    view,
                    false,
                    0.,
                );
                for (i, line) in o
                    .text
                    .chars()
                    .collect::<Vec<_>>()
                    .chunks((o.size.x * 0.84 / 5.4).floor().max(8.) as usize)
                    .take(2)
                    .enumerate()
                {
                    label(
                        &line.iter().collect::<String>(),
                        p.x - o.size.x * z * 0.44,
                        p.y - o.size.y * z * 0.60 + i as f32 * 11. * z,
                        10. * z,
                        Color::from_hex(0x493e2b),
                    );
                }
            }
            _ => {}
        }
        if sleeping {
            for i in 0..3 {
                let age = (time * 0.45 + i as f32 / 3.).fract();
                let q = view.screen(pos + vec2(5. + age * 12., -50. - age * 16.));
                label(
                    "z",
                    q.x,
                    q.y,
                    (10. + age * 3.) * z,
                    Color::new(0.33, 0.45, 0.37, 1. - age),
                );
            }
        }
    }
    pub fn outline(&self, o: &Object, pos: Vec2, view: View) {
        let (lo, hi) = o.bounds_at(pos);
        let a = view.screen(lo);
        let size = (hi - lo) * view.zoom;
        draw_rectangle_lines(a.x, a.y, size.x, size.y, 1., MAGENTA);
        for platform in o.platform_positions(pos) {
            let (lo, hi) = o.platform_polygon(platform).bounds();
            let a = view.screen(lo);
            let size = (hi - lo) * view.zoom;
            draw_rectangle_lines(a.x, a.y, size.x, size.y, 1., BLUE);
        }
    }
}

fn draw_prop(texture: &Texture2D, object: &Object, position: Vec2, view: View, season: Season) {
    let corner = view.screen(object.bounds_at(position).0);
    draw_texture_ex(
        texture,
        corner.x,
        corner.y,
        crate::scenery::outdoor_light(season),
        DrawTextureParams {
            dest_size: Some(object.size * view.zoom),
            flip_x: object.flip_x,
            ..Default::default()
        },
    );
}

//! Painted objects and registered creature animation; original source art is retained.
mod gate;
mod sleep;
use crate::render::{View, label};
use macroquad::prelude::*;
use nelinka::{
    creature_animation::{
        CreatureAtlas, CreaturePose, CreatureSheet, duckling_pose, hedgehog_pose,
    },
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
pub struct ObjectArt {
    hedgehog: Texture2D,
    duckling: Texture2D,
    creatures: CreatureAtlas,
    painted: Texture2D,
    wood: Texture2D,
    atlas: Atlas,
    treat: Texture2D,
    home: Texture2D,
    finish_atlas: FinishAtlas,
}
impl ObjectArt {
    pub fn new(wood: Texture2D) -> Self {
        let hedgehog = Texture2D::from_file_with_format(
            include_bytes!("../assets/meadow-hedgehog-walk.png"),
            Some(ImageFormat::Png),
        );
        let duckling = Texture2D::from_file_with_format(
            include_bytes!("../assets/meadow-duckling-walk.png"),
            Some(ImageFormat::Png),
        );
        let painted = Texture2D::from_file_with_format(
            include_bytes!("../assets/meadow-objects-v2.png"),
            Some(ImageFormat::Png),
        );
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
        Self {
            hedgehog,
            duckling,
            creatures: serde_json::from_str(include_str!("../assets/meadow-creature-walks.json"))
                .expect("Embedded creature frame registration"),
            painted,
            wood,
            treat,
            home,
            finish_atlas: serde_json::from_str(include_str!("../assets/meadow-finish.json"))
                .expect("Embedded finish sprite bounds"),
            atlas: serde_json::from_str(include_str!("../assets/meadow-objects-v2.json"))
                .expect("Embedded object atlas"),
        }
    }
    fn creature(
        &self,
        texture: &Texture2D,
        sheet: &CreatureSheet,
        pose: CreaturePose,
        feet: Vec2,
        view: View,
        angle: f32,
    ) {
        let frame = sheet.frames[pose.frame];
        let [x, y, w, h] = frame.crop;
        let scale = pose.stretch * sheet.scale;
        let anchor = vec2(
            if pose.flip {
                w - frame.anchor[0]
            } else {
                frame.anchor[0]
            },
            frame.anchor[1],
        );
        let p = view.screen(feet + pose.offset - anchor * scale);
        draw_texture_ex(
            texture,
            p.x,
            p.y,
            WHITE,
            DrawTextureParams {
                source: Some(Rect::new(x, y, w, h)),
                dest_size: Some(vec2(w, h) * scale * view.zoom),
                flip_x: pose.flip,
                rotation: angle,
                pivot: Some(view.screen(feet)),
                ..Default::default()
            },
        );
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
    pub fn home(&self, position: Vec2, view: View) {
        let [x, y, w, h] = self.finish_atlas.home;
        let size = vec2(150., 150. * h / w);
        // The entrance sits at the existing finish anchor; art adds no solid walls.
        let p = view.screen(position - vec2(size.x * 0.44, size.y - 3.));
        draw_texture_ex(
            &self.home,
            p.x,
            p.y,
            WHITE,
            DrawTextureParams {
                source: Some(Rect::new(x, y, w, h)),
                dest_size: Some(size * view.zoom),
                ..Default::default()
            },
        );
    }
    /// A small mesh lets wings, pennants and leaves move without changing collision.
    fn sprite(&self, index: usize, rect: Rect, view: View, flip: bool, sway: f32) {
        self.sprite_on_slope(index, rect, view, flip, sway, 0.);
    }
    fn sprite_on_slope(
        &self,
        index: usize,
        rect: Rect,
        view: View,
        flip: bool,
        sway: f32,
        angle: f32,
    ) {
        let [sx, sy, sw, sh] = self.atlas.sprites[index];
        let mut vertices = vec![];
        let mut indices = vec![];
        for y in 0..=4 {
            for x in 0..=8 {
                let u = x as f32 / 8.;
                let v = y as f32 / 4.;
                let offset = (u * std::f32::consts::PI).sin() * (1. - v) * sway;
                // The log atlas includes a sprout above the trunk. Register the
                // moss rim (29% down the crop) to the physical walking surface.
                let log_y = (v - 0.29) / 0.71;
                let feet = vec2(rect.x + rect.w * 0.5, rect.bottom());
                let local = vec2(
                    (u - 0.5) * rect.w + offset * 0.3,
                    ((if index == 6 { log_y } else { v }) - 1.) * rect.h + offset,
                );
                let tangent = vec2(angle.cos(), angle.sin());
                let p = view.screen(feet + tangent * local.x + tangent.perp() * local.y);
                vertices.push(Vertex::new(
                    p.x,
                    p.y,
                    0.,
                    (sx + 0.5 + (if flip { 1. - u } else { u }) * (sw - 1.)) / self.painted.width(),
                    (sy + 0.5 + v * (sh - 1.)) / self.painted.height(),
                    WHITE,
                ));
            }
        }
        for y in 0..4 {
            for x in 0..8 {
                let i = (y * 9 + x) as u16;
                indices.extend([i, i + 1, i + 10, i, i + 10, i + 9]);
            }
        }
        draw_mesh(&Mesh {
            vertices,
            indices,
            texture: Some(self.painted.clone()),
        });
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
    pub fn draw(
        &self,
        o: &Object,
        state: Option<&ObjectState>,
        view: View,
        time: f32,
        collisions: bool,
        ground_angle: f32,
    ) {
        use ObjectKind::*;
        let pos = state.map_or(o.position, |s| s.position);
        let p = view.screen(pos);
        let z = view.zoom;
        let activated = state.is_some_and(|s| s.activated);
        let sleeping = state.is_some_and(|s| s.asleep > 0.);
        let flip = state.is_some_and(|s| s.direction < 0.);
        let wind = (time * 1.7 + pos.x * 0.017).sin();
        match o.kind {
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
                    &self.creatures.hedgehog,
                    pose,
                    pos,
                    view,
                    ground_angle,
                );
            }
            Frog => {
                let hopping = state.is_some_and(|s| s.phase == 2 && !sleeping);
                let crouch = state.is_some_and(|s| s.phase == 1 && !sleeping);
                let size = if hopping {
                    vec2(70., 43.)
                } else {
                    vec2(53., if crouch { 33. } else { 45. })
                };
                self.sprite_on_slope(
                    usize::from(hopping),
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
                self.sprite(
                    if sleeping { 3 } else { 2 },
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
                self.creature(
                    &self.duckling,
                    &self.creatures.duckling,
                    duckling_pose(time, o.id),
                    pos + vec2(0., 19.),
                    view,
                    ground_angle,
                );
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
                    let rect = Rect::new(
                        platform.x - o.size.x * bloom * 0.5 + wobble,
                        platform.y - 2. + wobble.abs() * 0.25,
                        o.size.x * bloom,
                        height * bloom,
                    );
                    self.sprite(
                        index,
                        rect,
                        view,
                        false,
                        if leaf { wind * 0.65 } else { wobble * 0.6 },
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
                self.sprite(
                    14,
                    Rect::new(pos.x - 7., pos.y - 76., 74., 76.),
                    view,
                    false,
                    wind * 1.2,
                );
                if activated {
                    self.centered(13, pos + vec2(25., -48.), vec2(12., 12.), view, 0.);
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
        if collisions {
            self.outline(o, pos, view);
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

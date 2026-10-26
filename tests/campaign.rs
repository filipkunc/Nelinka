use nelinka::{
    campaign::{self, Progress},
    objects::ObjectKind,
    simulation::{DT, Game, Input},
};
fn x(old: f32) -> f32 {
    (old + 21.5) * 0.8
}
struct Driver {
    game: Game,
    stage: String,
    tick: usize,
}
impl Driver {
    fn new(index: usize) -> Self {
        Self {
            game: Game::new(
                &nelinka::document::Level::from_json(
                    [
                        include_str!("../old_levels/paseka.json"),
                        include_str!("../old_levels/haj.json"),
                        include_str!("../old_levels/reka.json"),
                        include_str!("../old_levels/houby.json"),
                        include_str!("../old_levels/slavnost.json"),
                    ][index],
                )
                .unwrap(),
                None,
            ),
            stage: String::new(),
            tick: 0,
        }
    }
    fn step(&mut self, direction: f32, jump: bool) {
        self.game.step(Input {
            direction,
            jump,
            bark: self.tick.is_multiple_of(2)
                && self
                    .game
                    .level
                    .objects
                    .iter()
                    .zip(&self.game.objects)
                    .any(|(o, s)| {
                        o.kind.enemy()
                            && (s.position.x - self.game.position.x).abs() < 140.
                            && (s.position.y - 20. - self.game.position.y).abs() < 80.
                    }),
        });
        self.tick += 1;
    }
    fn until(&mut self, condition: impl Fn(&Game) -> bool, input: impl Fn(&Game) -> (f32, bool)) {
        for _ in 0..2400 {
            if condition(&self.game) {
                return;
            }
            let (d, j) = input(&self.game);
            self.step(d, j);
        }
        panic!(
            "{} timed out: feet {:?}, velocity {:?}, rescues {:?}, key {}, respawns {}, t {}",
            self.stage,
            self.game.feet(),
            self.game.velocity,
            self.game.rescued(),
            self.game.has_key(),
            self.game.respawn_count,
            self.game.time
        );
    }
    fn target(g: &Game, x: f32) -> f32 {
        ((x - g.position.x) / 24.).clamp(-1., 1.)
    }
    fn move_to(&mut self, old: f32) {
        self.stage = format!("move {old}");
        self.until(
            |g| (g.position.x - x(old)).abs() < 3.,
            |g| (Self::target(g, x(old)), false),
        );
        for _ in 0..12 {
            self.step(0., false);
        }
    }
    fn land(&mut self) {
        self.stage = "land".into();
        self.until(|g| g.grounded, |_| (0., false));
    }
    fn jump_to(&mut self, old: f32) {
        self.stage = format!("jump {old}");
        self.jump(|_| x(old));
    }
    fn jump(&mut self, target: impl Fn(&Game) -> f32) {
        for _ in 0..2 {
            self.step(0., false);
        }
        self.step(0., true);
        self.until(|g| g.grounded, |g| (Self::target(g, target(g)), true));
        for _ in 0..2 {
            self.step(0., false);
        }
    }
    fn bounce(&mut self, old: f32) {
        self.stage = format!("bounce {old}");
        let mushroom = self.index(ObjectKind::Mushroom, 0);
        let target = self.game.objects[mushroom].position.x;
        self.step(0., false);
        self.step(0., true);
        self.until(
            |g| g.velocity.y < -950.,
            |g| (Self::target(g, target), true),
        );
        self.until(|g| g.grounded, |g| (Self::target(g, x(old)), true));
        for _ in 0..2 {
            self.step(0., false);
        }
    }
    fn index(&self, kind: ObjectKind, n: usize) -> usize {
        self.game
            .level
            .objects
            .iter()
            .enumerate()
            .filter(|(_, o)| o.kind == kind)
            .nth(n)
            .unwrap()
            .0
    }
    fn river(&mut self, shore: f32) {
        let a = self.index(ObjectKind::MovingLog, 0);
        let b = self.index(ObjectKind::MovingLog, 1);
        self.stage = "first log".into();
        self.jump(|g| g.objects[a].position.x);
        self.stage = "wait for second log".into();
        self.until(
            |g| g.objects[b].position.x - g.position.x < 160.,
            |_| (0., false),
        );
        self.stage = "second log".into();
        self.jump(|g| g.objects[b].position.x);
        self.jump_to(shore);
    }
    fn ride(&mut self, n: usize, old: f32) {
        let i = self.index(ObjectKind::LeafLift, n);
        let bottom = self.game.level.objects[i].position.y;
        let top = bottom + self.game.level.objects[i].travel.y;
        self.stage = format!("wait for leaf {n}");
        self.until(|g| g.objects[i].position.y > bottom - 15., |_| (0., false));
        self.stage = format!("board leaf {n}");
        self.jump(|g| g.objects[i].position.x);
        self.stage = format!("ride leaf {n}");
        self.until(|g| g.objects[i].position.y < top + 15., |_| (0., false));
        self.jump_to(old);
    }
    fn flowers(&mut self) {
        self.stage = "flowers".into();
        self.step(0., false);
        self.game.step(Input {
            bark: true,
            ..Input::default()
        });
        for _ in 0..90 {
            self.step(0., false);
        }
    }
    fn run(&mut self, commands: &str) {
        for command in commands.split_whitespace() {
            let (kind, arg) = command.split_at(1);
            match kind {
                "m" => self.move_to(arg.parse().unwrap()),
                "j" => self.jump_to(arg.parse().unwrap()),
                "b" => self.bounce(arg.parse().unwrap()),
                "l" => self.land(),
                "f" => self.flowers(),
                "r" => self.river(arg.parse().unwrap()),
                "a" => self.ride(0, arg.parse().unwrap()),
                "z" => self.ride(1, arg.parse().unwrap()),
                _ => panic!("{command}"),
            }
            assert_eq!(
                self.game.respawn_count,
                0,
                "{}: {} caused a respawn, feet {:?}",
                self.game.level.name,
                command,
                self.game.feet()
            );
        }
    }
}
#[test]
fn five_routes_are_playable_with_real_movement_jump_and_bark() {
    let routes = [
        "m270 j420 j680 m720 m765 j1000 m1000 m1180 l b1490 m1560 j1800 m1820 m2350 l m2470 r3020 m3070 m3090 j3190 m3250 j3420 m3470",
        "m200 j340 m420 j620 m640 m700 j880 m900 m1120 l m1200 b1510 m1600 j1800 m1820 m2330 l f m2400 j2530 j2690 j2860 m2990 j3150 m3180",
        "m220 j390 m415 m590 l m630 r1190 m1200 j1290 m1380 j1550 m1600 m1760 l b2050 m2140 j2340 m2370 m2530 l j2660 j2830 j2980 j3090 m3120 m3140 j3260 m3330 j3490 m3550",
        "m300 a600 m615 m710 j900 m915 m1120 l m1210 b1530 m1610 j1810 m1850 m2180 l m2200 j2320 j2530 m2560 m2600 z2890 m2975 j3220 m3250",
        "m230 j390 m450 j660 m685 m740 j920 m945 m1070 l j1200 j1370 j1520 j1640 m1660 m1710 b2020 m2100 j2290 m2330 m2590 l m2610 a2790 j2990 m3160 l m3110 f j3260 j3430 j3610 m3710 j3900 m3930",
    ];
    for (index, route) in routes.iter().enumerate() {
        let mut d = Driver::new(index);
        d.run(route);
        assert_eq!(
            d.game.rescued(),
            (3, 3),
            "{} missing duck",
            d.game.level.name
        );
        assert!(d.game.has_key(), "{} missing key", d.game.level.name);
        assert!(
            d.game
                .level
                .objects
                .iter()
                .zip(&d.game.objects)
                .any(|(o, s)| o.kind == ObjectKind::Secret && s.activated),
            "{} missing secret",
            d.game.level.name
        );
        d.stage = "home".into();
        d.until(|g| g.won, |g| (Driver::target(g, g.level.exit.x), false));
        assert_eq!(d.game.respawn_count, 0);
        println!(
            "{} completed in {:.1}s",
            d.game.level.name,
            d.tick as f32 * DT
        );
    }
}
#[test]
fn levels_validate_and_progress_roundtrips_without_touching_editor_saves() {
    let mut progress = Progress::default();
    for i in 0..campaign::COUNT {
        let level = campaign::level(i).unwrap();
        level.validate().unwrap();
        let mut g = Game::new(&level, None);
        let ducks = level
            .objects
            .iter()
            .filter(|o| o.kind == ObjectKind::Duckling)
            .count();
        assert_eq!(g.rescued(), (0, ducks));
        let flag = level
            .objects
            .iter()
            .find(|o| o.kind == ObjectKind::Checkpoint);
        g.checkpoint = flag.map(|o| o.id);
        for (o, s) in level.objects.iter().zip(&mut g.objects) {
            if matches!(
                o.kind,
                ObjectKind::Duckling
                    | ObjectKind::Key
                    | ObjectKind::Secret
                    | ObjectKind::FlowerBridge
            ) {
                s.activated = true;
            }
        }
        g.collected[0] = true;
        g.won = true;
        progress.update(i, &g);
        let mut restored = Game::new(&level, None);
        restored.restore_progress(&progress.runs[i]).unwrap();
        assert_eq!(restored.rescued(), (ducks, ducks));
        assert_eq!(
            restored.has_key(),
            level.objects.iter().any(|o| o.kind == ObjectKind::Key)
        );
        assert_eq!(restored.checkpoint, g.checkpoint);
        assert_eq!(restored.feet(), flag.map_or(level.spawn, |o| o.position));
        assert_eq!(restored.level, level);
    }
    assert!(progress.completed.iter().all(|v| *v));
    assert_eq!(
        Progress::from_json(&serde_json::to_string(&progress).unwrap()).unwrap(),
        progress
    );
    progress.runs[0].checkpoint = Some(u32::MAX);
    assert!(Progress::from_json(&serde_json::to_string(&progress).unwrap()).is_err());
}

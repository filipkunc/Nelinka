use glam::{Vec2, vec2};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

pub const TILE: f32 = 64.0;
pub const VERSION: u32 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TileKind {
    Grass,
    Soil,
    Rise,
    Fall,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tile {
    pub x: i32,
    pub y: i32,
    pub kind: TileKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Material {
    Grass,
    Wood,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Platform {
    pub id: u32,
    pub a: Vec2,
    pub b: Vec2,
    pub depth: f32,
    pub material: Material,
    pub one_way: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Treat {
    pub id: u32,
    pub position: Vec2,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Level {
    pub version: u32,
    pub name: String,
    pub spawn: Vec2,
    pub exit: Vec2,
    pub tiles: Vec<Tile>,
    pub platforms: Vec<Platform>,
    pub treats: Vec<Treat>,
}

fn valid_point(p: Vec2) -> bool {
    p.is_finite() && p.abs().max_element() <= 100_000.0
}

impl Level {
    pub fn from_json(json: &str) -> Result<Self, String> {
        if json.len() > 4_000_000 {
            return Err("Level exceeds 4 MB".into());
        }
        let level: Self = serde_json::from_str(json).map_err(|e| e.to_string())?;
        level.validate()?;
        Ok(level)
    }
    pub fn to_json(&self) -> Result<String, String> {
        self.validate()?;
        let mut sorted = self.clone();
        sorted.tiles.sort_by_key(|t| (t.y, t.x));
        serde_json::to_string_pretty(&sorted).map_err(|e| e.to_string())
    }
    pub fn validate(&self) -> Result<(), String> {
        if self.version != VERSION {
            return Err(format!("Unsupported level version {}", self.version));
        }
        if self.name.len() > 200 || !valid_point(self.spawn) || !valid_point(self.exit) {
            return Err("Invalid name, spawn or exit".into());
        }
        if self.tiles.len() > 30_000 || self.platforms.len() > 1000 || self.treats.len() > 1000 {
            return Err("Level object limit exceeded".into());
        }
        let mut cells = HashSet::new();
        for tile in &self.tiles {
            if tile.x.abs_diff(0) > 1500
                || tile.y.abs_diff(0) > 1500
                || !cells.insert((tile.x, tile.y))
            {
                return Err("Invalid or duplicate tile coordinate".into());
            }
        }
        let mut ids = HashSet::new();
        for p in &self.platforms {
            if !ids.insert(p.id)
                || !valid_point(p.a)
                || !valid_point(p.b)
                || !(32.0..=2048.0).contains(&(p.b.x - p.a.x))
                || (p.b.y - p.a.y).abs() > (p.b.x - p.a.x) * 1.74
                || !p.depth.is_finite()
                || !(8.0..=256.0).contains(&p.depth)
            {
                return Err("Invalid platform: ordered endpoints, slope <= 60 degrees and unique ID required".into());
            }
        }
        for t in &self.treats {
            if !valid_point(t.position) || !ids.insert(t.id) {
                return Err("Invalid treat or duplicate object ID".into());
            }
        }
        Ok(())
    }
    pub fn next_id(&self) -> u32 {
        (0..=u32::MAX)
            .find(|id| {
                !self.platforms.iter().any(|p| p.id == *id)
                    && !self.treats.iter().any(|t| t.id == *id)
            })
            .expect("Object count is bounded")
    }
    pub fn paint(&mut self, x: i32, y: i32, kind: Option<TileKind>) {
        if self
            .tiles
            .iter()
            .find(|t| t.x == x && t.y == y)
            .map(|t| t.kind)
            == kind
        {
            return;
        }
        self.tiles.retain(|t| t.x != x || t.y != y);
        if let Some(kind) = kind {
            self.tiles.push(Tile { x, y, kind });
        }
    }
    pub fn demo() -> Self {
        let mut level = Self {
            version: VERSION,
            name: "The little hillside".into(),
            spawn: vec2(150., 448.),
            exit: vec2(1800., 448.),
            tiles: vec![],
            platforms: vec![],
            treats: vec![],
        };
        for x in -4..32 {
            if (12..15).contains(&x) {
                continue;
            }
            for y in 7..11 {
                level.paint(
                    x,
                    y,
                    Some(if y == 7 {
                        TileKind::Grass
                    } else {
                        TileKind::Soil
                    }),
                );
            }
        }
        for (x, y, kind) in [
            (5, 6, TileKind::Rise),
            (6, 5, TileKind::Rise),
            (7, 5, TileKind::Grass),
            (8, 5, TileKind::Fall),
            (9, 6, TileKind::Fall),
        ] {
            level.paint(x, y, Some(kind));
        }
        for x in 6..9 {
            level.paint(x, 6, Some(TileKind::Soil));
        }
        level.platforms = vec![
            Platform {
                id: 1,
                a: vec2(720., 360.),
                b: vec2(980., 304.),
                depth: 26.,
                material: Material::Wood,
                one_way: true,
            },
            Platform {
                id: 2,
                a: vec2(1088., 320.),
                b: vec2(1320., 256.),
                depth: 32.,
                material: Material::Grass,
                one_way: true,
            },
            Platform {
                id: 3,
                a: vec2(1450., 352.),
                b: vec2(1650., 352.),
                depth: 26.,
                material: Material::Wood,
                one_way: true,
            },
        ];
        for (i, p) in [
            vec2(300., 410.),
            vec2(480., 278.),
            vec2(850., 280.),
            vec2(1200., 220.),
            vec2(1540., 310.),
        ]
        .into_iter()
        .enumerate()
        {
            level.treats.push(Treat {
                id: 10 + i as u32,
                position: p,
            });
        }
        level
    }
}

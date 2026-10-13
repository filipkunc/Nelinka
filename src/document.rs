use glam::{Vec2, vec2};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

pub const TILE: f32 = 64.; // editor grid spacing, not a separate terrain representation
pub const VERSION: u32 = 2;
pub const MAX_DEPTH: f32 = 4096.;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Material {
    Grass,
    Soil,
    Wood,
}

/// All terrain is the same editable shape: a top edge and vertical thickness.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Surface {
    pub id: u32,
    pub a: Vec2,
    pub b: Vec2,
    pub depth: f32,
    pub material: Material,
    pub one_way: bool,
}
impl Surface {
    pub fn handles(&self) -> [Vec2; 3] {
        [
            self.a,
            self.b,
            self.a.lerp(self.b, 0.5) + vec2(0., self.depth),
        ]
    }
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
    pub surfaces: Vec<Surface>,
    pub treats: Vec<Treat>,
}
fn valid_point(p: Vec2) -> bool {
    p.is_finite() && p.abs().max_element() <= 100_000.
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
        serde_json::to_string_pretty(self).map_err(|e| e.to_string())
    }
    pub fn validate(&self) -> Result<(), String> {
        if self.version != VERSION {
            return Err(format!(
                "Unsupported level version {} (expected {VERSION})",
                self.version
            ));
        }
        if self.name.len() > 200 || !valid_point(self.spawn) || !valid_point(self.exit) {
            return Err("Invalid name, spawn or exit".into());
        }
        if self.surfaces.len() > 4000 || self.treats.len() > 1000 {
            return Err("Level object limit exceeded".into());
        }
        let mut ids = HashSet::new();
        for p in &self.surfaces {
            if !ids.insert(p.id)
                || !valid_point(p.a)
                || !valid_point(p.b)
                || !(32.0..=8192.0).contains(&(p.b.x - p.a.x))
                || (p.b.y - p.a.y).abs() > (p.b.x - p.a.x) * 1.74
                || !p.depth.is_finite()
                || !(8.0..=MAX_DEPTH).contains(&p.depth)
                || !valid_point(p.a + vec2(0., p.depth))
                || !valid_point(p.b + vec2(0., p.depth))
            {
                return Err("Invalid surface: ordered endpoints, slope <= 60 degrees, valid thickness and unique ID required".into());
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
                !self.surfaces.iter().any(|s| s.id == *id)
                    && !self.treats.iter().any(|t| t.id == *id)
            })
            .expect("Object count is bounded")
    }
    pub fn demo() -> Self {
        let surfaces = [
            (
                0,
                vec2(-256., 448.),
                vec2(768., 448.),
                1088.,
                Material::Grass,
                false,
            ),
            (
                4,
                vec2(960., 448.),
                vec2(2048., 448.),
                1088.,
                Material::Grass,
                false,
            ),
            (
                1,
                vec2(720., 360.),
                vec2(980., 304.),
                26.,
                Material::Wood,
                true,
            ),
            (
                2,
                vec2(1088., 320.),
                vec2(1320., 256.),
                32.,
                Material::Grass,
                true,
            ),
            (
                3,
                vec2(1450., 352.),
                vec2(1650., 352.),
                26.,
                Material::Wood,
                true,
            ),
            (
                20,
                vec2(256., 448.),
                vec2(448., 352.),
                96.,
                Material::Grass,
                false,
            ),
            (
                21,
                vec2(448., 352.),
                vec2(512., 352.),
                96.,
                Material::Grass,
                false,
            ),
            (
                22,
                vec2(512., 352.),
                vec2(704., 448.),
                96.,
                Material::Grass,
                false,
            ),
        ]
        .into_iter()
        .map(|(id, a, b, depth, material, one_way)| Surface {
            id,
            a,
            b,
            depth,
            material,
            one_way,
        })
        .collect();
        let treats = [
            vec2(300., 410.),
            vec2(480., 310.),
            vec2(850., 280.),
            vec2(1200., 220.),
            vec2(1540., 310.),
        ]
        .into_iter()
        .enumerate()
        .map(|(i, position)| Treat {
            id: 10 + i as u32,
            position,
        })
        .collect();
        Self {
            version: VERSION,
            name: "The stream meadow".into(),
            spawn: vec2(150., 448.),
            exit: vec2(1800., 448.),
            surfaces,
            treats,
        }
    }
}

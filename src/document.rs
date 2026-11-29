use glam::{Vec2, vec2};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

pub const TILE: f32 = 64.; // editor grid spacing, not a separate terrain representation
pub const VERSION: u32 = 10;
pub const MAX_DEPTH: f32 = 4096.;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Season {
    #[default]
    Meadow,
    Autumn,
    Winter,
}
impl Season {
    fn is_meadow(&self) -> bool {
        *self == Self::Meadow
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Material {
    Grass,
    Soil,
    Wood,
    Rock,
}

impl Material {
    /// Reuse the painted earth grain with a cool mineral tint for rock.
    pub fn tint(self) -> [f32; 4] {
        if self == Self::Rock {
            [0.60, 0.78, 0.92, 1.]
        } else {
            [1.; 4]
        }
    }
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
    #[serde(default, skip_serializing_if = "Season::is_meadow")]
    pub season: Season,
    pub name: String,
    pub spawn: Vec2,
    pub exit: Vec2,
    pub surfaces: Vec<Surface>,
    pub treats: Vec<Treat>,
    pub objects: Vec<crate::objects::Object>,
    /// Visual layers only; backdrops and cave details default to -1, others to zero.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub layers: BTreeMap<u32, i32>,
}
fn valid_point(p: Vec2) -> bool {
    p.is_finite() && p.abs().max_element() <= 100_000.
}
impl Level {
    pub fn from_json(json: &str) -> Result<Self, String> {
        if json.len() > 4_000_000 {
            return Err("Level exceeds 4 MB".into());
        }
        let mut value: serde_json::Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
        if value["version"]
            .as_u64()
            .is_some_and(|v| (2..=8).contains(&v))
            && (value.get("season").is_some()
                || value["objects"]
                    .as_array()
                    .is_some_and(|objects| objects.iter().any(|o| o["kind"] == "duck_track")))
        {
            return Err("Seasons and duck tracks require version 9".into());
        }
        if value["version"]
            .as_u64()
            .is_some_and(|v| (2..=9).contains(&v))
            && (value["season"] == "autumn"
                || value["objects"]
                    .as_array()
                    .is_some_and(|objects| objects.iter().any(|o| o["kind"] == "leaf_shelter")))
        {
            return Err("Autumn rain and leaf shelters require version 10".into());
        }
        let legacy_caves = value["version"]
            .as_u64()
            .is_some_and(|v| (2..=7).contains(&v));
        if legacy_caves
            && value["objects"].as_array().is_some_and(|objects| {
                objects.iter().any(|o| {
                    matches!(
                        o["kind"].as_str(),
                        Some("cave_edge" | "hanging_vines" | "loose_rock" | "grass_tuft")
                    ) || o.get("flip_x").is_some()
                })
            })
        {
            return Err("Editable cave scenery requires version 8".into());
        }
        if value
            .get("version")
            .and_then(|v| v.as_u64())
            .is_some_and(|v| (2..=6).contains(&v))
            && value["objects"]
                .as_array()
                .is_some_and(|items| items.iter().any(|o| o["kind"] == "mine_lamp"))
        {
            return Err("Mine lamps require version 7".into());
        }
        // New authored types must not silently acquire semantics in old documents.
        if value
            .get("version")
            .and_then(|v| v.as_u64())
            .is_some_and(|v| (2..=5).contains(&v))
            && (value["surfaces"]
                .as_array()
                .is_some_and(|items| items.iter().any(|s| s["material"] == "rock"))
                || value["objects"]
                    .as_array()
                    .is_some_and(|items| items.iter().any(|o| o["kind"] == "cave_backdrop")))
        {
            return Err("Rock and cave backdrops require version 6".into());
        }
        if value
            .get("version")
            .and_then(|v| v.as_u64())
            .is_some_and(|v| (2..=4).contains(&v))
            && value.get("layers").is_some()
        {
            return Err("Visual layers require version 5".into());
        }
        // Version 2 had only terrain and treats. Keep its IDs and win condition.
        if value.get("version").and_then(|v| v.as_u64()) == Some(2) {
            let map = value.as_object_mut().ok_or("Expected a level object")?;
            if map.contains_key("objects") {
                return Err("Version 2 cannot contain objects".into());
            }
            map.insert("version".into(), 4.into());
            map.insert("objects".into(), serde_json::json!([]));
        }
        // Version 4 introduces waterfalls and a thicker default log. Custom
        // dimensions, anchors, motion and stable IDs are preserved.
        if value.get("version").and_then(|v| v.as_u64()) == Some(3) {
            if let Some(objects) = value.get_mut("objects").and_then(|v| v.as_array_mut()) {
                for object in objects {
                    if object["kind"] == "waterfall" {
                        return Err("Waterfalls require version 4".into());
                    }
                    if object["kind"] == "moving_log" && object["size"][1].as_f64() == Some(24.) {
                        object["size"][1] = 48.into();
                    }
                }
            }
            value["version"] = 4.into();
        }
        if value.get("version").and_then(|v| v.as_u64()) == Some(4) {
            value["version"] = 5.into();
        }
        if value.get("version").and_then(|v| v.as_u64()) == Some(5) {
            value["version"] = 6.into();
        }
        if value.get("version").and_then(|v| v.as_u64()) == Some(6) {
            value["version"] = 7.into();
        }
        if value
            .get("version")
            .and_then(|v| v.as_u64())
            .is_some_and(|v| (7..=9).contains(&v))
        {
            value["version"] = VERSION.into();
        }
        let mut level: Self = serde_json::from_value(value).map_err(|e| e.to_string())?;
        level.validate()?;
        if legacy_caves {
            crate::cave::migrate_details(&mut level)?;
        }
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
        if self.surfaces.len() > 4000 || self.treats.len() > 1000 || self.objects.len() > 1000 {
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
        for object in &self.objects {
            if !object.validate() || !ids.insert(object.id) {
                return Err("Invalid object settings or duplicate object ID".into());
            }
        }
        if self.layers.keys().any(|id| !ids.contains(id)) {
            return Err("Visual layer references an unknown object ID".into());
        }
        Ok(())
    }
    pub fn layer(&self, id: u32) -> i32 {
        self.layers.get(&id).copied().unwrap_or_else(|| {
            if self
                .objects
                .iter()
                .any(|o| o.id == id && o.kind.background())
            {
                -1
            } else {
                0
            }
        })
    }
    pub fn next_id(&self) -> u32 {
        (0..=u32::MAX)
            .find(|id| {
                !self.surfaces.iter().any(|s| s.id == *id)
                    && !self.treats.iter().any(|t| t.id == *id)
                    && !self.objects.iter().any(|o| o.id == *id)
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
            season: Season::Meadow,
            layers: BTreeMap::new(),
            name: "The stream meadow".into(),
            spawn: vec2(150., 448.),
            exit: vec2(1800., 448.),
            surfaces,
            treats,
            objects: vec![],
        }
    }
}

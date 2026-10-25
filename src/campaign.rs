//! Six bundled adventures and validated progress, independent of graphics.
use crate::{document::Level, objects::ObjectKind, simulation::Game};
use serde::{Deserialize, Serialize};
pub const COUNT: usize = 6;
pub const LEVELS: [&str; COUNT] = [
    include_str!("../levels/uvod.json"),
    include_str!("../levels/voda.json"),
    include_str!("../levels/skoky.json"),
    include_str!("../levels/zacatek.json"),
    include_str!("../levels/posledni.json"),
    include_str!("../levels/burrow.json"),
];
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Chapter {
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub description: String,
}
pub fn chapters() -> Vec<Chapter> {
    serde_json::from_str(include_str!("../levels/campaign.json")).expect("Bundled chapter metadata")
}
pub fn level(index: usize) -> Option<Level> {
    LEVELS
        .get(index)
        .map(|json| Level::from_json(json).expect("Validated campaign"))
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RunProgress {
    pub checkpoint: Option<u32>,
    pub activated: Vec<u32>,
    pub collected: Vec<u32>,
}
impl RunProgress {
    pub fn capture(game: &Game) -> Self {
        Self {
            checkpoint: game.checkpoint,
            activated: game
                .level
                .objects
                .iter()
                .zip(&game.objects)
                .filter(|(o, s)| s.activated && persistent(o.kind))
                .map(|(o, _)| o.id)
                .collect(),
            collected: game
                .level
                .treats
                .iter()
                .zip(&game.collected)
                .filter(|(_, c)| **c)
                .map(|(t, _)| t.id)
                .collect(),
        }
    }
    pub fn validate(&self, level: &Level) -> bool {
        let unique =
            |ids: &[u32]| ids.iter().collect::<std::collections::HashSet<_>>().len() == ids.len();
        self.checkpoint.is_none_or(|id| {
            level
                .objects
                .iter()
                .any(|o| o.id == id && o.kind == ObjectKind::Checkpoint)
        }) && unique(&self.activated)
            && unique(&self.collected)
            && self.activated.iter().all(|id| {
                level
                    .objects
                    .iter()
                    .any(|o| o.id == *id && persistent(o.kind))
            })
            && self
                .collected
                .iter()
                .all(|id| level.treats.iter().any(|t| t.id == *id))
    }
}
fn persistent(kind: ObjectKind) -> bool {
    matches!(
        kind,
        ObjectKind::Duckling
            | ObjectKind::Key
            | ObjectKind::Secret
            | ObjectKind::Gate
            | ObjectKind::FlowerBridge
    )
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Progress {
    pub version: u32,
    pub current: usize,
    pub completed: [bool; COUNT],
    pub best_treats: [usize; COUNT],
    pub secrets: [bool; COUNT],
    pub runs: [RunProgress; COUNT],
}
impl Default for Progress {
    fn default() -> Self {
        Self {
            version: 4,
            current: 0,
            completed: [false; COUNT],
            best_treats: [0; COUNT],
            secrets: [false; COUNT],
            runs: std::array::from_fn(|_| RunProgress::default()),
        }
    }
}
impl Progress {
    pub fn from_json(json: &str) -> Result<Self, String> {
        if json.len() > 100_000 {
            return Err("Campaign save is too large".into());
        }
        let mut value: serde_json::Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
        let legacy = matches!(value["version"].as_u64(), Some(1..=3));
        if legacy {
            if value["current"].as_u64().is_none_or(|i| i >= 5) {
                return Err("Invalid legacy chapter".into());
            }
            for (field, default) in [
                ("completed", serde_json::json!(false)),
                ("best_treats", serde_json::json!(0)),
                ("secrets", serde_json::json!(false)),
                (
                    "runs",
                    serde_json::to_value(RunProgress::default()).unwrap(),
                ),
            ] {
                let entries = value[field]
                    .as_array_mut()
                    .ok_or("Invalid legacy progress")?;
                if entries.len() != 5 {
                    return Err("Invalid legacy chapter count".into());
                }
                entries.push(default);
            }
        }
        let mut p: Self = serde_json::from_value(value).map_err(|e| e.to_string())?;
        if !matches!(p.version, 1..=4) || p.current >= COUNT {
            return Err("Invalid campaign save".into());
        }
        for (i, run) in p
            .runs
            .iter()
            .enumerate()
            .take(if legacy { 5 } else { COUNT })
        {
            let l = match p.version {
                1 => Level::from_json(
                    [
                        include_str!("../old_levels/paseka.json"),
                        include_str!("../old_levels/haj.json"),
                        include_str!("../old_levels/reka.json"),
                        include_str!("../old_levels/houby.json"),
                        include_str!("../old_levels/slavnost.json"),
                    ][i],
                )
                .expect("Validated legacy campaign"),
                2 if i >= 2 => Level::from_json(
                    [
                        include_str!("../old_levels/koruny.json"),
                        include_str!("../old_levels/rokle.json"),
                        include_str!("../old_levels/navrat.json"),
                    ][i - 2],
                )
                .expect("Validated previous campaign"),
                _ => level(i).unwrap(),
            };
            if !run.validate(&l) || p.best_treats[i] > l.treats.len() {
                return Err("Invalid campaign progress".into());
            }
        }
        if p.version == 1 {
            return Ok(Self::default());
        }
        if p.version == 2 {
            for i in 2..COUNT {
                p.completed[i] = false;
                p.best_treats[i] = 0;
                p.secrets[i] = false;
                p.runs[i] = RunProgress::default();
            }
        }
        p.version = 4;
        Ok(p)
    }
    pub fn update(&mut self, index: usize, game: &Game) {
        self.current = index;
        self.runs[index] = RunProgress::capture(game);
        if game.won {
            self.completed[index] = true;
            self.best_treats[index] =
                self.best_treats[index].max(game.collected.iter().filter(|v| **v).count());
            self.secrets[index] |= game
                .level
                .objects
                .iter()
                .zip(&game.objects)
                .any(|(o, s)| o.kind == ObjectKind::Secret && s.activated);
        }
    }
}

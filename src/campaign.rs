//! Five bundled adventures and validated progress, independent of graphics.
use crate::{document::Level, objects::ObjectKind, simulation::Game};
use serde::{Deserialize, Serialize};
pub const COUNT: usize = 5;
pub const LEVELS: [&str; COUNT] = [
    include_str!("../levels/uvod.json"),
    include_str!("../levels/voda.json"),
    include_str!("../levels/skoky.json"),
    include_str!("../levels/zacatek.json"),
    include_str!("../levels/posledni.json"),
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
            version: 5,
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
        if value["version"].as_u64() == Some(4) {
            if value["current"].as_u64().is_none_or(|i| i >= 6) {
                return Err("Invalid previous chapter".into());
            }
            // Validate the retired chapter before dropping it from the save.
            let burrow = Level::from_json(include_str!("../levels/burrow.json"))
                .expect("Validated workshop level");
            let run: RunProgress =
                serde_json::from_value(value["runs"][5].clone()).map_err(|e| e.to_string())?;
            if !run.validate(&burrow)
                || value["best_treats"][5]
                    .as_u64()
                    .is_none_or(|n| n > burrow.treats.len() as u64)
                || !value["completed"][5].is_boolean()
                || !value["secrets"][5].is_boolean()
            {
                return Err("Invalid retired chapter progress".into());
            }
            for field in ["completed", "best_treats", "secrets", "runs"] {
                let entries = value[field]
                    .as_array_mut()
                    .ok_or("Invalid previous progress")?;
                if entries.len() != 6 {
                    return Err("Invalid previous chapter count".into());
                }
                entries.truncate(COUNT);
            }
            if value["current"] == 5 {
                value["current"] = serde_json::json!(COUNT - 1);
            }
        }
        let mut p: Self = serde_json::from_value(value).map_err(|e| e.to_string())?;
        if !matches!(p.version, 1..=5) || p.current >= COUNT {
            return Err("Invalid campaign save".into());
        }
        for (i, run) in p.runs.iter().enumerate() {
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
                3 | 4 if i == COUNT - 1 => {
                    Level::from_json(include_str!("../old_levels/posledni.json"))
                        .expect("Validated previous finale")
                }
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
        if matches!(p.version, 3 | 4) {
            let finale = level(COUNT - 1).unwrap();
            p.runs[COUNT - 1].activated.retain(|id| {
                finale
                    .objects
                    .iter()
                    .any(|o| o.id == *id && persistent(o.kind))
            });
        }
        p.version = 5;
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

pub fn english_chapters() -> Vec<Chapter> {
    serde_json::from_str(include_str!("../levels/campaign.en.json"))
        .expect("English chapter metadata")
}

#[test]
fn translations_follow_campaign_order() {
    let english = english_chapters();
    assert_eq!(english.len(), COUNT);
    for (cs, en) in chapters().iter().zip(english) {
        assert_eq!(cs.id, en.id);
        assert!(!en.title.is_empty() && !en.subtitle.is_empty() && !en.description.is_empty());
    }
}

/// Only apply to a bundled play snapshot. Custom signs belong to their author.
pub fn localize_signs(level: &mut Level, chapter: &str, english: bool) {
    for sign in level
        .objects
        .iter_mut()
        .filter(|o| o.kind == ObjectKind::Sign)
    {
        let (cs, en) = match (chapter, sign.id) {
            ("uvod", 15) => ("Stiskni šipku    dolů", "Press Down"),
            ("voda", 17) => (
                "E: štěknout      Mezerník: skok",
                "E: bark          Space: jump",
            ),
            ("skoky", 64) => ("Nezapomeň klíč", "Remember the key"),
            ("zacatek", 39) => ("Seskoč dolů", "Jump down"),
            ("zacatek", 42) => ("Jdi zpátky", "Go back"),
            _ => continue,
        };
        sign.text = if english { en } else { cs }.to_owned();
    }
}

#[test]
fn every_bundled_sign_switches_language() {
    for (i, chapter) in chapters().iter().enumerate() {
        let mut snapshot = level(i).unwrap();
        localize_signs(&mut snapshot, &chapter.id, true);
        let english = snapshot.clone();
        localize_signs(&mut snapshot, &chapter.id, false);
        for (cs, en) in snapshot.objects.iter().zip(english.objects) {
            if cs.kind == ObjectKind::Sign && !cs.text.is_empty() {
                assert_ne!(cs.text, en.text);
                assert!(en.text.is_ascii());
            }
        }
    }
}

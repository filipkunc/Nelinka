//! Portable campaigns embed validated level documents, without external paths.
use crate::{
    campaign::{Progress, RunProgress},
    document::Level,
    simulation::Game,
};
use serde::{Deserialize, Serialize};

pub const MAX_BYTES: usize = 16_000_000;
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CustomCampaign {
    pub format: String,
    pub version: u32,
    pub name: String,
    pub levels: Vec<Level>,
}
impl CustomCampaign {
    pub fn from_json(text: &str) -> Result<Self, String> {
        if text.len() > MAX_BYTES {
            return Err("Campaign exceeds 16 MB".into());
        }
        let mut value: serde_json::Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
        let levels = value
            .get_mut("levels")
            .and_then(serde_json::Value::as_array_mut)
            .ok_or("Campaign needs levels")?;
        if levels.is_empty() || levels.len() > 100 {
            return Err("Campaign needs 1–100 levels".into());
        }
        for level in levels {
            *level = serde_json::to_value(Level::from_json(&level.to_string())?)
                .map_err(|e| e.to_string())?;
        }
        let campaign: Self = serde_json::from_value(value).map_err(|e| e.to_string())?;
        if campaign.format != "nelinka-campaign" || campaign.version != 1 {
            return Err("Unsupported campaign format or version".into());
        }
        if campaign.name.trim().is_empty() || campaign.name.len() > 200 {
            return Err("Campaign name must contain 1–200 bytes".into());
        }
        Ok(campaign)
    }
}

/// Dynamic player progress; the original campaign's on-disk format is unchanged.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SessionProgress {
    pub current: usize,
    pub completed: Vec<bool>,
    pub best_treats: Vec<usize>,
    pub secrets: Vec<bool>,
    pub runs: Vec<RunProgress>,
}
impl SessionProgress {
    pub fn new(count: usize) -> Self {
        Self {
            current: 0,
            completed: vec![false; count],
            best_treats: vec![0; count],
            secrets: vec![false; count],
            runs: vec![RunProgress::default(); count],
        }
    }
    pub fn validate(&self, levels: &[Level]) -> bool {
        let n = levels.len();
        self.current < n
            && self.completed.len() == n
            && self.best_treats.len() == n
            && self.secrets.len() == n
            && self.runs.len() == n
            && self
                .runs
                .iter()
                .zip(levels)
                .enumerate()
                .all(|(i, (run, level))| {
                    run.validate(level) && self.best_treats[i] <= level.treats.len()
                })
    }
    pub fn update(&mut self, index: usize, game: &Game) {
        // Reuse the built-in campaign's progress semantics.
        let mut single = Progress::default();
        single.completed[0] = self.completed[index];
        single.best_treats[0] = self.best_treats[index];
        single.secrets[0] = self.secrets[index];
        single.update(0, game);
        self.current = index;
        self.completed[index] = single.completed[0];
        self.best_treats[index] = single.best_treats[0];
        self.secrets[index] = single.secrets[0];
        self.runs[index] = single.runs[0].clone();
    }
    pub fn builtin(&self) -> Progress {
        Progress {
            version: 5,
            current: self.current,
            completed: self
                .completed
                .clone()
                .try_into()
                .expect("Built-in chapter count"),
            best_treats: self
                .best_treats
                .clone()
                .try_into()
                .expect("Built-in chapter count"),
            secrets: self
                .secrets
                .clone()
                .try_into()
                .expect("Built-in chapter count"),
            runs: self
                .runs
                .clone()
                .try_into()
                .expect("Built-in chapter count"),
        }
    }
}
impl From<Progress> for SessionProgress {
    fn from(p: Progress) -> Self {
        Self {
            current: p.current,
            completed: p.completed.into(),
            best_treats: p.best_treats.into(),
            secrets: p.secrets.into(),
            runs: p.runs.into(),
        }
    }
}

//! Browser library and campaign authoring rules; persistence is supplied by the host.
use crate::{custom_campaign::CustomCampaign, document::Level};
use serde::{Deserialize, Serialize};

pub const STORAGE_KEY: &str = "nelinka-workshop-library-v1";
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LibraryLevel {
    pub id: String,
    pub level: Level,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BrowserLibrary {
    pub version: u32,
    pub levels: Vec<LibraryLevel>,
    pub campaign: CustomCampaign,
    #[serde(skip)]
    chapter_ids: Vec<u64>,
    #[serde(skip)]
    next_id: u64,
}
#[derive(Serialize)]
pub struct LibraryItem<'a> {
    pub source: String,
    pub name: &'a str,
}
#[derive(Serialize)]
pub struct LibraryView<'a> {
    pub levels: Vec<LibraryItem<'a>>,
    pub chapters: Vec<LibraryItem<'a>>,
    pub name: &'a str,
}
impl Default for BrowserLibrary {
    fn default() -> Self {
        Self {
            version: 1,
            levels: vec![],
            campaign: CustomCampaign {
                format: "nelinka-campaign".into(),
                version: 1,
                name: "My adventure".into(),
                levels: vec![],
            },
            chapter_ids: vec![],
            next_id: 1,
        }
    }
}
impl BrowserLibrary {
    pub fn from_json(text: &str) -> Result<Self, String> {
        if text.len() > 32_000_000 {
            return Err("Local library exceeds 32 MB".into());
        }
        let mut value: serde_json::Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
        let entries = value
            .get_mut("levels")
            .and_then(serde_json::Value::as_array_mut)
            .ok_or("Missing library levels")?;
        if entries.len() > 1000 {
            return Err("Library exceeds 1000 levels".into());
        }
        for entry in entries {
            let level = entry.get_mut("level").ok_or("Missing library level")?;
            *level = serde_json::to_value(Level::from_json(&level.to_string())?)
                .map_err(|e| e.to_string())?;
        }
        // Drafts may have no chapters. Validate their envelope using a temporary level.
        let campaign = value.get_mut("campaign").ok_or("Missing campaign draft")?;
        let empty = campaign
            .get("levels")
            .and_then(serde_json::Value::as_array)
            .is_some_and(Vec::is_empty);
        if empty {
            campaign["levels"] = serde_json::json!([Level::demo()]);
        }
        let mut validated = CustomCampaign::from_json(&campaign.to_string())?;
        if empty {
            validated.levels.clear();
        }
        *campaign = serde_json::to_value(validated).map_err(|e| e.to_string())?;
        let mut library: Self = serde_json::from_value(value).map_err(|e| e.to_string())?;
        if library.version != 1 {
            return Err("Unsupported library version".into());
        }
        let mut ids = std::collections::HashSet::new();
        for entry in &library.levels {
            if entry.id.is_empty() || entry.id.len() > 200 || !ids.insert(&entry.id) {
                return Err("Invalid or duplicate library ID".into());
            }
        }
        library.next_id = 1;
        library.reset_chapter_ids();
        Ok(library)
    }
    pub fn to_json(&self) -> Result<String, String> {
        serde_json::to_string(self).map_err(|e| e.to_string())
    }
    fn id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }
    fn reset_chapter_ids(&mut self) {
        self.chapter_ids = (0..self.campaign.levels.len()).map(|_| self.id()).collect();
    }
    pub fn chapter_index(&self, source: &str) -> Option<usize> {
        let id = source.strip_prefix("chapter:")?.parse::<u64>().ok()?;
        self.chapter_ids.iter().position(|&v| v == id)
    }
    fn level_index(&self, source: &str) -> Option<usize> {
        let id = source.strip_prefix("library:")?;
        self.levels.iter().position(|entry| entry.id == id)
    }
    pub fn level(&self, source: &str) -> Result<&Level, String> {
        if let Some(i) = self.chapter_index(source) {
            return Ok(&self.campaign.levels[i]);
        }
        self.level_index(source)
            .map(|i| &self.levels[i].level)
            .ok_or("Level no longer exists".into())
    }
    pub fn contains(&self, source: &str) -> bool {
        self.level(source).is_ok()
    }
    pub fn save(&mut self, source: &str, level: Level) -> Result<String, String> {
        level.validate()?;
        if let Some(i) = self.chapter_index(source) {
            self.campaign.levels[i] = level;
            return Ok(source.into());
        }
        if let Some(i) = self.level_index(source) {
            self.levels[i].level = level;
            return Ok(source.into());
        }
        if self.levels.len() >= 1000 {
            return Err("Library exceeds 1000 levels".into());
        }
        let id = loop {
            let id = format!("level-{}", self.id());
            if self.levels.iter().all(|entry| entry.id != id) {
                break id;
            }
        };
        let source = format!("library:{id}");
        self.levels.push(LibraryLevel { id, level });
        Ok(source)
    }
    pub fn add_chapter(&mut self, source: &str) -> Result<(), String> {
        if self.campaign.levels.len() >= 100 {
            return Err("Campaigns support up to 100 levels".into());
        }
        let level = self.level(source)?.clone();
        let id = self.id();
        self.chapter_ids.push(id);
        self.campaign.levels.push(level);
        Ok(())
    }
    pub fn remove(&mut self, source: &str) -> Result<(), String> {
        if let Some(i) = self.chapter_index(source) {
            self.chapter_ids.remove(i);
            self.campaign.levels.remove(i);
        } else if let Some(i) = self.level_index(source) {
            self.levels.remove(i);
        } else {
            return Err("Level no longer exists".into());
        }
        Ok(())
    }
    pub fn move_chapter(&mut self, source: &str, up: bool) -> Result<(), String> {
        let i = self
            .chapter_index(source)
            .ok_or("Chapter no longer exists")?;
        let j = if up {
            i.checked_sub(1)
        } else {
            i.checked_add(1).filter(|&n| n < self.chapter_ids.len())
        }
        .ok_or("Chapter is already at the end")?;
        self.chapter_ids.swap(i, j);
        self.campaign.levels.swap(i, j);
        Ok(())
    }
    pub fn rename_campaign(&mut self, name: &str) -> Result<(), String> {
        if name.trim().is_empty() || name.len() > 200 {
            return Err("Campaign name must contain 1–200 bytes".into());
        }
        self.campaign.name = name.into();
        Ok(())
    }
    pub fn import_campaign(&mut self, text: &str) -> Result<(), String> {
        let campaign = CustomCampaign::from_json(text)?;
        self.campaign = campaign;
        self.reset_chapter_ids();
        Ok(())
    }
    /// Fork the bundled adventures into the existing portable campaign format.
    /// Existing draft replacement must be explicitly confirmed by the caller.
    pub fn customize_builtin(&mut self, replace: bool) -> Result<(), String> {
        if !self.campaign.levels.is_empty() && !replace {
            return Err("Export your current campaign or confirm replacing its draft".into());
        }
        let levels = crate::campaign::chapters()
            .into_iter()
            .enumerate()
            .map(|(i, chapter)| {
                let mut level = crate::campaign::level(i).expect("Validated built-in chapter");
                level.name = chapter.title;
                level
            })
            .collect();
        self.campaign = CustomCampaign {
            format: "nelinka-campaign".into(),
            version: 1,
            name: "My Nelinka campaign".into(),
            levels,
        };
        // Fresh identities prevent old open chapter tabs from changing this new copy.
        self.reset_chapter_ids();
        Ok(())
    }
    pub fn export_campaign(&self) -> Result<CustomCampaign, String> {
        CustomCampaign::from_json(
            &serde_json::to_string(&self.campaign).map_err(|e| e.to_string())?,
        )
    }
    pub fn view(&self) -> LibraryView<'_> {
        LibraryView {
            name: &self.campaign.name,
            levels: self
                .levels
                .iter()
                .map(|e| LibraryItem {
                    source: format!("library:{}", e.id),
                    name: &e.level.name,
                })
                .collect(),
            chapters: self
                .campaign
                .levels
                .iter()
                .zip(&self.chapter_ids)
                .map(|(l, id)| LibraryItem {
                    source: format!("chapter:{id}"),
                    name: &l.name,
                })
                .collect(),
        }
    }
}

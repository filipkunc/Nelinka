use nelinka::document::Level;

#[cfg(not(target_arch = "wasm32"))]
pub fn load() -> Result<Level, String> {
    let path = std::path::Path::new("level.json");
    if std::fs::metadata(path).map_err(|e| e.to_string())?.len() > 4_000_000 {
        return Err("Level exceeds 4 MB".into());
    }
    Level::from_json(&std::fs::read_to_string(path).map_err(|e| e.to_string())?)
}

pub fn ready() {
    #[cfg(target_arch = "wasm32")]
    crate::web::ready();
}
#[cfg(target_arch = "wasm32")]
pub fn save(level: &Level) -> Result<(), String> {
    let text = level.to_json()?;
    if crate::web::save("nelinka-workshop-level-v2", &text) && crate::web::workshop_saved(&text) {
        Ok(())
    } else {
        Err("Browser storage unavailable; use Export in the web toolbar".into())
    }
}
#[cfg(target_arch = "wasm32")]
pub fn load() -> Result<Level, String> {
    let text = crate::web::load("nelinka-workshop-level-v2");
    if text.len() > 4_000_000 {
        return Err("Level exceeds 4 MB".into());
    }
    Level::from_json(&text)
}
pub fn frame() {
    #[cfg(target_arch = "wasm32")]
    crate::web::frame();
}

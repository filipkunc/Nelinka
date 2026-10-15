use nelinka::document::Level;

#[cfg(not(target_arch = "wasm32"))]
pub fn save(level: &Level) -> Result<(), String> {
    use std::io::Write;
    let data = level.to_json()?;
    let path = std::path::Path::new("level.json");
    let temp = path.with_extension(format!("{}.tmp", std::process::id()));
    let result = (|| -> std::io::Result<()> {
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp)?;
        file.write_all(data.as_bytes())?;
        file.sync_all()?;
        std::fs::rename(&temp, path)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    result.map_err(|e| format!("Save failed: {e}"))
}
#[cfg(not(target_arch = "wasm32"))]
pub fn load() -> Result<Level, String> {
    let path = std::path::Path::new("level.json");
    if std::fs::metadata(path).map_err(|e| e.to_string())?.len() > 4_000_000 {
        return Err("Level exceeds 4 MB".into());
    }
    Level::from_json(&std::fs::read_to_string(path).map_err(|e| e.to_string())?)
}

#[cfg(target_arch = "wasm32")]
#[link(wasm_import_module = "env")]
unsafe extern "C" {
    fn nelinka_ready();
    fn nelinka_frame();
    fn nelinka_save(pointer: *const u8, length: usize) -> i32;
    fn nelinka_load(pointer: *mut u8, capacity: usize) -> i32;
}

pub fn ready() {
    #[cfg(target_arch = "wasm32")]
    // The host marks the canvas ready; no memory is shared by this call.
    unsafe {
        nelinka_ready();
    }
}
#[cfg(target_arch = "wasm32")]
pub fn save(level: &Level) -> Result<(), String> {
    let json = level.to_json()?;
    // JS reads the borrowed UTF-8 bytes synchronously; it cannot retain this pointer.
    let result = unsafe { nelinka_save(json.as_ptr(), json.len()) };
    if result == 1 {
        Ok(())
    } else {
        Err("Browser storage unavailable; use Export in the web toolbar".into())
    }
}
#[cfg(target_arch = "wasm32")]
pub fn load() -> Result<Level, String> {
    let mut buffer = vec![0u8; 4_000_000];
    // JS bounds-checks the encoded data before writing to this allocated slice.
    let len = unsafe { nelinka_load(buffer.as_mut_ptr(), buffer.len()) };
    if len <= 0 || len as usize > buffer.len() {
        return Err("No valid browser save. Import a JSON level first.".into());
    }
    Level::from_json(std::str::from_utf8(&buffer[..len as usize]).map_err(|e| e.to_string())?)
}

/// Let browser automation observe completed application frames rather than RAF callbacks.
pub fn frame() {
    #[cfg(target_arch = "wasm32")]
    // Scalar notification; the host retains no WASM memory.
    unsafe {
        nelinka_frame();
    }
}

//! Asset loading that works on the desktop and in the browser.
//!
//! The desktop reads files from the project folder. The browser build embeds
//! the built-in assets in the wasm, so `assets/textures/leaf.png` and the fonts
//! are always there with no extra fetch.

use image::RgbaImage;

#[cfg(target_arch = "wasm32")]
thread_local! {
    static PICKED: std::cell::RefCell<std::collections::HashMap<String, Vec<u8>>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
}

/// Keep a texture the browser picker returned and return the path name that
/// reads it again, so the renderer and the exporters see the same image.
#[cfg(target_arch = "wasm32")]
pub fn register_picked(name: &str, bytes: Vec<u8>) -> String {
    let path = format!("picked/{name}");
    PICKED.with(|slot| {
        slot.borrow_mut().insert(path.clone(), bytes);
    });
    path
}

/// Read one asset as bytes. The desktop reads it from disk.
#[cfg(not(target_arch = "wasm32"))]
pub fn read_bytes(path: &str) -> Result<Vec<u8>, String> {
    if let Some(bytes) = crate::tree::leaf_shape::builtin_texture_png(path) {
        return Ok(bytes);
    }
    std::fs::read(path).map_err(|e| format!("Cannot read {path}: {e}"))
}

/// Read one asset as bytes from the embedded browser assets, or from a
/// texture the user picked in this tab.
#[cfg(target_arch = "wasm32")]
pub fn read_bytes(path: &str) -> Result<Vec<u8>, String> {
    let trimmed = path.trim();
    if let Some(bytes) = PICKED.with(|slot| slot.borrow().get(trimmed).cloned()) {
        return Ok(bytes);
    }
    if let Some(bytes) = crate::tree::leaf_shape::builtin_texture_png(trimmed) {
        return Ok(bytes);
    }
    let name = std::path::Path::new(trimmed)
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("");
    match name {
        "leaf.png" => Ok(include_bytes!("../assets/textures/leaf.png").to_vec()),
        _ => Err(format!(
            "{trimmed} is not in the browser build. Use assets/textures/leaf.png or a texture you pick from your computer."
        )),
    }
}

/// Decode an asset path as an RGBA image.
pub fn read_rgba(path: &str) -> Result<RgbaImage, String> {
    if let Some(image) = crate::tree::leaf_shape::builtin_texture_image(path) {
        return Ok(image);
    }
    let bytes = read_bytes(path)?;
    let image =
        image::load_from_memory(&bytes).map_err(|e| format!("Cannot read image {path}: {e}"))?;
    Ok(image.to_rgba8())
}

/// True when the path names one of the assets shipped with the app.
pub fn is_builtin(path: &str) -> bool {
    let trimmed = path.trim();
    trimmed == "assets/textures/leaf.png" || trimmed.ends_with("/leaf.png")
}

//! User interface settings: one versioned JSON document with the same keys
//! and defaults on desktop and in the browser.
//!
//! Desktop: `<platform config dir>/grove/settings.json` (or
//! `$GROVE_SETTINGS_DIR/settings.json` when that variable is set).
//! Browser: `localStorage` under the key `grove.settings`.
//!
//! Every field is optional or carries a fixed default, so an old file with
//! only `theme` still loads. Colours are stored as `#RRGGBB` and `None` keeps
//! the token default. The values reach the real widgets through
//! [`crate::ui::tokens::Theme::with_overrides`].

use crate::theme::ThemeMode;
use crate::ui::tokens::{ButtonStyle, Density, Overrides, PanelHeaderStyle, TagStyle, ToggleStyle};
use eframe::egui::Color32;
use std::path::{Path, PathBuf};

/// Schema version written by this build.
pub const VERSION: u32 = 1;
/// Browser storage key. Desktop uses the JSON file instead.
pub const STORAGE_KEY: &str = "grove.settings";

/// One complete set of user settings. The field names are the JSON keys and
/// the browser storage keys.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Settings {
    pub version: u32,
    /// `"dark"` or `"light"`.
    pub theme: String,
    /// `"dense"` or `"comfortable"`.
    pub density: Density,
    pub accent: Option<String>,
    pub success: Option<String>,
    pub warning: Option<String>,
    pub danger: Option<String>,
    pub info: Option<String>,
    pub toolbar_gap: Option<f32>,
    pub toolbar_pad: Option<f32>,
    pub row_height: Option<f32>,
    pub control_height: Option<f32>,
    pub radius: Option<u8>,
    pub border_weight: Option<f32>,
    pub button_style: ButtonStyle,
    pub toggle_style: ToggleStyle,
    pub tag_style: TagStyle,
    pub panel_header_style: PanelHeaderStyle,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: VERSION,
            theme: "dark".to_owned(),
            density: Density::Dense,
            accent: None,
            success: None,
            warning: None,
            danger: None,
            info: None,
            toolbar_gap: None,
            toolbar_pad: None,
            row_height: None,
            control_height: None,
            radius: None,
            border_weight: None,
            button_style: ButtonStyle::Solid,
            toggle_style: ToggleStyle::Checkbox,
            tag_style: TagStyle::Soft,
            panel_header_style: PanelHeaderStyle::Flat,
        }
    }
}

/// Pair a colour setting's label with its field accessors.
pub const COLOUR_KEYS: [&str; 5] = ["accent", "success", "warning", "danger", "info"];
/// Spacing settings, in pixels, with their JSON keys.
pub const SPACING_KEYS: [&str; 4] = ["toolbar_gap", "toolbar_pad", "row_height", "control_height"];

/// Parse `#RRGGBB` or `RRGGBB` into a colour. Any other text is `None`.
pub fn parse_hex(text: &str) -> Option<Color32> {
    let hex = text.trim().trim_start_matches('#');
    if hex.len() != 6 || !hex.is_ascii() {
        return None;
    }
    let value = u32::from_str_radix(hex, 16).ok()?;
    Some(Color32::from_rgb(
        (value >> 16) as u8,
        (value >> 8) as u8,
        value as u8,
    ))
}

/// A colour as `#RRGGBB`, the form stored in the settings file.
pub fn hex(color: Color32) -> String {
    format!("#{:02X}{:02X}{:02X}", color.r(), color.g(), color.b())
}

/// Turn a colour field's 0..1 triple into a colour.
pub fn colour_from_unit(rgb: [f32; 3]) -> Color32 {
    Color32::from_rgb(
        (rgb[0].clamp(0.0, 1.0) * 255.0).round() as u8,
        (rgb[1].clamp(0.0, 1.0) * 255.0).round() as u8,
        (rgb[2].clamp(0.0, 1.0) * 255.0).round() as u8,
    )
}

/// Turn a colour into a colour field's 0..1 triple.
pub fn colour_to_unit(color: Color32) -> [f32; 3] {
    [
        color.r() as f32 / 255.0,
        color.g() as f32 / 255.0,
        color.b() as f32 / 255.0,
    ]
}

/// Parse stored JSON. Invalid JSON or an unknown theme name returns `None`,
/// so callers fall back to defaults.
pub fn settings_from_json(text: &str) -> Option<Settings> {
    let mut settings: Settings = serde_json::from_str(text).ok()?;
    if !matches!(settings.theme.as_str(), "light" | "dark") {
        return None;
    }
    settings.sanitize();
    Some(settings)
}

impl Settings {
    /// Read a settings document from JSON text.
    pub fn from_json(text: &str) -> Option<Settings> {
        settings_from_json(text)
    }

    /// Write the document as pretty JSON, with every key present.
    pub fn to_json(&self) -> String {
        let mut clean = self.clone();
        clean.sanitize();
        serde_json::to_string_pretty(&clean).unwrap_or_else(|_| "{}".to_owned())
    }

    /// Keep values inside the ranges the settings screen offers and make
    /// colour strings canonical. Invalid colours fall back to the token
    /// default.
    pub fn sanitize(&mut self) {
        self.version = VERSION;
        let theme = self.theme.trim().to_ascii_lowercase();
        self.theme = if theme == "light" { "light" } else { "dark" }.to_owned();
        for key in COLOUR_KEYS {
            let slot = self.colour_slot(key);
            *slot = slot.as_deref().and_then(parse_hex).map(hex);
        }
        if let Some(v) = self.toolbar_gap.as_mut() {
            *v = v.clamp(0.0, 16.0);
        }
        if let Some(v) = self.toolbar_pad.as_mut() {
            *v = v.clamp(0.0, 32.0);
        }
        if let Some(v) = self.row_height.as_mut() {
            *v = v.clamp(16.0, 48.0);
        }
        if let Some(v) = self.control_height.as_mut() {
            *v = v.clamp(16.0, 48.0);
        }
        if let Some(v) = self.radius.as_mut() {
            *v = (*v).min(16);
        }
        if let Some(v) = self.border_weight.as_mut() {
            *v = v.clamp(0.5, 4.0);
        }
    }

    /// The stored colour text for one key, for the settings rows.
    pub fn colour_slot(&mut self, key: &str) -> &mut Option<String> {
        match key {
            "accent" => &mut self.accent,
            "success" => &mut self.success,
            "warning" => &mut self.warning,
            "danger" => &mut self.danger,
            _ => &mut self.info,
        }
    }

    /// The spacing setting for one key, for the settings rows.
    pub fn spacing_slot(&mut self, key: &str) -> &mut Option<f32> {
        match key {
            "toolbar_gap" => &mut self.toolbar_gap,
            "toolbar_pad" => &mut self.toolbar_pad,
            "row_height" => &mut self.row_height,
            _ => &mut self.control_height,
        }
    }

    /// The theme mode named by the `theme` key.
    pub fn mode(&self) -> ThemeMode {
        if self.theme == "light" {
            ThemeMode::Light
        } else {
            ThemeMode::Dark
        }
    }

    pub fn set_mode(&mut self, mode: ThemeMode) {
        self.theme = match mode {
            ThemeMode::Light => "light",
            ThemeMode::Dark => "dark",
        }
        .to_owned();
    }

    pub fn density(&self) -> Density {
        self.density
    }

    pub fn set_density(&mut self, density: Density) {
        self.density = density;
    }

    /// Reset every setting to its default (dark, dense, token colours and
    /// styles).
    pub fn reset_all(&mut self) {
        *self = Settings::default();
    }

    /// Turn the stored settings into token overrides for the real theme.
    pub fn overrides(&self) -> Overrides {
        Overrides {
            accent: self.accent.as_deref().and_then(parse_hex),
            success: self.success.as_deref().and_then(parse_hex),
            warning: self.warning.as_deref().and_then(parse_hex),
            danger: self.danger.as_deref().and_then(parse_hex),
            info: self.info.as_deref().and_then(parse_hex),
            toolbar_gap: self.toolbar_gap,
            toolbar_pad: self.toolbar_pad,
            row_height: self.row_height,
            control_height: self.control_height,
            radius: self.radius.map(|r| r as f32),
            border_weight: self.border_weight,
            button_style: Some(self.button_style),
            toggle_style: Some(self.toggle_style),
            tag_style: Some(self.tag_style),
            panel_header_style: Some(self.panel_header_style),
        }
    }

    /// A clearly changed set for the proof screenshots: new accent, rounder
    /// corners, heavier borders, outline buttons, switch toggles, solid tags
    /// and an accent panel header. Layout spacing stays at its defaults.
    pub fn demo() -> Settings {
        Self {
            accent: Some("#7C3AED".to_owned()),
            radius: Some(8),
            border_weight: Some(2.0),
            button_style: ButtonStyle::Outline,
            toggle_style: ToggleStyle::Switch,
            tag_style: TagStyle::Solid,
            panel_header_style: PanelHeaderStyle::Accent,
            ..Self::default()
        }
    }
}

/// Where the desktop settings file lives. `GROVE_SETTINGS_DIR` overrides the
/// platform config directory, which the tests and the render tool use.
#[cfg(not(target_arch = "wasm32"))]
pub fn path() -> PathBuf {
    if let Some(dir) = std::env::var_os("GROVE_SETTINGS_DIR").filter(|value| !value.is_empty()) {
        return PathBuf::from(dir).join("settings.json");
    }
    crate::theme::settings_path()
}

/// Read settings from one file. A missing or invalid file gives `None`.
pub fn load_from(path: &Path) -> Option<Settings> {
    let text = std::fs::read_to_string(path).ok()?;
    Settings::from_json(&text)
}

/// Write settings to one file, creating the folder when needed.
pub fn save_to(path: &Path, settings: &Settings) -> Result<(), String> {
    if let Some(parent) = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        std::fs::create_dir_all(parent)
            .map_err(|error| format!("Cannot create {}: {error}", parent.display()))?;
    }
    std::fs::write(path, settings.to_json())
        .map_err(|error| format!("Cannot write {}: {error}", path.display()))
}

#[cfg(not(target_arch = "wasm32"))]
pub fn load() -> Settings {
    load_from(&path()).unwrap_or_default()
}

#[cfg(not(target_arch = "wasm32"))]
pub fn save(settings: &Settings) -> Result<(), String> {
    save_to(&path(), settings)
}

#[cfg(target_arch = "wasm32")]
fn browser_storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok()?
}

#[cfg(target_arch = "wasm32")]
pub fn load() -> Settings {
    browser_storage()
        .and_then(|store| store.get_item(STORAGE_KEY).ok().flatten())
        .and_then(|text| Settings::from_json(&text))
        .unwrap_or_default()
}

#[cfg(target_arch = "wasm32")]
pub fn save(settings: &Settings) -> Result<(), String> {
    let store =
        browser_storage().ok_or_else(|| "Browser localStorage is not available.".to_owned())?;
    store
        .set_item(STORAGE_KEY, &settings.to_json())
        .map_err(|_| "Cannot write browser localStorage.".to_owned())
}

/// One line for the settings header that names where changes are stored.
#[cfg(not(target_arch = "wasm32"))]
pub fn storage_label() -> String {
    format!("Saved to {}", path().display())
}

#[cfg(target_arch = "wasm32")]
pub fn storage_label() -> String {
    format!("Saved in browser localStorage \u{00b7} {STORAGE_KEY}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_round_trip_through_json() {
        let json = Settings::default().to_json();
        let loaded = Settings::from_json(&json).expect("defaults must parse");
        assert_eq!(loaded, Settings::default());
        assert!(json.contains("\"version\": 1"));
        assert!(json.contains("\"accent\": null"));
    }

    #[test]
    fn old_theme_only_file_loads_with_defaults() {
        let loaded = Settings::from_json("{\"theme\":\"light\"}").expect("old file must parse");
        assert_eq!(loaded.mode(), ThemeMode::Light);
        assert_eq!(loaded.density, Density::Dense);
        assert_eq!(loaded.button_style, ButtonStyle::Solid);
    }

    #[test]
    fn bad_json_and_bad_theme_are_rejected() {
        assert!(Settings::from_json("not json").is_none());
        assert!(Settings::from_json("{\"theme\":\"purple\"}").is_none());
    }

    #[test]
    fn invalid_colours_and_out_of_range_numbers_are_cleaned() {
        let mut settings = Settings::from_json(
            "{\"theme\":\"dark\",\"accent\":\"nope\",\"radius\":99,\"toolbar_gap\":40}",
        )
        .expect("numbers are clamped");
        assert_eq!(settings.accent, None);
        assert_eq!(settings.radius, Some(16));
        assert_eq!(settings.toolbar_gap, Some(16.0));
        settings.sanitize();
    }

    #[test]
    fn overrides_reach_the_real_tokens() {
        use crate::ui::tokens;
        let settings = Settings::demo();
        let ov = settings.overrides();
        let theme = tokens::Theme::with_overrides(tokens::Mode::Dark, Density::Dense, false, &ov);
        assert_eq!(theme.components.button_style, ButtonStyle::Outline);
        assert_eq!(theme.components.toggle_style, ToggleStyle::Switch);
        assert_eq!(theme.components.tag_style, TagStyle::Solid);
        assert_eq!(
            theme.components.panel_header_style,
            PanelHeaderStyle::Accent
        );
        assert!(theme.components.button.primary.bg.a() == 0);
        // Radius setting 8 reaches the button radius token.
        assert!((theme.components.button.radius - 8.0).abs() < 0.01);
        // Border weight setting 2 reaches the thin stroke.
        assert!((theme.core.border.thin - 2.0).abs() < 0.01);
        // Status text and fills still pass WCAG AA against their backgrounds.
        for (_, role) in theme.semantic.status.all() {
            assert!(tokens::contrast(role.on, role.fill) >= 4.5);
            assert!(tokens::contrast(role.text, theme.semantic.surface.panel) >= 4.5);
            assert!(tokens::contrast(role.text, role.soft) >= 4.5);
        }
        // The chosen accent keeps its hue in both themes: #7C3AED already
        // carries white text at AA, so step 600 is the colour itself.
        let chosen = tokens::rgb_bytes(0x7C, 0x3A, 0xED);
        for mode in [tokens::Mode::Dark, tokens::Mode::Light] {
            let th = tokens::Theme::with_overrides(mode, Density::Dense, false, &ov);
            assert_eq!(th.semantic.status.accent.fill, chosen);
            let st = th.semantic.status.accent;
            assert!(st.text.b() > st.text.r() + 40, "text keeps the accent hue");
            assert!(tokens::contrast(st.text, th.semantic.surface.panel) >= 4.5);
            assert!(tokens::contrast(st.fill, st.on) >= 4.5);
            assert_eq!(th.components.button.primary.fg, st.text);
            assert_eq!(th.components.button.primary.border, st.border);
        }
        // A light colour such as yellow is darkened until white text passes.
        let bright = tokens::rgb_bytes(0xFF, 0xD4, 0x00);
        let mut only = tokens::Overrides::default();
        only.accent = Some(bright);
        let yellow =
            tokens::Theme::with_overrides(tokens::Mode::Dark, Density::Dense, false, &only);
        let yellow_fill = yellow.semantic.status.accent.fill;
        assert!(tokens::contrast(yellow_fill, Color32::WHITE) >= 4.5);
        assert!(tokens::luminance(yellow_fill) < tokens::luminance(bright));
        // An accent override moves the accent fill and the link colour.
        assert_ne!(
            theme.semantic.status.accent.fill,
            tokens::Theme::dark().semantic.status.accent.fill
        );
        assert_eq!(theme.semantic.ink.link, theme.semantic.status.accent.text);
    }

    #[test]
    fn reset_all_restores_defaults() {
        let mut settings = Settings::demo();
        settings.set_mode(ThemeMode::Light);
        settings.set_density(Density::Comfortable);
        settings.reset_all();
        assert_eq!(settings, Settings::default());
    }

    #[test]
    fn hex_round_trip() {
        let c = parse_hex("#7c3aed").expect("valid hex");
        assert_eq!(hex(c), "#7C3AED");
        assert_eq!(parse_hex("7C3AED"), Some(c));
        assert_eq!(parse_hex("#XYZ"), None);
    }
}

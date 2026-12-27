//! Grove's Ember theme: Ember DS v1.0.0.
//!
//! Every colour comes from [`crate::ember_tokens`] (`DARK` and `LIGHT`), the
//! same token set Stream uses. This module adds the runtime theme switch, the
//! Ember type scale and the small set of chrome controls Grove draws by hand.
//! The interface starts in the dark theme and remembers the user's choice.

use crate::ember_tokens::{self, EmberPalette, metrics};
use eframe::egui;
use std::collections::BTreeMap;
use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// The active colour palette. The same field names as Stream's token module.
pub type Palette = EmberPalette;

/// The two themes. Dark is the default.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ThemeMode {
    Light,
    #[default]
    Dark,
}

impl ThemeMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Light => "Light",
            Self::Dark => "Dark",
        }
    }

    pub fn is_dark(self) -> bool {
        self == Self::Dark
    }
}

/// Type sizes in points. The dense Ember workstation scale: no interface text
/// goes below 11 px.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TypeScale {
    pub label: f32,
    pub body: f32,
    pub header: f32,
    pub title: f32,
    pub line_height: f32,
}

impl Default for TypeScale {
    fn default() -> Self {
        Self {
            label: FONT_SMALL,
            body: FONT_BODY,
            header: FONT_HEADING,
            title: FONT_TITLE,
            line_height: FONT_CAPTION_LINE,
        }
    }
}

/// The Ember spacing, radius and size tokens.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spacing {
    pub grid: f32,
    pub space_1: f32,
    pub space_2: f32,
    pub space_3: f32,
    pub space_4: f32,
    pub space_5: f32,
    pub space_6: f32,
    pub space_8: f32,
    pub space_10: f32,
    pub radius_xs: f32,
    pub radius_sm: f32,
    pub radius_md: f32,
    pub radius_lg: f32,
    pub row_dense: f32,
    pub row_comfortable: f32,
    pub control_dense: f32,
    pub target_min: f32,
}

impl Default for Spacing {
    fn default() -> Self {
        Self {
            grid: metrics::SPACE_1,
            space_1: metrics::SPACE_1,
            space_2: metrics::SPACE_2,
            space_3: metrics::SPACE_3,
            space_4: metrics::SPACE_4,
            space_5: 20.0,
            space_6: 24.0,
            space_8: 32.0,
            space_10: 40.0,
            radius_xs: 2.0,
            radius_sm: metrics::RADIUS_SM as f32,
            radius_md: metrics::RADIUS_MD as f32,
            radius_lg: metrics::RADIUS_LG as f32,
            row_dense: metrics::ROW_DENSE,
            row_comfortable: metrics::ROW_COMFORTABLE,
            control_dense: metrics::CONTROL_DENSE,
            target_min: metrics::TARGET_MIN,
        }
    }
}

/// Control sizes and line widths.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Controls {
    pub primary_height: f32,
    pub secondary_height: f32,
    pub field_height: f32,
    pub slider_track: f32,
    pub slider_handle: f32,
    pub value_width: f32,
    pub border: f32,
    pub divider: f32,
    pub hover_fade: f32,
}

impl Default for Controls {
    fn default() -> Self {
        Self {
            primary_height: 24.0,
            secondary_height: 24.0,
            field_height: 24.0,
            slider_track: 4.0,
            slider_handle: 11.0,
            value_width: 52.0,
            border: 1.0,
            divider: 1.0,
            hover_fade: metrics::MOTION_FAST,
        }
    }
}

/// One complete skin.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Theme {
    pub mode: ThemeMode,
    pub palette: Palette,
    pub type_scale: TypeScale,
    pub spacing: Spacing,
    pub controls: Controls,
}

impl Theme {
    pub fn light() -> Self {
        Self {
            mode: ThemeMode::Light,
            palette: ember_tokens::LIGHT,
            type_scale: TypeScale::default(),
            spacing: Spacing::default(),
            controls: Controls::default(),
        }
    }

    pub fn dark() -> Self {
        Self {
            mode: ThemeMode::Dark,
            palette: ember_tokens::DARK,
            type_scale: TypeScale::default(),
            spacing: Spacing::default(),
            controls: Controls::default(),
        }
    }

    pub fn for_mode(mode: ThemeMode) -> Self {
        match mode {
            ThemeMode::Light => Self::light(),
            ThemeMode::Dark => Self::dark(),
        }
    }

    /// Hover shade of a filled accent control (accent mixed toward surface).
    pub fn accent_hover(&self) -> egui::Color32 {
        mix(self.palette.accent_default, self.palette.bg_surface, 0.12)
    }

    /// Pressed shade of a filled accent control.
    pub fn accent_pressed(&self) -> egui::Color32 {
        mix(self.palette.accent_default, self.palette.bg_surface, 0.24)
    }
}

/// The Ember colour tokens, as (name, dark, light) hex values. The test checks
/// every palette field against this list.
pub const TOKENS: &[(&str, u32, u32)] = &[
    ("bg.canvas", 0x111214, 0xF4F3F0),
    ("bg.surface", 0x17191C, 0xFFFFFF),
    ("bg.raised", 0x1D2024, 0xFAF9F7),
    ("bg.overlay", 0x24272C, 0xFFFFFF),
    ("bg.sunken", 0x0C0D0F, 0xE9E8E4),
    ("bg.hover", 0x2B2F35, 0xEFEEEA),
    ("border.subtle", 0x2A2E34, 0xDCDAD4),
    ("border.strong", 0x40464F, 0xB9B7B0),
    ("text.primary", 0xF2F3F5, 0x1B1D20),
    ("text.secondary", 0xC5C9CF, 0x3D434B),
    ("text.muted", 0xAAB0B8, 0x4D555F),
    ("text.disabled", 0x969DA7, 0x5D6570),
    ("accent.default", 0xE2E5EA, 0x1B1D20),
    ("accent.text", 0x111214, 0xFFFFFF),
    ("accent.faint", 0x26292F, 0xE9E8E4),
    ("status.up.text", 0x8DD8A9, 0x14643B),
    ("status.up.faint", 0x173326, 0xE0F0E6),
    ("status.down.text", 0xF3A0A5, 0xA12D36),
    ("status.down.faint", 0x3A2025, 0xF6E3E4),
    ("status.warning.text", 0xEBC788, 0x754E06),
    ("status.warning.faint", 0x382D1B, 0xF5EAD5),
    ("status.info.text", 0x9DBEEB, 0x28578F),
    ("status.info.faint", 0x1C2B3D, 0xE1EAF5),
    ("focus", 0xF2F3F5, 0x1B1D20),
    ("selection", 0x30343C, 0xDFDDD7),
    ("pressed", 0x343941, 0xDFDDD7),
];

/// Every palette field with its token name, for the tests.
pub fn palette_tokens(palette: &Palette) -> Vec<(&'static str, egui::Color32)> {
    vec![
        ("bg.canvas", palette.bg_canvas),
        ("bg.surface", palette.bg_surface),
        ("bg.raised", palette.bg_raised),
        ("bg.overlay", palette.bg_overlay),
        ("bg.sunken", palette.bg_sunken),
        ("bg.hover", palette.bg_hover),
        ("border.subtle", palette.border_subtle),
        ("border.strong", palette.border_strong),
        ("text.primary", palette.text_primary),
        ("text.secondary", palette.text_secondary),
        ("text.muted", palette.text_muted),
        ("text.disabled", palette.text_disabled),
        ("accent.default", palette.accent_default),
        ("accent.text", palette.accent_text),
        ("accent.faint", palette.accent_faint),
        ("status.up.text", palette.status_up_text),
        ("status.up.faint", palette.status_up_faint),
        ("status.down.text", palette.status_down_text),
        ("status.down.faint", palette.status_down_faint),
        ("status.warning.text", palette.status_warning_text),
        ("status.warning.faint", palette.status_warning_faint),
        ("status.info.text", palette.status_info_text),
        ("status.info.faint", palette.status_info_faint),
        ("focus", palette.focus),
        ("selection", palette.selection),
        ("pressed", palette.pressed),
    ]
}

pub fn hex(color: egui::Color32) -> u32 {
    ((color.r() as u32) << 16) | ((color.g() as u32) << 8) | color.b() as u32
}

// ---- shape and motion tokens -----------------------------------------------

/// Radii: xs 2 (bars), sm 4 (buttons, inputs, tabs), md 6 (nodes, menus),
/// lg 8 (panels, dialogs).
pub const SHAPE_XS: u8 = metrics::RADIUS_SM - 2;
pub const SHAPE_S: u8 = metrics::RADIUS_SM;
pub const SHAPE_M: u8 = metrics::RADIUS_MD;
pub const SHAPE_XL: u8 = metrics::RADIUS_LG;

/// Space scale from `tokens.json`: 0, 4, 8, 12, 16, 20, 24, 32, 40 px.
pub mod space {
    pub const SPACE_0: f32 = 0.0;
    pub const SPACE_1: f32 = 4.0;
    pub const SPACE_2: f32 = 8.0;
    pub const SPACE_3: f32 = 12.0;
    pub const SPACE_4: f32 = 16.0;
    pub const SPACE_5: f32 = 20.0;
    pub const SPACE_6: f32 = 24.0;
    pub const SPACE_8: f32 = 32.0;
    pub const SPACE_10: f32 = 40.0;
}

// ---- bundled fonts ---------------------------------------------------------

// Inter (interface text) and JetBrains Mono (numbers and paths), both SIL OFL
// 1.1. The licence files sit next to the fonts.
pub const FONT_REGULAR: &[u8] = include_bytes!("../assets/fonts/Inter-Regular.ttf");
pub const FONT_MEDIUM: &[u8] = include_bytes!("../assets/fonts/Inter-Medium.ttf");
pub const FONT_SEMIBOLD: &[u8] = include_bytes!("../assets/fonts/Inter-SemiBold.ttf");
pub const FONT_BOLD: &[u8] = include_bytes!("../assets/fonts/Inter-Bold.ttf");
pub const FONT_MONO_REGULAR: &[u8] = include_bytes!("../assets/fonts/JetBrainsMono-Regular.ttf");
pub const FONT_MONO_MEDIUM: &[u8] = include_bytes!("../assets/fonts/JetBrainsMono-Medium.ttf");
pub const FONT_FAMILY: &str = "Inter";
pub const FONT_FAMILY_SEMIBOLD: &str = "Inter SemiBold";
pub const FONT_MONO_FAMILY: &str = "JetBrains Mono";
pub const FONT_MONO_PATH: &str = "assets/fonts/JetBrainsMono-Regular.ttf";

const MEDIUM_FAMILY: &str = "inter-medium";
const SEMIBOLD_FAMILY: &str = "inter-semibold";
const BOLD_FAMILY: &str = "inter-bold";
const READOUT_FAMILY: &str = "jetbrains-readout";

/// Install the bundled fonts. Returns false and leaves the system font in place
/// when the bundled bytes are not fonts.
pub fn install_fonts(ctx: &egui::Context) -> bool {
    // A character that no installed font can draw must draw an empty box, not
    // stop the program. The bundled fonts have no emoji, and a headless Linux
    // runner has no system emoji font, so a glyph that Windows draws from
    // Segoe UI Emoji would otherwise abort every test that lays out that text.
    ctx.set_missing_glyph_policy(egui::MissingGlyphPolicy::Tofu);
    for bytes in [
        FONT_REGULAR,
        FONT_MEDIUM,
        FONT_SEMIBOLD,
        FONT_BOLD,
        FONT_MONO_REGULAR,
        FONT_MONO_MEDIUM,
    ] {
        if !looks_like_font(bytes) {
            return false;
        }
    }
    let mut fonts = egui::FontDefinitions::default();
    let mut insert = |name: &str, bytes: &'static [u8]| {
        fonts.font_data.insert(
            name.to_owned(),
            Arc::new(egui::FontData::from_static(bytes)),
        );
    };
    insert("inter", FONT_REGULAR);
    insert("inter-medium-font", FONT_MEDIUM);
    insert("inter-semibold-font", FONT_SEMIBOLD);
    insert("inter-bold-font", FONT_BOLD);
    insert("jbmono", FONT_MONO_REGULAR);
    insert("jbmono-medium", FONT_MONO_MEDIUM);

    let proportional = fonts
        .families
        .entry(egui::FontFamily::Proportional)
        .or_default();
    proportional.insert(0, "inter".to_owned());
    proportional.push("jbmono".to_owned());

    let families = [
        (
            MEDIUM_FAMILY,
            vec![
                "inter-medium-font".to_owned(),
                "inter".to_owned(),
                "jbmono".to_owned(),
            ],
        ),
        (
            SEMIBOLD_FAMILY,
            vec![
                "inter-semibold-font".to_owned(),
                "inter".to_owned(),
                "jbmono".to_owned(),
            ],
        ),
        (
            BOLD_FAMILY,
            vec![
                "inter-bold-font".to_owned(),
                "inter".to_owned(),
                "jbmono".to_owned(),
            ],
        ),
        (
            READOUT_FAMILY,
            vec![
                "jbmono-medium".to_owned(),
                "jbmono".to_owned(),
                "inter".to_owned(),
            ],
        ),
    ];
    for (name, list) in families {
        fonts
            .families
            .insert(egui::FontFamily::Name(name.into()), list);
    }
    fonts.families.insert(
        egui::FontFamily::Monospace,
        vec![
            "jbmono".to_owned(),
            "jbmono-medium".to_owned(),
            "inter".to_owned(),
        ],
    );
    ctx.set_fonts(fonts);
    true
}

fn looks_like_font(bytes: &[u8]) -> bool {
    bytes.len() > 4
        && (bytes.starts_with(&[0, 1, 0, 0])
            || bytes.starts_with(b"OTTO")
            || bytes.starts_with(b"true")
            || bytes.starts_with(b"ttcf"))
}

// ---- type scale ------------------------------------------------------------

/// Dense workstation scale: panel titles 12, body 12, labels and captions 11.
/// No interface text goes below 11 px.
pub const FONT_DISPLAY: f32 = 24.0;
pub const FONT_TITLE: f32 = 12.0;
pub const FONT_HEADING: f32 = 12.0;
pub const FONT_BODY: f32 = 12.0;
pub const FONT_SMALL: f32 = 11.0;
pub const FONT_CAPTION: f32 = 11.0;
pub const FONT_MONO: f32 = 11.0;
pub const FONT_CAPTION_LINE: f32 = 16.0;

pub fn regular(size: f32) -> egui::FontId {
    egui::FontId::new(size, egui::FontFamily::Proportional)
}

pub fn medium(size: f32) -> egui::FontId {
    egui::FontId::new(size, egui::FontFamily::Name(MEDIUM_FAMILY.into()))
}

/// The semibold family, for callers that build their own `FontId`.
pub fn semibold() -> egui::FontFamily {
    egui::FontFamily::Name(SEMIBOLD_FAMILY.into())
}

pub fn semibold_at(size: f32) -> egui::FontId {
    egui::FontId::new(size, semibold())
}

pub fn bold(size: f32) -> egui::FontId {
    egui::FontId::new(size, egui::FontFamily::Name(BOLD_FAMILY.into()))
}

/// Numeric readout face (tabular figures).
pub fn mono(size: f32) -> egui::FontId {
    egui::FontId::new(size, egui::FontFamily::Name(READOUT_FAMILY.into()))
}

// ---- helpers ---------------------------------------------------------------

/// Linear mix of two colours, used for control state layers and overlays.
pub fn mix(a: egui::Color32, b: egui::Color32, t: f32) -> egui::Color32 {
    let t = t.clamp(0.0, 1.0);
    let blend = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    egui::Color32::from_rgba_unmultiplied(
        blend(a.r(), b.r()),
        blend(a.g(), b.g()),
        blend(a.b(), b.b()),
        blend(a.a(), b.a()),
    )
}

/// The same token colour with a new alpha, for viewport overlays and plates.
pub fn with_alpha(color: egui::Color32, alpha: u8) -> egui::Color32 {
    egui::Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha)
}

/// Texture tint that leaves an image unchanged.
pub const IMAGE_TINT: egui::Color32 = egui::Color32::WHITE;

/// Apply the skin to every style. Call again when the theme changes.
pub fn apply(ctx: &egui::Context, theme: &Theme) {
    let dark = theme.mode.is_dark();
    ctx.set_theme(if dark {
        egui::ThemePreference::Dark
    } else {
        egui::ThemePreference::Light
    });
    let p = &theme.palette;
    ember_tokens::apply_ember_style(ctx, dark);

    let mut v = if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    v.dark_mode = dark;
    v.override_text_color = Some(p.text_primary);
    v.panel_fill = p.bg_surface;
    v.window_fill = p.bg_overlay;
    v.faint_bg_color = p.bg_raised;
    v.extreme_bg_color = p.bg_sunken;
    v.text_edit_bg_color = Some(p.bg_sunken);
    v.selection.bg_fill = p.selection;
    v.selection.stroke = egui::Stroke::new(1.0, p.accent_default);
    v.hyperlink_color = p.accent_default;
    v.warn_fg_color = p.status_warning_text;
    v.error_fg_color = p.status_down_text;
    v.window_shadow = egui::epaint::Shadow {
        offset: [0, 8],
        blur: 28,
        spread: 0,
        color: egui::Color32::from_black_alpha(120),
    };
    v.popup_shadow = egui::epaint::Shadow {
        offset: [0, 8],
        blur: 28,
        spread: 0,
        color: egui::Color32::from_black_alpha(120),
    };
    v.window_stroke = egui::Stroke::new(1.0, p.border_strong);
    v.window_corner_radius = egui::CornerRadius::same(metrics::RADIUS_LG);
    v.menu_corner_radius = egui::CornerRadius::same(metrics::RADIUS_MD);
    v.slider_trailing_fill = true;
    v.handle_shape = egui::style::HandleShape::Circle;
    v.text_cursor.stroke = egui::Stroke::new(1.0, p.focus);
    v.weak_text_color = Some(p.text_muted);
    v.button_frame = true;
    v.collapsing_header_frame = false;
    v.indent_has_left_vline = false;
    // egui fades disabled widgets instead of using a separate visual.
    v.disabled_alpha = 0.5;
    v.widgets.noninteractive = widget(
        p.bg_surface,
        p.bg_surface,
        p.border_subtle,
        p.text_secondary,
    );
    v.widgets.inactive = widget(p.bg_raised, p.bg_raised, p.border_strong, p.text_primary);
    v.widgets.hovered = widget(p.bg_hover, p.bg_hover, p.border_strong, p.text_primary);
    v.widgets.active = widget(p.pressed, p.pressed, p.accent_default, p.text_primary);
    v.widgets.open = widget(p.bg_overlay, p.bg_overlay, p.border_subtle, p.text_primary);

    let text_styles = text_styles(theme);
    ctx.all_styles_mut(|style| {
        style.visuals = v.clone();
        style.text_styles = text_styles.clone();
        style.spacing.item_spacing = egui::vec2(6.0, 4.0);
        style.spacing.button_padding = egui::vec2(8.0, 3.0);
        style.spacing.interact_size = egui::vec2(metrics::TARGET_MIN, metrics::TARGET_MIN);
        style.spacing.combo_width = 144.0;
        style.spacing.slider_width = 120.0;
        style.spacing.slider_rail_height = theme.controls.slider_track;
        style.spacing.text_edit_width = 200.0;
        style.spacing.indent = 14.0;
        style.spacing.icon_width = 16.0;
        style.spacing.icon_width_inner = 8.0;
        style.spacing.icon_spacing = 8.0;
        style.spacing.window_margin = egui::Margin::same(metrics::SPACE_4 as i8);
        style.spacing.menu_margin = egui::Margin::same(6);
        style.animation_time = theme.controls.hover_fade;
    });
}

fn widget(
    bg_fill: egui::Color32,
    weak_bg_fill: egui::Color32,
    border: egui::Color32,
    text: egui::Color32,
) -> egui::style::WidgetVisuals {
    egui::style::WidgetVisuals {
        bg_fill,
        weak_bg_fill,
        bg_stroke: egui::Stroke::new(1.0, border),
        corner_radius: egui::CornerRadius::same(metrics::RADIUS_SM),
        fg_stroke: egui::Stroke::new(1.0, text),
        expansion: 0.0,
    }
}

fn text_styles(theme: &Theme) -> BTreeMap<egui::TextStyle, egui::FontId> {
    let mut styles = BTreeMap::new();
    styles.insert(egui::TextStyle::Small, regular(theme.type_scale.label));
    styles.insert(egui::TextStyle::Body, regular(theme.type_scale.body));
    styles.insert(egui::TextStyle::Button, medium(theme.type_scale.body));
    styles.insert(
        egui::TextStyle::Heading,
        semibold_at(theme.type_scale.header),
    );
    styles.insert(egui::TextStyle::Monospace, mono(FONT_MONO));
    styles.insert(
        egui::TextStyle::Name("title".into()),
        semibold_at(theme.type_scale.title),
    );
    styles.insert(
        egui::TextStyle::Name("label".into()),
        regular(theme.type_scale.label),
    );
    styles
}

/// Store the active theme for the small helpers below.
pub fn set_current(ctx: &egui::Context, theme: Theme) {
    ctx.data_mut(|data| data.insert_temp(egui::Id::unique("grove_theme"), theme));
}

pub fn current(ui: &egui::Ui) -> Theme {
    ui.ctx()
        .data(|data| data.get_temp::<Theme>(egui::Id::unique("grove_theme")))
        .unwrap_or_else(Theme::dark)
}

// ---- saved theme choice ----------------------------------------------------

/// The settings file in the user's config folder.
pub fn settings_path() -> PathBuf {
    if let Some(appdata) = std::env::var_os("APPDATA").filter(|value| !value.is_empty()) {
        return PathBuf::from(appdata).join("Grove").join("settings.json");
    }
    if let Some(config) = std::env::var_os("XDG_CONFIG_HOME").filter(|value| !value.is_empty()) {
        return PathBuf::from(config).join("grove").join("settings.json");
    }
    if let Some(home) = std::env::var_os("HOME").filter(|value| !value.is_empty()) {
        return PathBuf::from(home)
            .join(".config")
            .join("grove")
            .join("settings.json");
    }
    PathBuf::from("grove_settings.json")
}

#[derive(serde::Serialize, serde::Deserialize)]
struct SavedSettings {
    theme: Option<String>,
}

/// Read a saved theme choice. A missing or invalid file returns `None`, so the
/// caller keeps the dark default.
pub fn load_saved_mode(path: &Path) -> Option<ThemeMode> {
    let text = std::fs::read_to_string(path).ok()?;
    let saved: SavedSettings = serde_json::from_str(&text).ok()?;
    match saved.theme?.to_ascii_lowercase().as_str() {
        "light" => Some(ThemeMode::Light),
        "dark" => Some(ThemeMode::Dark),
        _ => None,
    }
}

/// Write the theme choice to `path`, so the next start uses it.
pub fn save_mode_to(path: &Path, mode: ThemeMode) -> Result<(), String> {
    if let Some(parent) = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        std::fs::create_dir_all(parent)
            .map_err(|error| format!("Cannot create {}: {error}", parent.display()))?;
    }
    let saved = SavedSettings {
        theme: Some(mode.label().to_ascii_lowercase()),
    };
    let text = serde_json::to_string_pretty(&saved)
        .map_err(|error| format!("Cannot encode the settings: {error}"))?;
    std::fs::write(path, text).map_err(|error| format!("Cannot write {}: {error}", path.display()))
}

#[cfg(not(target_arch = "wasm32"))]
pub fn load_saved_mode_or_dark() -> ThemeMode {
    load_saved_mode(&settings_path()).unwrap_or_default()
}

/// The browser keeps the dark default and does not write local settings.
#[cfg(target_arch = "wasm32")]
pub fn load_saved_mode_or_dark() -> ThemeMode {
    ThemeMode::default()
}

#[cfg(not(target_arch = "wasm32"))]
pub fn save_mode(mode: ThemeMode) {
    let _ = save_mode_to(&settings_path(), mode);
}

#[cfg(target_arch = "wasm32")]
pub fn save_mode(_mode: ThemeMode) {}

// ---- chrome helpers --------------------------------------------------------

/// A panel header: 12 px semibold, main text colour, 1 px divider under it.
pub fn section_header(ui: &mut egui::Ui, text: &str) {
    let theme = current(ui);
    ui.add_space(metrics::SPACE_1);
    ui.label(
        egui::RichText::new(text)
            .font(semibold_at(theme.type_scale.header))
            .color(theme.palette.text_primary),
    );
    ui.add_space(metrics::SPACE_1);
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), theme.controls.divider),
        egui::Sense::hover(),
    );
    ui.painter()
        .rect_filled(rect, 0.0, theme.palette.border_subtle);
    ui.add_space(metrics::SPACE_2);
}

/// A slider with a 4 px track, accent fill, 10 px thumb and a fixed-width value.
pub fn slider_f32(
    ui: &mut egui::Ui,
    value: &mut f32,
    range: RangeInclusive<f32>,
    label: &str,
    suffix: &str,
    decimals: usize,
) -> egui::Response {
    let theme = current(ui);
    let (min, max) = (*range.start(), *range.end());
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let response = ui
            .scope(|ui| {
                let mut style = (**ui.style()).clone();
                let hidden = theme.palette.bg_surface;
                for visuals in [
                    &mut style.visuals.widgets.inactive,
                    &mut style.visuals.widgets.hovered,
                    &mut style.visuals.widgets.active,
                    &mut style.visuals.widgets.open,
                ] {
                    visuals.bg_fill = hidden;
                    visuals.fg_stroke = egui::Stroke::NONE;
                    visuals.bg_stroke = egui::Stroke::NONE;
                }
                style.visuals.selection.bg_fill = hidden;
                ui.set_style(style);
                ui.add(egui::Slider::new(value, range.clone()).show_value(false))
            })
            .inner;
        let rect = response.rect;
        let track = egui::Rect::from_center_size(
            rect.center(),
            egui::vec2(
                (rect.width() - theme.controls.slider_handle).max(0.0),
                theme.controls.slider_track,
            ),
        );
        let t = if (max - min).abs() > f32::EPSILON {
            ((*value - min) / (max - min)).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let x = egui::lerp(track.left()..=track.right(), t);
        let painter = ui.painter();
        painter.rect_filled(track, 2.0, theme.palette.border_strong);
        let fill =
            egui::Rect::from_min_max(track.min, egui::pos2(x.max(track.left()), track.max.y));
        painter.rect_filled(fill, 2.0, theme.palette.accent_default);
        painter.circle(
            egui::pos2(x, rect.center().y),
            theme.controls.slider_handle / 2.0,
            theme.palette.bg_surface,
            egui::Stroke::new(theme.controls.border, theme.palette.accent_default),
        );
        // The value is painted in a column of fixed width. A label here would
        // widen its row when a longer number appears, and the name beside it
        // would jump; painting keeps the name still at every value.
        let number = format!("{:.decimals$}{suffix}", *value);
        let (value_rect, _) = ui.allocate_exact_size(
            egui::vec2(theme.controls.value_width, theme.spacing.row_dense),
            egui::Sense::hover(),
        );
        ui.painter().text(
            value_rect.left_center(),
            egui::Align2::LEFT_CENTER,
            number,
            mono(FONT_CAPTION),
            theme.palette.text_secondary,
        );
        ui.label(
            egui::RichText::new(label)
                .size(theme.type_scale.body)
                .color(theme.palette.text_primary),
        );
        response
    })
    .inner
}

pub fn slider_u32(
    ui: &mut egui::Ui,
    value: &mut u32,
    range: RangeInclusive<u32>,
    label: &str,
    suffix: &str,
) -> egui::Response {
    let start = *range.start();
    let end = *range.end();
    let mut temp = *value as f32;
    let response = slider_f32(ui, &mut temp, start as f32..=end as f32, label, suffix, 0);
    *value = (temp.round() as u32).clamp(start, end);
    response
}

/// A compact Ember text field: sunken fill, strong border, 4 px radius.
pub fn text_field(ui: &mut egui::Ui, text: &mut String, width: f32, hint: &str) -> egui::Response {
    let theme = current(ui);
    let frame = egui::Frame::new()
        .fill(theme.palette.bg_sunken)
        .stroke(egui::Stroke::new(
            theme.controls.border,
            theme.palette.border_strong,
        ))
        .corner_radius(egui::CornerRadius::same(SHAPE_S))
        .inner_margin(egui::Margin::symmetric(6, 2));
    ui.add_sized(
        [width, theme.controls.field_height],
        egui::TextEdit::singleline(text)
            .frame(frame)
            .hint_text(hint)
            .font(regular(FONT_SMALL))
            .desired_width(f32::INFINITY),
    )
}

/// A secondary button: raised fill, 1 px strong border, dense 22 px tall.
pub fn button(ui: &mut egui::Ui, text: &str, width: f32) -> egui::Response {
    let theme = current(ui);
    ui.add_sized(
        [width, theme.controls.secondary_height],
        egui::Button::new(text),
    )
}

/// The one primary action in an area: accent fill, accent text, 22 px tall.
pub fn primary_button(ui: &mut egui::Ui, text: &str, width: f32) -> egui::Response {
    let theme = current(ui);
    ui.scope(|ui| {
        let mut style = (**ui.style()).clone();
        let widgets = &mut style.visuals.widgets;
        widgets.inactive.weak_bg_fill = theme.palette.accent_default;
        widgets.inactive.bg_fill = theme.palette.accent_default;
        widgets.hovered.weak_bg_fill = theme.accent_hover();
        widgets.hovered.bg_fill = theme.accent_hover();
        widgets.active.weak_bg_fill = theme.accent_pressed();
        widgets.active.bg_fill = theme.accent_pressed();
        widgets.open.weak_bg_fill = theme.accent_pressed();
        widgets.open.bg_fill = theme.accent_pressed();
        for visuals in [
            &mut widgets.inactive,
            &mut widgets.hovered,
            &mut widgets.active,
            &mut widgets.open,
        ] {
            visuals.bg_stroke =
                egui::Stroke::new(theme.controls.border, theme.palette.accent_default);
            visuals.fg_stroke = egui::Stroke::new(theme.controls.border, theme.palette.accent_text);
        }
        ui.set_style(style);
        ui.add_sized(
            [width, theme.controls.primary_height],
            egui::Button::new(egui::RichText::new(text).color(theme.palette.accent_text)),
        )
    })
    .inner
}

/// A preset button. The selected one uses the accent-faint state.
pub fn preset_button(ui: &mut egui::Ui, text: &str, selected: bool, width: f32) -> egui::Response {
    let theme = current(ui);
    let mut button = egui::Button::new(egui::RichText::new(text).color(theme.palette.text_primary));
    if selected {
        button = button
            .fill(theme.palette.accent_faint)
            .stroke(egui::Stroke::new(
                theme.controls.border,
                theme.palette.accent_default,
            ));
    }
    ui.add_sized([width, theme.controls.secondary_height], button)
}

/// A shorter preset button for the compact Season and Growth rows. It has the
/// same selected state as `preset_button` but a smaller label and height.
pub fn compact_button(ui: &mut egui::Ui, text: &str, selected: bool, width: f32) -> egui::Response {
    let theme = current(ui);
    let mut button = egui::Button::new(
        egui::RichText::new(text)
            .size(10.5)
            .color(theme.palette.text_primary),
    );
    if selected {
        button = button
            .fill(theme.palette.accent_faint)
            .stroke(egui::Stroke::new(
                theme.controls.border,
                theme.palette.accent_default,
            ));
    }
    ui.add_sized([width, 21.0], button)
}

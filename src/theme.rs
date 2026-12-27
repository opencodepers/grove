//! Grove's theme: a thin adapter over the shared `opencodepers-ui` design
//! system crate, pinned at tag `v0.2.0`.
//!
//! The kit owns the palette, type, spacing, component metrics and widgets.
//! Grove selects the **GROVE** accent with the **Dense** density (the dense
//! workstation scale the SpeedTree-style layout uses), adds a few compatibility
//! names for the existing drawing code, and keeps the runtime theme switch and
//! the saved-theme setting.

use eframe::egui;
use opencodepers_ui::{Density, GROVE, Mode, Theme as KitTheme, ThemeExt as _};
use std::collections::BTreeMap;
use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};

/// The density Grove uses from the shared kit. Dense gives 22 px controls,
/// 3 px gaps and 7 px padding, which is the scale the SpeedTree-style layout
/// was designed for.
pub const DENSITY: Density = Density::Dense;

/// Grove's accent in the shared kit.
pub const ACCENT: opencodepers_ui::Accent = GROVE;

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

    pub fn to_kit(self) -> Mode {
        match self {
            Self::Light => Mode::Light,
            Self::Dark => Mode::Dark,
        }
    }

    pub fn from_kit(mode: Mode) -> Self {
        match mode {
            Mode::Light => Self::Light,
            Mode::Dark => Self::Dark,
        }
    }
}

/// The kit palette under Grove's existing field names. Existing drawing code
/// reads these names; every value comes from the kit's `GROVE` palette, with
/// the status warning/info colours kept as small Grove extras because the kit
/// has no warning or info roles.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    pub bg_canvas: egui::Color32,
    pub bg_surface: egui::Color32,
    pub bg_raised: egui::Color32,
    pub bg_overlay: egui::Color32,
    pub bg_sunken: egui::Color32,
    pub bg_hover: egui::Color32,
    pub border_subtle: egui::Color32,
    pub border_strong: egui::Color32,
    pub text_primary: egui::Color32,
    pub text_secondary: egui::Color32,
    pub text_muted: egui::Color32,
    pub text_disabled: egui::Color32,
    pub accent_default: egui::Color32,
    pub accent_text: egui::Color32,
    pub accent_faint: egui::Color32,
    pub status_up_text: egui::Color32,
    pub status_up_faint: egui::Color32,
    pub status_down_text: egui::Color32,
    pub status_down_faint: egui::Color32,
    pub status_warning_text: egui::Color32,
    pub status_warning_faint: egui::Color32,
    pub status_info_text: egui::Color32,
    pub status_info_faint: egui::Color32,
    pub focus: egui::Color32,
    pub selection: egui::Color32,
    pub pressed: egui::Color32,
}

fn rgb(hex: u32) -> egui::Color32 {
    egui::Color32::from_rgb(
        ((hex >> 16) & 0xFF) as u8,
        ((hex >> 8) & 0xFF) as u8,
        (hex & 0xFF) as u8,
    )
}

impl Palette {
    pub fn from_kit(p: &opencodepers_ui::Palette, mode: Mode) -> Self {
        let (warning_text, info_text) = match mode {
            Mode::Dark => (rgb(0xEBC788), rgb(0x94C8FF)),
            Mode::Light => (rgb(0x754E06), rgb(0x1473E6)),
        };
        let danger_text = p.danger_text();
        Self {
            bg_canvas: p.canvas,
            bg_surface: p.surface,
            bg_raised: p.control,
            bg_overlay: p.overlay,
            bg_sunken: p.well,
            bg_hover: p.control_hover,
            border_subtle: p.border,
            border_strong: p.border_strong,
            text_primary: p.text,
            text_secondary: p.text_muted,
            text_muted: p.text_faint,
            text_disabled: p.text_faint,
            accent_default: p.accent,
            accent_text: p.on_accent,
            accent_faint: p.accent_soft,
            status_up_text: p.accent_text,
            status_up_faint: p.accent_soft,
            status_down_text: danger_text,
            status_down_faint: mix(p.surface, danger_text, 0.22),
            status_warning_text: warning_text,
            status_warning_faint: mix(p.surface, warning_text, 0.22),
            status_info_text: info_text,
            status_info_faint: mix(p.surface, info_text, 0.22),
            focus: p.accent_text,
            selection: p.accent_soft,
            pressed: p.control_active,
        }
    }
}

/// Type sizes in points. The dense workstation scale: no interface text goes
/// below 11 px.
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

/// Spacing, radius and row tokens, aligned to the kit's Dense scale.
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
            grid: 4.0,
            space_1: 4.0,
            space_2: 8.0,
            space_3: 12.0,
            space_4: 16.0,
            space_5: 20.0,
            space_6: 24.0,
            space_8: 32.0,
            space_10: 40.0,
            radius_xs: 2.0,
            radius_sm: 4.0,
            radius_md: 6.0,
            radius_lg: 8.0,
            row_dense: 20.0,
            row_comfortable: 24.0,
            control_dense: 22.0,
            target_min: 22.0,
        }
    }
}

/// Control sizes and line widths, kept for Grove's hand-drawn canvas pieces.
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
            primary_height: 22.0,
            secondary_height: 22.0,
            field_height: 22.0,
            slider_track: 4.0,
            slider_handle: 11.0,
            value_width: 52.0,
            border: 1.0,
            divider: 1.0,
            hover_fade: 0.14,
        }
    }
}

/// One complete skin, backed by the installed kit theme.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Theme {
    pub mode: ThemeMode,
    pub palette: Palette,
    pub type_scale: TypeScale,
    pub spacing: Spacing,
    pub controls: Controls,
    /// The exact theme handed to `opencodepers_ui::install`.
    pub kit: KitTheme,
}

impl Theme {
    pub fn light() -> Self {
        Self::for_mode(ThemeMode::Light)
    }

    pub fn dark() -> Self {
        Self::for_mode(ThemeMode::Dark)
    }

    pub fn for_mode(mode: ThemeMode) -> Self {
        let mut kit = KitTheme::new(ACCENT, mode.to_kit(), DENSITY);
        // Keep Grove's dense type scale (12 px body, 11 px labels); the
        // geometry stays the kit's Dense metrics.
        kit.metrics.font = FONT_BODY;
        kit.metrics.font_small = FONT_SMALL;
        Self {
            mode,
            palette: Palette::from_kit(&kit.palette, kit.mode),
            type_scale: TypeScale::default(),
            spacing: Spacing::default(),
            controls: Controls::default(),
            kit,
        }
    }

    pub fn for_kit(kit: KitTheme) -> Self {
        let mode = ThemeMode::from_kit(kit.mode);
        Self {
            mode,
            palette: Palette::from_kit(&kit.palette, kit.mode),
            type_scale: TypeScale::default(),
            spacing: Spacing::default(),
            controls: Controls::default(),
            kit,
        }
    }

    /// Hover shade of a filled accent control.
    pub fn accent_hover(&self) -> egui::Color32 {
        self.kit.palette.accent_hover
    }

    /// Pressed shade of a filled accent control.
    pub fn accent_pressed(&self) -> egui::Color32 {
        self.kit.palette.accent_active
    }
}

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

// ---- shape tokens ----------------------------------------------------------

/// Radii matching the kit's `radius` module (control 4 px, overlay 4 px),
/// with the larger radii Grove's graph and panel chrome use.
pub const SHAPE_XS: u8 = 2;
pub const SHAPE_S: u8 = 4;
pub const SHAPE_M: u8 = 6;
pub const SHAPE_XL: u8 = 8;

/// Space scale: 0, 4, 8, 12, 16, 20, 24, 32, 40 px.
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

// ---- fonts -----------------------------------------------------------------

/// Font families installed by the kit (`opencodepers_ui::fonts`):
/// Source Sans 3 for interface text and Source Code Pro for numbers and paths.
pub const FONT_FAMILY: &str = "Source Sans 3";
pub const FONT_FAMILY_SEMIBOLD: &str = "Source Sans 3 SemiBold";
pub const FONT_MONO_FAMILY: &str = "Source Code Pro";

const SEMIBOLD_FAMILY: &str = "ocp-semibold";

/// Install the kit's bundled fonts (and the missing-glyph policy so a glyph no
/// font can draw becomes a box instead of an abort in headless tests).
pub fn install_fonts(ctx: &egui::Context) -> bool {
    ctx.set_missing_glyph_policy(egui::MissingGlyphPolicy::Tofu);
    opencodepers_ui::fonts::install(ctx);
    true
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
    opencodepers_ui::fonts::regular(size)
}

pub fn medium(size: f32) -> egui::FontId {
    opencodepers_ui::fonts::medium(size)
}

/// The semibold family, for callers that build their own `FontId`.
pub fn semibold() -> egui::FontFamily {
    egui::FontFamily::Name(SEMIBOLD_FAMILY.into())
}

pub fn semibold_at(size: f32) -> egui::FontId {
    opencodepers_ui::fonts::semibold(size)
}

pub fn bold(size: f32) -> egui::FontId {
    opencodepers_ui::fonts::semibold(size)
}

/// Numeric readout face (tabular figures).
pub fn mono(size: f32) -> egui::FontId {
    opencodepers_ui::fonts::mono(size)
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

/// Apply the kit theme to every style. Call again when the theme changes.
pub fn apply(ctx: &egui::Context, theme: &Theme) {
    // The kit installs its own fonts, stores the theme for every kit component
    // and applies its palette, density spacing, visuals and scroll bars.
    opencodepers_ui::install(ctx, &theme.kit);
    set_current(ctx, *theme);

    let theme = *theme;
    ctx.all_styles_mut(|style| {
        // Grove extras the kit leaves to the host app: plain egui labels and
        // hand-drawn text use the explicit palette colour.
        style.visuals.override_text_color = Some(theme.palette.text_primary);
        style.visuals.weak_text_color = Some(theme.palette.text_muted);
        style.visuals.warn_fg_color = theme.palette.status_warning_text;
        style.visuals.error_fg_color = theme.palette.status_down_text;
        style.visuals.slider_trailing_fill = true;
        style.visuals.disabled_alpha = 0.5;
        style.visuals.window_shadow = egui::epaint::Shadow {
            offset: [0, 8],
            blur: 28,
            spread: 0,
            color: egui::Color32::from_black_alpha(120),
        };
        style.visuals.popup_shadow = style.visuals.window_shadow;
        style.spacing.combo_width = 144.0;
        style.spacing.slider_width = 120.0;
        style.spacing.text_edit_width = 200.0;
        style.spacing.indent = 14.0;
        style.spacing.icon_width = 16.0;
        style.spacing.icon_width_inner = 8.0;
        style.spacing.icon_spacing = 8.0;
        style.spacing.menu_margin = egui::Margin::same(6);
        style.text_styles = text_styles(&theme);
    });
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

/// Store the active Grove theme adapter for the helpers below. `apply` does
/// this too.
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

/// A plain panel header: 12 px semibold, main text colour and a 1 px divider.
/// The kit's `SectionHeader` is a boxed collapsible container, not this plain
/// in-panel heading, so Grove keeps this small helper.
pub fn section_header(ui: &mut egui::Ui, text: &str) {
    let theme = current(ui);
    ui.add_space(space::SPACE_1);
    ui.label(
        egui::RichText::new(text)
            .font(semibold_at(theme.type_scale.header))
            .color(theme.palette.text_primary),
    );
    ui.add_space(space::SPACE_1);
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), theme.controls.divider),
        egui::Sense::hover(),
    );
    ui.painter()
        .rect_filled(rect, 0.0, theme.palette.border_subtle);
    ui.add_space(space::SPACE_2);
}

/// A row with the kit Slider and Grove's name beside it. The kit's value field
/// shows the value inside its fill bar; keeping the name in the same row keeps
/// the existing SpeedTree layout and the label still at every value.
pub fn slider_f32(
    ui: &mut egui::Ui,
    value: &mut f32,
    range: RangeInclusive<f32>,
    label: &str,
    suffix: &str,
    decimals: usize,
) -> egui::Response {
    let theme = current(ui);
    let (min, max) = (*range.start() as f64, *range.end() as f64);
    let mut temp = (*value as f64).clamp(min, max);
    let response = ui
        .horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let response = ui.add(
                opencodepers_ui::Slider::new(&mut temp, min..=max)
                    .width(96.0)
                    .decimals(decimals)
                    .unit(suffix),
            );
            ui.label(
                egui::RichText::new(label)
                    .size(theme.type_scale.body)
                    .color(theme.palette.text_primary),
            );
            response
        })
        .inner;
    *value = temp as f32;
    response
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

/// A compact text field using the kit's `TextInput`.
pub fn text_field(ui: &mut egui::Ui, text: &mut String, width: f32, hint: &str) -> egui::Response {
    ui.add(
        opencodepers_ui::TextInput::new(text)
            .hint(hint)
            .width(width.max(1.0)),
    )
}

fn add_kit_button(
    ui: &mut egui::Ui,
    button: opencodepers_ui::Button<'_>,
    width: f32,
) -> egui::Response {
    let height = ui.theme().metrics.control;
    if width <= 0.0 {
        return ui.add(button);
    }
    ui.allocate_ui_with_layout(
        egui::vec2(width, height),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.set_min_width(width);
            ui.add(button.full_width())
        },
    )
    .inner
}

/// A secondary button using the kit's `Button` in its Secondary variant.
pub fn button(ui: &mut egui::Ui, text: &str, width: f32) -> egui::Response {
    add_kit_button(ui, opencodepers_ui::Button::new(text), width)
}

/// The one primary action in an area: the kit's Primary button in GROVE.
pub fn primary_button(ui: &mut egui::Ui, text: &str, width: f32) -> egui::Response {
    add_kit_button(ui, opencodepers_ui::Button::primary(text), width)
}

/// A preset button. The selected one uses the kit's Primary fill so the accent
/// is visible; unselected ones use the kit's subtle state.
pub fn preset_button(ui: &mut egui::Ui, text: &str, selected: bool, width: f32) -> egui::Response {
    let button = if selected {
        opencodepers_ui::Button::primary(text)
    } else {
        opencodepers_ui::Button::subtle(text)
    };
    add_kit_button(ui, button, width)
}

/// A shorter preset button for the compact Season and Growth rows. It shares
/// the kit's selected and rest states with `preset_button`.
pub fn compact_button(ui: &mut egui::Ui, text: &str, selected: bool, width: f32) -> egui::Response {
    let button = if selected {
        opencodepers_ui::Button::primary(text)
    } else {
        opencodepers_ui::Button::subtle(text)
    };
    add_kit_button(ui, button, width)
}

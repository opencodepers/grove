//! Grove's theme: a thin application adapter over the three-tier token system
//! in [`crate::ui::tokens`].
//!
//! The tokens own every colour, dimension and motion value. This module keeps
//! the names the rest of Grove was written against (`Palette`, `TypeScale`,
//! `Spacing`, `Controls`, the `Theme` struct and the drawing helpers), maps
//! them onto the semantic tokens, and keeps the runtime theme switch and the
//! saved-theme setting.
//!
//! The shared `opencodepers-ui` crate is still the source of the **GROVE**
//! accent identity and of the `Dense` density name, and its kit widgets stay
//! installed and fed from the tokens where they are still used. Grove's own
//! primitives read the tokens directly.

pub use crate::ui::tokens;
use crate::ui::tokens::{Density as TokenDensity, Mode as TokenMode};
use eframe::egui;
use opencodepers_ui::{Density, GROVE, Mode, Theme as KitTheme};
use std::collections::BTreeMap;
use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};

/// The density Grove uses from the shared kit. Dense gives 22 px controls
/// and 7 px padding, which is the scale the SpeedTree-style layout was
/// designed for.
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

    pub fn to_tokens(self) -> TokenMode {
        match self {
            Self::Light => TokenMode::Light,
            Self::Dark => TokenMode::Dark,
        }
    }
}

/// The token palette under Grove's existing field names. Existing drawing code
/// reads these names; every value is a Tier 2 semantic token.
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

impl Palette {
    /// Build the compatibility palette from the Tier 2 semantic tokens.
    pub fn from_tokens(theme: &tokens::Theme) -> Self {
        let s = &theme.semantic;
        let surface = &s.surface;
        let status = &s.status;
        Self {
            bg_canvas: surface.canvas,
            bg_surface: surface.panel,
            bg_raised: surface.raised,
            bg_overlay: surface.overlay,
            bg_sunken: surface.sunken,
            bg_hover: surface.hover,
            border_subtle: s.border.subtle,
            border_strong: s.border.strong,
            text_primary: s.ink.primary,
            text_secondary: s.ink.secondary,
            text_muted: s.ink.muted,
            text_disabled: s.ink.disabled,
            accent_default: status.accent.fill,
            accent_text: status.accent.on,
            accent_faint: status.accent.soft,
            status_up_text: status.accent.text,
            status_up_faint: status.accent.soft,
            status_down_text: status.danger.text,
            status_down_faint: status.danger.soft,
            status_warning_text: status.warning.text,
            status_warning_faint: status.warning.soft,
            status_info_text: status.info.text,
            status_info_faint: status.info.soft,
            focus: s.border.focus,
            selection: surface.selected,
            pressed: surface.press,
        }
    }
}

/// The shared kit's theme object, with its palette and metrics filled from the
/// tokens so any remaining kit widget draws in Grove's colours.
fn kit_from_tokens(theme: &tokens::Theme) -> KitTheme {
    let mode = match theme.mode {
        TokenMode::Light => Mode::Light,
        TokenMode::Dark => Mode::Dark,
    };
    let mut kit = KitTheme::new(GROVE, mode, DENSITY);
    let s = &theme.semantic;
    let st = &s.status;
    let p = &mut kit.palette;
    p.canvas = s.surface.canvas;
    p.surface = s.surface.panel;
    p.control = s.surface.raised;
    p.control_hover = s.surface.hover;
    p.control_active = s.surface.press;
    p.well = s.surface.sunken;
    p.overlay = s.surface.overlay;
    p.border = s.border.subtle;
    p.border_strong = s.border.strong;
    p.text = s.ink.primary;
    p.text_muted = s.ink.secondary;
    p.text_faint = s.ink.muted;
    p.accent = st.accent.fill;
    p.accent_hover = st.accent.hover;
    p.accent_active = st.accent.active;
    p.on_accent = st.accent.on;
    p.accent_soft = st.accent.soft;
    p.accent_text = st.accent.text;
    p.danger = st.danger.fill;
    p.danger_hover = st.danger.hover;
    p.danger_active = st.danger.active;
    p.on_danger = st.danger.on;
    // Keep Grove's dense type scale (12 px body, 11 px labels); the geometry
    // stays the kit's Dense metrics.
    kit.metrics.font = FONT_BODY;
    kit.metrics.font_small = FONT_SMALL;
    kit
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

/// Spacing, radius and row tokens, read from the token scale.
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

impl Spacing {
    fn from_tokens(theme: &tokens::Theme) -> Self {
        let r = &theme.core.radius;
        let d = &theme.semantic.density;
        Self {
            grid: 4.0,
            space_1: tokens::space::S2,
            space_2: tokens::space::S3,
            space_3: tokens::space::S4,
            space_4: tokens::space::S5,
            space_5: tokens::space::S6,
            space_6: tokens::space::S7,
            space_8: tokens::space::S8,
            space_10: tokens::space::S9,
            radius_xs: r.xs,
            radius_sm: r.sm,
            radius_md: r.md,
            radius_lg: r.lg,
            row_dense: d.dense.row_h,
            row_comfortable: d.comfortable.row_h,
            control_dense: d.dense.control_h,
            target_min: d.dense.control_h,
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

impl Controls {
    fn from_tokens(theme: &tokens::Theme) -> Self {
        let c = &theme.components;
        Self {
            primary_height: c.button.height,
            secondary_height: c.button.height,
            field_height: c.input.height,
            slider_track: c.slider.track_h,
            slider_handle: c.slider.thumb,
            value_width: c.slider.value_w,
            border: theme.core.border.thin,
            divider: theme.core.border.divider,
            hover_fade: theme.core.motion.base,
        }
    }
}

/// One complete skin, backed by the three-tier token theme.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Theme {
    pub mode: ThemeMode,
    pub palette: Palette,
    pub type_scale: TypeScale,
    pub spacing: Spacing,
    pub controls: Controls,
    /// The complete token theme (Tier 1 core, Tier 2 semantic, Tier 3
    /// components) this skin was derived from.
    pub tokens: tokens::Theme,
    /// The kit theme, synced from the tokens for any remaining kit widget.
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
        Self::from_tokens(tokens::Theme::for_mode(mode.to_tokens()), mode)
    }

    /// Build a skin from an explicit token theme (with its own mode and
    /// density).
    pub fn from_tokens(token_theme: tokens::Theme, mode: ThemeMode) -> Self {
        Self {
            mode,
            palette: Palette::from_tokens(&token_theme),
            type_scale: TypeScale::default(),
            spacing: Spacing::from_tokens(&token_theme),
            controls: Controls::from_tokens(&token_theme),
            kit: kit_from_tokens(&token_theme),
            tokens: token_theme,
        }
    }

    /// The active token theme, including the density tier.
    pub fn token_theme(&self) -> &tokens::Theme {
        &self.tokens
    }

    /// The active density (dense or comfortable).
    pub fn density(&self) -> TokenDensity {
        self.tokens.density
    }

    pub fn for_kit(kit: KitTheme) -> Self {
        let mode = ThemeMode::from_kit(kit.mode);
        let density = match kit.density {
            Density::Dense => TokenDensity::Dense,
            _ => TokenDensity::Comfortable,
        };
        let token_theme = tokens::Theme::with(mode.to_tokens(), density, kit.reduced_motion);
        let mut theme = Self::from_tokens(token_theme, mode);
        theme.kit = kit;
        theme
    }

    /// Hover shade of a filled accent control.
    pub fn accent_hover(&self) -> egui::Color32 {
        self.tokens.semantic.status.accent.hover
    }

    /// Pressed shade of a filled accent control.
    pub fn accent_pressed(&self) -> egui::Color32 {
        self.tokens.semantic.status.accent.active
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

/// Radii matching the token radius scale (control 4 px, overlay 6 px), with
/// the larger radii Grove's graph and panel chrome use.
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

/// Family names of Grove's bundled faces (see `crate::ui::typography`).
/// Source Sans 3 sets interface text, Inter (tabular numerals) sets numbers
/// and micro-UI, Source Code Pro sets paths and raw code.
pub const FONT_FAMILY: &str = crate::ui::typography::UI_FAMILY;
/// The semibold cut of the interface face.
pub const FONT_FAMILY_SEMIBOLD: &str = "Source Sans 3 SemiBold";
/// Inter, the numeric and data face (tabular numerals baked in).
pub const FONT_DATA_FAMILY: &str = crate::ui::typography::DATA_FAMILY;
pub const FONT_MONO_FAMILY: &str = crate::ui::typography::CODE_FAMILY;

/// Install Grove's bundled fonts (Source Sans 3, Inter, Source Code Pro) and
/// the missing-glyph policy so a glyph no font can draw becomes a box instead
/// of an abort in headless tests.
pub fn install_fonts(ctx: &egui::Context) -> bool {
    crate::ui::typography::install(ctx);
    true
}

// ---- type scale ------------------------------------------------------------

/// The dense workstation scale (see `TypeRole`): micro 10, caption 11, body 12,
/// body-strong 12, title 13, heading 16, display 24. No interface text is
/// smaller than 10 px.
pub const FONT_DISPLAY: f32 = 24.0;
pub const FONT_TITLE: f32 = 13.0;
pub const FONT_HEADING: f32 = 16.0;
pub const FONT_BODY: f32 = 12.0;
pub const FONT_SMALL: f32 = 11.0;
pub const FONT_CAPTION: f32 = 11.0;
pub const FONT_MONO: f32 = 11.0;
pub const FONT_CAPTION_LINE: f32 = 16.0;

pub use crate::ui::typography::{Face, TypeRole};

/// A role of the type scale as a font.
pub fn role(role: TypeRole) -> egui::FontId {
    role.font()
}

/// Source Sans 3 Regular: interface text.
pub fn regular(size: f32) -> egui::FontId {
    Face::Ui.font(size)
}

/// Medium emphasis. No separate Medium cut is bundled, so this is SemiBold.
pub fn medium(size: f32) -> egui::FontId {
    Face::UiStrong.font(size)
}

/// The semibold family, for callers that build their own `FontId`.
pub fn semibold() -> egui::FontFamily {
    Face::UiStrong.family()
}

pub fn semibold_at(size: f32) -> egui::FontId {
    Face::UiStrong.font(size)
}

pub fn bold(size: f32) -> egui::FontId {
    Face::UiStrong.font(size)
}

/// Inter Regular with tabular numerals: numbers, readouts and data tables.
pub fn data(size: f32) -> egui::FontId {
    Face::Data.font(size)
}

/// Inter SemiBold with tabular numerals: numeric emphasis.
pub fn data_strong(size: f32) -> egui::FontId {
    Face::DataStrong.font(size)
}

/// Source Code Pro: paths and raw code.
pub fn mono(size: f32) -> egui::FontId {
    Face::Code.font(size)
}

/// Micro-UI: Inter Medium 10 with open tracking. Badges, caps labels, token
/// names and overlay tags use it.
pub fn micro() -> egui::FontId {
    role(TypeRole::Micro)
}

/// Caption: Source Sans 3 11. Field labels, captions and status text.
pub fn caption() -> egui::FontId {
    role(TypeRole::Caption)
}

/// Caption weight: SemiBold 11 for tiny strong labels in painted chrome.
pub fn caption_strong() -> egui::FontId {
    semibold_at(TypeRole::Caption.size())
}

/// Body: Source Sans 3 12. Rows, values and running text.
pub fn body() -> egui::FontId {
    role(TypeRole::Body)
}

/// Body strong: Source Sans 3 SemiBold 12. Buttons and emphasis.
pub fn body_strong() -> egui::FontId {
    role(TypeRole::BodyStrong)
}

/// Title: Source Sans 3 SemiBold 13. Panel titles and tab labels.
pub fn title() -> egui::FontId {
    role(TypeRole::Title)
}

/// Heading: Source Sans 3 SemiBold 16. Sections and dialog titles.
pub fn heading() -> egui::FontId {
    role(TypeRole::Heading)
}

/// Display: Source Sans 3 SemiBold 24. Workbench display and large numerals.
pub fn display() -> egui::FontId {
    role(TypeRole::Display)
}

/// Data: Inter Regular 12 with tabular numerals. Numbers and tables.
pub fn number() -> egui::FontId {
    role(TypeRole::Data)
}

/// Code: Source Code Pro 11. Paths and raw code.
pub fn code() -> egui::FontId {
    role(TypeRole::Code)
}

// ---- helpers ---------------------------------------------------------------

/// Linear mix of two colours, used for control state layers and overlays.
pub fn mix(a: egui::Color32, b: egui::Color32, t: f32) -> egui::Color32 {
    tokens::mix(a, b, t)
}

/// The same token colour with a new alpha, for overlays and plates.
pub fn with_alpha(color: egui::Color32, alpha: u8) -> egui::Color32 {
    tokens::with_alpha(color, alpha)
}

/// Texture tint that leaves an image unchanged.
pub const IMAGE_TINT: egui::Color32 = egui::Color32::WHITE;

/// Apply the theme to every style. Call again when the theme changes.
pub fn apply(ctx: &egui::Context, theme: &Theme) {
    // The kit installs its own fonts, stores its theme for every remaining kit
    // component, and applies its visuals. The token theme then takes over the
    // styles and the data store.
    opencodepers_ui::install(ctx, &theme.kit);
    // The typography layer owns the fonts: install after the kit so the
    // bundled Source Sans 3, Inter (tabular digits) and Source Code Pro faces
    // replace the kit's set.
    crate::ui::typography::install(ctx);
    set_current(ctx, *theme);
    tokens::set_current(ctx, theme.tokens);

    let theme = *theme;
    let t = &theme.tokens;
    let s = &t.semantic;
    let c = &t.components;
    let d = t.density_scale();
    let (surface, ink, border, status) = (s.surface, s.ink, s.border, s.status);
    ctx.all_styles_mut(|style| {
        style.visuals.override_text_color = Some(ink.primary);
        style.visuals.weak_text_color = Some(ink.muted);
        style.visuals.warn_fg_color = status.warning.text;
        style.visuals.error_fg_color = status.danger.text;
        style.visuals.panel_fill = surface.panel;
        style.visuals.window_fill = surface.overlay;
        style.visuals.extreme_bg_color = surface.sunken;
        style.visuals.faint_bg_color = surface.raised;
        style.visuals.window_stroke = egui::Stroke::new(t.core.border.thin, border.strong);
        style.visuals.window_corner_radius = egui::CornerRadius::same(t.core.radius.md as u8);
        style.visuals.menu_corner_radius = egui::CornerRadius::same(t.core.radius.md as u8);
        style.visuals.selection.bg_fill = surface.selected;
        style.visuals.selection.stroke = egui::Stroke::new(t.core.border.thin, border.focus);
        style.visuals.slider_trailing_fill = true;
        style.visuals.disabled_alpha = 0.5;
        style.visuals.window_shadow = c.dialog.shadow;
        style.visuals.popup_shadow = c.menu.shadow;
        style.spacing.item_spacing = egui::vec2(d.gap, d.gap);
        style.spacing.button_padding = egui::vec2(d.pad_x, d.pad_y);
        style.spacing.interact_size = egui::vec2(d.control_h, d.control_h);
        style.spacing.combo_width = 144.0;
        style.spacing.slider_width = 120.0;
        style.spacing.text_edit_width = 200.0;
        style.spacing.indent = 14.0;
        style.spacing.icon_width = 16.0;
        style.spacing.icon_width_inner = 8.0;
        style.spacing.icon_spacing = 8.0;
        style.spacing.menu_margin = egui::Margin::same(6);
        style.spacing.scroll.bar_width = c.scrollbar.width;
        style.spacing.scroll.handle_min_length = 24.0;
        style.spacing.scroll.bar_inner_margin = 2.0;
        style.spacing.scroll.bar_outer_margin = 2.0;
        style.animation_time = anim(t, t.core.motion.base);
        style.text_styles = text_styles(&theme);
    });
}

fn anim(t: &tokens::Theme, seconds: f32) -> f32 {
    t.anim(seconds)
}

fn text_styles(_theme: &Theme) -> BTreeMap<egui::TextStyle, egui::FontId> {
    let mut styles = BTreeMap::new();
    styles.insert(egui::TextStyle::Small, caption());
    styles.insert(egui::TextStyle::Body, body());
    styles.insert(egui::TextStyle::Button, body_strong());
    styles.insert(egui::TextStyle::Heading, heading());
    styles.insert(egui::TextStyle::Monospace, code());
    styles.insert(egui::TextStyle::Name("title".into()), title());
    styles.insert(egui::TextStyle::Name("label".into()), caption());
    styles.insert(egui::TextStyle::Name("micro".into()), micro());
    styles.insert(egui::TextStyle::Name("data".into()), number());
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

/// The active token theme for drawing code that wants Tier 2 or Tier 3
/// tokens directly.
pub fn tokens(ui: &egui::Ui) -> tokens::Theme {
    tokens::tokens(ui)
}

/// One row height for the top bar, its switches, a toolbar cell and a panel
/// header: the density control height (22 px dense, 28 px comfortable).
pub fn row_height(t: &tokens::Theme) -> f32 {
    t.density_scale().control_h
}

/// A fixed bar (top bar, panel header, status strip) grows by the density's
/// control delta so its controls keep the same inset on every edge.
pub fn bar_height(t: &tokens::Theme, base: f32) -> f32 {
    base + (row_height(t) - tokens::DensityScale::dense().control_h).max(0.0)
}

/// The spacing tokens shared by the workbench screen and the workspace chrome.
pub fn toolbar(ui: &egui::Ui) -> tokens::ToolbarTokens {
    tokens::tokens(ui).components.toolbar
}

/// Install a theme for an explicit mode and density, for offscreen tests and
/// renders that draw one combination.
pub fn apply_for(ctx: &egui::Context, mode: TokenMode, density: TokenDensity) {
    let theme_mode = match mode {
        TokenMode::Light => ThemeMode::Light,
        TokenMode::Dark => ThemeMode::Dark,
    };
    let theme = Theme::from_tokens(tokens::Theme::with(mode, density, false), theme_mode);
    apply(ctx, &theme);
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

/// A plain panel header: the title role, the primary ink and a hairline
/// divider.
pub fn section_header(ui: &mut egui::Ui, text: &str) {
    let theme = current(ui);
    let t = theme.tokens;
    ui.add_space(space::SPACE_1);
    ui.label(
        egui::RichText::new(text)
            .font(semibold_at(theme.type_scale.header))
            .color(t.semantic.ink.primary),
    );
    ui.add_space(space::SPACE_1);
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), t.core.border.divider),
        egui::Sense::hover(),
    );
    ui.painter()
        .rect_filled(rect, 0.0, t.semantic.border.subtle);
    ui.add_space(space::SPACE_2);
}

/// A row with the kit slider, a numeric value box and Grove's name beside
/// it. The slider sits left of the label so the label stays at every value.
pub fn slider_f32(
    ui: &mut egui::Ui,
    value: &mut f32,
    range: RangeInclusive<f32>,
    label: &str,
    suffix: &str,
    decimals: usize,
) -> egui::Response {
    let t = tokens(ui);
    let value_w = t.components.slider.value_w.max(44.0);
    let (min, max) = (*range.start() as f64, *range.end() as f64);
    let mut temp = (*value as f64).clamp(min, max);
    let response = ui
        .horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = t.semantic.density.dense.gap + 2.0;
            crate::ui::kit::slider_row(
                ui,
                &mut temp,
                min..=max,
                label,
                suffix,
                decimals,
                96.0,
                value_w,
            )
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

/// A compact text field drawn by the kit.
pub fn text_field(ui: &mut egui::Ui, text: &mut String, width: f32, hint: &str) -> egui::Response {
    let id = ui.next_auto_id();
    ui.skip_ahead_auto_ids(1);
    crate::ui::kit::text_input(
        ui,
        id,
        text,
        crate::ui::kit::TextInputOptions::new(width.max(1.0)).hint(hint),
    )
}

fn add_button(
    ui: &mut egui::Ui,
    text: &str,
    kind: crate::ui::kit::ButtonKind,
    width: f32,
) -> egui::Response {
    if width > 0.0 {
        crate::ui::kit::button_sized(ui, text, kind, width)
    } else {
        crate::ui::kit::button(ui, text, kind)
    }
}

/// A secondary button.
pub fn button(ui: &mut egui::Ui, text: &str, width: f32) -> egui::Response {
    add_button(ui, text, crate::ui::kit::ButtonKind::Secondary, width)
}

/// The one primary action in an area, filled with the GROVE accent.
pub fn primary_button(ui: &mut egui::Ui, text: &str, width: f32) -> egui::Response {
    add_button(ui, text, crate::ui::kit::ButtonKind::Primary, width)
}

/// A preset button. The selected one uses the primary fill; unselected ones
/// use the subtle state.
pub fn preset_button(ui: &mut egui::Ui, text: &str, selected: bool, width: f32) -> egui::Response {
    let kind = if selected {
        crate::ui::kit::ButtonKind::Primary
    } else {
        crate::ui::kit::ButtonKind::Subtle
    };
    add_button(ui, text, kind, width)
}

/// A shorter preset button for the compact Season and Growth rows.
pub fn compact_button(ui: &mut egui::Ui, text: &str, selected: bool, width: f32) -> egui::Response {
    let kind = if selected {
        crate::ui::kit::ButtonKind::Primary
    } else {
        crate::ui::kit::ButtonKind::Subtle
    };
    add_button(ui, text, kind, width)
}

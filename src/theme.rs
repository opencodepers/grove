//! The Adobe Spectrum skin: tokens, type, spacing and styled controls.
//!
//! The layout is not defined here. The app keeps its panels, sections and
//! controls in the same order; this module only changes how they look.
//! Values come from `grove-spectrum.md` (Adobe Spectrum global and semantic
//! tokens). The bundled font is Source Sans 3, SIL Open Font License 1.1.

use eframe::egui;
use std::collections::BTreeMap;
use std::ops::RangeInclusive;
use std::sync::Arc;

/// The two themes. Light is the default.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeMode {
    Light,
    Dark,
}

impl ThemeMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Light => "Light",
            Self::Dark => "Dark",
        }
    }
}

/// Every colour the UI may use. The test checks each one against [`TOKENS`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Palette {
    pub app_bg: egui::Color32,
    pub panel_bg: egui::Color32,
    pub raised: egui::Color32,
    pub divider: egui::Color32,
    pub border: egui::Color32,
    pub text: egui::Color32,
    pub text_secondary: egui::Color32,
    pub text_disabled: egui::Color32,
    pub accent: egui::Color32,
    pub accent_hover: egui::Color32,
    pub accent_pressed: egui::Color32,
    pub accent_down: egui::Color32,
    pub selected_bg: egui::Color32,
    pub error: egui::Color32,
    pub notice: egui::Color32,
    pub positive: egui::Color32,
    pub handle_outline: egui::Color32,
    pub field_bg: egui::Color32,
    pub white: egui::Color32,
}

impl Palette {
    /// All palette values, for the token test and the docs table.
    pub fn colors(&self) -> Vec<(&'static str, egui::Color32)> {
        vec![
            ("app_bg", self.app_bg),
            ("panel_bg", self.panel_bg),
            ("raised", self.raised),
            ("divider", self.divider),
            ("border", self.border),
            ("text", self.text),
            ("text_secondary", self.text_secondary),
            ("text_disabled", self.text_disabled),
            ("accent", self.accent),
            ("accent_hover", self.accent_hover),
            ("accent_pressed", self.accent_pressed),
            ("accent_down", self.accent_down),
            ("selected_bg", self.selected_bg),
            ("error", self.error),
            ("notice", self.notice),
            ("positive", self.positive),
            ("handle_outline", self.handle_outline),
            ("field_bg", self.field_bg),
            ("white", self.white),
        ]
    }
}

/// Type sizes in points. Weight is chosen by family: regular or semibold.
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
            label: 12.0,
            body: 13.0,
            header: 16.0,
            title: 18.0,
            line_height: 1.25,
        }
    }
}

/// The 4 px grid and the two control heights.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spacing {
    pub grid: f32,
    pub gap_2: f32,
    pub gap_4: f32,
    pub gap_8: f32,
    pub gap_12: f32,
    pub gap_16: f32,
    pub gap_24: f32,
    pub radius: f32,
    pub row: f32,
    pub control: f32,
}

impl Default for Spacing {
    fn default() -> Self {
        Self {
            grid: 4.0,
            gap_2: 2.0,
            gap_4: 4.0,
            gap_8: 8.0,
            gap_12: 12.0,
            gap_16: 16.0,
            gap_24: 24.0,
            radius: 4.0,
            row: 24.0,
            control: 32.0,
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
            primary_height: 32.0,
            secondary_height: 32.0,
            field_height: 32.0,
            slider_track: 2.0,
            slider_handle: 12.0,
            value_width: 56.0,
            border: 1.0,
            divider: 1.0,
            hover_fade: 0.1,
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
            palette: Palette {
                app_bg: gray_50(),
                panel_bg: gray_100(),
                raised: gray_100(),
                divider: gray_200(),
                border: gray_300(),
                text: gray_800(),
                text_secondary: gray_600(),
                text_disabled: gray_500(),
                accent: blue_600(),
                accent_hover: blue_400(),
                accent_pressed: blue_500(),
                accent_down: blue_700(),
                selected_bg: blue_200(),
                error: red_500(),
                notice: orange_500(),
                positive: green_500(),
                handle_outline: gray_400(),
                field_bg: gray_50(),
                white: white(),
            },
            type_scale: TypeScale::default(),
            spacing: Spacing::default(),
            controls: Controls::default(),
        }
    }

    pub fn dark() -> Self {
        Self {
            mode: ThemeMode::Dark,
            palette: Palette {
                app_bg: dark_gray_50(),
                panel_bg: dark_gray_75(),
                raised: dark_gray_100(),
                divider: dark_gray_200(),
                border: dark_gray_300(),
                text: dark_gray_800(),
                text_secondary: dark_gray_600(),
                text_disabled: gray_500(),
                accent: blue_500(),
                accent_hover: blue_400(),
                accent_pressed: blue_600(),
                accent_down: blue_700(),
                selected_bg: blue_700(),
                error: red_500(),
                notice: orange_500(),
                positive: green_500(),
                handle_outline: gray_400(),
                field_bg: dark_gray_100(),
                white: white(),
            },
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
}

// The documented tokens. `gray-400` is the Spectrum value named by the slider
// spec; the attached list omits its hex. Dark values reuse the same names.
pub const TOKENS: &[(&str, u32)] = &[
    ("gray-50", 0xFFFFFF),
    ("gray-75", 0xFDFDFD),
    ("gray-100", 0xF8F8F8),
    ("gray-200", 0xE6E6E6),
    ("gray-300", 0xD5D5D5),
    ("gray-400", 0xB3B3B3),
    ("gray-500", 0x909090),
    ("gray-600", 0x6D6D6D),
    ("gray-800", 0x222222),
    ("blue-200", 0xAADBFF),
    ("blue-400", 0x378EF0),
    ("blue-500", 0x2680EB),
    ("blue-600", 0x1473E6),
    ("blue-700", 0x0D66D0),
    ("red-500", 0xEE2323),
    ("orange-500", 0xE68619),
    ("green-500", 0x2D9D78),
    ("dark-gray-50", 0x252525),
    ("dark-gray-75", 0x2C2C2C),
    ("dark-gray-100", 0x323232),
    ("dark-gray-200", 0x3E3E3E),
    ("dark-gray-300", 0x4A4A4A),
    ("dark-gray-800", 0xD5D5D5),
    ("dark-gray-600", 0x909090),
];

const fn rgb(hex: u32) -> egui::Color32 {
    egui::Color32::from_rgb(
        ((hex >> 16) & 0xFF) as u8,
        ((hex >> 8) & 0xFF) as u8,
        (hex & 0xFF) as u8,
    )
}

const fn gray_50() -> egui::Color32 {
    rgb(0xFFFFFF)
}
const fn gray_100() -> egui::Color32 {
    rgb(0xF8F8F8)
}
const fn gray_200() -> egui::Color32 {
    rgb(0xE6E6E6)
}
const fn gray_300() -> egui::Color32 {
    rgb(0xD5D5D5)
}
const fn gray_400() -> egui::Color32 {
    rgb(0xB3B3B3)
}
const fn gray_500() -> egui::Color32 {
    rgb(0x909090)
}
const fn gray_600() -> egui::Color32 {
    rgb(0x6D6D6D)
}
const fn gray_800() -> egui::Color32 {
    rgb(0x222222)
}
const fn blue_200() -> egui::Color32 {
    rgb(0xAADBFF)
}
const fn blue_400() -> egui::Color32 {
    rgb(0x378EF0)
}
const fn blue_500() -> egui::Color32 {
    rgb(0x2680EB)
}
const fn blue_600() -> egui::Color32 {
    rgb(0x1473E6)
}
const fn blue_700() -> egui::Color32 {
    rgb(0x0D66D0)
}
const fn red_500() -> egui::Color32 {
    rgb(0xEE2323)
}
const fn orange_500() -> egui::Color32 {
    rgb(0xE68619)
}
const fn green_500() -> egui::Color32 {
    rgb(0x2D9D78)
}
const fn white() -> egui::Color32 {
    rgb(0xFFFFFF)
}
const fn dark_gray_50() -> egui::Color32 {
    rgb(0x252525)
}
const fn dark_gray_75() -> egui::Color32 {
    rgb(0x2C2C2C)
}
const fn dark_gray_100() -> egui::Color32 {
    rgb(0x323232)
}
const fn dark_gray_200() -> egui::Color32 {
    rgb(0x3E3E3E)
}
const fn dark_gray_300() -> egui::Color32 {
    rgb(0x4A4A4A)
}
const fn dark_gray_600() -> egui::Color32 {
    rgb(0x909090)
}
const fn dark_gray_800() -> egui::Color32 {
    rgb(0xD5D5D5)
}

pub fn hex(color: egui::Color32) -> u32 {
    ((color.r() as u32) << 16) | ((color.g() as u32) << 8) | color.b() as u32
}

// The bundled font. The licence is in `assets/fonts/OFL.txt`.
pub const FONT_REGULAR: &[u8] = include_bytes!("../assets/fonts/SourceSans3-Regular.ttf");
pub const FONT_SEMIBOLD: &[u8] = include_bytes!("../assets/fonts/SourceSans3-Semibold.ttf");
pub const FONT_FAMILY: &str = "Source Sans 3";
pub const FONT_FAMILY_SEMIBOLD: &str = "Source Sans 3 Semibold";

/// Install the bundled font. Returns false and leaves the system font in place
/// when the bundled bytes are not a font.
pub fn install_fonts(ctx: &egui::Context) -> bool {
    // A character that no installed font can draw must draw an empty box, not
    // stop the program. The bundled font has no emoji, and a headless Linux
    // runner has no system emoji font, so a glyph that Windows draws from
    // Segoe UI Emoji would otherwise abort every test that lays out that text.
    ctx.set_missing_glyph_policy(egui::MissingGlyphPolicy::Tofu);
    if !looks_like_font(FONT_REGULAR) || !looks_like_font(FONT_SEMIBOLD) {
        return false;
    }
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "source_sans_3".to_owned(),
        Arc::new(egui::FontData::from_static(FONT_REGULAR)),
    );
    fonts.font_data.insert(
        "source_sans_3_semibold".to_owned(),
        Arc::new(egui::FontData::from_static(FONT_SEMIBOLD)),
    );
    fonts
        .families
        .entry(egui::FontFamily::Proportional)
        .or_default()
        .insert(0, "source_sans_3".to_owned());
    fonts.families.insert(
        egui::FontFamily::Name(FONT_FAMILY.into()),
        vec!["source_sans_3".to_owned()],
    );
    fonts.families.insert(
        egui::FontFamily::Name(FONT_FAMILY_SEMIBOLD.into()),
        vec![
            "source_sans_3_semibold".to_owned(),
            "source_sans_3".to_owned(),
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

pub fn semibold() -> egui::FontFamily {
    egui::FontFamily::Name(FONT_FAMILY_SEMIBOLD.into())
}

/// Apply the skin to every style. Call again when the theme changes.
pub fn apply(ctx: &egui::Context, theme: &Theme) {
    ctx.set_theme(match theme.mode {
        ThemeMode::Light => egui::ThemePreference::Light,
        ThemeMode::Dark => egui::ThemePreference::Dark,
    });
    let visuals = visuals(theme);
    let text_styles = text_styles(theme);
    ctx.all_styles_mut(|style| {
        style.visuals = visuals.clone();
        style.text_styles = text_styles.clone();
        style.spacing.item_spacing = egui::vec2(8.0, 4.0);
        style.spacing.button_padding = egui::vec2(12.0, 4.0);
        style.spacing.interact_size = egui::vec2(40.0, 24.0);
        style.spacing.slider_width = 128.0;
        style.spacing.slider_rail_height = 2.0;
        style.spacing.text_edit_width = 200.0;
        style.spacing.indent = 16.0;
        style.spacing.icon_width = 16.0;
        style.spacing.icon_width_inner = 8.0;
        style.spacing.icon_spacing = 8.0;
        style.spacing.window_margin = egui::Margin::same(8);
        style.spacing.menu_margin = egui::Margin::same(4);
        style.spacing.extra_text_line_spacing = 1.0;
        style.animation_time = theme.controls.hover_fade;
    });
}

fn visuals(theme: &Theme) -> egui::Visuals {
    let p = &theme.palette;
    let mut v = if theme.mode == ThemeMode::Dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    v.dark_mode = theme.mode == ThemeMode::Dark;
    v.panel_fill = p.panel_bg;
    v.window_fill = p.panel_bg;
    v.extreme_bg_color = p.field_bg;
    v.text_edit_bg_color = Some(p.field_bg);
    v.faint_bg_color = p.raised;
    v.selection.bg_fill = p.selected_bg;
    v.selection.stroke = egui::Stroke::new(1.0, p.text);
    v.hyperlink_color = p.accent;
    v.warn_fg_color = p.notice;
    v.error_fg_color = p.error;
    v.window_shadow = egui::Shadow::NONE;
    v.popup_shadow = egui::Shadow::NONE;
    v.window_stroke = egui::Stroke::new(1.0, p.border);
    v.window_corner_radius = egui::CornerRadius::same(4);
    v.menu_corner_radius = egui::CornerRadius::same(4);
    v.slider_trailing_fill = true;
    v.handle_shape = egui::style::HandleShape::Circle;
    v.text_cursor.stroke = egui::Stroke::new(1.0, p.text);
    v.weak_text_color = Some(p.text_secondary);
    v.button_frame = true;
    v.collapsing_header_frame = false;
    v.indent_has_left_vline = false;
    // egui fades disabled widgets instead of using a separate visual. At 50%
    // the raised fill stays raised and the text lands near gray-500.
    v.disabled_alpha = 0.5;
    v.widgets.noninteractive = widget(p.panel_bg, p.panel_bg, p.divider, p.text);
    v.widgets.inactive = widget(p.border, p.raised, p.border, p.text);
    v.widgets.hovered = widget(p.divider, p.divider, p.border, p.text);
    v.widgets.active = widget(p.border, p.border, p.border, p.text);
    v.widgets.open = v.widgets.active;
    v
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
        corner_radius: egui::CornerRadius::same(4),
        fg_stroke: egui::Stroke::new(1.0, text),
        expansion: 0.0,
    }
}

fn text_styles(theme: &Theme) -> BTreeMap<egui::TextStyle, egui::FontId> {
    let proportional = egui::FontFamily::Proportional;
    let semibold = semibold();
    let mut styles = BTreeMap::new();
    styles.insert(
        egui::TextStyle::Small,
        egui::FontId::new(theme.type_scale.label, proportional.clone()),
    );
    styles.insert(
        egui::TextStyle::Body,
        egui::FontId::new(theme.type_scale.body, proportional.clone()),
    );
    styles.insert(
        egui::TextStyle::Button,
        egui::FontId::new(theme.type_scale.body, proportional.clone()),
    );
    styles.insert(
        egui::TextStyle::Heading,
        egui::FontId::new(theme.type_scale.header, semibold.clone()),
    );
    styles.insert(
        egui::TextStyle::Monospace,
        egui::FontId::new(theme.type_scale.label, proportional.clone()),
    );
    styles.insert(
        egui::TextStyle::Name("title".into()),
        egui::FontId::new(theme.type_scale.title, semibold.clone()),
    );
    styles.insert(
        egui::TextStyle::Name("label".into()),
        egui::FontId::new(theme.type_scale.label, proportional),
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
        .unwrap_or_else(Theme::light)
}

/// A panel header: 16 px semibold, main text colour, 1 px divider under it.
pub fn section_header(ui: &mut egui::Ui, text: &str) {
    let theme = current(ui);
    ui.add_space(theme.spacing.gap_4);
    ui.label(
        egui::RichText::new(text)
            .font(egui::FontId::new(theme.type_scale.header, semibold()))
            .color(theme.palette.text),
    );
    ui.add_space(theme.spacing.gap_2);
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), theme.controls.divider),
        egui::Sense::hover(),
    );
    ui.painter().rect_filled(rect, 0.0, theme.palette.divider);
    ui.add_space(theme.spacing.gap_4);
}

/// A slider with a 2 px track, blue fill, 12 px handle and a fixed-width value.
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
        let response = ui
            .scope(|ui| {
                let mut style = (**ui.style()).clone();
                let hidden = theme.palette.panel_bg;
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
        painter.rect_filled(
            track,
            theme.controls.slider_track / 2.0,
            theme.palette.border,
        );
        let fill =
            egui::Rect::from_min_max(track.min, egui::pos2(x.max(track.left()), track.max.y));
        painter.rect_filled(
            fill,
            theme.controls.slider_track / 2.0,
            theme.palette.accent,
        );
        painter.circle(
            egui::pos2(x, rect.center().y),
            theme.controls.slider_handle / 2.0,
            theme.palette.white,
            egui::Stroke::new(theme.controls.border, theme.palette.handle_outline),
        );
        // The value is painted in a column of fixed width. A label here would
        // widen its row when a longer number appears, and the name beside it
        // would jump; painting keeps the name still at every value.
        let number = format!("{:.decimals$}{suffix}", *value);
        let (value_rect, _) = ui.allocate_exact_size(
            egui::vec2(theme.controls.value_width, theme.spacing.row),
            egui::Sense::hover(),
        );
        ui.painter().text(
            value_rect.left_center(),
            egui::Align2::LEFT_CENTER,
            number,
            egui::FontId::proportional(theme.type_scale.label),
            theme.palette.text_secondary,
        );
        ui.label(
            egui::RichText::new(label)
                .size(theme.type_scale.body)
                .color(theme.palette.text),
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

/// A 32 px text field: white (light) or raised (dark) fill, 1 px border, 4 px radius.
pub fn text_field(ui: &mut egui::Ui, text: &mut String, width: f32, hint: &str) -> egui::Response {
    let theme = current(ui);
    let frame = egui::Frame::new()
        .fill(theme.palette.field_bg)
        .stroke(egui::Stroke::new(
            theme.controls.border,
            theme.palette.border,
        ))
        .corner_radius(theme.spacing.radius)
        .inner_margin(egui::Margin::symmetric(8, 8));
    ui.add_sized(
        [width, theme.controls.field_height],
        egui::TextEdit::singleline(text)
            .frame(frame)
            .hint_text(hint)
            .desired_width(f32::INFINITY),
    )
}

/// A secondary button: raised fill, 1 px border, 32 px tall.
pub fn button(ui: &mut egui::Ui, text: &str, width: f32) -> egui::Response {
    let theme = current(ui);
    ui.add_sized(
        [width, theme.controls.secondary_height],
        egui::Button::new(text),
    )
}

/// The one primary action in an area: blue fill, white text, 32 px tall.
pub fn primary_button(ui: &mut egui::Ui, text: &str, width: f32) -> egui::Response {
    let theme = current(ui);
    ui.scope(|ui| {
        let mut style = (**ui.style()).clone();
        let widgets = &mut style.visuals.widgets;
        widgets.inactive.weak_bg_fill = theme.palette.accent;
        widgets.hovered.weak_bg_fill = theme.palette.accent_hover;
        widgets.active.weak_bg_fill = theme.palette.accent_pressed;
        widgets.open.weak_bg_fill = theme.palette.accent_pressed;
        for visuals in [
            &mut widgets.inactive,
            &mut widgets.hovered,
            &mut widgets.active,
            &mut widgets.open,
        ] {
            visuals.bg_stroke = egui::Stroke::new(theme.controls.border, theme.palette.accent);
            visuals.fg_stroke = egui::Stroke::new(theme.controls.border, theme.palette.white);
        }
        ui.set_style(style);
        ui.add_sized(
            [width, theme.controls.primary_height],
            egui::Button::new(egui::RichText::new(text).color(theme.palette.white)),
        )
    })
    .inner
}

/// A preset button. The selected one uses the blue-tint state.
pub fn preset_button(ui: &mut egui::Ui, text: &str, selected: bool, width: f32) -> egui::Response {
    let theme = current(ui);
    let mut button = egui::Button::new(egui::RichText::new(text).color(theme.palette.text));
    if selected {
        button = button
            .fill(theme.palette.selected_bg)
            .stroke(egui::Stroke::new(
                theme.controls.border,
                theme.palette.accent,
            ));
    }
    ui.add_sized([width, theme.controls.secondary_height], button)
}

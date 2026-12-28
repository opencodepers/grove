//! Grove's type system.
//!
//! * **Source Sans 3** sets interface text and controls.
//! * **Inter** sets numbers, micro-UI and data tables. The bundled Inter faces
//!   have tabular numerals baked in (every digit has the same advance), so
//!   numeric columns line up without OpenType feature support.
//! * **Source Code Pro** sets paths and raw code.
//!
//! Every face is compiled into the binary (desktop and wasm), so no web font
//! is fetched at runtime. The scale has explicit sizes, line heights and
//! tracking; labels truncate with an ellipsis instead of wrapping.

use eframe::egui::{
    self, Color32, FontData, FontDefinitions, FontFamily, FontId, Galley, TextFormat,
};
use std::sync::Arc;

/// Human-readable family names, reported by the font picker and the tests.
pub const UI_FAMILY: &str = "Source Sans 3";
pub const DATA_FAMILY: &str = "Inter";
pub const CODE_FAMILY: &str = "Source Code Pro";

/// egui family keys for the six bundled faces.
const UI_FACE: &str = "grove-ui";
const UI_STRONG_FACE: &str = "grove-ui-strong";
const DATA_FACE: &str = "grove-data";
const DATA_MEDIUM_FACE: &str = "grove-data-medium";
const DATA_STRONG_FACE: &str = "grove-data-strong";
const CODE_FACE: &str = "grove-code";

/// A bundled font face.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Face {
    /// Source Sans 3 Regular: interface text.
    Ui,
    /// Source Sans 3 SemiBold: titles, strong labels, buttons.
    UiStrong,
    /// Inter Regular (tabular digits): numbers and data.
    Data,
    /// Inter Medium (tabular digits): micro-UI, badges, token names.
    DataMedium,
    /// Inter SemiBold (tabular digits): numeric emphasis and table headers.
    DataStrong,
    /// Source Code Pro Regular: paths and raw code.
    Code,
}

impl Face {
    pub const ALL: [Face; 6] = [
        Face::Ui,
        Face::UiStrong,
        Face::Data,
        Face::DataMedium,
        Face::DataStrong,
        Face::Code,
    ];

    /// The family display name of the font file behind this face.
    pub fn family_name(self) -> &'static str {
        match self {
            Face::Ui | Face::UiStrong => UI_FAMILY,
            Face::Data | Face::DataMedium | Face::DataStrong => DATA_FAMILY,
            Face::Code => CODE_FAMILY,
        }
    }

    /// The egui family key this face is installed under.
    pub fn family_key(self) -> &'static str {
        match self {
            Face::Ui => UI_FACE,
            Face::UiStrong => UI_STRONG_FACE,
            Face::Data => DATA_FACE,
            Face::DataMedium => DATA_MEDIUM_FACE,
            Face::DataStrong => DATA_STRONG_FACE,
            Face::Code => CODE_FACE,
        }
    }

    /// The egui family a role using this face asks for.
    pub fn family(self) -> FontFamily {
        match self {
            Face::Ui => FontFamily::Proportional,
            Face::Code => FontFamily::Monospace,
            other => FontFamily::Name(other.family_key().into()),
        }
    }

    /// The font at `size` points.
    pub fn font(self, size: f32) -> FontId {
        FontId::new(size, self.family())
    }
}

fn crisp() -> egui::FontTweak {
    egui::FontTweak {
        hinting_target: egui::epaint::text::HintingTarget::Smooth(
            egui::epaint::text::SmoothHinting {
                light: true,
                symmetric_rendering: false,
                preserve_linear_metrics: false,
            },
        ),
        ..Default::default()
    }
}

/// Install Grove's bundled fonts on `ctx`. Always (re)installs, so call it
/// after any other font setup; `theme::apply` calls it on every theme change.
pub fn install(ctx: &egui::Context) {
    ctx.set_missing_glyph_policy(egui::MissingGlyphPolicy::Tofu);
    let mut fonts = FontDefinitions::default();
    let mut add = |name: &str, bytes: &'static [u8]| {
        fonts.font_data.insert(
            name.to_owned(),
            Arc::new(FontData::from_static(bytes).tweak(crisp())),
        );
    };
    add(
        UI_FACE,
        include_bytes!("../../assets/fonts/SourceSans3-Regular.ttf"),
    );
    add(
        UI_STRONG_FACE,
        include_bytes!("../../assets/fonts/SourceSans3-Semibold.ttf"),
    );
    add(
        DATA_FACE,
        include_bytes!("../../assets/fonts/Inter-Regular.ttf"),
    );
    add(
        DATA_MEDIUM_FACE,
        include_bytes!("../../assets/fonts/Inter-Medium.ttf"),
    );
    add(
        DATA_STRONG_FACE,
        include_bytes!("../../assets/fonts/Inter-SemiBold.ttf"),
    );
    add(
        CODE_FACE,
        include_bytes!("../../assets/fonts/SourceCodePro-Regular.ttf"),
    );
    let fallback = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    // Interface text falls back to Inter, then to egui's own fallback glyphs
    // (which cover symbols no bundled face has).
    let mut proportional = vec![UI_FACE.to_owned(), DATA_FACE.to_owned()];
    proportional.extend(fallback.iter().cloned());
    fonts
        .families
        .insert(FontFamily::Proportional, proportional);
    for face in [
        Face::Ui,
        Face::UiStrong,
        Face::Data,
        Face::DataMedium,
        Face::DataStrong,
    ] {
        let mut chain = vec![face.family_key().to_owned()];
        chain.extend(fallback.iter().cloned());
        fonts
            .families
            .insert(FontFamily::Name(face.family_key().into()), chain);
    }
    let mut mono = vec![CODE_FACE.to_owned()];
    mono.extend(
        fonts
            .families
            .get(&FontFamily::Monospace)
            .cloned()
            .unwrap_or_default(),
    );
    fonts.families.insert(FontFamily::Monospace, mono);
    ctx.set_fonts(fonts);
}

/// A role in the type scale. Pick a role, not a size.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TypeRole {
    /// 10 px Inter Medium: micro-UI, badges, token names, overlay labels.
    Micro,
    /// 11 px Source Sans 3: captions, field labels, status text.
    Caption,
    /// 12 px Source Sans 3: body text, rows, values.
    Body,
    /// 12 px Source Sans 3 SemiBold: buttons, emphasis, active labels.
    BodyStrong,
    /// 13 px Source Sans 3 SemiBold: panel titles, tab labels.
    Title,
    /// 16 px Source Sans 3 SemiBold: section headings, dialog titles.
    Heading,
    /// 24 px Source Sans 3 SemiBold: workbench display and large numerals.
    Display,
    /// 12 px Inter Regular with tabular numerals: numbers and data tables.
    Data,
    /// 12 px Inter SemiBold with tabular numerals: numeric emphasis.
    DataStrong,
    /// 11 px Source Code Pro: paths and raw code.
    Code,
}

/// One role of the scale: size, line height, tracking and face.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TypeStyle {
    pub role: TypeRole,
    pub size: f32,
    pub line_height: f32,
    /// Extra letter spacing in points (0.2 px at micro, negative on display).
    pub tracking: f32,
    pub face: Face,
}

impl TypeRole {
    /// The seven steps of the interface scale, small to large.
    pub const UI_SCALE: [TypeRole; 7] = [
        TypeRole::Micro,
        TypeRole::Caption,
        TypeRole::Body,
        TypeRole::BodyStrong,
        TypeRole::Title,
        TypeRole::Heading,
        TypeRole::Display,
    ];
    pub const ALL: [TypeRole; 10] = [
        TypeRole::Micro,
        TypeRole::Caption,
        TypeRole::Body,
        TypeRole::BodyStrong,
        TypeRole::Title,
        TypeRole::Heading,
        TypeRole::Display,
        TypeRole::Data,
        TypeRole::DataStrong,
        TypeRole::Code,
    ];

    pub fn name(self) -> &'static str {
        match self {
            TypeRole::Micro => "micro",
            TypeRole::Caption => "caption",
            TypeRole::Body => "body",
            TypeRole::BodyStrong => "body-strong",
            TypeRole::Title => "title",
            TypeRole::Heading => "heading",
            TypeRole::Display => "display",
            TypeRole::Data => "data",
            TypeRole::DataStrong => "data-strong",
            TypeRole::Code => "code",
        }
    }

    pub fn style(self) -> TypeStyle {
        let (size, line_height, tracking, face) = match self {
            TypeRole::Micro => (10.0, 14.0, 0.2, Face::DataMedium),
            TypeRole::Caption => (11.0, 15.0, 0.1, Face::Ui),
            TypeRole::Body => (12.0, 16.0, 0.0, Face::Ui),
            TypeRole::BodyStrong => (12.0, 16.0, 0.0, Face::UiStrong),
            TypeRole::Title => (13.0, 18.0, 0.0, Face::UiStrong),
            TypeRole::Heading => (16.0, 22.0, -0.1, Face::UiStrong),
            TypeRole::Display => (24.0, 30.0, -0.2, Face::UiStrong),
            TypeRole::Data => (12.0, 16.0, 0.0, Face::Data),
            TypeRole::DataStrong => (12.0, 16.0, 0.0, Face::DataStrong),
            TypeRole::Code => (11.0, 15.0, 0.0, Face::Code),
        };
        TypeStyle {
            role: self,
            size,
            line_height,
            tracking,
            face,
        }
    }

    pub fn size(self) -> f32 {
        self.style().size
    }

    pub fn line_height(self) -> f32 {
        self.style().line_height
    }

    pub fn tracking(self) -> f32 {
        self.style().tracking
    }

    pub fn face(self) -> Face {
        self.style().face
    }

    /// The font for this role.
    pub fn font(self) -> FontId {
        let style = self.style();
        style.face.font(style.size)
    }

    /// Every token of the scale (`type.<role>.size`, `.line-height`,
    /// `.tracking`, `.face`).
    pub fn tokens(self) -> Vec<(String, f32)> {
        let style = self.style();
        let name = self.name();
        vec![
            (format!("type.{name}.size"), style.size),
            (format!("type.{name}.line-height"), style.line_height),
            (format!("type.{name}.tracking"), style.tracking),
        ]
    }

    /// The seven interface scale steps, sized and spaced for the table.
    pub fn scale_tokens() -> Vec<(String, f32)> {
        let mut out = Vec::new();
        for role in Self::UI_SCALE {
            out.extend(role.tokens());
        }
        out
    }

    /// The font family display name for this role.
    pub fn family_name(self) -> &'static str {
        self.face().family_name()
    }
}

/// The width of `text` set in `role`, with tracking applied.
pub fn measure(ctx: &egui::Context, text: &str, role: TypeRole) -> f32 {
    let style = role.style();
    let mut layout = egui::text::LayoutJob::single_section(
        text.to_owned(),
        TextFormat {
            font_id: style.face.font(style.size),
            color: Color32::PLACEHOLDER,
            extra_letter_spacing: style.tracking,
            ..Default::default()
        },
    );
    layout.wrap.max_width = f32::INFINITY;
    ctx.fonts_mut(|fonts| fonts.layout_job(layout)).size().x
}

/// Truncate `text` to `max_width` with a trailing ellipsis. The result never
/// exceeds `max_width` when measured in the same role, and has a single row.
/// Text that already fits is returned unchanged.
pub fn truncate_to_width(
    ctx: &egui::Context,
    text: &str,
    role: TypeRole,
    max_width: f32,
) -> String {
    if text.is_empty() {
        return String::new();
    }
    if max_width <= 0.0 {
        return String::new();
    }
    if measure(ctx, text, role) <= max_width {
        return text.to_owned();
    }
    let chars: Vec<char> = text.chars().collect();
    let mut lo = 0usize;
    let mut hi = chars.len();
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        let mut candidate: String = chars[..mid].iter().collect();
        while candidate.ends_with(' ') {
            candidate.pop();
        }
        candidate.push('…');
        if measure(ctx, &candidate, role) <= max_width {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    if lo == 0 {
        return "…".to_owned();
    }
    let mut out: String = chars[..lo].iter().collect();
    while out.ends_with(' ') {
        out.pop();
    }
    out.push('…');
    out
}

/// Lay `text` out on one row in `role`. When `max_width` is set the text is
/// truncated with an ellipsis rather than wrapped or clipped.
pub fn layout(
    ui: &egui::Ui,
    text: &str,
    role: TypeRole,
    color: Color32,
    max_width: Option<f32>,
) -> Arc<Galley> {
    let shown = match max_width {
        Some(width) => truncate_to_width(ui.ctx(), text, role, width),
        None => text.to_owned(),
    };
    let style = role.style();
    let mut layout = egui::text::LayoutJob::single_section(
        shown,
        TextFormat {
            font_id: style.face.font(style.size),
            color,
            extra_letter_spacing: style.tracking,
            ..Default::default()
        },
    );
    layout.wrap.max_width = max_width.unwrap_or(f32::INFINITY);
    layout.wrap.max_rows = 1;
    layout.wrap.break_anywhere = true;
    let _ = ui;
    ui.painter().layout_job(layout)
}

/// Paint one line of text inside `rect`, aligned; truncates to the rect width
/// when `truncate` is true (or when `rect.width()` is finite and positive).
#[allow(clippy::too_many_arguments)]
pub fn paint_in(
    painter: &egui::Painter,
    ctx: &egui::Context,
    rect: egui::Rect,
    text: &str,
    role: TypeRole,
    color: Color32,
    align: egui::Align2,
    truncate: bool,
) -> Arc<Galley> {
    let width = rect.width().max(0.0);
    // A tenth of a pixel of slack: a box sized to the measured text width
    // must never lose its last glyph or its ellipsis to float rounding.
    let shown = if truncate && width > 0.0 {
        truncate_to_width(ctx, text, role, width + 0.1)
    } else {
        text.to_owned()
    };
    let cut = shown != text;
    let style = role.style();
    let mut layout = egui::text::LayoutJob::single_section(
        shown,
        TextFormat {
            font_id: style.face.font(style.size),
            color,
            extra_letter_spacing: style.tracking,
            ..Default::default()
        },
    );
    layout.wrap.max_width = if cut { width + 0.1 } else { f32::INFINITY };
    layout.wrap.max_rows = 1;
    layout.wrap.break_anywhere = cut;
    let galley = painter.layout_job(layout);
    let pos = align.align_size_within_rect(galley.size(), rect).min;
    // Snap the baseline box to whole pixels so text stems stay crisp.
    let ppp = ctx.pixels_per_point();
    let pos = egui::pos2((pos.x * ppp).round() / ppp, (pos.y * ppp).round() / ppp);
    painter.galley(pos, galley.clone(), color);
    galley
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_scale_is_tight_and_ordered() {
        let sizes: Vec<f32> = TypeRole::UI_SCALE.iter().map(|r| r.size()).collect();
        assert_eq!(sizes, vec![10.0, 11.0, 12.0, 12.0, 13.0, 16.0, 24.0]);
        for role in TypeRole::ALL {
            let style = role.style();
            assert!(style.line_height > style.size, "{}", role.name());
            assert!(
                style.line_height <= style.size * 1.6 + 0.5,
                "{} line height is loose",
                role.name()
            );
        }
    }
}

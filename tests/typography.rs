//! The type system: the scale, the face behind each role, tabular numerals
//! for numbers and truncation with an ellipsis at a fixed width.

use eframe::egui;
use grove::theme::{self, Theme, ThemeMode, TypeRole};
use grove::ui::typography::{self, Face};

fn context() -> egui::Context {
    let ctx = egui::Context::default();
    assert!(theme::install_fonts(&ctx));
    theme::apply(&ctx, &Theme::for_mode(ThemeMode::Dark));
    ctx
}

/// Run one egui pass and discard its texture delta (the test has no painter).
fn pass(ctx: &egui::Context, mut run: impl FnMut(&mut egui::Ui)) {
    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| run(ui));
    output.textures_delta.clear();
}

#[test]
fn the_scale_has_tight_sizes_line_heights_and_tracking() {
    let expected = [
        (TypeRole::Micro, "micro", 10.0, 14.0, 0.2),
        (TypeRole::Caption, "caption", 11.0, 15.0, 0.1),
        (TypeRole::Body, "body", 12.0, 16.0, 0.0),
        (TypeRole::BodyStrong, "body-strong", 12.0, 16.0, 0.0),
        (TypeRole::Title, "title", 13.0, 18.0, 0.0),
        (TypeRole::Heading, "heading", 16.0, 22.0, -0.1),
        (TypeRole::Display, "display", 24.0, 30.0, -0.2),
        (TypeRole::Data, "data", 12.0, 16.0, 0.0),
        (TypeRole::DataStrong, "data-strong", 12.0, 16.0, 0.0),
        (TypeRole::Code, "code", 11.0, 15.0, 0.0),
    ];
    assert_eq!(TypeRole::ALL.len(), expected.len());
    for (role, name, size, line_height, tracking) in expected {
        let style = role.style();
        assert_eq!(role.name(), name);
        assert_eq!(style.size, size, "{name} size");
        assert_eq!(style.line_height, line_height, "{name} line height");
        assert_eq!(style.tracking, tracking, "{name} tracking");
        assert!(style.size >= 10.0, "{name} is below the 10 px floor");
        assert!(
            style.line_height >= style.size && style.line_height <= style.size * 1.5,
            "{name} line height is not tight"
        );
        assert_eq!(role.font(), style.face.font(style.size));
        let tokens: Vec<String> = role.tokens().into_iter().map(|(key, _)| key).collect();
        assert_eq!(
            tokens,
            vec![
                format!("type.{name}.size"),
                format!("type.{name}.line-height"),
                format!("type.{name}.tracking"),
            ]
        );
    }
    // The interface scale is the seven steps from micro to display.
    assert_eq!(
        TypeRole::UI_SCALE,
        [
            TypeRole::Micro,
            TypeRole::Caption,
            TypeRole::Body,
            TypeRole::BodyStrong,
            TypeRole::Title,
            TypeRole::Heading,
            TypeRole::Display,
        ]
    );
    let scale = TypeRole::scale_tokens();
    assert_eq!(scale.len(), 21);
    assert_eq!(
        scale
            .iter()
            .find(|(k, _)| k == "type.display.size")
            .unwrap()
            .1,
        24.0
    );
    assert!(scale.chunks(3).all(|w| {
        w[0].0.ends_with(".size")
            && w[1].0.ends_with(".line-height")
            && w[2].0.ends_with(".tracking")
    }));
    assert_eq!(scale.len(), 21);
}

#[test]
fn each_role_uses_its_face() {
    use TypeRole::*;
    let cases = [
        (Micro, Face::DataMedium, "Inter"),
        (Caption, Face::Ui, "Source Sans 3"),
        (Body, Face::Ui, "Source Sans 3"),
        (BodyStrong, Face::UiStrong, "Source Sans 3"),
        (Title, Face::UiStrong, "Source Sans 3"),
        (Heading, Face::UiStrong, "Source Sans 3"),
        (Display, Face::UiStrong, "Source Sans 3"),
        (Data, Face::Data, "Inter"),
        (DataStrong, Face::DataStrong, "Inter"),
        (Code, Face::Code, "Source Code Pro"),
    ];
    for (role, face, family_name) in cases {
        assert_eq!(role.face(), face, "{}", role.name());
        assert_eq!(role.family_name(), family_name, "{}", role.name());
        assert_eq!(role.font().family, face.family(), "{}", role.name());
    }
    // Interface text and controls ask for the proportional family, which is
    // Source Sans 3 at the head of the chain.
    assert_eq!(Body.font().family, egui::FontFamily::Proportional);
    assert_eq!(Caption.font().family, egui::FontFamily::Proportional);
    assert_eq!(
        BodyStrong.font().family,
        egui::FontFamily::Name("grove-ui-strong".into())
    );
    assert_eq!(
        Title.font().family,
        egui::FontFamily::Name("grove-ui-strong".into())
    );
    assert_eq!(Code.font().family, egui::FontFamily::Monospace);
    assert_eq!(
        Data.font().family,
        egui::FontFamily::Name("grove-data".into())
    );
    assert_eq!(
        Micro.font().family,
        egui::FontFamily::Name("grove-data-medium".into())
    );
    assert_eq!(theme::body().size, 12.0);
    assert_eq!(theme::body_strong().size, 12.0);
    assert_eq!(theme::title().size, 13.0);
    assert_eq!(theme::heading().size, 16.0);
    assert_eq!(theme::display().size, 24.0);
    assert_eq!(theme::number().size, 12.0);
    assert_eq!(theme::micro().size, 10.0);
}

#[test]
fn the_bundled_fonts_are_installed_for_desktop_and_web() {
    let ctx = context();
    // Force one pass so the fonts are built, then inspect what is installed.
    let mut inspected = None;
    pass(&ctx, |ui| {
        let ctx = ui.ctx();
        inspected = Some(ctx.fonts(|f| {
            let defs = f.definitions();
            let chain =
                |family: &egui::FontFamily| defs.families.get(family).cloned().unwrap_or_default();
            (
                chain(&egui::FontFamily::Proportional),
                chain(&egui::FontFamily::Monospace),
                chain(&egui::FontFamily::Name("grove-ui-strong".into())),
                chain(&egui::FontFamily::Name("grove-data".into())),
                chain(&egui::FontFamily::Name("grove-data-medium".into())),
                chain(&egui::FontFamily::Name("grove-data-strong".into())),
                defs.font_data.len(),
            )
        }));
    });
    let families = inspected.expect("a pass ran");
    assert_eq!(families.0.first().map(String::as_str), Some("grove-ui"));
    assert!(families.0.iter().any(|f| f == "grove-data"));
    assert_eq!(families.1.first().map(String::as_str), Some("grove-code"));
    assert_eq!(
        families.2.first().map(String::as_str),
        Some("grove-ui-strong")
    );
    assert_eq!(families.3.first().map(String::as_str), Some("grove-data"));
    assert_eq!(
        families.4.first().map(String::as_str),
        Some("grove-data-medium")
    );
    assert_eq!(
        families.5.first().map(String::as_str),
        Some("grove-data-strong")
    );
    // Six bundled faces on top of egui's own fallback glyph fonts.
    assert!(families.6 >= 6 + 3, "font data count {}", families.6);

    // Every face covers basic Latin, digits and the punctuation the interface
    // prints (ellipsis, middle dot, dashes, percent).
    let latin =
        "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789 .,:;-_/()[]%·…—–+×±°";
    for face in Face::ALL {
        let font = face.font(12.0);
        let covered = ctx.fonts_mut(|f| f.has_glyphs(&font, latin));
        assert!(covered, "{face:?} misses an interface glyph");
    }
    // Inter carries the check and cross marks the overlays and toasts use.
    for face in [Face::Data, Face::DataMedium, Face::DataStrong] {
        let font = face.font(12.0);
        let covered = ctx.fonts_mut(|f| f.has_glyphs(&font, "✓×"));
        assert!(covered, "{face:?} misses ✓ or ×");
    }
}

#[test]
fn inter_digits_are_tabular_for_numeric_labels() {
    let ctx = context();
    pass(&ctx, |ui| {
        let ctx = ui.ctx();
        for role in [TypeRole::Data, TypeRole::DataStrong, TypeRole::Micro] {
            let widths: Vec<f32> = ('0'..='9')
                .map(|d| typography::measure(ctx, &d.to_string(), role))
                .collect();
            let first = widths[0];
            for (digit, width) in widths.iter().enumerate() {
                assert!(
                    (width - first).abs() < 0.01,
                    "{} digit {digit} advance {width} differs from {first}",
                    role.name()
                );
            }
            assert_eq!(
                typography::measure(ctx, "1111", role),
                typography::measure(ctx, "8888", role),
                "{}",
                role.name()
            );
        }
        // Whole numbers of the same length line up in columns.
        for (a, b) in [
            ("1,234.56", "9,876.54"),
            ("0.00", "8.88"),
            ("12 ms", "47 ms"),
            ("frame 96", "frame 41"),
        ] {
            let wa = typography::measure(ctx, a, TypeRole::Data);
            let wb = typography::measure(ctx, b, TypeRole::Data);
            assert!((wa - wb).abs() < 0.01, "{a} ({wa}) vs {b} ({wb})");
        }
        // The data role measures exactly what the Inter face measures, so the
        // tabular digits above come from the bundled Inter cut.
        let via_role = typography::measure(ctx, "1,234.56", TypeRole::Data);
        let mut job = egui::text::LayoutJob::single_section(
            "1,234.56".to_owned(),
            egui::TextFormat {
                font_id: Face::Data.font(12.0),
                color: egui::Color32::WHITE,
                ..Default::default()
            },
        );
        job.wrap.max_width = f32::INFINITY;
        let direct = ctx.fonts_mut(|f| f.layout_job(job)).size().x;
        assert!((via_role - direct).abs() < 0.01);
        // A numeric readout is wider for more digits, and the comma and minus
        // keep the column rhythm.
        assert!(
            typography::measure(ctx, "123456", TypeRole::Data)
                > typography::measure(ctx, "12345", TypeRole::Data)
        );
    });
}

#[test]
fn labels_truncate_with_an_ellipsis_instead_of_wrapping() {
    let ctx = context();
    let long = "Generation pipeline: primary trunk with wind, growth and seasons";
    pass(&ctx, |ui| {
        let ctx = ui.ctx();
        {
            // Text that fits is untouched.
            assert_eq!(
                typography::truncate_to_width(ctx, "Seed", TypeRole::Caption, 200.0),
                "Seed"
            );
            for width in [64.0, 96.0, 140.0, 180.0] {
                let shown = typography::truncate_to_width(ctx, long, TypeRole::Caption, width);
                assert!(shown.ends_with('…'), "{width}: {shown}");
                assert!(shown.chars().count() < long.chars().count());
                assert!(!shown.ends_with(" …"), "no space before the ellipsis");
                let measured = typography::measure(ctx, &shown, TypeRole::Caption);
                assert!(
                    measured <= width + 0.01,
                    "{width}: '{shown}' measures {measured}"
                );
                // Laid out, it is one row inside the same width.
                let galley = typography::layout(
                    ui,
                    long,
                    TypeRole::Caption,
                    egui::Color32::WHITE,
                    Some(width),
                );
                assert_eq!(galley.rows.len(), 1, "{width}");
                assert!(galley.size().x <= width + 0.01, "{width}");
                assert!(galley.text().ends_with('…'));
            }
            // Narrower widths show less text.
            let wide = typography::truncate_to_width(ctx, long, TypeRole::Caption, 180.0);
            let narrow = typography::truncate_to_width(ctx, long, TypeRole::Caption, 64.0);
            assert!(narrow.chars().count() < wide.chars().count());
            // The same rule holds for every interface role.
            for role in TypeRole::UI_SCALE {
                let shown = typography::truncate_to_width(ctx, long, role, 80.0);
                assert!(shown.ends_with('…'), "{}: {shown}", role.name());
                assert!(
                    typography::measure(ctx, &shown, role) <= 80.5,
                    "{}: {shown}",
                    role.name()
                );
            }
            // Without a width limit the full text stays on one row.
            let full = typography::layout(ui, long, TypeRole::Body, egui::Color32::WHITE, None);
            assert_eq!(full.rows.len(), 1);
            assert_eq!(full.text(), long);
        }
    });
}

#[test]
fn egui_text_styles_follow_the_scale() {
    let ctx = context();
    let theme = Theme::for_mode(ThemeMode::Light);
    theme::apply(&ctx, &theme);
    pass(&ctx, |ui| {
        let ctx = ui.ctx();
        let styles = &ui.style().text_styles;
        assert_eq!(styles[&egui::TextStyle::Body], theme::body());
        assert_eq!(styles[&egui::TextStyle::Button], theme::body_strong());
        assert_eq!(styles[&egui::TextStyle::Small], theme::caption());
        assert_eq!(styles[&egui::TextStyle::Heading], theme::heading());
        assert_eq!(styles[&egui::TextStyle::Monospace], theme::code());
        assert_eq!(
            styles[&egui::TextStyle::Name("title".into())],
            theme::title()
        );
        assert_eq!(
            styles[&egui::TextStyle::Name("label".into())],
            theme::caption()
        );
        assert_eq!(
            styles[&egui::TextStyle::Name("micro".into())],
            theme::micro()
        );
        assert_eq!(
            styles[&egui::TextStyle::Name("data".into())],
            theme::number()
        );
        // The fonts are the bundled ones after a theme change too.
        let first = ctx.fonts(|f| {
            f.definitions()
                .families
                .get(&egui::FontFamily::Proportional)
                .and_then(|chain| chain.first().cloned())
        });
        assert_eq!(first.as_deref(), Some("grove-ui"));
        let data = ctx.fonts(|f| {
            f.definitions()
                .families
                .get(&egui::FontFamily::Name("grove-data".into()))
                .and_then(|chain| chain.first().cloned())
        });
        assert_eq!(data.as_deref(), Some("grove-data"));
    });
}

#[test]
fn role_fonts_snap_to_whole_physical_pixels_at_windows_scales() {
    let ctx = context();
    // (scale factor, caption pixels, title pixels)
    for (ppp, caption_px, title_px) in [
        (1.0_f32, 11.0_f32, 13.0_f32),
        (1.25, 14.0, 16.0),
        (1.5, 17.0, 20.0),
    ] {
        ctx.set_zoom_factor(ppp);
        pass(&ctx, |_| {});
        assert!((ctx.pixels_per_point() - ppp).abs() < 1e-4);
        typography::sync_scale(&ctx);
        pass(&ctx, |ui| {
            let _ = ui.label("scale");
            let caption = theme::caption();
            let title = theme::title();
            let body = theme::body();
            assert!(
                (caption.size * ppp - caption_px).abs() < 1e-4,
                "caption at {ppp} is {} px, expected {caption_px}",
                caption.size * ppp
            );
            assert!(
                (title.size * ppp - title_px).abs() < 1e-4,
                "title at {ppp} is {} px, expected {title_px}",
                title.size * ppp
            );
            assert!(
                (body.size * ppp - (body.size * ppp).round()).abs() < 1e-4,
                "body at {ppp} is not whole-pixel"
            );
            for role in TypeRole::ALL {
                let font = role.font_at(ppp);
                assert!(
                    (font.size * ppp - (font.size * ppp).round()).abs() < 1e-4,
                    "{} at {ppp} is not whole-pixel",
                    role.name()
                );
            }
        });
    }
    // Back to 1.0 so the thread's remembered scale does not leak.
    ctx.set_zoom_factor(1.0);
    pass(&ctx, |_| {});
    typography::sync_scale(&ctx);
}

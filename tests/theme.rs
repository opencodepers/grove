//! Grove's theme is the shared `opencodepers-ui` kit at tag `v0.2.0`:
//! GROVE accent, Dense density, the kit's fonts and visuals. These tests prove
//! the adapter reads the kit palette for both modes, installs the kit theme on
//! the context, keeps the saved theme choice, and uses the kit's fonts.

use eframe::egui;
use grove::app::UiOptions;
use grove::theme::{
    self, ACCENT, DENSITY, FONT_BODY, FONT_CAPTION, FONT_DISPLAY, FONT_FAMILY, FONT_HEADING,
    FONT_MONO, FONT_SMALL, FONT_TITLE, Theme, ThemeMode, hex, mix, palette_tokens,
};
use opencodepers_ui::{Density, GROVE, Mode, Theme as KitTheme, ThemeExt};

#[test]
fn grove_uses_the_grove_accent_and_dense_density_from_the_kit() {
    assert_eq!(ACCENT, GROVE);
    assert_eq!(ACCENT.name, "Grove");
    assert_eq!(ACCENT.fill, 0x12805C);
    assert_eq!(ACCENT.on_dark, 0x7CDDB4);
    assert_eq!(DENSITY, Density::Dense);
    for mode in [ThemeMode::Dark, ThemeMode::Light] {
        let theme = Theme::for_mode(mode);
        assert_eq!(theme.kit.accent, GROVE);
        assert_eq!(theme.kit.mode, mode.to_kit());
        assert_eq!(theme.kit.density, DENSITY);
        assert_eq!(theme.kit.metrics.control, 22.0);
        assert_eq!(theme.kit.metrics.gap, 3.0);
        assert_eq!(theme.kit.metrics.pad, 7.0);
        assert_eq!(hex(theme.kit.palette.accent), 0x12805C);
        assert_eq!(theme.palette.accent_default, theme.kit.palette.accent);
    }
}

#[test]
fn dark_theme_reads_the_kit_grove_dark_palette() {
    let theme = Theme::dark();
    let kit = theme.kit.palette;
    assert_eq!(theme.mode, ThemeMode::Dark);
    assert_eq!(hex(theme.palette.bg_canvas), 0x1D1D1D);
    assert_eq!(hex(theme.palette.bg_surface), 0x323232);
    assert_eq!(hex(theme.palette.bg_raised), 0x3A3A3A);
    assert_eq!(hex(theme.palette.bg_overlay), 0x2C2C2C);
    assert_eq!(hex(theme.palette.bg_sunken), 0x262626);
    assert_eq!(hex(theme.palette.bg_hover), 0x3F3F3F);
    assert_eq!(hex(theme.palette.border_subtle), 0x454545);
    assert_eq!(hex(theme.palette.border_strong), 0x8E8E8E);
    assert_eq!(hex(theme.palette.text_primary), 0xEFEFEF);
    assert_eq!(hex(theme.palette.text_secondary), 0xD0D0D0);
    assert_eq!(hex(theme.palette.accent_default), hex(kit.accent));
    assert_eq!(hex(theme.palette.accent_text), hex(kit.on_accent));
    assert_eq!(hex(theme.palette.accent_faint), hex(kit.accent_soft));
    assert_eq!(theme.palette.bg_canvas, kit.canvas);
    assert_eq!(theme.palette.bg_surface, kit.surface);
    assert_eq!(theme.palette.border_strong, kit.border_strong);
    assert_eq!(theme.palette.text_primary, kit.text);
    assert_eq!(theme.palette.text_secondary, kit.text_muted);
    assert_eq!(theme.palette.focus, kit.accent_text);
    assert_eq!(theme.palette.selection, kit.accent_soft);
    assert_eq!(theme.palette.status_up_text, kit.accent_text);
    assert_eq!(
        theme.palette.status_down_text,
        theme.tokens.semantic.status.danger.text
    );
}

#[test]
fn light_theme_reads_the_kit_grove_light_palette() {
    let theme = Theme::light();
    let kit = KitTheme::new(GROVE, Mode::Light, Density::Dense).palette;
    assert_eq!(theme.mode, ThemeMode::Light);
    assert_eq!(theme.palette.bg_canvas, kit.canvas);
    assert_eq!(theme.palette.bg_surface, kit.surface);
    assert_eq!(theme.palette.bg_raised, kit.control);
    assert_eq!(theme.palette.bg_overlay, kit.overlay);
    assert_eq!(theme.palette.bg_sunken, kit.well);
    assert_eq!(theme.palette.border_subtle, kit.border);
    assert_eq!(theme.palette.border_strong, kit.border_strong);
    assert_eq!(theme.palette.text_primary, kit.text);
    assert_eq!(theme.palette.text_secondary, kit.text_muted);
    assert_eq!(theme.palette.accent_default, kit.accent);
    assert_eq!(hex(theme.palette.accent_default), 0x12805C);
    assert_eq!(theme.palette.accent_text, kit.on_accent);
    assert_eq!(theme.palette.accent_faint, kit.accent_soft);
    assert_eq!(theme.palette.focus, kit.accent_text);
    assert_eq!(theme.palette.selection, kit.accent_soft);
    assert_eq!(
        theme.palette.status_down_text,
        theme.tokens.semantic.status.danger.text
    );
}

#[test]
fn every_palette_field_is_mapped_from_the_kit_theme() {
    for theme in [Theme::dark(), Theme::light()] {
        let fields = palette_tokens(&theme.palette);
        assert_eq!(fields.len(), 26);
        let kit = &theme.kit.palette;
        let get = |name: &str| {
            fields
                .iter()
                .find(|(token, _)| *token == name)
                .unwrap_or_else(|| panic!("{name} is missing"))
                .1
        };
        assert_eq!(get("bg.canvas"), kit.canvas);
        assert_eq!(get("bg.surface"), kit.surface);
        assert_eq!(get("bg.raised"), kit.control);
        assert_eq!(get("bg.overlay"), kit.overlay);
        assert_eq!(get("bg.sunken"), kit.well);
        assert_eq!(get("bg.hover"), kit.control_hover);
        assert_eq!(get("border.subtle"), kit.border);
        assert_eq!(get("border.strong"), kit.border_strong);
        assert_eq!(get("text.primary"), kit.text);
        assert_eq!(get("text.secondary"), kit.text_muted);
        assert_eq!(get("text.muted"), kit.text_faint);
        assert_eq!(get("accent.default"), kit.accent);
        assert_eq!(get("accent.text"), kit.on_accent);
        assert_eq!(get("accent.faint"), kit.accent_soft);
        assert_eq!(get("selection"), kit.accent_soft);
        assert_eq!(get("pressed"), kit.control_active);
        // Warning and info are small Grove extras because the kit has no
        // warning or info roles; they still follow light and dark mode.
        assert_ne!(get("status.warning.text"), kit.text);
        assert_ne!(get("status.info.text"), kit.text);
    }
}

#[test]
fn light_and_dark_differ_in_the_expected_tokens() {
    let light = Theme::light();
    let dark = Theme::dark();
    for field in [
        "bg.canvas",
        "bg.surface",
        "bg.raised",
        "bg.overlay",
        "bg.sunken",
        "bg.hover",
    ] {
        assert_ne!(
            field_value(&light, field),
            field_value(&dark, field),
            "{field}"
        );
    }
    assert_ne!(light.palette.border_subtle, dark.palette.border_subtle);
    assert_ne!(light.palette.border_strong, dark.palette.border_strong);
    assert_ne!(light.palette.text_primary, dark.palette.text_primary);
    assert_ne!(light.palette.text_secondary, dark.palette.text_secondary);
    assert_ne!(light.palette.text_muted, dark.palette.text_muted);
    assert_ne!(light.palette.accent_faint, dark.palette.accent_faint);
    assert_ne!(light.palette.selection, dark.palette.selection);
    assert_ne!(light.palette.status_up_text, dark.palette.status_up_text);
    assert_ne!(
        light.palette.status_down_text,
        dark.palette.status_down_text
    );
    assert_ne!(
        light.palette.status_warning_text,
        dark.palette.status_warning_text
    );
    assert_ne!(
        light.palette.status_info_text,
        dark.palette.status_info_text
    );
    assert_eq!(light.type_scale, dark.type_scale);
    assert_eq!(light.spacing, dark.spacing);
    assert_eq!(light.controls, dark.controls);
}

fn field_value(theme: &Theme, token: &str) -> u32 {
    let (_, color) = palette_tokens(&theme.palette)
        .into_iter()
        .find(|(name, _)| *name == token)
        .expect("token");
    hex(color)
}

#[test]
fn spacing_and_shape_tokens_match_the_dense_scale() {
    for t in [Theme::light(), Theme::dark()] {
        assert_eq!(t.spacing.grid, 4.0);
        assert_eq!(t.spacing.space_1, 4.0);
        assert_eq!(t.spacing.space_2, 8.0);
        assert_eq!(t.spacing.space_3, 12.0);
        assert_eq!(t.spacing.space_4, 16.0);
        assert_eq!(t.spacing.space_5, 20.0);
        assert_eq!(t.spacing.space_6, 24.0);
        assert_eq!(t.spacing.space_8, 32.0);
        assert_eq!(t.spacing.space_10, 40.0);
        assert_eq!(t.spacing.radius_xs, 2.0);
        assert_eq!(t.spacing.radius_sm, 4.0);
        assert_eq!(t.spacing.radius_md, 6.0);
        assert_eq!(t.spacing.radius_lg, 8.0);
        assert_eq!(t.spacing.row_dense, 20.0);
        assert_eq!(t.spacing.control_dense, 22.0);
        assert_eq!(t.spacing.target_min, 22.0);
        assert_eq!(t.kit.metrics, {
            let mut metrics = opencodepers_ui::Metrics::new(DENSITY);
            metrics.font = FONT_BODY;
            metrics.font_small = FONT_SMALL;
            metrics
        });

        assert_eq!(theme::space::SPACE_0, 0.0);
        assert_eq!(theme::space::SPACE_1, 4.0);
        assert_eq!(theme::space::SPACE_2, 8.0);
        assert_eq!(theme::space::SPACE_3, 12.0);
        assert_eq!(theme::space::SPACE_4, 16.0);
        assert_eq!(theme::space::SPACE_5, 20.0);
        assert_eq!(theme::space::SPACE_6, 24.0);
        assert_eq!(theme::space::SPACE_8, 32.0);
        assert_eq!(theme::space::SPACE_10, 40.0);
        assert_eq!(theme::SHAPE_XS, 2);
        assert_eq!(theme::SHAPE_S, 4);
        assert_eq!(theme::SHAPE_M, 6);
        assert_eq!(theme::SHAPE_XL, 8);
    }
}

#[test]
fn type_scale_matches_the_dense_workstation_scale() {
    assert_eq!(FONT_DISPLAY, 24.0);
    assert_eq!(FONT_TITLE, 13.0);
    assert_eq!(FONT_HEADING, 16.0);
    assert_eq!(FONT_BODY, 12.0);
    assert_eq!(FONT_SMALL, 11.0);
    assert_eq!(FONT_CAPTION, 11.0);
    assert_eq!(FONT_MONO, 11.0);
    for t in [Theme::light(), Theme::dark()] {
        assert_eq!(t.type_scale.label, 11.0);
        assert_eq!(t.type_scale.body, 12.0);
        assert_eq!(t.type_scale.header, 16.0);
        assert_eq!(t.type_scale.title, 13.0);
        assert_eq!(t.type_scale.line_height, 16.0);
        assert_eq!(t.controls.border, 1.0);
        assert_eq!(t.controls.divider, 1.0);
    }
}

#[test]
fn dark_is_the_default_theme() {
    assert_eq!(ThemeMode::default(), ThemeMode::Dark);
    assert_eq!(Theme::for_mode(ThemeMode::default()).mode, ThemeMode::Dark);
    assert_eq!(UiOptions::app().theme, ThemeMode::Dark);
    assert_eq!(UiOptions::showcase().theme, ThemeMode::Dark);
    assert_eq!(ThemeMode::Dark.label(), "Dark");
    assert_eq!(ThemeMode::Light.label(), "Light");
}

#[test]
fn apply_installs_the_kit_theme_and_dense_styles_for_both_modes() {
    let ctx = egui::Context::default();
    assert!(theme::install_fonts(&ctx));
    for theme in [Theme::dark(), Theme::light()] {
        theme::apply(&ctx, &theme);
        let installed = ThemeExt::theme(&ctx);
        assert_eq!(installed, theme.kit);
        assert_eq!(installed.accent, GROVE);
        assert_eq!(installed.density, DENSITY);
        for egui_theme in [egui::Theme::Dark, egui::Theme::Light] {
            let style = ctx.style_of(egui_theme);
            assert_eq!(style.visuals.panel_fill, theme.palette.bg_surface);
            assert_eq!(style.visuals.window_fill, theme.palette.bg_overlay);
            assert_eq!(style.visuals.extreme_bg_color, theme.palette.bg_sunken);
            assert_eq!(style.visuals.faint_bg_color, theme.palette.bg_raised);
            assert_eq!(
                style.visuals.override_text_color,
                Some(theme.palette.text_primary)
            );
            assert_eq!(
                style.text_styles.get(&egui::TextStyle::Body).unwrap().size,
                FONT_BODY
            );
        }
    }
}

#[test]
fn the_bundled_fonts_come_from_the_typography_layer() {
    assert_eq!(FONT_FAMILY, "Source Sans 3");
    assert_eq!(theme::FONT_DATA_FAMILY, "Inter");
    assert_eq!(theme::FONT_MONO_FAMILY, "Source Code Pro");
    let ctx = egui::Context::default();
    assert!(theme::install_fonts(&ctx));
    let theme = Theme::dark();
    theme::apply(&ctx, &theme);
    assert_eq!(theme::regular(12.0).size, 12.0);
    assert_eq!(theme::mono(11.0).size, 11.0);
    assert_eq!(theme::data(12.0).size, 12.0);
    assert!(matches!(
        theme::regular(12.0).family,
        egui::FontFamily::Proportional
    ));
    assert!(matches!(
        theme::semibold(),
        egui::FontFamily::Name(name) if name.as_ref() == "grove-ui-strong"
    ));
    assert!(matches!(
        &theme::semibold_at(12.0).family,
        egui::FontFamily::Name(name) if name.as_ref() == "grove-ui-strong"
    ));
    assert!(matches!(
        &theme::data(12.0).family,
        egui::FontFamily::Name(name) if name.as_ref() == "grove-data"
    ));
    assert!(matches!(
        &theme::mono(11.0).family,
        egui::FontFamily::Monospace
    ));
}

#[test]
fn the_theme_choice_is_saved_and_loaded() {
    let directory = tempfile::tempdir().expect("temporary folder");
    let path = directory.path().join("Grove").join("settings.json");
    assert_eq!(theme::load_saved_mode(&path), None);

    theme::save_mode_to(&path, ThemeMode::Light).expect("save light");
    assert_eq!(theme::load_saved_mode(&path), Some(ThemeMode::Light));

    theme::save_mode_to(&path, ThemeMode::Dark).expect("save dark");
    assert_eq!(theme::load_saved_mode(&path), Some(ThemeMode::Dark));

    std::fs::write(&path, "not json").expect("write bad settings");
    assert_eq!(theme::load_saved_mode(&path), None);
}

#[test]
fn mix_uses_kit_palette_colours() {
    let a = egui::Color32::from_rgb(0, 0, 0);
    let b = egui::Color32::from_rgb(100, 200, 40);
    assert_eq!(mix(a, b, 0.5), egui::Color32::from_rgb(50, 100, 20));
    assert_eq!(
        Theme::dark().accent_hover(),
        Theme::dark().kit.palette.accent_hover
    );
}

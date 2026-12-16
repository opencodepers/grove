//! Grove's Ember skin. These tests prove the token sets load, match Stream's
//! Ember DS values, differ between the light and dark themes, and that the
//! bundled fonts and the saved theme choice work.

use eframe::egui;
use grove::app::UiOptions;
use grove::ember_tokens::{self, DARK, LIGHT, metrics};
use grove::theme::{
    self, FONT_BODY, FONT_CAPTION, FONT_DISPLAY, FONT_FAMILY, FONT_HEADING, FONT_MONO, FONT_SMALL,
    FONT_TITLE, TOKENS, Theme, ThemeMode, hex, palette_tokens,
};

#[test]
fn dark_theme_loads_the_ember_dark_tokens() {
    let palette = ember_tokens::DARK;
    assert_eq!(hex(palette.bg_canvas), 0x111214);
    assert_eq!(hex(palette.bg_surface), 0x17191C);
    assert_eq!(hex(palette.bg_raised), 0x1D2024);
    assert_eq!(hex(palette.bg_overlay), 0x24272C);
    assert_eq!(hex(palette.bg_sunken), 0x0C0D0F);
    assert_eq!(hex(palette.bg_hover), 0x2B2F35);
    assert_eq!(hex(palette.border_subtle), 0x2A2E34);
    assert_eq!(hex(palette.border_strong), 0x40464F);
    assert_eq!(hex(palette.text_primary), 0xF2F3F5);
    assert_eq!(hex(palette.text_secondary), 0xC5C9CF);
    assert_eq!(hex(palette.text_muted), 0xAAB0B8);
    assert_eq!(hex(palette.text_disabled), 0x969DA7);
    assert_eq!(hex(palette.accent_default), 0xE2E5EA);
    assert_eq!(hex(palette.accent_text), 0x111214);
    assert_eq!(hex(palette.accent_faint), 0x26292F);
    assert_eq!(hex(palette.status_up_text), 0x8DD8A9);
    assert_eq!(hex(palette.status_down_text), 0xF3A0A5);
    assert_eq!(hex(palette.status_warning_text), 0xEBC788);
    assert_eq!(hex(palette.status_info_text), 0x9DBEEB);
    assert_eq!(hex(palette.focus), 0xF2F3F5);
    assert_eq!(hex(palette.selection), 0x30343C);
    assert_eq!(hex(palette.pressed), 0x343941);

    let theme = Theme::dark();
    assert_eq!(theme.mode, ThemeMode::Dark);
    assert_eq!(theme.palette, DARK);
}

#[test]
fn light_theme_loads_the_ember_light_tokens() {
    let palette = ember_tokens::LIGHT;
    assert_eq!(hex(palette.bg_canvas), 0xF4F3F0);
    assert_eq!(hex(palette.bg_surface), 0xFFFFFF);
    assert_eq!(hex(palette.bg_raised), 0xFAF9F7);
    assert_eq!(hex(palette.bg_overlay), 0xFFFFFF);
    assert_eq!(hex(palette.bg_sunken), 0xE9E8E4);
    assert_eq!(hex(palette.bg_hover), 0xEFEEEA);
    assert_eq!(hex(palette.border_subtle), 0xDCDAD4);
    assert_eq!(hex(palette.border_strong), 0xB9B7B0);
    assert_eq!(hex(palette.text_primary), 0x1B1D20);
    assert_eq!(hex(palette.text_secondary), 0x3D434B);
    assert_eq!(hex(palette.text_muted), 0x4D555F);
    assert_eq!(hex(palette.text_disabled), 0x5D6570);
    assert_eq!(hex(palette.accent_default), 0x1B1D20);
    assert_eq!(hex(palette.accent_text), 0xFFFFFF);
    assert_eq!(hex(palette.accent_faint), 0xE9E8E4);
    assert_eq!(hex(palette.status_up_text), 0x14643B);
    assert_eq!(hex(palette.status_down_text), 0xA12D36);
    assert_eq!(hex(palette.status_warning_text), 0x754E06);
    assert_eq!(hex(palette.status_info_text), 0x28578F);
    assert_eq!(hex(palette.focus), 0x1B1D20);
    assert_eq!(hex(palette.selection), 0xDFDDD7);
    assert_eq!(hex(palette.pressed), 0xDFDDD7);

    let theme = Theme::light();
    assert_eq!(theme.mode, ThemeMode::Light);
    assert_eq!(theme.palette, LIGHT);
}

#[test]
fn every_palette_field_matches_the_token_table() {
    for theme in [Theme::dark(), Theme::light()] {
        let dark = theme.mode == ThemeMode::Dark;
        let fields = palette_tokens(&theme.palette);
        assert_eq!(fields.len(), TOKENS.len());
        for (name, color) in fields {
            let (_, dark_hex, light_hex) = TOKENS
                .iter()
                .find(|(token, _, _)| *token == name)
                .unwrap_or_else(|| panic!("{name} is not in the Ember token table"));
            let expected = if dark { *dark_hex } else { *light_hex };
            assert_eq!(hex(color), expected, "{name} does not match its token");
        }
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
    assert_ne!(light.palette.accent_default, dark.palette.accent_default);
    assert_ne!(light.palette.accent_text, dark.palette.accent_text);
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
fn radii_spacing_and_motion_match_the_ember_tokens() {
    for t in [Theme::light(), Theme::dark()] {
        assert_eq!(metrics::SPACE_1, 4.0);
        assert_eq!(metrics::SPACE_2, 8.0);
        assert_eq!(metrics::SPACE_3, 12.0);
        assert_eq!(metrics::SPACE_4, 16.0);
        assert_eq!(metrics::RADIUS_SM, 4);
        assert_eq!(metrics::RADIUS_MD, 6);
        assert_eq!(metrics::RADIUS_LG, 8);
        assert_eq!(metrics::ROW_DENSE, 22.0);
        assert_eq!(metrics::ROW_COMFORTABLE, 28.0);
        assert_eq!(metrics::CONTROL_DENSE, 22.0);
        assert_eq!(metrics::TARGET_MIN, 22.0);
        assert_eq!(metrics::PANEL_MIN, 200.0);
        assert_eq!(metrics::PANEL_MAX, 480.0);
        assert_eq!(metrics::MOTION_FAST, 0.090);
        assert_eq!(metrics::MOTION_BASE, 0.160);
        assert_eq!(metrics::MOTION_SLOW, 0.240);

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
        assert_eq!(t.spacing.row_dense, 22.0);
        assert_eq!(t.spacing.row_comfortable, 28.0);
        assert_eq!(t.spacing.control_dense, 22.0);
        assert_eq!(t.spacing.target_min, 22.0);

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
fn type_scale_matches_ember() {
    assert_eq!(FONT_DISPLAY, 24.0);
    assert_eq!(FONT_TITLE, 12.0);
    assert_eq!(FONT_HEADING, 12.0);
    assert_eq!(FONT_BODY, 12.0);
    assert_eq!(FONT_SMALL, 11.0);
    assert_eq!(FONT_CAPTION, 11.0);
    assert_eq!(FONT_MONO, 11.0);
    for t in [Theme::light(), Theme::dark()] {
        assert_eq!(t.type_scale.label, 11.0);
        assert_eq!(t.type_scale.body, 12.0);
        assert_eq!(t.type_scale.header, 12.0);
        assert_eq!(t.type_scale.title, 12.0);
        assert_eq!(t.type_scale.line_height, 16.0);
        assert_eq!(t.controls.border, 1.0);
        assert_eq!(t.controls.divider, 1.0);
        assert_eq!(t.controls.hover_fade, 0.090);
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
fn apply_installs_the_ember_visuals_for_both_themes() {
    let ctx = egui::Context::default();
    assert!(theme::install_fonts(&ctx));
    for theme in [Theme::dark(), Theme::light()] {
        theme::apply(&ctx, &theme);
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
fn the_bundled_fonts_are_inter_and_jetbrains_mono() {
    assert_eq!(FONT_FAMILY, "Inter");
    assert_eq!(theme::FONT_MONO_FAMILY, "JetBrains Mono");
    for bytes in [
        theme::FONT_REGULAR,
        theme::FONT_MEDIUM,
        theme::FONT_SEMIBOLD,
        theme::FONT_BOLD,
        theme::FONT_MONO_REGULAR,
        theme::FONT_MONO_MEDIUM,
    ] {
        assert!(bytes.len() > 4);
        assert!(
            bytes.starts_with(&[0, 1, 0, 0])
                || bytes.starts_with(b"OTTO")
                || bytes.starts_with(b"true")
                || bytes.starts_with(b"ttcf"),
            "the bundled file is not a font"
        );
    }
    let ctx = egui::Context::default();
    assert!(theme::install_fonts(&ctx));
}

#[test]
fn the_font_licences_are_shipped() {
    let inter = include_str!("../assets/fonts/Inter-OFL.txt");
    let mono = include_str!("../assets/fonts/JetBrainsMono-OFL.txt");
    assert!(inter.contains("SIL OPEN FONT LICENSE"));
    assert!(inter.contains("Inter"));
    assert!(mono.contains("SIL OPEN FONT LICENSE"));
    assert!(mono.contains("JetBrains Mono"));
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

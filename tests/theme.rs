//! The Spectrum skin is a set of values. These tests prove every documented
//! value, the two themes, the token-only palette and the bundled font.

use eframe::egui;
use grove::theme::{self, FONT_FAMILY, FONT_REGULAR, FONT_SEMIBOLD, TOKENS, Theme, ThemeMode, hex};

#[test]
fn light_theme_has_the_documented_values() {
    let t = Theme::light();
    assert_eq!(t.mode, ThemeMode::Light);
    assert_eq!(hex(t.palette.app_bg), 0xFFFFFF);
    assert_eq!(hex(t.palette.panel_bg), 0xF8F8F8);
    assert_eq!(hex(t.palette.raised), 0xF8F8F8);
    assert_eq!(hex(t.palette.divider), 0xE6E6E6);
    assert_eq!(hex(t.palette.border), 0xD5D5D5);
    assert_eq!(hex(t.palette.text), 0x222222);
    assert_eq!(hex(t.palette.text_secondary), 0x6D6D6D);
    assert_eq!(hex(t.palette.text_disabled), 0x909090);
    assert_eq!(hex(t.palette.accent), 0x1473E6);
    assert_eq!(hex(t.palette.accent_hover), 0x378EF0);
    assert_eq!(hex(t.palette.accent_pressed), 0x2680EB);
    assert_eq!(hex(t.palette.accent_down), 0x0D66D0);
    assert_eq!(hex(t.palette.selected_bg), 0xAADBFF);
    assert_eq!(hex(t.palette.error), 0xEE2323);
    assert_eq!(hex(t.palette.notice), 0xE68619);
    assert_eq!(hex(t.palette.positive), 0x2D9D78);
    assert_eq!(hex(t.palette.handle_outline), 0xB3B3B3);
    assert_eq!(hex(t.palette.field_bg), 0xFFFFFF);
    assert_eq!(hex(t.palette.white), 0xFFFFFF);
}

#[test]
fn dark_theme_has_the_documented_values() {
    let t = Theme::dark();
    assert_eq!(t.mode, ThemeMode::Dark);
    assert_eq!(hex(t.palette.app_bg), 0x252525);
    assert_eq!(hex(t.palette.panel_bg), 0x2C2C2C);
    assert_eq!(hex(t.palette.raised), 0x323232);
    assert_eq!(hex(t.palette.divider), 0x3E3E3E);
    assert_eq!(hex(t.palette.border), 0x4A4A4A);
    assert_eq!(hex(t.palette.text), 0xD5D5D5);
    assert_eq!(hex(t.palette.text_secondary), 0x909090);
    assert_eq!(hex(t.palette.text_disabled), 0x909090);
    assert_eq!(hex(t.palette.accent), 0x2680EB);
    assert_eq!(hex(t.palette.accent_hover), 0x378EF0);
    assert_eq!(hex(t.palette.accent_pressed), 0x1473E6);
    assert_eq!(hex(t.palette.accent_down), 0x0D66D0);
    assert_eq!(hex(t.palette.selected_bg), 0x0D66D0);
    assert_eq!(hex(t.palette.error), 0xEE2323);
    assert_eq!(hex(t.palette.notice), 0xE68619);
    assert_eq!(hex(t.palette.positive), 0x2D9D78);
    assert_eq!(hex(t.palette.handle_outline), 0xB3B3B3);
    assert_eq!(hex(t.palette.field_bg), 0x323232);
    assert_eq!(hex(t.palette.white), 0xFFFFFF);
}

#[test]
fn type_spacing_and_controls_match_the_spec() {
    for t in [Theme::light(), Theme::dark()] {
        assert_eq!(t.type_scale.label, 12.0);
        assert_eq!(t.type_scale.body, 13.0);
        assert_eq!(t.type_scale.header, 16.0);
        assert_eq!(t.type_scale.title, 18.0);
        assert_eq!(t.type_scale.line_height, 1.25);

        assert_eq!(t.spacing.grid, 4.0);
        assert_eq!(t.spacing.gap_2, 2.0);
        assert_eq!(t.spacing.gap_4, 4.0);
        assert_eq!(t.spacing.gap_8, 8.0);
        assert_eq!(t.spacing.gap_12, 12.0);
        assert_eq!(t.spacing.gap_16, 16.0);
        assert_eq!(t.spacing.gap_24, 24.0);
        assert_eq!(t.spacing.radius, 4.0);
        assert_eq!(t.spacing.row, 24.0);
        assert_eq!(t.spacing.control, 32.0);

        assert_eq!(t.controls.primary_height, 32.0);
        assert_eq!(t.controls.secondary_height, 32.0);
        assert_eq!(t.controls.field_height, 32.0);
        assert_eq!(t.controls.slider_track, 2.0);
        assert_eq!(t.controls.slider_handle, 12.0);
        assert_eq!(t.controls.value_width, 56.0);
        assert_eq!(t.controls.border, 1.0);
        assert_eq!(t.controls.divider, 1.0);
        assert_eq!(t.controls.hover_fade, 0.1);
    }
}

#[test]
fn light_and_dark_differ_where_they_should() {
    let light = Theme::light();
    let dark = Theme::dark();
    assert_ne!(light.palette.app_bg, dark.palette.app_bg);
    assert_ne!(light.palette.panel_bg, dark.palette.panel_bg);
    assert_ne!(light.palette.text, dark.palette.text);
    assert_ne!(light.palette.accent, dark.palette.accent);
    assert_ne!(light.palette.selected_bg, dark.palette.selected_bg);
    assert_eq!(light.palette.accent_hover, dark.palette.accent_hover);
    assert_eq!(light.type_scale, dark.type_scale);
    assert_eq!(light.spacing, dark.spacing);
    assert_eq!(light.controls, dark.controls);
}

#[test]
fn palette_uses_only_the_token_list() {
    for t in [Theme::light(), Theme::dark()] {
        for (name, color) in t.palette.colors() {
            let value = hex(color);
            assert!(
                TOKENS.iter().any(|(_, token)| *token == value),
                "{name} #{value:06X} is not in the token list"
            );
        }
    }
    for (name, value) in TOKENS {
        assert!(
            (0..=0xFFFFFF).contains(value),
            "{name} is not a 24-bit colour"
        );
    }
}

#[test]
fn the_bundled_font_is_source_sans_3() {
    assert_eq!(FONT_FAMILY, "Source Sans 3");
    for bytes in [FONT_REGULAR, FONT_SEMIBOLD] {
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
fn the_font_licence_is_shipped() {
    let licence = include_str!("../assets/fonts/OFL.txt");
    assert!(licence.contains("SIL OPEN FONT LICENSE"));
    assert!(licence.contains("Source"));
}

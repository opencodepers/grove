//! The three-tier token system: completeness, semantic resolution in both
//! themes, WCAG AA contrast for every ink-on-surface pair, and a guard that
//! no widget module hard-codes a colour.

use grove::ui::tokens::{
    self, Components, Core, Density, Mode, RAMP_STEPS, Semantic, Theme, contrast, space,
};

fn themes() -> [Theme; 2] {
    [Theme::light(), Theme::dark()]
}

#[test]
fn tier_one_core_scales_are_complete() {
    for theme in themes() {
        let core: &Core = &theme.core;
        for (name, ramp) in [
            ("neutral", core.neutral),
            ("accent", core.accent),
            ("success", core.success),
            ("warning", core.warning),
            ("danger", core.danger),
            ("info", core.info),
        ] {
            assert_eq!(ramp.steps.len(), 13, "{name} ramp length");
            assert_eq!(RAMP_STEPS.len(), 13);
            // A full ramp runs light to dark and every step is distinct.
            for pair in ramp.steps.windows(2) {
                assert!(
                    tokens::luminance(pair[0]) > tokens::luminance(pair[1]),
                    "{name} ramp is not ordered light to dark: {:?}",
                    ramp.steps
                );
            }
            assert_eq!(ramp.tokens(name).len(), 13);
            for (step, colour) in RAMP_STEPS.iter().zip(ramp.steps.iter()) {
                assert_eq!(ramp.named(step), Some(*colour));
            }
        }
        // Radii, border widths, spacing, z, motion and elevation.
        let radius = core.radius.tokens();
        assert_eq!(radius.len(), 6);
        assert!(radius.iter().any(|(name, _)| *name == "radius.sm"));
        assert_eq!(core.border.tokens().len(), 4);
        assert_eq!(core.border.thin, 1.0);
        assert_eq!(core.border.focus, 2.0);
        for (name, value) in space::TOKENS {
            if value > 2.0 {
                assert_eq!(value % 4.0, 0.0, "{name} is off the 4 px rhythm");
            }
        }
        let z = core.z.tokens();
        assert_eq!(z.len(), 8);
        for pair in z.windows(2) {
            assert!(pair[0].1 < pair[1].1, "z layers are not ordered");
        }
        assert_eq!(core.z.base, 0);
        assert!(core.z.modal > core.z.dropdown);
        assert!(core.z.toast > core.z.modal);
        assert_eq!(core.motion.tokens().len(), 4);
        assert!(core.motion.fast < core.motion.base);
        assert!(core.motion.base < core.motion.slow);
        assert_eq!(core.elevation.tokens().len(), 4);
        assert!(core.elevation.modal.offset_y > core.elevation.overlay.offset_y);
    }
}

#[test]
fn tier_two_semantic_tokens_resolve_in_both_themes() {
    for theme in themes() {
        let semantic: &Semantic = &theme.semantic;
        let colours = semantic.colour_tokens();
        // 8 surfaces + 7 ink + 4 borders + 2 focus + 5 status families x 7.
        assert_eq!(colours.len(), 8 + 7 + 4 + 2 + 35);
        for (name, colour) in &colours {
            assert_eq!(colour.a(), 255, "{name} is not opaque");
        }
        for (name, colour) in semantic.surface.all() {
            assert_ne!(colour, eframe::egui::Color32::TRANSPARENT, "surface.{name}");
        }
        for (name, colour) in semantic.ink.on_surfaces() {
            assert_ne!(colour, eframe::egui::Color32::TRANSPARENT, "ink.{name}");
        }
        for (family, role) in semantic.status.all() {
            assert_eq!(role.on, semantic.ink.on_status, "{family}.on");
            assert_ne!(role.fill, role.soft, "{family} fill and soft differ");
            assert_ne!(role.text, role.soft, "{family} text differs from soft");
        }
        // The Grove accent keeps its exact fill in both themes.
        assert_eq!(
            semantic.status.accent.fill,
            tokens::rgb_bytes(0x12, 0x80, 0x5C)
        );
        // Density is a pair of full token sets.
        let scales = semantic.density.tokens();
        assert_eq!(scales.len(), 48);
        for (name, value) in scales {
            assert!(value > 0.0, "{name} is not positive");
        }
        let dense = semantic.density.dense;
        let comfy = semantic.density.comfortable;
        assert!(comfy.control_h > dense.control_h);
        assert!(comfy.pad_x > dense.pad_x);
        assert!(comfy.row_h > dense.row_h);
        assert!(comfy.font_body > dense.font_body);
        assert!(comfy.toggle_w > dense.toggle_w);
        assert_eq!(semantic.density.pick(Density::Dense), dense);
        assert_eq!(semantic.density.pick(Density::Comfortable), comfy);
    }
}

#[test]
fn every_ink_on_surface_pair_meets_wcag_aa() {
    let mut failures: Vec<String> = Vec::new();
    for theme in themes() {
        let label = theme.mode.label();
        let s = &theme.semantic;
        let surfaces = s.surface.all();
        // Body text, secondary text, muted text, disabled text and links on
        // every surface: 4.5:1.
        for (ink_name, ink) in s.ink.on_surfaces() {
            for (surface_name, surface) in surfaces {
                let ratio = contrast(ink, surface);
                if ratio < 4.5 {
                    failures.push(format!(
                        "{label}: ink.{ink_name} on surface.{surface_name} is {ratio:.2}:1"
                    ));
                }
            }
        }
        // Status text and icons on every surface: 4.5:1.
        for (family, role) in s.status.all() {
            for (surface_name, surface) in surfaces {
                let ratio = contrast(role.text, surface);
                if ratio < 4.5 {
                    failures.push(format!(
                        "{label}: status.{family}.text on surface.{surface_name} is {ratio:.2}:1"
                    ));
                }
                let soft = contrast(role.soft, surface);
                if soft < 1.0 {
                    failures.push(format!("{label}: status.{family}.soft vanished"));
                }
            }
            // Text on a filled accent or status control, including hover and
            // active, and on the soft badge wash: 4.5:1.
            for (state, fill) in [
                ("fill", role.fill),
                ("hover", role.hover),
                ("active", role.active),
            ] {
                let ratio = contrast(role.on, fill);
                if ratio < 4.5 {
                    failures.push(format!(
                        "{label}: {family}.on on {family}.{state} is {ratio:.2}:1"
                    ));
                }
            }
            let on_soft = contrast(role.text, role.soft);
            if on_soft < 4.5 {
                failures.push(format!(
                    "{label}: status.{family}.text on status.{family}.soft is {on_soft:.2}:1"
                ));
            }
            let body_on_soft = contrast(s.ink.primary, role.soft);
            if body_on_soft < 4.5 {
                failures.push(format!(
                    "{label}: ink.primary on status.{family}.soft is {body_on_soft:.2}:1"
                ));
            }
        }
        // Non-text contrast: control outlines and the focus ring on every
        // surface: 3:1.
        for (surface_name, surface) in surfaces {
            let outline = contrast(s.border.strong, surface);
            if outline < 3.0 {
                failures.push(format!(
                    "{label}: border.strong on surface.{surface_name} is {outline:.2}:1"
                ));
            }
            let ring = contrast(s.border.focus, surface);
            if ring < 3.0 {
                failures.push(format!(
                    "{label}: border.focus on surface.{surface_name} is {ring:.2}:1"
                ));
            }
            let focus_gap = contrast(s.focus.color, surface);
            if focus_gap < 3.0 {
                failures.push(format!(
                    "{label}: focus.color on surface.{surface_name} is {focus_gap:.2}:1"
                ));
            }
        }
    }
    assert!(
        failures.is_empty(),
        "contrast below WCAG AA:\n{}",
        failures.join("\n")
    );
}

#[test]
fn tier_three_component_tokens_derive_from_tier_two() {
    for theme in themes() {
        let s = &theme.semantic;
        let c: &Components = &theme.components;
        // Buttons.
        assert_eq!(c.button.primary.bg, s.status.accent.fill);
        assert_eq!(c.button.primary.fg, s.ink.on_accent);
        assert_eq!(c.button.secondary.bg, s.surface.raised);
        assert_eq!(c.button.danger.bg, s.status.danger.fill);
        assert_eq!(c.button.disabled_fg, s.ink.disabled);
        // Inputs and numbers.
        assert_eq!(c.input.bg, s.surface.sunken);
        assert_eq!(c.input.fg, s.ink.primary);
        assert_eq!(c.input.placeholder, s.ink.muted);
        assert_eq!(c.input.border_focus, s.border.focus);
        assert_eq!(c.input.border_error, s.status.danger.fill);
        // Menus, selects, tabs, tables.
        assert_eq!(c.menu.bg, s.surface.overlay);
        assert_eq!(c.menu.fg, s.ink.primary);
        assert_eq!(c.menu.hover_bg, s.surface.selected);
        assert_eq!(c.select.option_bg, s.surface.overlay);
        assert_eq!(c.tabs.indicator, s.status.accent.fill);
        assert_eq!(c.tabs.fg_selected, s.ink.primary);
        assert_eq!(c.table.row_selected_bg, s.surface.selected);
        assert_eq!(c.table.rule, s.border.subtle);
        assert_eq!(c.table.row_fg, s.ink.primary);
        // Toggles.
        assert_eq!(c.checkbox.checked_bg, s.status.accent.fill);
        assert_eq!(c.checkbox.checked_fg, s.ink.on_accent);
        assert_eq!(c.switch.on_bg, s.status.accent.fill);
        assert_eq!(c.radio.dot, s.status.accent.text);
        assert_eq!(c.slider.track_fill, s.status.accent.fill);
        assert_eq!(c.segmented.selected_fg, s.ink.primary);
        // Overlays.
        assert_eq!(c.tooltip.bg, s.surface.overlay);
        assert_eq!(c.tooltip.fg, s.ink.primary);
        assert_eq!(c.toast.bg, s.surface.overlay);
        assert_eq!(c.toast.info, s.status.info.text);
        assert_eq!(c.dialog.bg, s.surface.overlay);
        assert_eq!(
            c.dialog.shadow,
            theme
                .core
                .elevation
                .shadow(theme.core.elevation.modal, theme.core.shadow)
        );
        assert_eq!(c.drawer.title_bg, s.surface.raised);
        assert_eq!(c.flying.bg, s.surface.panel);
        assert_eq!(c.split.grip_active, s.status.accent.text);
        assert_eq!(c.badge.accent_fg, s.status.accent.text);
        assert_eq!(c.badge.accent_bg, s.status.accent.soft);
        assert_eq!(c.empty.fg, s.ink.muted);
        assert_eq!(c.loading.arc, s.status.accent.fill);
        assert_eq!(c.property.label_fg, s.ink.secondary);
        assert_eq!(c.property.value_fg, s.ink.primary);
        // Component text pairs stay readable too.
        for (name, fg, bg) in [
            ("button.primary", c.button.primary.fg, c.button.primary.bg),
            ("button.danger", c.button.danger.fg, c.button.danger.bg),
            (
                "button.disabled",
                c.button.disabled_fg,
                c.button.disabled_bg,
            ),
            ("menu", c.menu.fg, c.menu.bg),
            ("menu.hover", c.menu.hover_fg, c.menu.hover_bg),
            ("tooltip", c.tooltip.fg, c.tooltip.bg),
            ("toast", c.toast.fg, c.toast.bg),
            ("dialog", c.dialog.fg, c.dialog.bg),
            ("badge.accent", c.badge.accent_fg, c.badge.accent_bg),
            ("badge.success", c.badge.success_fg, c.badge.success_bg),
            ("badge.warning", c.badge.warning_fg, c.badge.warning_bg),
            ("badge.danger", c.badge.danger_fg, c.badge.danger_bg),
            ("badge.info", c.badge.info_fg, c.badge.info_bg),
            ("empty", c.empty.fg, s.surface.panel),
            ("loading", c.loading.fg, s.surface.panel),
        ] {
            let ratio = contrast(fg, bg);
            assert!(
                ratio >= 4.5,
                "{} {name}: {fg:?} on {bg:?} is {ratio:.2}:1",
                theme.mode.label()
            );
        }
    }
}

#[test]
fn a_theme_switch_swaps_tier_one_and_rederives_everything() {
    let dark = Theme::dark();
    let light = Theme::light();
    assert_eq!(dark.mode, Mode::Dark);
    assert_eq!(light.mode, Mode::Light);
    assert_ne!(dark.core.neutral, light.core.neutral);
    assert_ne!(dark.semantic.surface, light.semantic.surface);
    assert_ne!(dark.semantic.ink, light.semantic.ink);
    assert_ne!(dark.components, light.components);
    // Switching through the public method gives the same result as building
    // the other theme directly.
    assert_eq!(dark.with_mode(Mode::Light), light);
    assert_eq!(light.with_mode(Mode::Dark), dark);
    // Every named colour token exists in both themes and they differ.
    let dark_names: Vec<String> = dark
        .all_colour_tokens()
        .into_iter()
        .map(|(n, _)| n)
        .collect();
    let light_names: Vec<String> = light
        .all_colour_tokens()
        .into_iter()
        .map(|(n, _)| n)
        .collect();
    assert_eq!(dark_names, light_names);
    assert_eq!(dark_names.len(), 13 * 6 + 2 + 56);
    // Density is orthogonal to the mode.
    let comfy = dark.with_density(Density::Comfortable);
    assert_eq!(comfy.semantic.surface, dark.semantic.surface);
    assert!(comfy.components.button.height > dark.components.button.height);
    assert_eq!(comfy.with_density(Density::Dense), dark);
}

#[test]
fn no_widget_module_hard_codes_a_colour() {
    fn walk(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        for entry in std::fs::read_dir(dir).expect("ui folder") {
            let path = entry.expect("entry").path();
            if path.is_dir() {
                walk(&path, out);
            } else if path.extension().and_then(|ext| ext.to_str()) == Some("rs") {
                out.push(path);
            }
        }
    }
    let mut files = Vec::new();
    walk(std::path::Path::new("src/ui"), &mut files);
    files.sort();
    assert!(files.len() >= 5, "the UI layer is missing");
    let forbidden = [
        "Color32::from_rgb",
        "Color32::from_rgba",
        "Color32::from_gray",
        "Color32::new(",
        "Color32::from_black_alpha",
        "Color32::from_white_alpha",
        "Color32::WHITE",
        "Color32::BLACK",
        "Rgba::from_rgb",
        "Rgba::from_rgba",
    ];
    let mut hits = Vec::new();
    for path in files {
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        // The token module is the one place raw colour values are allowed.
        if name == "tokens.rs" {
            continue;
        }
        let text = std::fs::read_to_string(&path).expect("read");
        for (number, line) in text.lines().enumerate() {
            for pattern in forbidden {
                if line.contains(pattern) {
                    hits.push(format!("{}:{}: {pattern}", path.display(), number + 1));
                }
            }
            // A six-digit hex literal is a raw colour wherever it appears.
            let bytes = line.as_bytes();
            let mut index = 0;
            while index + 2 < bytes.len() {
                if bytes[index] == b'0' && (bytes[index + 1] == b'x' || bytes[index + 1] == b'X') {
                    let count = bytes[index + 2..]
                        .iter()
                        .take_while(|b| b.is_ascii_hexdigit())
                        .count();
                    // A 6 or 8 digit hex literal is a raw colour; short values
                    // such as 0x0 or 0x10 are plain numbers.
                    if count == 6 || count == 8 {
                        hits.push(format!("{}:{}: hex literal", path.display(), number + 1));
                        break;
                    }
                }
                index += 1;
            }
        }
    }
    assert!(
        hits.is_empty(),
        "widget modules must read tokens, not hard-code colours:\n{}",
        hits.join("\n")
    );
}

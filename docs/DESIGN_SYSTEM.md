# Design system: `opencodepers-ui` at tag `v0.2.0`

Grove is wired onto Skyray's own design system crate,
[`opencodepers-ui`](https://github.com/opencodepers/opencodepers-ui), pinned by
git tag `v0.2.0` (commit `f01f0e1`). The crate is MIT licensed, built on egui
0.38, and supplies the palette, accents (CORE, GROVE, STREAM, MUSLIN), density,
light/dark modes, fonts and 23 components with hover, pressed, focused and
disabled states.

## Dependency and egui match

```toml
opencodepers-ui = { git = "https://github.com/opencodepers/opencodepers-ui", tag = "v0.2.0" }
```

- Grove uses `eframe = "0.38"`, which resolves to `egui 0.38.0`.
- `opencodepers-ui` v0.2.0 uses `egui = "0.38"` and resolves to the same
  `egui 0.38.0`; `Cargo.lock` has one egui package and the tag is recorded as
  `git+https://github.com/opencodepers/opencodepers-ui?tag=v0.2.0#f01f0e1...`.
- Grove's desktop build and the `wasm32-unknown-unknown` browser build both
  compile with the crate. The kit enables its `bundled-fonts` feature by
  default, so Source Sans 3 and Source Code Pro are compiled into both builds.

## How Grove uses the kit

`src/theme.rs` is now a thin adapter over the crate; `src/ember_tokens.rs` is
deleted.

- **Theme setter and app identity.** `theme::apply` calls
  `opencodepers_ui::install(ctx, &theme.kit)` with
  `Theme::new(opencodepers_ui::GROVE, Mode::Dark | Mode::Light, Density::Dense)`.
  `install` sets the kit theme on the egui context, installs the kit fonts and
  applies the palette, spacing, scroll bars and component visuals. Calling it
  again when the user switches theme is the only theme-setter path.
- **Accent and density.** Grove uses the **GROVE** accent (fill `#12805C`,
  on-dark `#7CDDB4`) and **Dense** density (22 px controls, 7 px padding, 3 px
  gaps, 13 px/12 px kit type). Grove keeps its dense 12 px body / 11 px label
  scale by setting `kit.metrics.font = 12.0` and `kit.metrics.font_small = 11.0`
  while leaving every Dense geometry token in place.
- **Palette.** `theme::Palette` keeps Grove's existing field names for the
  hand-drawn panels and graph, but every value comes from the kit's
  `opencodepers-ui::Palette` for GROVE in dark or light mode. The kit has no
  warning or info semantic roles, so `status_warning_*` and `status_info_*` are
  small Grove extras derived in `Palette::from_kit`. `focus` and `selection`
  map to the kit's `accent_text` and `accent_soft`; danger text maps to
  `danger_text()`.
- **Fonts and type helpers.** `theme::regular`, `medium`, `semibold`,
  `semibold_at`, `bold` and `mono` route to `opencodepers_ui::fonts`; the kit's
  Source Sans 3 / Source Code Pro families replace the old Inter / JetBrains
  Mono assets.
- **Widgets.** `theme::button`, `primary_button`, `preset_button` and
  `compact_button` draw the kit's `Button` (Secondary, Primary and Subtle
  variants with the selected preset using Primary); `theme::text_field` draws
  the kit's `TextInput`; `theme::slider_f32` and `slider_u32` draw the kit's
  `Slider` with Grove's name label beside the field to keep the existing panel
  rows. `theme::section_header` is kept as a plain in-panel header because the
  kit's `SectionHeader` is a boxed collapsible container.
- **Theme switch and saved choice.** Grove still persists Light/Dark in its
  `settings.json` and maps `ThemeMode` to the kit's `Mode`; the top-bar switch
  and the window layout remain Grove's own.

## What stayed Grove's own

The kit is used where it has an equivalent; these parts stay in Grove:

- **Layout and panels.** The SpeedTree Modeler layout, the two toolbar rows
  (wrapping to the same compact rows at 1280x800), the panel positions, panel
  frames and the three draggable splitters. The kit's `Splitter` creates its own
  side panels, which does not fit Grove's manual panel rects and layout.
- **Custom icon set and toolbar controls.** `src/ui/widgets.rs` keeps the
  hand-drawn 16x16 stroke icons (gear, play/pause, transport, wind, sun, gizmo,
  eye, zoom, leaf, graph and the rest) and the rect-based toolbar toggles and
  icon buttons (`toggle`, `toggle_response`, `icon_button`) that paint one of
  those icons beside a label. The kit's `Icon` enum has a smaller set and its
  `IconButton`/`Toggle` allocate their own sizes; they cannot draw Grove's
  toolbar cells without changing the toolbar layout and icons.
- **Canvas editors.** The node graph, curve editors, timeline/transport and
  viewport overlays are Grove's own painting code; they read the kit-backed
  palette and type helpers.
- **Plain section header and top-bar theme switch.** Kept because the kit has
  no plain divider header and its segmented control has different semantics.
- **Status warning and info colours.** Two small semantic colour pairs because
  the kit defines danger but not warning/info.

No window, control, keyboard shortcut or feature was removed. The control audit
(`tests/shell.rs`, `docs/CONTROLS.md`) still reports 169 working controls and no
disabled controls.

## Verification

- `tests/theme.rs` proves the adapter reads the kit GROVE dark and light
  palettes, uses Dense density, installs the kit theme/visuals on the context,
  uses kit fonts and keeps the saved theme choice.
- `tests/design_system.rs` builds the real Grove window with `ui::build` and
  proves the installed context theme is the kit's GROVE accent with Dense
  density, kit buttons/sliders/text fields are in the accessibility tree,
  a solid rectangle in the GROVE accent fill `#12805C` is painted, and dragging
  a kit slider changes the setting.
- Desktop: full test suite, fmt, check, clippy and release build. Browser:
  `cargo check --locked --release --target wasm32-unknown-unknown
  --no-default-features --bin grove` and `bash tools/build-web.sh` both pass.
- Screenshots: `docs/shots/ds-wiring/ds-wiring-1440x900.png`,
  `docs/shots/ds-wiring/ds-wiring-1280x800.png` and `scene.json` (made by
  `cargo run --release --bin render_ds_wiring`).

### Not verified

- **Browser runtime interaction.** The wasm32 check and full browser site build
  pass and the shared Rust app code includes the kit widgets, but this
  repository has no automated in-browser interaction test; the built bundle was
  not driven in a live browser here.
- **Pixel-for-pixel comparison with the old Ember palette.** The palette is now
  the kit's neutral dark/light palette with the GROVE accent, so surface and
  accent colours intentionally differ from the removed Ember copy while panel
  geometry, toolbar rows and control positions are unchanged.

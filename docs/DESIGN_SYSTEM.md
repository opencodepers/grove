# Design system: Grove tokens, typography and primitives

Grove's visual system is its own: a three-tier token system in
`src/ui/tokens.rs`, a ten-role type scale in `src/ui/typography.rs` and a
primitive library in `src/ui/kit/`. Full reference in
[`THEME.md`](THEME.md); the audit of the rendered screens is in
[`AUDIT.md`](AUDIT.md).

## What changed from the `opencodepers-ui` wiring

Earlier the interface took its palette, spacing, type and the buttons,
sliders and text fields from the shared `opencodepers-ui` crate at tag
`v0.2.0` (commit `f01f0e1`). That crate is still a dependency in `Cargo.toml`
and still does two jobs: it is the source of the **GROVE** accent identity and
its theme is installed on the egui context from the token values. Grove's
`src/theme.rs` keeps its old names (`Palette`, `TypeScale`, `Spacing`,
`Controls`, the drawing helpers) as a thin adapter onto the tokens.

Everything paint-related now comes from Grove's own tokens:

- **Tier 1 core scales** — 13-step neutral and status ramps, radii, border
  widths, 4 px spacing, z-layers, motion and elevation. Raw colours exist
  only here.
- **Tier 2 semantic tokens** — surface, ink, border, focus, status and
  density roles, with WCAG AA contrast in light and dark.
- **Tier 3 component tokens** — one block per primitive.
- **Typography** — ten roles on Source Sans 3, Inter (tabular digits) and
  Source Code Pro. The bundled fonts live in `assets/fonts/` and compile into
  both the desktop and browser builds.
- **Primitives (`src/ui/kit/`)** — every control, overlay and layout piece is
  painted from Tier 3 only, with default, hover, active, focus, disabled,
  error, empty and loading states over the Dense and Comfortable density
  scales. Buttons, toggles, text and numeric inputs, select, combobox,
  checkbox, radio, switch, slider with value box, colour and gradient fields,
  segmented controls, tab bars, tables and property grids, split panes,
  drawers, flying panels, badges, pills, tooltips, toasts, dialogs, confirm
  dialogs, menus, empty and loading states.

## What stays Grove's own

- The SpeedTree Modeler layout, the two toolbar rows, panel positions and the
  three draggable splitters (now built from the kit split-pane primitive).
- The hand-drawn 16x16 stroke icons in `src/ui/widgets.rs` and the rect-based
  toolbar toggles that paint them.
- The canvas editors: node graph, curve editors, timeline and transport,
  viewport overlays. They read the token palette and type roles.
- The viewport renderer and every generator, wind and export path. Nothing
  outside `src/ui/` changed behaviour for the visual-system work.

No window, control, keyboard shortcut or feature was removed. The control
audit (`tests/shell.rs`, [`CONTROLS.md`](CONTROLS.md)) reports 225 working
controls and no disabled controls.

## Spacing

The Workbench and the workspace chrome share one spacing block,
`components.toolbar` (`gap`, `pad`, `row`), derived from the active density.
Every icon cell uses one pitch (4 px + icon + 4 px + label + 4 px), the top
bar, its Light/Dark switch and panel headers use one row height
(`theme::row_height`), and the Timeline ruler, track and curve inset by the
panel pad and line up with the panel title. The Workbench and the Settings
screen share `kit::screen_header` (slim title bar with actions at the right)
and `kit::section_header` (collapsible header with a disclosure arrow and one
thin hairline). The Workbench gallery is a scrolling stack of collapsible
sections with one uniform grid per group, even gutters and one cell size
(palette tiles for colour roles, centred specimens for the rest). The
Settings screen puts a fixed narrow sidebar on the left and one scrolling
pane on the right; every category fits at dense 1280x800 and comfortable
1440x900 at 100 % and 125 % type. Details and the token table are in
[`THEME.md`](THEME.md#workbench-and-workspace-spacing); shots for desktop and
browser in light and dark are in `docs/shots/settings-layout/` (earlier shots
remain in `docs/shots/workbench-spacing/`).

## Settings and variants

The Settings screen exposes user settings live through
`tokens::Theme::with_overrides`: accent and status colours (guarded for WCAG AA),
theme, density, radius, border weight, the density gap/pad/row/control values,
and four component variants on `Components` — button style (Solid, Outline,
Soft), toggle style (Checkbox, Switch), tag style (Soft, Outline, Solid) and
panel header style (Flat, Filled, Accent). It follows the reference
project-settings layout: a slim "Grove Settings" title bar with **Reset to
defaults** at the right, a narrow fixed sidebar of five single-line categories
(Appearance, Colour, Shape, Spacing, Components) with the active item
highlighted, and a right pane with a search field, the active category as a
collapsible section heading, label-left / control-right rows aligned on one
column edge, and the live component preview in its own collapsible section
below the rows. Search filters the sidebar categories and the rows; only the
right pane scrolls. Every real widget reads the variant tokens; nothing checks
the settings file in a widget. Stores, keys, defaults and reset rules are in
[`SETTINGS-UI.md`](SETTINGS-UI.md), `tests/settings.rs` proves the stores,
restart, reset and the headless screen, and `tests/spacing.rs` proves the fit,
search and collapse behaviour.

## Verification

- `tests/tokens.rs` — tiers complete, AA contrast in both themes, theme switch
  re-derives, no widget module hard-codes a colour.
- `tests/typography.rs` — roles, faces, bundled fonts, tabular digits,
  truncation.
- `tests/primitives.rs` — one behaviour test per primitive and the overlay
  focus-trap and focus-return tests.
- `tests/design_system.rs` — the real window uses the token accent and the
  kit controls in the accessibility tree; a slider drag changes a setting.
- `tests/shell.rs` — the full window, the control audit and the
  no-`#[allow(dead_code)]` guard.
- Screenshots: `docs/shots/settings-layout/` (Settings categories, search,
  collapsed section, 125 % type and the regrouped Workbench at 1440x900 and
  1280x800 in light and dark, desktop and browser, 72 shots) and
  `docs/shots/visual-system/` (refreshed workbench and editor window at
  1440x900 and 1280x800 in light and dark, made by
  `cargo run --release --bin render_visual_system`); the earlier Settings,
  workbench-spacing and kit-wiring shots remain in `docs/shots/settings/`,
  `docs/shots/workbench-spacing/` and `docs/shots/ds-wiring/`.
- Desktop: fmt, check, clippy, full test suite and release build. Browser:
  `cargo check --locked --release --target wasm32-unknown-unknown
  --no-default-features --bin grove` and `bash tools/build-web.sh`.

### Not verified

- **Browser runtime interaction.** The wasm32 check and the browser site
  build pass and the shared app code includes every primitive, but no
  automated in-browser interaction test was run here.
- **Pixel-for-pixel comparison with the old Ember palette.** The palette is
  the token system's neutral ramp with the GROVE accent, so surface and
  accent colours differ from both the old Ember copy and the kit palette
  while panel geometry and control positions are unchanged.

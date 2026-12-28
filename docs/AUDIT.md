# Visual audit

This audit looked at Grove's visual system as it actually renders: the main
editor window and the **Workbench** specimen view, in light and dark themes,
at 1440x900 and 1280x800. The defects below were real defects seen on screen,
not hypotheticals. Each was fixed, the shots were rendered again, and the
before and after images are kept side by side in the repository.

## Method

- **Harness.** `tools/render_visual_system.rs` drives the real application
  through `ui_render::render` with `RenderOptions { workbench }` and writes PNG
  frames. No layout is mocked: the same `AppState`, panels, kit widgets and
  theme that run in the editor produce the images. The Workbench shots are the
  same view the **Window → Workbench** menu opens.
- **Matrix.** Main window and Workbench × Light and Dark × 1440x900 and
  1280x800: eight 1:1 PNGs in `docs/shots/visual-system/`, with
  `scene.json` recording the sizes, theme modes, font families and files.
- **Renderer.** Headless eframe/wgpu on llvmpipe (Vulkan, CPU) so the output
  is deterministic on a machine with no GPU. Only edge anti-aliasing can
  differ from a hardware driver.
- **Reproduce.**
  `cargo run --locked --release --bin render_visual_system` (writes the eight
  PNGs and `scene.json`; needs a Vulkan driver or the Mesa lavapipe ICD).

Every image was inspected at 1:1 and, for defects, enlarged with nearest or
Lanczos scaling to check glyph edges, clipping and alignment.

### Shots

| View | Theme | Size | Before | After |
| --- | --- | --- | --- | --- |
| Main window | Dark | 1440x900 | `before/window-dark-1440x900.png` | `window-dark-1440x900.png` |
| Main window | Light | 1280x800 | `before/window-light-1280x800.png` | `window-light-1280x800.png` |
| Main window | Light | 1440x900 | — | `window-light-1440x900.png` |
| Main window | Dark | 1280x800 | — | `window-dark-1280x800.png` |
| Workbench | Dark | 1440x900 | `before/workbench-dark-1440x900.png` | `workbench-dark-1440x900.png` |
| Workbench | Light | 1440x900 | — | `workbench-light-1440x900.png` |
| Workbench | Light | 1280x800 | — | `workbench-light-1280x800.png` |
| Workbench | Dark | 1280x800 | — | `workbench-dark-1280x800.png` |

All paths are relative to `docs/shots/visual-system/`. The `before/` images
are the first render, kept unchanged. In the Workbench the active application
theme's variant is shown first (Dark · Dense for the dark shots, Light · Dense
for the light shots); the other three variants follow as the page scrolls.

## Defects found and fixed

### 1. Painted text was anchored half its width off centre

**Seen:** almost every text label in the first render either overlapped the
next control or was cut at the edge of its box:

- Workbench, Selection controls: `Checkbox` read `Check■x` and `Unchecked`
  read `Unchec✓d` — the next checkbox's box sat on top of the word; the radio
  and switch labels were crossed by the next control's indicator; the
  buttons `Subtle`, `Secondary`, `Ghost` were shifted into each other.
- Workbench, Badges: `Neutral`, `Live`, `Draft`, `Exporting`, `Ready` ran into
  the following pill (`Neutra|Live|Draft|Exporti|Ready`).
- Workbench, Sliders: the value box read `0....`.
- Workbench, buttons: `Primary` / `Danger` captions sat against their right
  edge.
- Main window: the toolbar showed `Generat`, `Node`, `Freehand`, `Scene Obj`,
  `Wind`, `Light`, `Rende`, `Collision`; panel buttons truncated; stat rows
  and tab labels were off-centre.

**Cause:** `typography::paint_in` computed the paint origin with
`align.anchor_size(rect.center(), galley.size()).min`. `anchor_size` anchors
the child box at a *point*; `LEFT_*` and `RIGHT_*` alignments therefore put
the left (or right) edge of the glyph box on the rect's **centre**, not on the
rect's left (or right) edge. Any left-aligned label was painted half its own
width too far right, so it left its box and landed on the next widget. Only
centre-aligned text (most button captions) hid the bug.

**Fix:** `src/ui/typography.rs` — `paint_in` now aligns the galley within the
rect: `align.align_size_within_rect(galley.size(), rect).min`. One line, and
every label, badge, tab, table cell, toolbar item and button caption snaps
back inside its own box.

**After:** `window-dark-1440x900.png`, `window-light-1280x800.png`,
`workbench-dark-1440x900.png` — toolbar labels fully readable (`Generator`,
`Scene Objects`, `Collision`), checkboxes read `Checkbox` / `Unchecked`, the
badge row reads `Neutral · Live · Draft · Exporting · Ready`, the slider value
box shows `0.60`.

### 2. Truncation dropped the last glyph to float rounding

**Seen:** even with the origin right, a label in a box sized from `measure()`
could lose its last glyph or its ellipsis when the measured width and the
galley width differed by a few hundredths of a pixel.

**Cause:** `paint_in` called `truncate_to_width` with the rect width without
slack, and laid the text out with a hard `max_width` and `break_anywhere`
even when nothing was cut.

**Fix:** `src/ui/typography.rs` — the cut check uses `width + 0.1`; when the
text fits, the layout gets `max_width = INFINITY` and `break_anywhere = false`
so the galley keeps its natural width and is never broken mid-word; only cut
text is wrapped/ellipsised at `width + 0.1`.

### 3. Toolbar item widths measured in the wrong type role

**Seen:** `Generator`, `Freehand`, `Scene Objects`, `Collision` ran out of
their pills and truncated in the main window; toggles looked tighter than
plain buttons.

**Cause:** `shell::item_width` measured the label in regular weight while
toggle items paint in `TypeRole::BodyStrong` (SemiBold is wider), and the
padding allowance did not cover icon, gap and padding.

**Fix:** `src/ui/shell.rs` — `item_width` measures
`typography::measure(ctx, label, TypeRole::BodyStrong) + 40.0`.

### 4. Checkbox, radio and switch labels overlapped the next control

**Seen:** the Workbench Selection controls row showed `Dens◯`,
`Comforta` with the switch knob on top, and switch labels crossing into the
segmented control.

**Cause:** two width bugs on top of finding 1. `labelled_width` clamped the
control to the available width even inside a non-wrapping horizontal row, and
`radio_group` reserved less than the sum of its items (`size + measure` per
item but ignored the label gap), so the next control was allocated too early.

**Fix:** `src/ui/kit/controls.rs` — `labelled_width(ui, want, min)` clamps only
when `ui.layout().main_wrap()` (a wrapping row) and otherwise keeps the
natural width; `radio_group` allocates the natural total
(`size + gap + measure` per item plus spacing) in its horizontal row. Labels
are painted with the same `c.gap` the width is built from.

### 5. Slider value box truncated formatted values, and one row stacked

**Seen:** value boxes read `0....`, `1....` where the formatted value was
wider than the fixed box; in the Generation panel the "Branches" row in the
gear-panel stacked label and slider.

**Fix:** `src/ui/kit/controls.rs` — `slider_row` lays itself out in a single
`ui.horizontal` row (also fixes the stacked Branches row), and the value box
is widened to the widest formatted value
(`format!("{:.prec$}{suffix}", hi)` measured in `TypeRole::Data` plus
`2 * pad_x + stepper_w + 4`). The Workbench gradient is hosted in the slider
row as an inline kit control instead of a separate block.

### 6. Panel window buttons truncated

**Seen:** the Generation panel's `Season window` and `Growth window` buttons
read `Season windo…` / `Growth windo…` at both sizes.

**Fix:** `src/ui/panels.rs` — both rows compute the button width from
`typography::measure(label, TypeRole::BodyStrong) + 2 * pad_x + 4` and the
row reserves `label + value + button + 20.0` px of slack. Both buttons now
read in full in all four main-window shots.

### 7. Workbench first frame could not show the primitives it claims to show

**Seen:** the first Workbench render at 1440x900 stopped after the table card,
so badges, loading, empty, tooltip, dialog, drawer and toast controls were not
in the frame at all. Cards were loose and the header and scroll spacing were
tall.

**Fix:** `src/ui/workbench.rs` — header 46 px, scroll spacing 6, card margin
6; table and split pane sit side by side (pane 300x76, handle clamped with
`demo.split.min(280.0)`); gradient moved inline; each group carries a caption
naming its states and the token names it draws from. The shot now reaches the
badges, loading and overlay card, with the Comfortable and further variants
continuing below the fold.

### 8. Small wiring gaps for the audit render

- `ui_render::RenderOptions` gained `pub workbench: bool` (default `false`),
  which sets `state.workbench_open` before the first pass.
- `AppState::workbench_open` and `AppState::panel_drawer_open` are `pub` so
  the render binary and the UI tests can open them directly.

## Verified clean after the fixes

Checked on the final eight images and the tests named:

- **All labels fit their boxes and stay inside their rows** in every shot:
  toolbar (three rows at 1280x800, two at 1440x900), panel headers and rows,
  timeline, export panel, Output panel and HUD, and every Workbench group.
- **Dense and Comfortable, Light and Dark** all appear in the Workbench (the
  first variant follows the active theme; the others stack below). Contrast
  and token use are enforced by `tests/tokens.rs` (WCAG AA pairs, no
  hard-coded colour in widget modules) and `tests/design_system.rs` (kit
  pixels follow the active token set in both themes).
- **Full primitive coverage** — every primitive in default, hover, active,
  focus, disabled, error, empty and loading states — is asserted in
  `tests/primitives.rs` and `tests/shell.rs`; the screenshots show the
  default and content states of each.
- **Focus rings, keyboard operation and overlays** (Tab, arrows, Enter/Space,
  Escape, focus trap and return) are covered by `tests/primitives.rs` and
  `tests/shell.rs`; the live dialog, drawer and toast open from the Workbench
  buttons and are verified there, not in the static frames.
- **Numbers and table columns** use the Inter tabular faces
  (`tests/typography.rs`); table, property grid, slider readouts and HUD
  values align in the shots.
- **Theme switching leaves the kit intact** — Light and Dark shots are the
  same layout with no leftover hard-coded colour.

## Rough or left for later

- **Workbench is one scrolling page.** At 1440x900 and 1280x800 the frame
  shows the first variant's groups down to the badges/loading card. The
  Comfortable variants, the empty-state body, loading skeleton, tooltip and
  the live overlay demos sit below the fold or behind a click. Splitting the
  workbench into pages is not done.
- **Toolbar density at 1280x800.** The toolbar wraps to three rows, which
  pushes the viewport and timeline down; nothing is clipped, but it is tight.
  At 1440x900 it is two rows.
- **1280x800 Workbench token strip** wraps `status.info` onto its own second
  line.
- **A few raw egui controls remain outside the kit:** the studio row arrows
  (`Use`, `×`, `↑`) and the contents of the toolbar popups (`Season window…`,
  `Fit the tree (F)`, `1:1 (1)`). They pick up the theme but are not kit
  primitives. All top-level toolbar buttons, panel fields, sliders, selects,
  menus, tabs, tables and overlays use the kit.
- **Static frames do not capture hover, focus, pressed or open states.**
  Those are verified by the kittest-based suites; only default and content
  states appear in the screenshots.
- **`render_visual_system` is not in CI.** It needs a Vulkan driver (or the
  Mesa lavapipe ICD); the PNGs are committed so the docs stay stable.

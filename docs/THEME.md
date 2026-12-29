# Theme, tokens and typography

Grove's visual system is three token tiers, a type scale and a primitive
library that reads only those tokens. A widget never writes a raw colour or a
raw control size: `tests/tokens.rs` scans `src/ui/` and fails on any
`Color32::from_rgb*` or hex literal in a widget module.

| Layer | File | What lives there |
| --- | --- | --- |
| Tier 1 — core scales | `src/ui/tokens.rs` (`Core`) | Raw colour ramps, radii, border widths, 4 px spacing scale, z-layers, motion, elevations and shadow |
| Tier 2 — semantic tokens | `src/ui/tokens.rs` (`Semantic`) | Surface, ink, border, focus and status roles, derived from Tier 1 |
| Tier 3 — component tokens | `src/ui/tokens.rs` (`Components`) | One block per primitive, derived from Tier 2 only |
| Typography | `src/ui/typography.rs` (`TypeRole`) | Ten roles across three faces, line heights and tracking |
| Primitives | `src/ui/kit/` (`controls.rs`, `overlays.rs`, `layout.rs`) | Every control, overlay and layout piece, painted from Tier 3 |
| Adapter | `src/theme.rs` | Keeps Grove's old names (`Palette`, `TypeScale`, drawing helpers) and maps them onto the tokens |

## Tier 1 — core scales

`Core` is the only place raw colour values exist. It holds:

- `neutral`, `accent`, `success`, `warning`, `danger` and `info` ramps. Each
  `Ramp` has 13 steps named `R0`, `R50`, `R100`, `R200`, `R300`, `R400`,
  `R500`, `R600`, `R700`, `R800`, `R900`, `R950`, `R1000` (`RAMP_STEPS`).
- `radius` (`Radii`), `border` (`BorderWidths`), the 4 px spacing scale
  (`space(n)`), `z` (`ZLayers`), `motion` (`Motion`: durations and easing
  curves), `elevation` (`Elevations`: step offsets, blur and spread),
  `shadow` and `scrim`.

`Mode` is `Light` or `Dark`; Grove opens in dark. `Core::for_mode(mode)` picks
the neutral ramp. The accent is the GROVE green: the fill is `#12805C` (step
600) in both themes, hover is step 700 and active step 800. Accent text is
`#7CDDB4` (step 300) on dark surfaces and step 700 on light surfaces.

## Tier 2 — semantic tokens

`Semantic` names roles, never widgets:

- `surface`: `canvas`, `panel`, `raised`, `sunken`, `overlay`, `hover`,
  `selected`, `pressed`.
- `ink`: `primary`, `secondary`, `muted`, `disabled`, `inverse`, `link`.
- `border`: `subtle`, `default`, `strong`, `focus`.
- `focus`: the focus-ring colour, width, offset and gap.
- `status`: `accent`, `success`, `warning`, `danger`, `info`, each a
  `StatusRole { fill, text, soft, on, border }`.
- `density`: the two density scales (below).

Every ink-on-surface pair in both themes meets WCAG AA contrast (4.5:1 for
text, 3:1 for large text, icons and control outlines). `tests/tokens.rs`
checks each pair and the focus ring.

## Tier 3 — component tokens

`Components` has one block per primitive. Widget and primitive code reads
these (or Tier 2 for general layout) and never builds a colour itself.

`button`, `icon_button`, `toggle`, `input`, `menu`, `select`, `checkbox`,
`radio`, `switch`, `slider`, `segmented`, `color`, `tabs`, `table`,
`property`, `badge`, `tooltip`, `toast`, `dialog`, `split`, `drawer`,
`flying`, `empty`, `loading`, `scrollbar`, `viewport`, `toolbar`.

Each block carries the colours, heights, padding, radius and gaps for its
states: default, hover, active (pressed), focus, disabled, error (inputs),
empty and loading where the primitive has them. `components.tabs`,
`components.table` and `components.property` cover tab bars, data tables
(sortable header, resizable columns, striped and rule rows, selected row,
tabular numerals) and property grids.

## Density

`Density` is `Dense` or `Comfortable`, and `Density::ALL` lists both.
`Semantic::density` holds a `DensityTokens` pair and `Theme::density_scale()`
returns the active `DensityScale`: control height, row height, tab height,
padding, gaps and font step. Dense is Grove's default (22 px controls); the
comfortable scale opens the same primitives up for touch and larger displays.
The panel drawer and the Workbench header hold a Dense / Comfortable switch
that changes the whole interface at runtime.

## Workbench and workspace spacing

`components.toolbar` is the one spacing block the Workbench, the top bar, the
tool shelf and the Timeline share. It derives from the active density scale
only, so light and dark give the same spacing:

| Token | Dense | Comfortable |
| --- | --- | --- |
| `components.toolbar.gap` | 4 px | 8 px |
| `components.toolbar.pad` | 8 px | 12 px |
| `components.toolbar.row` | 20 px | 26 px |

- **One icon cell pitch.** `ui::shell::icon_cell_width` measures a cell as
  `4 px + icon + 4 px + label + 4 px` (three `space.2` steps and the density
  icon); `components.toggle` derives the same `pad_x` (4 px), `icon` and
  `gap` (4 px), so the drawn cell and the layout measure agree. The shelf
  toolbar (`ToolbarGrid`) lays every tool cell out on that measure with
  `components.toolbar.gap` between cells and `2 * gap` between groups (the
  divider sits in the middle), a `row` caption band and a `control_h` cell
  row. The shelf packs in two rows at 1440 dense and three rows at 1280 dense
  and 1280 comfortable.
- **One row height.** `theme::row_height` is the density control height (22 px
  dense, 28 px comfortable) and `theme::bar_height` grows a fixed bar by the
  same delta. The top bar (File, scene tab, Light/Dark switch, Window) and the
  switch itself all sit on one `control_h` row centred in the bar. Panel
  headers use the same measure and inset.
- **Timeline ruler flush.** `panels::timeline_band` insets the ruler, clip
  track and gust curve by the panel border plus `components.toolbar.pad`, the
  same inset as the header title. The labelled ruler (ticks every second,
  labels on a 1/2/5/10/15/30 s stride) spans exactly the clip track, the
  transport buttons are square `control_h` buttons on `gap`, and
  `panels::timeline_min_height` sizes the panel from the tokens so the three
  control rows never clip.
- **Workbench grid and Settings fit.** The Workbench pane is padded by `pad`;
  its specimens sit under collapsible section headers (`section_header`, the
  same header as the Settings categories: disclosure arrow, one hairline, no
  box) and one uniform gallery grid per group with `gutter = 2 * gap` and one
  cell size shared by the whole gallery. The Settings screen uses the same
  `screen_header` and `section_header` helpers; only its right pane scrolls,
  and every category fits without scrolling at dense 1280x800 and comfortable
  1440x900, at 100 % and 125 % type. `tests/spacing.rs` checks that fit, the
  frame clip, search filtering and header collapse, and a unit guard in
  `workbench.rs` rejects numeric spacing literals.

## Typography

Ten roles, three faces. Source Sans 3 draws the interface, Inter draws
numerals with tabular digits, Source Code Pro draws paths and code. The fonts
are bundled subsets in `assets/fonts/` and compile into both the desktop and
browser builds (`typography::install`).

| Role | Size | Face | Use |
| --- | --- | --- | --- |
| `Micro` | 10 px | Inter Medium | Badges, token names, overlay labels |
| `Caption` | 11 px | Source Sans 3 | Field labels, captions, status text |
| `Body` | 12 px | Source Sans 3 | Body text, rows, values |
| `BodyStrong` | 12 px | Source Sans 3 SemiBold | Buttons, emphasis, active labels |
| `Title` | 13 px | Source Sans 3 SemiBold | Panel titles, tab labels |
| `Heading` | 16 px | Source Sans 3 SemiBold | Section headings, dialog titles |
| `Display` | 24 px | Source Sans 3 SemiBold | Workbench display, large numerals |
| `Data` | 12 px | Inter Regular | Numbers, data tables (tabular digits) |
| `DataStrong` | 12 px | Inter SemiBold | Numeric emphasis (tabular digits) |
| `Code` | 11 px | Source Code Pro | Paths, raw code |

Each role has a size, line height, tracking and face (`TypeRole::style`).
`typography::measure`, `truncate_to_width`, `layout` and `paint_in` draw text
that truncates with an ellipsis instead of wrapping. `theme::micro`,
`caption`, `body`, `body_strong`, `title`, `heading`, `display`, `data`,
`data_strong`, `code` and the `theme::*` aliases return the role fonts.

## Primitive library

`src/ui/kit/` is the only place primitives are built. `controls.rs` holds
buttons, toggles, text and numeric inputs, select, combobox, checkbox, radio,
switch, slider, colour and gradient fields; `layout.rs` holds tab bars,
tables, property grids, split panes, drawers and flying panels; `overlays.rs`
holds badges, pills, tooltips, toasts, dialogs, confirm dialogs, menus,
empty states and loading states.

Shared keyboard rules:

- Every primitive is reachable with Tab and shows a visible focus ring.
- Enter or Space activates buttons, toggles, checkboxes, switches, segments
  and menu items.
- Arrow keys move through menus, tab bars, tables, numbers and sliders; the
  widgets lock arrow keys while focused so focus navigation does not steal
  them.
- Escape closes menus, popups, dialogs, drawers and the workbench.
- Dialogs trap Tab inside while open, and focus returns to the control that
  opened the overlay when it closes.

The real panels use these primitives: the top bar and menus, the window
splitters, the flying windows, the Generation, Forest, Materials, Studio
pages (as tab bars), Output and Environment panels, text fields, sliders,
number boxes, checkboxes, selects, colour fields and the confirm dialog.

`opencodepers-ui` v0.2.0 stays in `Cargo.toml` as the source of the GROVE
accent identity and its theme install, and `src/theme.rs` feeds it the token
values; the primitives themselves draw from Grove's tokens.

## Workbench

Open **Window → Workbench** (or press Escape from it to return). The
Workbench is a live specimen of the active theme and density. Its slim header
has the title and subtitle on the left and **Back to Grove**, the **Theme:
Light / Dark** button, the **Dense / Comfortable** switch, **Settings** and the
active control height on the right. The body is one scrolling gallery of
sixteen collapsible sections in the same style as the Settings categories:
**Surfaces**, **Typography**, **Ink and accent**, **Status**, **Gradient**,
**Badges and pills**, **Text and code**, **Selection**, **Tabs**, **Buttons**,
**Property grid**, **Table**, **Split pane**, **States**, **Empty and
loading** and **Overlays**. Each section has one gallery grid with even
gutters, one consistent cell width and height (four columns at 1440, three or
fewer on narrow panes) and no boxes or outlines: spacing and one thin divider
line under each header separate the groups. Surface, ink, accent and status
cells are palette tiles (a wide token swatch with its name and hex values
under it); the other specimens sit centred in the same size cell. Every
specimen is kept, including the table, split pane, empty and loading states
and the live dialog, drawer and toast buttons. A footer line names the spacing
tokens in use. All sizes, colours and radii come from the Full Spectrum
tokens; a unit test in `workbench.rs` keeps numeric spacing literals out of
the file. Screenshots of the regrouped gallery at 1440x900 and 1280x800 in
light and dark, for the desktop app and the browser build, are in
`docs/shots/settings-layout/`, with refreshed visual-system shots in
`docs/shots/visual-system/`; the earlier shots remain in
`docs/shots/workbench-spacing/`, and the audit is in [`AUDIT.md`](AUDIT.md).
The **Settings** button in the header (and **Window → Settings**) opens the
live Settings screen; see [`SETTINGS-UI.md`](SETTINGS-UI.md).

## User settings and token overrides

`src/settings.rs` holds the user settings as one version-1 JSON document;
[`SETTINGS-UI.md`](SETTINGS-UI.md) lists the keys, defaults, ranges and stores.
`Settings::overrides()` turns it into `tokens::Overrides`, and
`Theme::with_overrides(mode, density, reduced_motion, &overrides)` is the one
place those values reach the tokens. Radius and border weight reshape the Tier
1 core scales; each overridden status colour becomes a 13-step ramp anchored at
step 600 (darkened until white text reaches 4.5:1) and `guard_status` keeps the
fill, hover, active and text colours at AA on the panel and the soft wash;
spacing values reshape the active density scale before Tier 3 derives; and the
variant fields on `Components` (`button_style`, `toggle_style`, `tag_style`,
`panel_header_style`, `panel_header`) restyle the button variants and are read
by the real widgets (`kit::button_*`, `kit::checkbox_with`, `kit::badge_impl`,
`widgets::header`). `AppState::commit_settings` rebuilds the theme, installs it
and saves the settings; the Settings screen, the top bar theme switch, the
drawer density switch and the Workbench header all commit through it.

## Changing a token or adding a primitive

1. Change Tier 1 in `src/ui/tokens.rs`. Do not touch a widget for a colour
   change.
2. If the role is new, add it to Tier 2 and derive it in `Semantic::new`.
3. Add or adjust the Tier 3 block in `Components::new`.
4. If the primitive paints text, pick a `TypeRole` from `typography.rs`.
5. Run `cargo test --locked --test tokens --test typography --test primitives
   --test design_system`. The contrast gate and the hard-coded-colour guard
   fail if a token breaks AA or a widget builds its own colour.

## Verification

- `tests/tokens.rs` — Tier 1 completeness, Tier 2 resolution in both themes,
  WCAG AA for every ink/status pair, Tier 3 derivation, theme-switch
  re-derivation and the no-hard-coded-colour guard.
- `tests/typography.rs` — scale sizes, line heights, tracking, faces, bundled
  fonts, tabular digits and truncation.
- `tests/primitives.rs` — one behaviour test per primitive plus dialog
  focus-trap/return, confirm dialog and drawer tests.
- `tests/design_system.rs` — the real window uses the token accent and kit
  controls in the accessibility tree, and a slider drag changes a setting.
- `tests/shell.rs` — the control audit in `docs/CONTROLS.md` and the
  no-`#[allow(dead_code)]` guard.
- `tests/spacing.rs` — the Settings screen fits without scrolling at dense
  1280x800 and comfortable 1440x900 in every category at 100 % and 125 % type,
  no shape paints outside the frame, search filters the categories and rows,
  and Settings category headers and Workbench section headers collapse and
  open on click (shared with unit guards in `shell.rs`, `panels.rs`,
  `workbench.rs` and `tokens.rs` for the icon cell pitch, the top bar row
  height and the flush Timeline ruler).

## Species browser, variation presets and sculpt panel

The Species browser, the named variation presets and the Sculpt section use the
same Spectrum tokens and kit controls as the rest of the shell. The browser's
search field is `theme::text_field`, its family filters and the preset rows use
`theme::preset_button` for the selected state and `theme::button` for actions,
and its thumbnail cards are framed with `bg_sunken`, `bg_raised` and
`accent_default` only. Sliders use `theme::slider_f32`; the sculpt brush modes
use `preset_button` and the falloff and mirror axes use `kit::selectable_label`.
The images in the browser and the preview panel use the same `IMAGE_TINT` as
every other texture in the shell. No new colours, radii or spacing values were
added: one 2 px accent ring marks the selected thumbnail, and the sculpt brush
ring uses `components.viewport.accent` with a softer inner ring at half
radius. All of these controls fit the dense 1280x800 and comfortable 1440x900
layouts in light and dark themes; shots are in `docs/shots/library/`,
`docs/shots/variation-presets/` and `docs/shots/sculpt/`.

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
`flying`, `empty`, `loading`, `scrollbar`, `viewport`.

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
The panel drawer holds a Dense / Comfortable radio pair that changes the
whole interface at runtime.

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
workbench shows every primitive in every state, once for each of Light ·
Dense, Light · Comfortable, Dark · Dense and Dark · Comfortable, with the
token names printed beside each group. Dialog, drawer and toast buttons open
the live overlays over the workbench. Screenshots of the workbench and the
main window at 1440x900 and 1280x800 in both themes are in
`docs/shots/visual-system/`; the audit that was run on them is in
[`AUDIT.md`](AUDIT.md).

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

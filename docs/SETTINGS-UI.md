# Settings screen

**Window → Settings** (or **Settings** in the panel drawer, or **Settings** in
the Workbench header) opens the Workbench as the real Settings screen. It is a
live page, not the specimen gallery: every control changes the user settings,
applies the change to the running interface at once and saves it. The
**Workbench** button in the Settings header opens the specimen gallery below
the same primitives; **Back to Grove** returns to the editor and **Escape**
leaves the screen.

The page also opens from the browser address `?screen=settings`;
`?screen=workbench` opens the specimen gallery.

## Where the settings live

| Platform | Store | Location |
| --- | --- | --- |
| Desktop | JSON file | `<platform config dir>/grove/settings.json` — `%APPDATA%\Grove\settings.json` on Windows, `$XDG_CONFIG_HOME/grove/settings.json` or `~/.config/grove/settings.json` on Linux, `~/Library/Application Support/Grove/settings.json` on macOS. `GROVE_SETTINGS_DIR` overrides the directory (tests and `render_ui`). |
| Browser | `localStorage` | key `grove.settings`, same JSON text and keys as the desktop file |

`theme::settings_path()` is the desktop path helper, `settings::path()` adds the
`GROVE_SETTINGS_DIR` override, and `settings::storage_label()` prints the store
shown in the Settings subtitle (`Saved to <path>` on desktop,
`Saved in browser localStorage · grove.settings` in the browser).

The file and the browser key hold the same version-1 JSON object with the same
keys and defaults. A missing file, bad JSON or an unknown theme name falls back
to the defaults; an old file with only `{"theme":"light"}` still loads and
keeps every other key at its default.

## Keys and defaults

`version` is `1`. Colours are `#RRGGBB` strings; `null` means "use the token
default". Spacing values are pixels; `null` means "use the density scale".

| Key | Type | Default | Range / values | What it changes |
| --- | --- | --- | --- | --- |
| `version` | number | `1` | `1` | Schema version |
| `theme` | string | `"dark"` | `"dark"`, `"light"` | Light or dark theme |
| `density` | string | `"dense"` | `"dense"`, `"comfortable"` | Density scale |
| `accent` | string or null | `null` | `#RRGGBB` | Accent ramp (buttons, focus, switches, links, selection) |
| `success` | string or null | `null` | `#RRGGBB` | Success status family |
| `warning` | string or null | `null` | `#RRGGBB` | Warning status family |
| `danger` | string or null | `null` | `#RRGGBB` | Danger status family and Danger buttons |
| `info` | string or null | `null` | `#RRGGBB` | Info status family |
| `toolbar_gap` | number or null | `null` | 0–16 px | Density `gap`: toolbar cells, control rows, panel spacing |
| `toolbar_pad` | number or null | `null` | 0–32 px | Density `panel_pad`: pane pad, panel headers, toolbars |
| `row_height` | number or null | `null` | 16–48 px | Density `row_h` and `table_row_h` |
| `control_height` | number or null | `null` | 16–48 px | Density `control_h`: buttons, inputs, top bar row |
| `radius` | number or null | `null` | 0–16 px | Corner radius scale (`xs` = ½, `sm` = value, `md` = 1.5×, `lg` = 2×) |
| `border_weight` | number or null | `null` | 0.5–4 px | `border.thin` and `border.divider`; focus ring = weight + 1 px |
| `button_style` | string | `"solid"` | `"solid"`, `"outline"`, `"soft"` | Primary and Danger button look |
| `toggle_style` | string | `"checkbox"` | `"checkbox"`, `"switch"` | Checkboxes draw as tick boxes or as switches |
| `tag_style` | string | `"soft"` | `"soft"`, `"outline"`, `"solid"` | Badges and status pills |
| `panel_header_style` | string | `"flat"` | `"flat"`, `"filled"`, `"accent"` | Panel header bars |

Values outside the ranges are clamped when the file or storage is read, an
invalid colour string becomes `null`, and unknown theme or density names reject
the whole document so the defaults apply.

## How a change reaches the interface

`settings::Settings::overrides()` turns the document into
`ui::tokens::Overrides`. `ui::tokens::Theme::with_overrides(mode, density,
reduced_motion, &overrides)` builds the theme in one place:

1. Radius and border weight reshape the Tier 1 core scales.
2. A chosen status colour becomes a 13-step ramp anchored at step 600. Step 600
   is darkened until white text reaches WCAG AA 4.5:1, and the steps fan out
   lighter and darker from it.
3. Tier 2 semantic roles derive from that core. `guard_status` then checks the
   overridden family: fill, hover and active keep 4.5:1 against their on-colour,
   and the text colour keeps 4.5:1 against the panel and against the soft badge
   wash. For an accent override the link colour and focus ring follow the
   guarded accent text.
4. Spacing overrides reshape the active density scale before Tier 3 derives, so
   `components.toolbar`, button heights and every density reader follow.
5. The variant fields on `Components` (`button_style`, `toggle_style`,
   `tag_style`, `panel_header_style`, `panel_header`) are set and the button
   variants are restyled from the guarded semantic roles.

The real widgets read those tokens: `kit::button_with` and `kit::button_at`
paint whatever `components.button` holds, `kit::checkbox_with` draws the switch
painting when `toggle_style` is `switch`, `kit::badge_impl` paints the tag
style, and `widgets::header` paints the panel header tokens. Nothing in the
widgets checks the settings file or hard-codes a style of its own.

`AppState::commit_settings` rebuilds the theme, installs it on the egui
context and saves the settings (desktop file, or `localStorage` in the browser).
The theme strip, panel drawer density switch, Workbench header and Settings
screen all commit through it. The window and the browser page load the store at
startup before the first frame; a restart or page reload shows the same look.

## Controls on the screen

The page has four groups in the band above the live gallery:

- **Theme & density** — Light/Dark and Dense/Comfortable segmented switches.
- **Colour** — Accent, Success, Warning, Danger and Info colour fields with
  the stored hex value.
- **Shape** — Radius and Border weight sliders.
- **Spacing** — Gap, Panel pad, Row height and Control height sliders.
- **Components** — Button style, Toggle style, Tag style and Panel header
  style segmented switches, each with a live specimen of the same real
  component beside it.

Every row has a **Reset** button that is enabled only when that setting differs
from its default. Reset in a workspace row sets its key back to `null` (or its
default value for theme, density and component styles). **Reset to defaults**
in the header resets every key to its default: dark theme, dense scale, token
colours, default spacing, radius and border weight, Solid buttons, Checkbox
toggles, Soft tags and Flat panel headers. A reset is saved at once like any
other change.

## Proof tests and screenshots

`tests/settings.rs` covers the file contract (keys, defaults, JSON round trip,
old theme-only files, the `theme::load_saved_mode` / `theme::save_mode_to`
contract), live application and persistence across a simulated restart, per
component reset and full reset, the `GROVE_SETTINGS_DIR` store, and the Settings
screen drawn headless in both themes. Unit tests in `src/settings.rs` cover
sanitising, hex parsing, token overrides and WCAG AA on the guarded roles.

Screenshots are in `docs/shots/settings/`:

- `desktop-settings-{light,dark}-changed-{1440x900,1280x800}.png` — changed look
  rendered with `--settings-demo`.
- `desktop-settings-{light,dark}-reloaded-{1440x900,1280x800}.png` — a new
  process reading the saved file with `--use-settings`.
- `desktop-settings-dark-reset-{1440x900,1280x800}.png` — after
  `--reset-settings`, defaults are back.
- `browser-settings-{light,dark}-changed-{1440x900,1280x800}.png` — real
  clicks in the browser changing the variant controls and radius.
- `browser-settings-{light,dark}-reloaded-{1440x900,1280x800}.png` — the same
  page reloaded, still applied from `localStorage`.
- `browser-settings-dark-reset-{1440x900,1280x800}.png` — after clicking
  **Reset to defaults**, defaults are back.

Render tool flags: `--settings-screen`, `--settings-demo`, `--use-settings`,
`--reset-settings` (with `GROVE_SETTINGS_DIR` naming the temporary folder).

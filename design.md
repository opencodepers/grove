# Grove design and visual-quality standard

This is the contributor and agent contract for Grove's native Rust/egui editor and browser build. It supplements `docs/DESIGN_SYSTEM.md`, `docs/THEME.md` and `docs/AUDIT.md`; those files remain the detailed implementation references.

## Grove's visual identity is mandatory

Grove uses its own three-tier token system, ten-role typography scale and primitive kit. **Preserve that system. Do not replace it with Adobe Spectrum 2, Primer, raw egui defaults or a newly invented design language.**

- Core, semantic and component tokens live in `src/ui/tokens.rs`; typography lives in `src/ui/typography.rs`; reusable controls and layout live in `src/ui/kit/`; `src/theme.rs` is the compatibility adapter.
- All interface paint values and geometry must flow through the token tiers and primitives. Never add raw colours, arbitrary dimensions, one-off padding or widget-specific styling.
- Keep Source Sans 3 for interface text, Inter with tabular digits for numeric data, and Source Code Pro for paths and code.
- Preserve Grove's dark and light themes, Dense and Comfortable densities, GROVE green accent, hand-drawn icon style, SpeedTree Modeler-inspired editor layout and viewport-first workflow.
- Keep the desktop and browser builds visually coherent. A renderer-specific adjustment is acceptable only when required by the platform and documented.
- Avoid decorative gradients, glows, glass effects, gratuitous shadows and generic dashboard styling. Use the established Grove surfaces and component states.

## Geometry must be exact

A control is not finished just because it renders and responds.

- Use the spacing scale and component tokens for every gap, inset, row height, hit area and control size.
- Repeated controls must have identical padding, icon pitch, label gap and alignment. Keep toolbar groups, panel headers, property rows and timeline tracks on shared measures.
- Inspect the gap between an icon and every edge of its container. An icon must not touch one border while leaving visibly larger gaps on the other sides.
- Centre icons optically in their hit areas. Align icon-and-label groups as a unit, and keep icon-to-label gaps consistent.
- Check text baselines, glyph optical centres, numeric value alignment, separator positions and panel-edge alignment.
- Borders, radii, focus rings and strokes must use component tokens. No clipped glyphs, uneven corner joins, doubled outlines, accidental seams or 1–2 px drift.
- Hover, pressed, selected, disabled and focus states must not cause unintended layout movement.

## Typography and content

- Use the ten established type roles; do not select local font sizes or weights by eye.
- Check line height, tracking, baseline, truncation, tooltip behavior and tabular-number alignment.
- Prevent text from touching borders, overlapping adjacent controls, wrapping awkwardly or clipping at panel edges.
- Keep labels and status copy concise and consistent with Grove's established product voice.

## Component coverage

Use the existing kit for buttons, icon buttons, toggles, text and numeric inputs, selects, checkboxes, radios, switches, sliders, segmented controls, tabs, tables, property grids, split panes, drawers, flying panels, badges, pills, tooltips, toasts, dialogs, menus, empty states and loading states.

For every changed component, verify applicable default, hover, active, focus, disabled, error, empty and loading states in both themes and both densities. Check keyboard operation and hit-area size, not just appearance.

## Required visual QA

1. Run the real application and inspect the actual editor, not only a mock-up or source code.
2. Render the main window and Workbench at the established 1440×900 and 1280×800 sizes, in light and dark. Cover Dense and Comfortable where they affect layout.
3. Rebuild and inspect the browser version as well. Browser runtime interaction must be tested when the change affects browser-only behavior; a successful wasm build is not proof of runtime correctness.
4. Compare fresh captures with the current reference images in `docs/shots/visual-system/` and the relevant feature captures. Check for unrelated regressions.
5. Inspect at 1:1, then enlarge affected regions to 300–400%. Check all four icon insets, icon-to-label gaps, control padding, text baselines, border weights, corner joins, clipping and 1–2 px offsets.
6. Compare repeated controls side by side, both in the Workbench and in the real editor panel where they are used.
7. Fix every visible defect, regenerate screenshots and inspect the corrected result. Do not leave known visual defects as notes for later.
8. Record defects, causes, fixes and before/after evidence in `docs/AUDIT.md`.

Use image-diff and layout-measurement tools where available, but never treat a passing test or a clean diff as a substitute for inspecting the rendered images. If a tool or runtime is unavailable, state that limitation and do not claim the check passed.

## Definition of done

A UI change is complete only when it uses Grove's existing tokens and primitives, has no visible spacing or alignment defects, covers relevant themes/densities/states, has fresh inspected desktop and browser screenshots, updates the visual audit, and passes the relevant formatting, tests, desktop build and browser build. Do not claim the broader visual audit is clean unless the audit itself says so.

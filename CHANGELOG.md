# Changelog

## Unreleased

### Added

- **Growth stages.** Seedling, Sapling, Young, Mature and Old change the real generator inputs: trunk height and girth, branch levels, split angles and taper, branch count and length, crown spread, leaf card size and count, and the root flare at the base of the trunk. Old grows a thicker trunk with a stronger root flare, fewer but larger branches and sparse foliage. Mature is the unchanged reference, so existing plants do not move. The **Blend** slider mixes a stage with the next older one (0 to 1, exact endpoints), and a forest **Stage spread** slider gives each tree a different stage from the forest seed so the same seed always rebuilds the same forest. Per-tree and per-species stages save in species, scenes, presets, forest files and `forest.json`. App: the **Growth** row in the Generation panel has the five stages, the Blend slider, the Growth window button and the Stage spread slider in Forest mode; the **Growth window** shows the same species at all five stages side by side with the real wgpu renderer. CLI/MCP: `--stage`, `--stage-blend` and `--stage-spread`. Docs: `docs/GROWTH.md`, `docs/PARITY.md`. Proof tests are in `tests/growth.rs`; screenshots and the five-stage comparison strip are in `docs/shots/growth/`.
- **Texture atlas baker.** A forest bakes every bark texture into one bark atlas and every leaf texture into one leaf atlas. Tiles are packed without overlap, every tile sits inside the atlas with padding on every side, and the padding repeats the edge pixels so mipmaps do not bleed between tiles. Every tree's UVs move into the tile of its species, and the baked forest writes one `bark` material and one `leaves` material with both atlas images, `atlas.json` and `forest.json`. The plain forest export is unchanged when no atlas is baked. CLI: `grove atlas forest.json --out folder` and `grove export ... --format glb --atlas on`. App: **Bake atlas** in the Output panel opens the Forest atlas window with the atlas images and progress lines in the Output log, and explains why when there is no forest or no textures. Proof tests are in `tests/atlas.rs`; screenshots and atlas images are in `docs/shots/atlas/`.
- **Seasons.** Spring, Summer, Autumn and Winter each carry a leaf colour tint, a leaf density, a bark tint and a snow or frost amount. Summer is neutral, so existing trees keep their look. Winter drops most leaves (12% density) and puts snow on upward-facing leaf cards and branches; the viewport shader, software preview, billboards, glTF/GLB export (a `snow` material and snowy primitives) and OBJ/MTL (`usemtl Snow` / `newmtl Snow`) all show it. Per-season `season_colors` overrides on a species, tree or material set let an oak and a maple differ in autumn. App: the **Season** row at the top of the Generation panel has the four seasons as a segmented control, an **Amount** slider (0 to 1 blends the previous season into the selected one) and a **Season window** button; the window shows the same tree in all four seasons side by side, drawn by the real wgpu viewport pipeline from the base parameters, materials and growth. Species, scene, forest and preset files save `season`, `season_amount` and the palette, and forest trees write `season` and `season_amount` in `forest.json` and per-entry season overrides in forest files. CLI: `grove render --season autumn --season-amount 0.7`, plus `--season` and `--season-amount` on `new`, `export` and `atlas`; MCP takes `season` and `season_amount`. Docs: `docs/SEASONS.md`, `docs/PARITY.md`. Proof tests are in `tests/seasons.rs`; screenshots and the four-season comparison strip are in `docs/shots/seasons/`.

## 0.7.0 - 2026-12-26

### Added

- **Plant forms.** Grass tufts, ferns, bushes and palms have their own plant builders, shape controls, presets and form-specific species files. The new forms hide tree-only zones and graph controls while keeping LODs, billboards, wind bake and export.
- **Species files.** Save one plant as a named `.species.json` file and load it in the app, CLI, MCP or Forest mode. The species list shows the eight built-in presets and saved species together. Three example species are in `examples/species/`.
- **Variation.** A species holds a variation seed and ranges for trunk height, trunk radius, branch angle, branch count, foliage size, lean and twist. Fixed and random-per-plant seed modes, previous/next individual controls, a row of four and per-tree forest variation are included. CLI and MCP take `--variation-seed`, `--individual` and `--seed-mode`.
- **Mixed forests.** A forest is a list of species entries with shares, scale ranges, LOD caps, billboard switches and colour tints. Density gives count or trees per 100 m² with a spacing floor. Cluster strength, cluster size and tilt shape the stand, and zero cluster strength keeps the old even grid. Export writes `forest.json` with per-tree species, position, rotation and scale.
- **Per-species forest materials and billboards.** Each species in a mixed forest uses its own bark, leaf and billboard materials and its own baked billboard texture. A forest GLB keeps one bark and leaf material pair per species.
- **Reusable presets.** One versioned JSON format with a `kind` field holds a plant, a forest or a project (scene, materials, leaf settings, seeds and camera). Presets embed their species data so they open on another machine. The app has a compact preset library with built-in examples first and saved presets below, plus save, load, rename, delete and reset. CLI and MCP add `preset save`, `preset list`, and `--preset-file` / `preset_file` for build, export and headless render.
- **Browser presets.** The browser build shows built-in presets and bundled example saved presets. Save downloads a `.preset.json` file and adds it to the in-tab list.

### Fixed

- The species LOD selector now reaches level 3.
- Four proof and release tests were added for presets, MCP preset tools and loaded-preset reset.

## 0.6.0 - 2026-12-25

- Clearer editor layout with more open space and a stronger hierarchy.
- `grove import-lods` writes Unity C# and Unreal Python scripts that build the LOD group from `lod.json`.
- Multi-view billboard atlases with engine angle lookup.
- Baked looping wind animation for glTF and GLB export.

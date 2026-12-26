# Changelog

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

# Roadmap

Where Grove is, what comes next, and what it will not do.

Grove aims to be a powerful, free and open-source procedural vegetation creation tool. From individual plants to entire ecosystems, Grove should make it possible to create diverse, detailed and natural environments with complete control over how vegetation is generated, grows and interacts with its surroundings.

## Done

- Procedural trees from zones and curves, with pruning, forces and knots.
- Wind posed on the CPU in the app, with matching values for Unity and Unreal.
- Resolution and levels of detail, billboards, and preset scenes.
- Forest mode: one tree instanced across a ground area, with a scatter seed, per-tree variation, wind on every tree, LODs and billboards by distance, and a `forest.glb` with one named node per tree.
- Export to OBJ, glTF, LOD sets and wind samples.
- A SpeedTree Modeler-style interface with Generation, Properties, Materials, Output and a Timeline.
- More plant forms: palm, fern, grass tuft and bush, each with its own builder, preset and export support.
- A reusable species system: JSON species files with form, generator settings, materials, leaf settings and seed behaviour. Save and load in the app, a combined species list of presets and saved species, `grove species save|list`, `--species` for new/export/render, MCP tools, Forest mode species loading and three example species files.
- A variation engine: species hold a variation seed and ranges for trunk height, radius, branch angle, branch count, foliage size, lean and twist; fixed or random per-plant seed modes; Variation panel with previous/next individual, clear readout and a row of four; per-tree variation in Forest mode; CLI and MCP `--variation-seed` and `--individual` for one plant and forest; tidy form-specific species files; proof tests and screenshots in `docs/shots/variation/`.
- Improved forest generation: a mixed forest is a list of species entries, each with a share, its own scale range, LOD cap, billboard switch and colour tint. Density controls give count or trees per 100 m² plus a spacing floor, and the same seed gives the same forest. Cluster strength and cluster size group trees into patches with clearings; zero strength keeps the exact old even grid. Position jitter, rotation, scale and tilt all come from the forest seed and apply after species mixing. The Forest panel lists species with percentages and compact add, remove and edit controls. CLI and MCP take `--forest-file`, repeated `--forest-species FILE[:SHARE]`, density, spacing, cluster and tilt options. Forest export writes `forest.json` next to the model, with per-tree species, position, rotation and scale, and puts the species in each GLB node name. CLI `render` and MCP `render_preview` draw a whole forest headless. Proof tests are in `tests/forest_species.rs`, and screenshots are in `docs/shots/forest-species/`.
- Texture atlas baker: a forest bakes every bark texture into one bark atlas and every leaf texture into one leaf atlas, with power-of-two shelf packing, no overlaps, every tile inside the atlas and padding on every side. The padding repeats the edge pixels so mipmaps do not bleed. Every tree's UVs move into its tile, and the baked forest writes one `bark` material and one `leaves` material with the atlas images, `atlas.json` and `forest.json`. The plain forest export is unchanged when no atlas is baked. The app has a **Bake atlas** row in the Output panel with progress lines and a Forest atlas window; it explains why when there is no forest or no textures. CLI: `grove atlas forest.json --out folder` and `grove export ... --atlas on`. Proof tests are in `tests/atlas.rs`; screenshots, the atlas images and `scene.json` are in `docs/shots/atlas/`.
- Seasons: Spring, Summer, Autumn and Winter each carry leaf colour tints, leaf density, bark tint and a snow amount. Winter drops most leaves and adds snow on upward-facing leaf cards and branches in the viewport, software render, billboards, glTF/GLB (`snow` material and primitives) and OBJ (`Snow` material); per-season `season_colors` overrides let species differ; the Generation panel has a Season row (four seasons, Amount slider 0..1) and a Season window with four real-renderer previews; species, scene, preset and forest files round-trip season fields and `forest.json` carries them; CLI and MCP take `--season` / `--season-amount`; browser build shares the viewport and exporters (Season window previews are desktop only). Proof tests are in `tests/seasons.rs`; screenshots and the comparison strip are in `docs/shots/seasons/`; details in `docs/SEASONS.md` and `docs/PARITY.md`.
- Growth stages: Seedling, Sapling, Young, Mature and Old change the real generator inputs (trunk height and girth, branch levels, angles, taper, branch count and length, crown spread, leaf size and density, root flare); Old is thicker with fewer larger branches and sparse foliage, and Mature is the unchanged reference. A blend from 0 to 1 mixes a stage with the next older one, and forest stage spread gives each tree a different stage deterministically from the forest seed. Per-tree and per-species stages save in species, scenes, presets, forest files and `forest.json`; the Generation panel has a Growth row (five stages, Blend slider, Growth window button, Stage spread slider in Forest mode) and a Growth window with five real-renderer previews; CLI and MCP take `--stage`, `--stage-blend` and `--stage-spread`; browser shares the viewport and exporters (Growth window previews are desktop only). Proof tests are in `tests/growth.rs`; screenshots and the five-stage comparison strip are in `docs/shots/growth/`; details in `docs/GROWTH.md` and `docs/PARITY.md`.
- Ground ecosystems: a ground layer under a forest grows grasses, flowers, moss, ferns and bushes from a saved ground seed and saved species settings (share, own seed, size and base colour per kind). **Density**, **Height**, **Colour** variation, **Patches** and **Clearings** shape the cover, and the same seed and settings give the same ground every time. The **Ground** row in the Generation panel has On and Off, a seed field and those sliders. The layer saves in scenes, presets, forest files and `forest.json`, and the forest GLB carries one `ground_<kind>` node, mesh and material per kind with vertex colours, so the exported ground keeps its own materials and colour variation; the shared-mesh GLB route and the browser export carry it too. CLI flags: `--ground on|off`, `--ground-seed`, `--ground-density`, `--ground-height`, `--ground-color`, `--ground-patches` and `--ground-clearings`; MCP `new_tree`, `export`, `render_preview` and `save_preset` take the same fields. The browser shares the ground generator, viewport draws and exporters. Proof tests are in `tests/ground.rs`; screenshots and `scene.json` are in `docs/shots/ground/`; details in `docs/GROUND.md` and `docs/PARITY.md`.
- Advanced bark and leaf materials: a **Surface** group in the Materials Settings sub-tab sets **Leaf translucency**, **Subsurface**, **Bark bump**, **Bark wetness**, **Plant variation** and **Variation seed**. Leaf translucency adds transmitted light and a warm subsurface look; bark bump draws ridge relief; bark wetness darkens the bark with a cool sheen and lowers glTF bark roughness; plant variation shifts the bark and leaf colours from its seed, and the same seed always gives the same shift. The viewport, the software preview, the billboards, the glTF/GLB exports (tinted base colours plus an `extras.grove` block), the OBJ/MTL exports (tinted `Kd` and `# grove_` fields) and the forest GLB all carry the same values. CLI and MCP take `--leaf-translucency`, `--subsurface`, `--bark-bump`, `--bark-wetness`, `--material-variation` and `--material-seed` (snake_case MCP fields); old scenes load with neutral defaults; the browser build shares the viewport and exporters. Proof tests are in `tests/materials_advanced.rs`; screenshots and `scene.json` are in `docs/shots/materials/`; details in `docs/MATERIALS.md` and `docs/PARITY.md`.
- Vegetation painting: in Forest mode the **Paint** section of the Forest panel turns the viewport into a ground brush. **Add** places trees of the picked species with its own radius, density, scale and rotation; **Erase** removes trees under the brush. Pressure falls from 1 at the centre to 0 at the rim with `falloff(t) = 1 - t²`, so both modes thin out at the edge. The brush ring and an inner soft-edge ring show on the ground under the pointer. One drag is one stroke and one undo step (Paint Undo/Redo and normal Undo/Redo). Strokes and the brush save in scenes, presets, forest files and `forest.json`, and opening a file replays them to the same trees. Painting uses an 8 m tile map: a stroke only reads and writes the tiles under the brush, keeps untouched trees' meshes and builds only new trees. `forest.json` also carries the full `forest` block, so the exported file loads again as a forest file; CLI `export`, `render` and `atlas` with `--forest-file` apply the strokes. Browser shares the paint tool, viewport and file replay. Proof tests are in `tests/paint.rs`; screenshots and `scene.json` are in `docs/shots/paint/`; details in `docs/PAINT.md` and `docs/PARITY.md`.
- Reusable presets and species configurations: one versioned JSON format with a `kind` field for a plant preset (one species), a forest preset (embedded species list with shares, density, spacing and clusters) and a project preset (full scene, materials, leaf settings, seeds and camera). Every preset embeds the species definitions it needs, so it opens the same way on another machine; version 0/1 project presets, old species files and old `.preset.json` plants still load. The app has a compact preset library in the Generation panel with built-in examples first and saved presets below; save, load, rename and delete work there without covering Materials, and a loaded preset can be reset. In a mixed forest each species now draws with its own bark, leaf and billboard materials and its own baked billboard texture; one shared forest GLB carries every species material pair. The species LOD selector reaches level 3. Browser builds show built-in and in-tab saved presets, and Save downloads the preset file. CLI and MCP add `preset save`, `preset list` / `preset_save`, `preset_list`, and `--preset-file` / `preset_file` for build, export and headless render. Proof tests are in `tests/presets_library.rs`, `tests/mcp.rs` and `tests/ui.rs`; screenshots are in `docs/shots/presets/`.
- Interface redesign: a complete pass on the editor layout for clearer hierarchy and spacing, covering the toolbar, panel headers, parameter rows, node graph, Materials panel, Output panel, viewport overlays and status bar while keeping every control. Desktop and browser screenshots at 1440x900 and 1280x800 are in `docs/shots/redesign/`.
- Unity and Unreal importer: `grove import-lods lod.json --engine unity|unreal --out FILE` reads the real `lod.json` written by an LOD export and writes a Unity C# or Unreal Python editor script. The script builds the LOD group or LOD chain from the manifest thresholds, file names and billboard flag, embeds the billboard angle lookup, and needs no hand-typed values. Proof tests are in `tests/import_lods.rs`; details in `docs/ENGINE-IMPORT.md`, `docs/UNITY-IMPORT.md` and `docs/UNREAL-IMPORT.md`.
- Wind bake into glTF: `grove export ... --format glb|gltf --wind-bake on --wind-seconds N --wind-fps N` (or **Wind bake (glTF)** in the Output panel) bakes the Grove wind into a looping `wind` animation with skin on a small bone chain, one bone per trunk and branch tube and rotation keys only. The plain export stays static when bake is off. Proof tests are in `tests/wind_bake.rs`; screenshots are in `docs/shots/wind-bake/`; details in `README.md` and `docs/AI.md`.
- More billboard views: billboards bake as a 1-, 4- or 8-view atlas (four or eight angles around the tree, with `billboard-views` 1, 4 or 8 and atlas sizes 512, 1024 or 2048), and the exported `lod.json` carries the atlas grid, cell UVs and view angles for the Unity and Unreal importers. Proof tests are in `tests/billboard_views.rs`; atlas screenshots are in `docs/shots/billboards/`.
- Procedural root systems: a tap root, lateral roots and branching levels of fine roots grow under a plant from the seed, with configurable branching (levels, branch angle, length ratio, taper), spread (radius and spread angle) and depth (a growing downward bias). Roots are real bark tubes in `TreeMesh.roots`, carry bark material, wind channels and seasons, respect growth stages and form rules (trees and bushes get the full system, grass tufts and ferns a small fibrous mat, the palm a shallow spread), bend around a ground obstacle list (centre, radius, height) by pushing away and shortening the step, and stop at a configurable ground plane depth. The Generation panel has a **Roots** group with On/Off, Spread, Depth, Levels and the obstacle list with add/remove; CLI flags `--roots on|off`, `--root-spread`, `--root-depth`, `--root-levels` and `--root-obstacle`; MCP fields with the same names; settings save in species, scenes, presets and forest files and export in OBJ, glTF/GLB and `forest.json`. Proof tests are in `tests/roots.rs`; screenshots and `scene.json` are in `docs/shots/roots/`; details in `docs/ROOTS.md` and `docs/PARITY.md`.
- Stronger wind: a travelling gust (slow waveset over the ground plane plus a sharp envelope, with Gust strength, Gust length and Gust speed) rolls through a forest so trees bend as it reaches them, and every trunk, branch and leaf zone has its own Sway and Flutter multiplier and Phase offset. The same maths reaches the viewport, software preview, forest view, billboard bake, `--wind-bake` clip, `src/wind_shader.rs`, the Unity and Unreal shaders and `engine/wind_samples.json`; CLI and MCP take the settings. Proof tests are in `tests/wind_gusts.rs` and `tests/wind_channels.rs`; screenshots are in `docs/shots/wind-gusts/`; docs in `docs/WIND.md`.
- Large-forest performance: instanced drawing (one instance buffer per species and LOD, per-tree transform, tint and wind phase in the instance data, GPU wind from one uniform, one draw call per material part), incremental tile-based regeneration (a one-species edit, a variation seed change or a paint stroke rebuilds only affected 8 m tiles and trees, with trees-rebuilt and draw-call counters in the status bar) and LOD hysteresis of 12 percent with billboards at the far distance. Proof tests are in `tests/forest_perf.rs`, the measured before/after table is in `docs/PERFORMANCE.md`, screenshots are in `docs/shots/forest-perf/`.
- Node shader system: a built-in node editor like Blender's shader editor for bark, leaf and snow materials. The **Shader** sub-tab and **Shader** window have a canvas with eleven node kinds (Colour, Texture, Noise, Gradient, Mix, Fresnel, Translucency, Normal, Roughness, Snow, Output), typed sockets, wires, node values and the export report. Graphs save with scenes, species, presets and forest files under `materials.shaders`; the viewport, software preview, billboard bake and forest preview show them live. glTF export is exact when Base Colour comes straight from a Colour node and Roughness from a constant Roughness node; every other reachable node is baked to a base colour and roughness and listed as a drop with its reason in `extras.grove.shader`, OBJ/MTL comments, the CLI and browser export logs, the Output log, the Shader sub-tab and the Shader window. CLI flags `--shader-graph`, `--shader-target`, `--shader-preset`, `--shader-colour`, `--shader-roughness` and `--shader-noise`; MCP fields with the same names. Browser build gets the canvas, live preview and export report from the same Rust code, with a wasm smoke check export. Proof tests are in `tests/shaders.rs`; screenshots and `scene.json` are in `docs/shots/shaders/`; details in `docs/SHADERS.md` and `docs/PARITY.md`.

## Next

Nothing is scheduled for the next release. Open work is under **Later** below.

## Later

### Species and procedural generation

- Advanced species creation with control over branching behaviour, trunk structure, roots, leaves, growth characteristics and appearance.
- Procedural generation of complete plant families, including trees, shrubs, grasses, flowers and ground vegetation.
- Genetic variation between individual plants, allowing populations to share species characteristics without producing identical copies.
- Advanced random generation with controllable seeds, variation parameters, mutations and reproducible results.
- Individual plant generation and selection, allowing users to save, edit and reuse particularly interesting variations.

### Environmental and adaptive growth

- Environment-aware procedural growth, allowing vegetation to respond to surrounding geometry and environmental conditions.
- Obstacle-aware roots and branches that redirect their growth around nearby objects.
- Dynamic environmental updates when surrounding objects are moved, added or removed.
- Light-aware growth, allowing branches and foliage to respond to available sunlight.
- Terrain-aware growth influenced by elevation, slope and surface conditions.
- Environmental influences including moisture, temperature, soil conditions and available space.
- Incremental growth updates, regenerating affected areas without rebuilding entire plants unnecessarily.

### Ecosystems and forest generation

- Multi-species ecosystem generation, combining different procedural species into complete environments.
- Species-specific environmental preferences and distribution rules.
- Natural population distribution based on terrain, elevation, slope, moisture and environmental conditions.
- Vegetation competition for sunlight, space and resources.
- Natural forest structures, including clearings, understory, canopy layers and clustered populations.
- Advanced vegetation density, boundaries, exclusion areas and distribution masks.

### Vegetation editing and interaction

- Interactive editing of generated forests and ecosystems.
- Selective regeneration and replacement of individual plants or areas.
- Sculpting on generated trunks and branches.
- Interactive growth controls and adjustable environmental conditions.

### Materials and appearance

### Animation and performance

- Wind on the GPU in the app, so the tree is not re-uploaded each frame.
- Bakeable growth and environmental animation data for external engines.

### Automation and extensibility

- A command line mode: build trees, plants and ecosystems from scene files and export, with no window.
- Batch generation of species and vegetation populations.
- Extensible generation systems for future vegetation types and procedural behaviours.

## Not planned

- A renderer. Grove builds foliage; the engine renders it.
- A paid tier, an account, or a cloud. MIT licence, local files only.
- Importing SpeedTree `.spm` files. The format is proprietary and this is a separate tool, not a converter.
- A replacement for a full 3D modelling application.
- A game engine or terrain editor. Grove creates vegetation for other applications.

## Browser application (planned; not shipped unless checked off)

The native desktop application remains the primary full-capability product. A continuously updated browser version is also a product goal, not merely a marketing page or static demo.

- [ ] Establish a real browser application with its own documented build and deployment pipeline.
- [ ] Keep the browser build continuously updated from approved changes to this repository; use preview deployments for testing and a stable release channel for users.
- [ ] Show the browser app's version/build identifier and make release status clear.
- [ ] Support browser-native project creation, editing, saving, import and export wherever the underlying feature can run safely in a browser.
- [ ] Use WebAssembly and WebGPU where they are supported and appropriate; provide a clear fallback or explain the limitation when a browser lacks a required capability.
- [ ] Keep browser work local-first. Do not make an account, subscription, paid service or cloud storage mandatory.
- [ ] Add browser-specific automated tests and smoke tests, including project round-trips and representative workflows.
- [ ] Track browser support and limitations explicitly. Do not mark a feature complete merely because the desktop implementation exists; verify it in the browser build.
- [ ] Preserve the native desktop application and its existing workflows. Browser limitations must not silently reduce desktop functionality.
- [ ] Do not claim desktop/browser feature parity until each relevant workflow has been tested in both environments.

### Agent instructions

Treat this file as the canonical roadmap for this repository. Update the existing sections and checkboxes in place; do not create a competing roadmap or copy this roadmap into another file. Preserve the current release history, evidence requirements, known limitations and project-specific scope. Never mark work as done without implementation and verification evidence. Browser work is planned until the relevant checkbox is checked with proof. Do not infer that a browser version already exists from this roadmap entry.

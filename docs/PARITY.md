# Parity

This page records what each Grove surface does, what is shared, and where a
surface differs or has not been verified. A feature is not called at parity
just because the desktop implementation exists.

## Surfaces

- **Desktop app** — the Grove window with the wgpu viewport, panels, Season
  window and Growth window.
- **CLI and headless renders** — `grove new`, `grove export`, `grove atlas`,
  `grove render`, and the `grove --mcp` tools.
- **Exports** — OBJ/MTL, glTF/GLB, LOD sets, billboards, forest models,
  `forest.json` and baked atlases.
- **Browser build** — the wasm/WebGL2 window built by `tools/build-web.sh` and
  deployed to Pages.

## Pass 7: height fog, relief geometry and review URL guard (0.23.0)

| Capability | Desktop app | CLI, headless and MCP | Exports | Browser build |
| --- | --- | --- | --- | --- |
| Real height fog | Properties > Lighting: **Fog density**, **Fog height**, **Fog falloff**, **Fog distance** and **Fog colour**; viewport and software preview use `fog_optical_depth` / `fog_colour_at` with `density(h) = density0 * exp(-(h - h0) / falloff)` | `--fog-density`, `--fog-height`, `--fog-falloff`, `--fog-distance`, `--fog-colour` on new/set/render/export; MCP snake_case/camelCase; headless render uses the same shader | glTF/GLB, OBJ/MTL and billboard bake (`bake_with_settings_look`) use the same look; software render integrates the same optical depth | Same controls, shader and billboard bake; review URL `fog-density`, `fog-height`, `fog-falloff`, `fog-distance`, `fog-colour`; `grove_fog_smoke_test` and `tests/browser_fog_smoke.mjs` prove the same numbers (base 0.6293369 vs crown 0.4397104; same-depth 0.6779418; warm lift 0.2295975) |
| Leaf vein geometry | `append_vein_geometry`: midrib ridge and two secondary vein pairs (24 tris, 33 verts per leaf), **Vein relief** 0 to 0.01 m (default 0.002), off at LOD 2+ | `leaf_vein_relief` / `leaf-vein-relief`; MCP `leafVeinRelief`; review URL `leaf-vein-relief` | Viewport, software render, glTF/GLB (displaced mesh), OBJ/MTL and billboard bake; forest instance builders set `leaf_vein_relief` 0 to bound stand memory; round-trips in scene, species and preset files | Same generator and controls; `grove_relief_smoke_test` and `tests/browser_relief_smoke.mjs` check triangles 10 → 34 at LOD 0/1 and 10 at LOD 2 |
| Bark relief geometry | `push_tube_relief`: ring vertices displaced along normals from the bark depth pattern, **Relief height** 0 to 0.1 m (default 0.02), **Subdivision** 0 to 3 (default 2), bounded by 0.65 of height and 0.6 of radius, shader grain kept on top | `bark_relief_height`, `bark_relief_subdiv`; MCP snake_case/camelCase; review URL `bark-relief-height`, `bark-relief-subdiv` | Same displaced mesh in viewport, software render, glTF/GLB, OBJ/MTL and browser; round-trips in scenes, species and presets | Same code and controls; `grove_relief_smoke_test` checks 18 → 60 vertices and displacement bound 0.013 at height 0.02 |
| Review URL guards | n/a | `src/review_url.rs` unit tests | n/a | Every URL parameter guarded: unknown/missing `ecosystem-preset`, species, forest file or preset falls back to the default scene with a status-bar note; out-of-range numbers clamp; unknown strings fall back; no panic or trap (`grove_review_url_smoke_test`, `tests/review_url.rs` 7 tests, `tests/browser_review_smoke.mjs` loads a bad `ecosystem-preset=` and proves the scene renders) |

## Species library and plant forms (unreleased)

| Capability | Desktop app | CLI, headless and MCP | Exports | Browser build |
| --- | --- | --- | --- | --- |
| 36 built-in species across 7 groups | Species browser: search, family dropdown, group filters, real software thumbnails, live preview and **Use this species** | `grove species list --library`; `--species-library ID` on `new`, `export`, `render`, `species save`, forest swap and individuals; MCP `species_library` | glTF/GLB, OBJ/MTL, billboards, LODs, atlases and `forest.json` share the same generator and materials | Same browser, species data and generators; `?window=species-browser` opens it for review |
| New `climber` form | Twining stems, side shoots, trailing tips and leaf meshes from `forms::forms_extra::build_climber` | `--form climber` / species files | Same mesh in viewport, software render, glTF/GLB, OBJ, billboards and forest | Same Rust code in wasm |
| Real leaf meshes on palm, shrub, climber and flower cards | `leaf_placement: mesh` builds cards with `append_leaf` | Species files and `--leaf-placement mesh` | Leaf meshes in every export | Same generator |
| New **Lance** and **Sawtooth** leaf shapes | Leaf page, Meshes page and leaf atlas | `--leaf-shape lance|sawtooth` | Leaf outlines in exported geometry | Same generator |
| Browser smoke proof | n/a | `library::smoke_report()` in the test | In-memory GLB and OBJ text built for all 36 | `grove_species_library_smoke_test()` runs `smoke_report()`; `tests/browser_species_smoke.mjs` checks 36 built, 36 rendered, 36 GLB and 36 OBJ |

**Verified:** `tests/library.rs`, `src/tree/library.rs` unit tests, the browser smoke script, and shots in `docs/shots/species-library/` (desktop and browser, both sizes and themes). **Limit:** the browser smoke checks the in-memory export writers rather than a browser download dialog; thumbnails are generated in memory when the browser opens.

## Hand-placed branch and leaf overrides (unreleased)

| Capability | Desktop app | CLI, headless and MCP | Exports | Browser build |
| --- | --- | --- | --- | --- |
| Pick a branch or leaf cluster | **Properties > Branch editor > Branch tool**; viewport ring marks the pick; trunk and main stems are not pickable | Review tool `render_ui --branch-tool --branch-pick branch:2|leaf:12`; screenshot options on `RenderOptions` | n/a | Same app and viewport picking; `?branch-tool=1&branch-pick=branch:2` opens the state for review |
| Hide, move, scale, swap leaf mesh | Hide branch / Hide leaves, Move X/Y/Z sliders (-3 to 3 m), Scale slider (0.25x to 3x), Leaf mesh dropdown for leaf clusters; Reset override, Clear all, Clear pick | `--branch-hide`, `--branch-offset x,y,z`, `--branch-scale`, `--branch-leaf maple` | Geometry is rebuilt from the parameters, so the same edit reaches every writer | Same controls and code in wasm |
| Undo and redo per action | One undo step for hide, move, scale, leaf swap, reset and clear; a slider drag is one step; panel Undo and Redo buttons | n/a | n/a | Same undo stack |
| Saved in files | Scene, species and preset files keep `TreeParams.overrides`; skipped when empty | `grove new`, `export`, `render` read and write the same fields | `forest.json` carries a per-tree `"overrides"` array; forest GLB meshes include the edits | Same file serialization and app save paths |
| Respect in outputs | Viewport at every LOD; model polygon count updates | n/a | Software render, billboard bake, glTF/GLB, OBJ/MTL and the forest read the edited `TreeMesh` | Same Rust generator, software preview and in-memory exporters |
| Browser smoke proof | n/a | `overrides::smoke_report()` in the desktop test | In-memory GLB differs after the edits | `grove_branch_overrides_smoke_test()` runs `smoke_report()`; `tests/browser_branch_overrides_smoke.mjs` checks the report and opens the review URL |

**Verified:** `tests/branch_overrides.rs` (6 tests: subtree hide and leaves, exact move and scale, leaf-cluster-only edits, software render, billboard bake, glTF/GLB, OBJ, forest meshes, forest GLB, `forest.json`, scene/species/preset round-trips, app picking with per-action undo/redo) and the browser smoke script. **Limits:** forces run after the overrides, so a force can bend moved wood a little; tube ids belong to the generated structure; a forest tree's LOD can change when a moved branch changes its bounds. Shots in `docs/shots/branch-overrides/` (desktop and `web/` browser, 1440x900 and 1280x800, light and dark).

## Leaf mesh editor (unreleased)

| Capability | Desktop app | CLI, headless and MCP | Exports | Browser build |
| --- | --- | --- | --- | --- |
| Draw, pick and edit a leaf outline | **Window > Leaf mesh editor** or **Leaf mesh editor…** on the Leaf page; Point, Curve, Lasso and Edit modes; 3 to 96 points; eight-shape built-in atlas; readout of points, triangles per leaf and % area | Review tool `render_ui --page Leaf --leaf-editor --leaf-preset maple --leaf-drawn --leaf-texture gold --leaf-apply --leaf-demo-library`; screenshot options on `RenderOptions` | n/a | Same window and canvas; `?window=leaf-editor&leaf-drawn=star&leaf-texture=veined&leaf-apply=1&leaf-demo-library=1` opens the state for review |
| Leaf texture presets | Species, Classic leaf, Veined, Gold and Frost swatches with real thumbnails; a preset sets the species leaf texture at once | `--leaf-texture classic|veined|gold|frost`; saved as `materials.leaf_texture` (`assets/textures/leaf.png` or `builtin:leaf_*`) | Viewport, leaf atlas, software render, OBJ leaf atlas PNG and glTF/GLB resolve the same image through the asset resolver | Same presets, images and material paths |
| Apply, remove, undo and redo | Apply to species / Remove custom leaf and built-in shape chips are one undo step each with redo | Saved in `TreeParams.custom_leaf` in scene, species and preset files (skipped when absent); clamped on load | Every writer uses the generated leaf mesh, so the custom outline reaches glTF/GLB, OBJ/MTL, billboards and forests through `TreeParams` | Same app code, undo stack and files |
| Shape library | Save to library, Load and Delete rows in `grove_leaves/<slug>.leaf.json` | Library file `{ "version": 1, "shape": ... }` | n/a | Shape rows restored from the `localStorage` key `grove_leaf_shapes_v1` |
| Browser smoke proof | n/a | `leaf_shape::smoke_report()` in the desktop test | In-memory GLB differs and grows; atlas pixels differ | `grove_leaf_mesh_smoke_test()` runs the same report; `tests/browser_leaf_mesh_smoke.mjs` checks oak leaf triangles 183,840 → 551,520, 3 other forms, render, GLB, texture and library round trip, then opens the review URL |

**Verified:** `tests/leaf_mesh_editor.rs` (6 tests: custom leaf in viewport, software render, billboard, glTF/GLB, OBJ/MTL, scene and species round-trips; library save/list/replace/delete and bad input; smoke report; distinct texture presets; app apply/texture/undo/redo; saved shape rebuild) and the browser smoke script. **Limits:** one custom leaf per plant; 3 to 96 points; built-in textures only (Classic leaf is the shipped image, Veined, Gold and Frost are generated 128 px images), with no freehand texture painting; leaf size, fold, thickness and stem stay on the Leaf page; forces run on the built leaves; the browser library stays in that browser profile. Shots in `docs/shots/leaf-mesh-editor/` (desktop and `web/` browser, 1440x900 and 1280x800, light and dark).

## Procedural forces and habit controls (unreleased)

| Capability | Desktop app | CLI, headless and MCP | Exports | Browser build |
| --- | --- | --- | --- | --- |
| Gravity droop and wind-swept lean | **Properties > Habit**: Gravity droop 0 to 1, Wind sweep 0 to 1, Wind dir 0 to 360 degrees; one undo step per edit | `set_param` keys `habit_gravity_droop`, `habit_wind_sweep`, `habit_wind_direction` and aliases such as `habit.droop`, `force.wind` and `wind.direction` | Shaped mesh in software render, billboard bake, glTF/GLB, OBJ/MTL and forest meshes | Same controls and code; review URL `?habit-droop=0.85&habit-wind=0.8&habit-wind-dir=30` |
| Clipped forms | Clip form chips None, Pollard, Hedge, Ball, Cone and Cube; Cut / Hedge / Stem height 0.6 to 12 m; Half width / Clip radius 0.3 to 6 m; live hint | `habit_clip`, `habit_clip_height`, `habit_clip_radius` and `habit.clip`, `clip.height`, `clip.radius`, `habit.height` aliases; scene, species and preset files keep `TreeParams.habit` | The clipped structure is meshed once and exported: pollard, hedge, ball, cone and cube stay inside their volumes in glTF/GLB and OBJ | Review URL `?habit-clip=cone&habit-height=1.2&habit-radius=1.4`; out-of-range URL values clamp |
| Saved state and undo | Scene, species and preset files write `habit` (skipped at default) and clamp it on load; each slider drag, chip or number change is one undo step with redo | `grove new`, `export`, `render` and MCP read and write the same fields | `forest.json` and forest trees carry the plant parameters, so the habit travels with them | Same file serialization and undo stack |
| Browser smoke proof | n/a | `habit::smoke_report()` in the desktop test | In-memory software render and GLB differ after shaping; all five clips fit | `grove_habit_smoke_test()` runs the same report; `tests/browser_forces_smoke.mjs` checks droop, wind, clips, JSON, render, GLB and the review URLs |

**Verified:** `tests/procedural_forces.rs` (8 tests: smoke report, inert default and clamping, droop, wind direction, all five clip shapes, software render, billboard, glTF/GLB, OBJ, scene and species round trips, `set_param` keys and aliases, app rebuild with undo and redo) and the browser smoke script. **Limits:** droop and wind sweep bake one pose into the generated mesh and are not animated; the clip forms cut the current species' crown and do not grow a dedicated topiary species; leaf cards shrink at very thin tips; clipped branch wood is thinned to twigs; there is no collision; only the oak was measured. Shots in `docs/shots/procedural-forces/` (desktop and `web/` browser, 1440x900 and 1280x800, light and dark).

## Captured individuals (unreleased)

| Capability | Desktop app | CLI, headless and MCP | Exports | Browser build |
| --- | --- | --- | --- | --- |
| Capture a single plant or selected forest tree | **Window → Individuals**, name field, **Capture current plant** / **Capture selected tree**; Forest panel **Capture tree** | `grove individual save`, `--individual-capture N`; MCP `save_individual` / `capture_individual` | Saved files carry full generator values, seed, age, stage, materials and sculpt dabs | Same window and capture code; entries store in IndexedDB (`grove_individuals_db`) with a localStorage mirror and fallback, so they survive a reload |
| Library list with thumbnails | Reads `grove_individuals/*.individual.json` and PNG; software preview regenerates missing thumbnails | `grove individual list [--dir]`; MCP `list_individuals` | Versioned JSON (`version: 1`) plus PNG | Same rows restored from IndexedDB or the localStorage fallback, with software preview thumbnails |
| Open, rename, delete, place back | Row buttons; open loads a single plant; place adds a one-tree species share to the forest | `grove individual open FILE [--out]`; MCP `open_individual`, `rename_individual`, `delete_individual` | Scene files keep `species_id` and `species_name` | Same row actions, saved to IndexedDB; **Export library** and **Import library** move the whole library as one `.library.json` file |

**Verified:** `tests/individuals.rs`, `tests/individual_library.rs`, `tests/mcp.rs`, `tests/rough_edges.rs`; browser smoke in `tests/browser_individuals_smoke.mjs` (save, reload, list, open, rename, place, library file and localStorage fallback in the built wasm app); shots in `docs/shots/individuals/`. **Limit:** browser entries stay in that browser profile, not on disk; use Export library and Import library to move them.

## Selective forest editing (unreleased)

| Capability | Desktop app | CLI, headless and MCP | Exports | Browser build |
| --- | --- | --- | --- | --- |
| Pick trees in the viewport | **Select** tool: click, Shift+click, Shift+drag box; highlight overlay; **Clear** | `grove forest select FILE --trees 1,4`; MCP `select_trees` | Selection saves as `selected_trees` in scenes, presets and forest files | Same viewport picking and selection code |
| Regrow, swap, delete, age | Forest panel selection row and Individuals capture; per-action undo/redo | `grove forest regrow|swap|delete|age`; MCP `regrow_trees`, `swap_trees`, `delete_trees`, `age_trees` | Saved as `tree_actions`; viewport, glTF/GLB/OBJ, atlas and `forest.json` replay the same actions | Same app actions and save paths |
| Rebuild scope and report | 8 m tiles of the edited trees; status bar and Forest panel show the rebuilt count | Refresh report `tiles` and `trees_rebuilt` in proof tests | `forest.json` trees match the viewport | Same `ForestScene::refresh` code |

**Verified:** `tests/selective_regeneration.rs` (including a headless GPU app pick/select/regrow/swap/delete/undo/redo round trip), `tests/mcp.rs`; shots in `docs/shots/selective-forest/`. **Limit:** layout fields resample the scatter and re-index keys; actions apply to the keys of the new scatter.

## Dynamic environment and incremental growth (unreleased)

| Capability | Desktop app | CLI, headless and MCP | Exports | Browser build |
| --- | --- | --- | --- | --- |
| Environment, terrain, sun, temperature, slope, obstacle and ecosystem refresh | Only trees whose result changes rebuild; far trees keep exact mesh bytes; rebuilt count in status bar and Forest panel; **Full rebuild** button | Builds from current forest values; `forest.json` carries the edited fields | Exports match the viewport | Same `ForestScene::refresh` code |
| Growth updates: age, max age, growth rate, stage, blend, site growth speed | Resolved stage and blend compared per tree; unchanged trees keep mesh bytes; panel hover text and docs name full-rebuild cases | `grove forest age`, `--age`, `--stage`, `--stage-blend`, `--stage-spread`, `--age-spread`; MCP `age_trees` | Exported stage, age and growth speed match the viewport | Same app code |
| Proof and numbers | `tests/dynamic_environment.rs`, `tests/incremental_growth.rs`; 500-tree age update under 100 ms; `tools/bench_incremental.rs` and `docs/PERFORMANCE.md` | Refresh report `trees_rebuilt` and `ms` | n/a | Same tests and shared generator |

**Verified:** `tests/dynamic_environment.rs`, `tests/incremental_growth.rs`, `tests/incremental_cases.rs`; shots in `docs/shots/dynamic-environment/` and `docs/shots/incremental-growth/`. **Behaviour:** layout, variation and growth multiplier changes run one full pass and report **Full pass (wholesale change)**; LOD, billboard, sculpt, material and season reuse stored generator output where they can (a wholesale season pass runs one full pass); the 500-tree `tests/incremental_cases.rs` fails if the incremental path is slower than a full rebuild by more than 20 percent.

## Seasons

| Capability | Desktop app | CLI, headless and MCP | Exports | Browser build |
| --- | --- | --- | --- | --- |
| Pick Spring, Summer, Autumn or Winter | Generation **Season** row and toolbar **Season** menu | `--season`, MCP `season` | n/a (stored in files) | Same app controls; shared season data |
| Blend 0 to 1 between neighbouring seasons | **Amount** slider | `--season-amount`, MCP `season_amount` / `seasonAmount` | n/a | Same slider; shared blend math |
| Leaf colour and bark tint | Viewport shader | Software preview and file writers | glTF/GLB materials, OBJ/MTL `Kd` | Viewport shader and browser downloads share the same code |
| Leaf density | Generator uses blended density | Generator uses blended density | Fewer leaf triangles in glTF/GLB/OBJ | Same generator |
| Snow on upward-facing cards and branches | Viewport shader mixes snow in linear light | Software preview and billboards mix snow | glTF/GLB `snow` material and snowy primitives; OBJ `usemtl Snow` / `newmtl Snow`; billboard pixels | Viewport shader; browser OBJ/glTF use the same exporters |
| Per-species and per-season colour overrides | `season_colors` on materials | Species, scene, forest and preset files | Idle palettes travel into forest materials | Shared data and UI |
| Forest season and per-entry season overrides | Forest panel and generation uses resolved season | `--season` with forest files, MCP forest options | Per-tree seasonal models and `forest.json` season fields | Shared forest builders |
| Season window with the same tree in four seasons | Real wgpu pipeline previews, cached by base state | n/a (`--season-window` renders the window into UI shots) | n/a | **Differences:** the window shows a message that the four previews render on the desktop build and the viewport shows the selected season |
| Files round-trip season fields | Open and save keep season and base colours | `new`, `export`, `render` read the flags and write files | `forest.json` carries season top-level and per tree | Shared file parsing and saving |

### What is verified

- `tests/seasons.rs` checks the season look and blend math, tint clamping,
  palette overrides, leaf density at 0 and 1, round-trips in species, scene,
  preset and forest files, glTF/OBJ and forest exports, billboard snow, the CLI
  flags and errors, one headless render per season, `gpu::render_seasons`, the
  Season window previews and the app's save/reopen state.
- `docs/shots/seasons/` holds the 1440x900 and 1280x800 app screenshots with
  the Season window open, the four-season comparison strip drawn by the real
  GPU renderer, and `scene.json`. All three images were opened and checked.
- CI runs the full test suite, the desktop release build, and the wasm32
  browser build. The Pages workflow rebuilds and deploys the browser site from
  the same commit.

### What is not verified here

- **Browser runtime.** The browser build is compiled by CI, not exercised by an
  automated browser test in this repository, and it was not run in this
  environment. Its season viewport, Season row and exports rely on the shared
  Rust code listed above. The four-preview Season window is the known
  intentional difference and is explained in the window itself.
- **Pixel-for-pixel equality.** The GPU viewport, the software preview and the
  billboard rasteriser use the same season inputs and snow formula, but their
  lighting and sampling differ, so images are not identical pixels. The season
  colours, leaf counts and snow placement are the same rules.
- **Engine shaders.** The Unity and Unreal wind shaders are unchanged and have
  no season switch. Snow is carried by the exported `snow` material and extra
  triangles (or OBJ `Snow` material), not by an engine-side seasonal blend.

## Growth stages

| Capability | Desktop app | CLI, headless and MCP | Exports | Browser build |
| --- | --- | --- | --- | --- |
| Pick Seedling, Sapling, Young, Mature or Old | Generation **Growth** row | `--stage`, MCP `stage` | n/a (stored in files) | Same app controls; shared stage data |
| Blend 0 to 1 between a stage and the next older stage | **Blend** slider | `--stage-blend`, MCP `stage_blend` / `stageBlend` | n/a | Same slider; shared blend math |
| Real generator changes: levels, angles, taper, branch count and length, leaf size and count, root flare | Generator reads staged parameters | Generator and software preview read them | glTF/GLB, OBJ, LODs, billboards, atlases and collision use staged geometry | Same generator |
| Forest stage spread from a deterministic seed | **Stage spread** slider in Forest mode | `--stage-spread`, MCP `stage_spread` / `stageSpread` | Per-tree resolved stage in forest models and `forest.json` | Shared forest builders |
| Per-species stage overrides | Forest species entries and species files | Species, scene, forest and preset files | Resolved per tree | Shared data |
| Growth window with the same species at five stages | Real wgpu pipeline previews, cached by tree, materials, season and growth | n/a (`--growth-window` renders the window into UI shots) | n/a | Same window; the stage previews and age strip use the software preview (same framing and cache key as the desktop strips) and clicking an age sets it |
| Files round-trip stage fields | Open and save keep stage, blend and forest spread | `new`, `export`, `atlas` and `render` read the flags and write files | `forest.json` carries stage top-level and per tree | Shared file parsing and saving |
| Season window follows the selected stage | Four season previews use staged parameters | n/a | n/a | Desktop only, like the Season window |

### What is verified

- `tests/growth.rs` checks the stage looks and blend endpoints, Mature
  equality with the old generator output, real generator changes, root flare,
  round-trips in species, scene, presets, forest files and `forest.json`,
  deterministic stage spread, per-species overrides, CLI and MCP flags,
  headless renders for all five stages, `gpu::render_stages`, the Growth
  window previews and the app save/reopen state.
- `docs/shots/growth/` holds the 1440x900 and 1280x800 app screenshots with
  the Growth window open, a forest view with the Stage spread slider, the
  five-stage comparison strip drawn by the real GPU renderer, and `scene.json`.
  All images were opened and checked.
- CI runs the full test suite, the desktop release build, and the wasm32
  browser build. The Pages workflow rebuilds and deploys the browser site from
  the same commit.

### What is not verified here

- **Browser runtime.** The browser build is compiled by CI. Its stage
  viewport, Growth row, Growth window previews and exports rely on the shared
  Rust code and software preview listed above; the 0.9.0 browser build was
  opened and checked by hand, and the repository still has no automated browser
  test.
- **Pixel-for-pixel equality.** The GPU viewport, the software preview and the
  billboard rasteriser use the same staged parameters, but their lighting and
  sampling differ, so images are not identical pixels.
- **Forest billboards with spread.** A per-species billboard is baked from
  that species' base stage; distant trees that drop to the billboard keep
  their own resolved stage and materials in `forest.json` and in the model's
  node data, but share the species billboard image.
- **Engine shaders.** The Unity and Unreal wind shaders are unchanged and have
  no stage switch. Stage changes are baked into the exported geometry.

## Vegetation painting

| Capability | Desktop app | CLI, headless and MCP | Exports | Browser build |
| --- | --- | --- | --- | --- |
| Add and Erase brush on the ground | Forest **PAINT** section, Paint tool, ground ring with soft-edge ring | Same file replay through `--forest-file` on `export`, `render` and `atlas` | n/a (stored in files) | Same app controls and viewport; shared Rust code |
| Radius, density, scale, rotation and species picker | Paint section sliders and species buttons | Stored in the forest file `paint` block | `paint` in scenes, presets, forest files and `forest.json` | Same controls |
| Soft-edge pressure falloff | `falloff(t) = 1 - t²` on Add and Erase | Same replay math | n/a | Same math |
| One undo step per stroke | Paint **Undo** / **Redo** and normal Undo / Redo | n/a | `paint_strokes` array | Same controls |
| Tile-local updates | 8 m tile map, only brush tiles resampled; untouched trees keep their meshes | Initial replay builds tiles once | n/a | Same app code |
| Strokes applied on reload | Open scene, preset, forest file or `forest.json` | `--forest-file` reads the strokes and replays them | `forest.json` carries `paint`, `paint_strokes`, the `forest` block and the painted `trees` | Shared open/export code |
| Browser downloads carry paint | n/a | n/a | Browser `forest.obj` / `forest.glb` include `forest.json` with the strokes | Same exporters |

### What is verified

- `tests/paint.rs` checks the falloff and brush clamps, Add species, scale
  and rotation inside the radius, density, soft edge, deterministic Erase,
  tile-local changes with untouched tiles equal, scene / preset / forest file
  / `forest.json` round-trips with replay, CLI export and headless render from
  a painted forest file, and the app's incremental update, far-tree mesh
  reuse, undo and redo.
- `docs/shots/paint/` holds the 1440x900 and 1280x800 app screenshots and
  `scene.json`. Both images were opened and checked.
- CI runs the full test suite, the desktop release build, and the wasm32
  browser build. The Pages workflow rebuilds and deploys the browser site from
  the same commit.

### What is not verified here

- **Browser runtime.** The browser build is compiled by CI, not exercised by an
  automated browser test in this repository, and it was not run in this
  environment. Its paint tool, viewport, scene open and forest exporters rely
  on the shared Rust code listed above.
- **Large painted forests.** Only brush tiles are resampled and rebuilt, but
  combining the draw groups after a stroke still visits every tree, so a
  5000-tree forest repaints slowly.

## Ground ecosystems

| Capability | Desktop app | CLI, headless and MCP | Exports | Browser build |
| --- | --- | --- | --- | --- |
| Grasses, flowers, moss, ferns and bushes from seeds and species settings | Forest **Ground** row and viewport with one draw group per kind | Same generator from scenes and forest files; `--ground`, `--ground-seed` and the five slider flags on `new`, `export`, `render`, `atlas`; MCP `new_tree`, `export`, `render_preview`, `save_preset` | Scene, preset, forest file and `forest.json` keep `ground_layer` | Same app controls and renderer |
| Density, height, colour variation, patches, clearings | Ground row sliders | `--ground-density`, `--ground-height`, `--ground-color`, `--ground-patches`, `--ground-clearings` | Saved in every file | Same controls |
| Deterministic seed | Seed field in the Ground row; same seed gives the same plants | Same seed in a file gives the same plants and GLB | Same replay on load | Shared Rust generator |
| Own materials in the forest GLB | Viewport draws each kind in its own material colour with vertex colour variation | `export --format glb` adds `ground_<kind>` nodes, meshes and materials with `COLOR_0` | Normal and shared-mesh routes carry the same ground nodes, materials and colours | Browser GLB export carries them |

### What is verified

- `tests/ground.rs` checks determinism from the seed, heightfield ground
  heights, all five kinds with their meshes, custom species share, size and
  colour, height scaling, colour variation, density, patches, clearings,
  scene and preset round-trips, the app's ground update without resampling
  trees, CLI flags and export, MCP fields, and the ground nodes, materials and
  `COLOR_0` in the GLB on both mesh routes.
- `docs/shots/ground/` holds the 1440x900 and 1280x800 app screenshots and
  `scene.json`. Both images were opened and checked.
- CI runs the full test suite, the desktop release build and the wasm32
  browser build; the Pages workflow rebuilds and deploys the browser site
  from the same commit.

### What is not verified here

- **Browser runtime.** The browser build is compiled and deployed, not driven
  by an automated browser test in this repository. Its Ground row, viewport
  draws and GLB export use the shared Rust code listed above.
- **OBJ ground.** The ground layer is exported in the forest GLB only, not in
  the forest OBJ.
- **Per-kind UI.** Per-kind share, seed, size and colour are saved in
  `ground_layer.species` and edited in the file; the Ground row edits the seed
  and the shared sliders.
- **Wind.** Ground plants do not move in wind.

## Advanced bark and leaf materials

| Capability | Desktop app | CLI, headless and MCP | Exports | Browser build |
| --- | --- | --- | --- | --- |
| Leaf translucency and subsurface | **Surface** group in Materials Settings; leaf shader adds transmitted warm light | Same fields in scene files; `--leaf-translucency`, `--subsurface` on `new`, `export`, `render`, `atlas`; MCP fields | glTF/GLB `extras.grove`; OBJ `# grove_` lines and tinted `Kd` | Same controls and shader |
| Bark bump and wetness | Surface sliders; bark shader draws ridges, wetness darkens and adds sheen | Same fields; `--bark-bump`, `--bark-wetness`; MCP fields | glTF/GLB `extras.grove`; wetness lowers bark `roughnessFactor`; OBJ `# grove_` lines | Same controls and shader |
| Seeded per-plant variation | Surface sliders **Plant variation** and **Variation seed**; tinted bark and leaf colours | `--material-variation`, `--material-seed`; MCP fields; saved in scene materials | Tinted base colours and `Kd`; variation values in `extras.grove` / `# grove_` | Shared Rust tint and controls |
| Software preview and billboards | Same values shade `preview::render_tree_materials`, the forest preview and `billboard::bake_with` | `grove render` uses the software preview | Billboard export bakes the same shading | Shared Rust code |

### What is verified

- `tests/materials_advanced.rs` checks scene round-trips and old-scene defaults, the seeded and bounded variation, the software preview and billboard response, single-tree glTF extras and tinted colours, OBJ/MTL comments, forest GLB extras, CLI flags and MCP fields and schema.
- `docs/shots/materials/` holds the 1440x900 and 1280x800 app screenshots and `scene.json`. Both images were opened and checked.
- CI runs the full test suite, the desktop release build and the wasm32 browser build; the Pages workflow rebuilds and deploys the browser site from the same commit.

### What is not verified here

- **Browser runtime.** The browser build is compiled and deployed, not driven by an automated browser test in this repository. Its Surface controls, viewport shader and GLB export use the shared Rust code listed above.
- **Per-tree forest variation.** Variation is one seeded shift per plant material: trees that share a species material get the same shift. Individual trees in a mixed forest keep their own species materials.
- **OBJ standards.** OBJ and MTL have no standard fields for translucency or wetness, so those values travel as comments and tinted colours.

## Node shader system

| Capability | Desktop app | CLI, headless and MCP | Exports | Browser build |
| --- | --- | --- | --- | --- |
| Node canvas for bark, leaf and snow | **Shader** sub-tab in Materials and the **Shader** window: palette, draggable nodes, typed sockets, wires, node values, delete, pan and zoom | Graph JSON files via `--shader-graph`; `--shader-preset`, `--shader-target`, `--shader-colour`, `--shader-roughness`, `--shader-noise`; MCP `shader_graph`, `shader_target`, `shader_preset`, `shader_colour`, `shader_roughness`, `shader_noise` | Graphs save in scenes, species, presets and forest files under `materials.shaders` | Same Rust canvas, palette and Shader window |
| Live preview | WGSL viewport shader reads the compiled `ShaderLook` (base and secondary colour, noise layer, gradient, roughness sheen, snow cover and colour); billboards bake with the graph | `grove render` shades every triangle from the graph; forest render uses each tree's graphs | Preview PNG, billboard texture | Same viewport shader and shared Rust code |
| Exact export | A direct Colour to Output Base Colour and a constant Roughness to Output Roughness travel unchanged | Report printed after every export summary | glTF `baseColorFactor` and `roughnessFactor`; `extras.grove.shader.exportable` true; empty `dropped`; OBJ `Kd`, `Ns`, `# grove_shader` comments | Same shared exporters |
| Baked export and drops | Sub-tab and Shader window list the export report lines | Report lines in CLI output, app Output log and browser export log | Baked `baseColorFactor` and `roughnessFactor`; `extras.grove.shader` with `baked`, `dropped` (node, label, reason), `report` and full `graph`; OBJ baked `Kd`/`Ns` plus one `# grove_shader <target> dropped ...` line per drop; forest GLB and snow material carry the same block | Shared Rust exporters and report lines |
| Snow graph | Snow target graph sets the snow cover amount and colour | `--shader-preset snow`, `--shader-target snow`; MCP fields | `snow` material colour, roughness and extras; snowy primitives follow the graph amount | Same shared code |

### What is verified

- `tests/shaders.rs` checks graph JSON round trips and scene saving, old scenes without graphs, evaluation of every node kind, link type checks and cycle refusal, a real GPU renderer check that changing a Colour node and adding Noise each change shaded pixels, glTF and OBJ exports with (exact) and without (baked, with every drop listed) exportable nodes, snow graph export, the software preview and billboard change, and CLI and MCP options with tool schemas.
- The wasm32 check compiles the browser build with the shared shader code and the `grove_shader_smoke_test` export. The smoke check runs the preset round trips, evaluation, preview pixel change and export reports in the wasm build.
- `docs/shots/shaders/` holds the 1440x900 and 1280x800 app screenshots and `scene.json`. Both images were opened and checked.
- CI runs the full test suite, the desktop release build, the wasm32 browser build and the Pages deploy from the same commit.

### What is not verified here

- **GPU browser preview.** The browser build compiles the same viewport shader and Shader window, and the wasm smoke check proves the shared graph evaluation, preview pixels and export report. The WebGL2 viewport itself is not screenshotted by an automated browser test in this repository.
- **glTF node graphs.** glTF has no node material format, so procedural nodes never travel as nodes; they bake to a base colour and roughness and are listed as drops in `extras.grove.shader` and the export report. Texture nodes do not bind `baseColorTexture`; set the Materials texture for that.
- **Shader graph animation.** Graphs are static material definitions; there are no time or wind sockets.

## Environment-aware growth

| Capability | Desktop app | CLI, headless and MCP | Exports and files | Browser build |
| --- | --- | --- | --- | --- |
| Terrain and surface | Generation **Environment** section: **On**, **Terrain** (Flat / Procedural / Image), **Heightmap**, **Height**, **Wavelength**, **Map size**, **Surface** (Soil / Rock / Sand / Snow), **Rock slope**, **Snow line**, **Sand level** | `--environment`, `--env-terrain`, `--env-heightmap`, `--env-height-scale`, `--env-map-size`, `--env-wavelength`, `--env-surface`, `--env-rock-slope`, `--env-snow-line`, `--env-sand-level` / `environment`, `env_terrain`, `env_heightmap`, ... | Saved in `TreeParams.environment` and `ForestParams.environment` in scenes, species, presets and forest files; `forest.json` carries `forest.environment` | Same controls and shared terrain field; image paths fall back to flat (no local file reads) |
| Slope and snow growth | **Slope limit** slows growth (`1 - 0.8 * slope / limit`) and stops it past the limit; **Snow shorten** shortens the season on snow with fewer leaves; **Temperature** (-30 to 45 °C, 15 neutral) and the soil type at the place (soil, sand, rock, snow) scale adaptive growth speed | `--env-slope-limit`, `--env-temperature`, `--env-snow-shorten` / `env_slope_limit`, `env_temperature`, `env_snow_shorten` | Same generator in previews and every export | Shared Rust generator |
| Roots follow the surface | Root points add the terrain height at their own place and stay between the surface and **Ground depth** | Same generator; `GrowthEnv::surface_offset` is public | Same root mesh in previews and every export | Shared Rust generator |
| Light-aware branches | **Light**, **Light response**, **Sun azimuth**, **Sun height**; five-ray sky visibility against the plant's own tubes; shaded branches stretch longer and low dark branches die back | `--env-light`, `--env-light-strength`, `--env-sun-azimuth`, `--env-sun-elevation` / `env_light`, `env_light_strength`, `env_sun_azimuth`, `env_sun_elevation` | Same generator in previews and every export | Shared Rust generator |
| Branch obstacles | **Branch obstacles** bends the trunk and branches around the shared root obstacle list with the roots' push-away rule | `--env-obstacle-bend`, `--root-obstacle` / `env_obstacle_bend`, `root_obstacles` | Same mesh in previews and every export | Shared Rust generator |
| Old scenes stay neutral | Off by default; environment off builds the same tree, vertex for vertex | `--environment off` / `environment: false` | Files without the block load with neutral defaults | Shared code |

### What is verified

- `tests/environment.rs` checks the neutral default and old scene load, a steeper slope giving a shorter tree and stopping past the limit, the surface rule and rocky slopes, snow shortening the season, roots between the surface and ground depth, shaded branches stretching and low dark branches dying back, obstacles keeping every bark vertex clear of the cylinder, CLI and MCP flags with the tool schemas, the forest environment and `forest.json`.
- `docs/shots/environment/` holds the 1440x900 and 1280x800 app screenshots (Environment section complete, shorter tree, bent trunk, roots on the terrain) and `scene.json`. Both images were opened and checked.
- `docs/ENVIRONMENT.md` records the controls, formulas, files, flags and proofs.

### What is not verified here

- **Browser image maps.** The browser build compiles the same fields and terrain rules; it cannot read local heightmap image paths, so `image` terrain falls back to flat there.
- **Neighbour shading and collision meshes.** The light test uses the plant's own tubes, and obstacles are cylinders from the root list, not arbitrary scene geometry.
- **Browser runtime.** The browser build compiles the same generator; it was not driven interactively by an automated browser test here.

## Procedural roots

| Capability | Desktop app | CLI, headless and MCP | Exports | Browser build |
| --- | --- | --- | --- | --- |
| Root system controls and generators | Generation **Roots** row with **On** / **Off**, **Levels**, **Spread**, **Depth**, **Spread angle**, **Length ratio**, **Ground depth** sliders, the obstacle list with **Add** / **Remove** and editable centre, radius and height, and the **Tap root** / **Lateral roots** / **Fine roots** tabs with **Count**, **Angle**, **Taper**, **Spread**, **Depth** sliders | `--roots on|off`, `--root-{levels,spread,depth,spread-angle,length-ratio,ground-depth}`, repeatable `--root-obstacle x,z,radius,height` and `--root-{tap,lateral,fine}-{count,angle,taper,spread,depth}` on `new`, `export`, `render`, `atlas`; same overrides on `species save` and `preset save`; MCP `roots`, `root_levels`, `root_spread`, `root_depth`, `root_spread_angle`, `root_length_ratio`, `root_ground_depth`, `root_obstacles` and `root_tap_*`, `root_lateral_*`, `root_fine_*` on `new_tree`, `export`, `render_preview`, `preset_save` | Saved in `TreeParams.roots` in scenes, species, presets and forest files (and `forest.json` through the species parameters) | Same app controls and shared generator |
| Branching levels and child length | **Levels** adds a finer generation per level; **Length ratio** shortens or lengthens each child | `--root-levels`, `--root-length-ratio` / `root_levels`, `root_length_ratio` | Same mesh in previews and every export | Shared Rust generator |
| Plant form root rules | Trees and bushes grow the full system; grass tufts and ferns grow a small fibrous mat; the palm grows a shallow spread | Same generator in every form | Same mesh in previews and every export | Shared Rust generator |
| Obstacle avoidance and ground plane | Obstacles push a root direction away, slide it around and shorten its step; roots stop at **Ground depth** | `--root-obstacle`, `--root-ground-depth` / `root_obstacles`, `root_ground_depth` | Same mesh in previews and every export | Shared Rust generator |
| Ground-following shape and fade | Roots go deep near the centre, shallow at the rim and fade to a thin tip from the shared curve profiles | Same generator; `depth_profile`, `spread_profile` and `taper_profile` are public | Same mesh in previews and every export | Shared Rust generator |
| Bark material, wind and seasons | Roots draw with the bark pipeline, wind channels and seasonal bark tint and snow | Software preview draws roots in bark; wind applies the same weights | OBJ `o Roots` / `usemtl Bark`; glTF/GLB `roots` node and mesh with `bark` material and wind UV sets; forest GLB includes roots per tree | Shared viewport shader and exporters |
| Off leaves the classic tree unchanged | **Off** gives an empty root mesh and old bounds | `--roots off` / `roots: false` | No roots node in glTF/GLB or OBJ; old files load with roots off | Shared code |
| Forest roots | Forest trees grow from the same species parameters | `--forest-file` and species definitions carry roots | Forest meshes and groups include roots | Shared forest builders |

### What is verified

- `tests/roots.rs` checks that roots off gives the classic tree and an empty
  root mesh, old files default to off, the tap, lateral and fine generators
  and their counts, the depth, spread and taper profiles, every control's
  effect and clamping, obstacle avoidance and the taller obstacle keeping
  roots clear, the ground plane stop, the plant form root rules, determinism, wind channels and
  motion, seasonal colour, OBJ and glTF own nodes with bark material, baked
  wind export skin rules, round-trips in scenes, species, presets and forest
  files, forest generation, CLI flags, and MCP fields and schemas.
- `docs/shots/roots/` holds the 1440x900 and 1280x800 app screenshots and
  `scene.json`. Both images were opened and checked.
- `docs/ROOTS.md` records the controls, profiles, export shapes, files, flags,
  limits and proof list.
- CI runs the full test suite, the desktop release build and the wasm32
  browser build; the Pages workflow rebuilds and deploys the browser site from
  the same commit.

### What is not verified here

- **Browser runtime.** The browser build compiles the same roots generator,
  viewport draw and exporters; it was not driven in an interactive browser
  session by this repository.
- **Roots in forest ground cover.** Dense forest ground cover and the forest
  ground heightfield can hide roots in a forest view; they are still in the
  mesh and exports.
- **Root physics.** Roots follow fixed profile curves and wind weights; they
  bend around the cylindrical ground obstacles in the list and stop at the
  ground plane depth, but they do not collide with slopes, rocks of other
  shapes or each other.

## Wind gusts and per-zone response

The wind maths in `src/wind.rs` is the one source of truth; gusts and zone
responses extend it and no copy replaces it.

| Feature | App path | CLI and MCP | Export and engine path | Parity |
| --- | --- | --- | --- | --- |
| Travelling gust | Slow waveset moving along the wind at Gust speed, with a sharp smoothstep envelope that adds `1.5 x Gust strength` at the crest; Gust length is the wavelength | `--gust-strength`, `--gust-length`, `--gust-speed` / `gust_strength`, `gust_length`, `gust_speed`; saved in the scene `wind` block and forest files | Same term in the viewport, software preview, forest view (each tree at its own ground origin and seed), billboard bake, `--wind-bake` clip, `src/wind_shader.rs`, Unity `GroveWind.hlsl`, Unreal `GroveWind.ush` and `engine/wind_samples.json` | **Same maths.** `tests/wind_channels.rs` compares the CPU copy with the shader lines to 1 mm on 63 samples; the Unity and Unreal blocks are byte-identical |
| Per-zone response | Each zone row in the Generation panel has Sway (0 to 1), Flutter (0 to 1) and Phase (-180 to 180 degrees); a zero Sway keeps the zone still and a zero Trunk Sway also holds the whole-tree lean back | `--wind-zone NAME:SWAY:FLUTTER:PHASE` (repeatable) / `wind_zones: [{ zone, sway, flutter, phase }]`; saved in `params.zones` of species, presets, scenes and forest files | Baked into chunk `Sway` weights, vertex phases, UV4 (sway response, flutter response) and the wind skeleton bone `trunk_response`; used by the viewport, preview, forest view, billboard cards, wind bake, glTF/GLB, `forest.json`, Unity and Unreal shaders | **Same channels.** The app and the engine shaders read the same UV4 multipliers |
| Forest gust wave | Forest pose places each tree with `WindPlace::at(position, seed_offset)`; the single tree uses its plant seed at the origin | Not a CLI flag; `grove render` and the forest view pass the tree's ground origin and forest seed | The baked forest wind sample carries origin and seed per tree | **Same term.** `tests/wind_gusts.rs` checks a crest visits trees in travel order and that time plus seed gives one pose |

### What is verified

- `tests/wind_gusts.rs` checks the gust envelope and speed, length and strength
  effects, determinism, the forest wave arriving at trees in order, linear zone
  sway and flutter, a zero response keeping the zone still, phase offsets, the
  billboard bake, the baked wind clip, and CLI and MCP round-trips.
- `tests/wind_channels.rs` checks UV1 to UV4 on the mesh, the UV4 range, the
  shader functions and the sample file against the app.
- `docs/shots/wind-gusts/` holds three software-renderer screenshots of a
  26-tree forest with the gust crest on the left, middle and right trees, plus
  `scene.json`. All three images were opened and checked.
- `docs/WIND.md` records the controls, gust formula, zone fields, exports,
  flags and limits.

### What is not verified here

- **Unity and Unreal editors.** The engine files are checked by the shared
  block test and the sample set, not compiled in Unity or Unreal on this
  machine.
- **Per-tree gusts in an engine.** One Unity material and one Unreal material
  share one Tree Origin and Seed; driving per-tree values needs per-instance
  material inputs.
- **Browser runtime.** The browser build runs the same Rust wind code and the
  viewport; it was not driven interactively by an automated browser test.

## Ecosystems and natural distribution

| Capability | Desktop app | CLI, headless and MCP | Exports and files | Browser build |
| --- | --- | --- | --- | --- |
| Density map | Forest panel **ECOSYSTEM** section: **Ecosystem**, **Elevation** min/max, **Slope limit**, **Moisture** min/max, **Competition**, **Mask**, **Moisture map**, **Exclusions** with **+ Circle** / **+ Rect** and editable fields; **Ground cover** window draws the density grid | `--eco`, `--eco-elevation-min`, `--eco-elevation-max`, `--eco-slope-limit`, `--eco-moisture-min`, `--eco-moisture-max`, `--eco-moisture-map`, `--eco-mask`, `--eco-exclude-circle`, `--eco-exclude-rect`, `--eco-spacing` / `eco`, `eco_elevation_min`, ..., `eco_exclusions`, `eco_spacing` | Saved in `ForestParams.ecosystem`; `forest.json` carries `forest.ecosystem`; old files load neutral | Same controls and shared field; map image paths fall back (mask 0, seeded moisture) because the browser cannot read local files |
| Species preferences | Species edit block **Elev**, **Slope**, **Moist** min/max rows | Saved in forest files and scene forest blocks (per-species fields) | `ForestSpecies.elevation_range`, `slope_range`, `moisture_range`; `forest.json` species entries carry them | Shared scatter and files |
| Competition | **Competition** spacing floor; trees closer than the floor thin out, earlier trees stay | `--eco-spacing` / `eco_spacing` | Same instances in previews and exports; indices renumbered | Shared Rust code |
| Canopy layers | Layer from tree height: Emergent 12 m+, Canopy 4 to 12 m, Understory 1.2 to 4 m, Ground below 1.2 m; Ground cover window colours dots and counts layers | `ForestScene::layers`, `layer_counts`, `tree_height_at` are public | Not a separate export field; derived from the exported tree heights | Shared Rust code |
| Terrain growth in forests | **Terrain growth** switch and environment controls in the ECOSYSTEM section | `--environment` and `--env-*` on forest scenes | `ForestParams.environment` in files and `forest.json` | Shared generator |
| Old forests stay neutral | Off by default; neutral settings and preferences keep the exact old scatter | `--eco off` / `eco: false` | Files without the blocks load neutral | Shared code |

### What is verified

- `tests/ecosystems.rs` checks the neutral scatter, trees never landing inside exclusion circles or rectangles, a slope limit removing trees from the slope, general and per-species elevation bands sorting species, a moisture map and species moisture ranges, a seeded moisture field, a half mask and a fully black mask, competition thinning with renumbered indices, canopy layers one per species height, forest file and `forest.json` round trips, the CLI flags and MCP schemas and `new_tree`.
- `docs/shots/ecosystems/` holds the 1440x900 and 1280x800 app screenshots (Forest panel ECOSYSTEM section, mixed forest on the heightfield, Ground cover window with the density map and layer counts) and `scene.json`. Both images were opened and checked.
- `docs/ECOSYSTEMS.md` records the controls, density rules, layers, files, flags and proofs.

### What is not verified here

- **Browser image maps.** The browser build compiles the same fields and scatter; it cannot read local mask or moisture images, so a mask path removes all trees and moisture uses the seeded field there.
- **Hard count reduction.** A failed candidate retries elsewhere, so a partial mask or exclusion band moves trees rather than lowering the requested count unless the allowed area is too small for the 64 attempts.
- **Browser runtime.** The browser build compiles the same scatter; it was not driven interactively by an automated browser test here.

## Competition over time (unreleased)

| Capability | Desktop app | CLI, headless and MCP | Exports and files | Browser build |
| --- | --- | --- | --- | --- |
| Stand competition | Forest panel **COMPETITION**: **On**, **Strength** 0..1, **Shading** 0..1, **Die-out** 0..1; species editor **Shade tol.** 0..1 | `--competition on|off`, `--competition-strength`, `--competition-shading`, `--competition-die-out`, `--competition-tolerance`; MCP `competition`, `competition_strength`, `competition_shading`, `competition_die_out`, `competition_tolerance` | Saved in `ForestParams.competition`, skipped when default; `ForestSpecies.competition_tolerance` clamped 0..1 | Same controls and shared Rust simulation; review URL `?mode=forest&competition=1&...`; wasm export `grove_competition_smoke_test()` |
| Stand result | Close same-layer trees shade each other from the seed, ages and canopy layers; smaller grows slower, can die out, survivors get more room; deterministic; 8 m tile reuse on one age or delete edit | `grove render` previews the thinned forest; `grove new` saves the competition block | Viewport, software preview, billboards and glTF/GLB show only survivors; `forest.json` carries `survivors`, `competition`, and per-tree `survival` and `shade` (dead trees written too) | `tests/browser_competition_smoke.mjs` calls the wasm smoke report and opens review URLs; `grove_competition_smoke_test()` proves thinning, JSON, software pixels, GLB and tile reuse |

- `tests/competition.rs` covers 8 proving tests; `docs/COMPETITION.md` records controls, the yearly model, files, flags and proofs.

### What is not verified here

- **Browser low-memory stand.** A default 50-tree mature oak stand exhausts the
  wasm memory in a headless software WebGL session; review URLs use smaller
  counts (10 to 24 trees) and the browser smoke export runs the 36-tree stand
  through the shared Rust code.
- **Not a full light model.** Reach, layer and height rules are simple and
  deterministic, not a radiative or biomass simulation.
- **Final dead-tree data.** `forest.json` writes each dead tree's final shade and
  survival, not the year it died.

## Soil and water fields (unreleased)

| Capability | Desktop app | CLI, headless and MCP | Exports and files | Browser build |
| --- | --- | --- | --- | --- |
| Soil and water field | Forest panel **SOIL & WATER**: **On**, **Seed** + **New**, **Scale**, **Depth min/max**, **Quality min/max**, **Water min/max**, **Depth / Quality / Water map** path fields, **Preview** tabs and a small heat map reusing `draw_field_grid` from the Ground cover window | `--soil on|off`, `--soil-seed`, `--soil-scale`, `--soil-depth-min/max`, `--soil-quality-min/max`, `--soil-water-min/max`, `--soil-depth-map`, `--soil-quality-map`, `--soil-water-map`; MCP `soil`, `soil_seed`, `soil_scale`, `soil_depth_min/max`, `soil_quality_min/max`, `soil_water_min/max`, `soil_depth_map`, `soil_quality_map`, `soil_water_map` | Saved in `ForestParams.soil`, skipped when default; scenes, presets and forest files round-trip it; image maps are desktop file paths, missing or empty maps fall back to the seeded field | Same controls and shared Rust field; review URL `?mode=forest&soil=1&soil-seed=...&soil-preview=quality&...`; wasm export `grove_soil_smoke_test()` |
| Growth and shape response | Shallow (under 0.25 m), poor or dry (water table over 0.6 m) ground slows growth, lowers final height and thins whole leaf clusters; past 0.08 m depth or 2.5 m water table the tree stops at 0.04 speed, 0.3 height and 0.25 leaves; deep rich wet ground stays full | `grove render` previews the shaped forest; `grove new` saves the soil block | Per-tree LOD meshes, software preview, billboards and glTF/GLB carry scaled, leaf-thinned geometry; `forest.json` writes root `soil` and per-tree `soil` (`depth`, `quality`, `water_table`, `growth_speed`, `height_factor`, `leaf_density`, `stopped`); instanced viewport applies height and crown width per instance and does not drop leaf cards | `tests/browser_soil_water_smoke.mjs` calls the wasm smoke report (determinism, stopped/reduced trees, leaf thinning, software pixels, GLB, `forest.json`) and opens review URLs with clamping |
| Roots on terrain | Soil does not touch root placement; roots stay on the heightfield and around obstacles | `--soil` with `--forest-ground heightfield` | `tests/soil_water.rs::roots_follow_the_terrain_with_soil_on` checks ground height, non-empty roots and root vertices below the trunk base | Shared Rust code |

- `tests/soil_water.rs` covers 8 proving tests and `src/tree/soil.rs` has 5 unit tests; `docs/SOIL_WATER.md` records controls, response rules, files, flags and proofs.

### What is not verified here

- **Instanced leaf-card thinning.** The instanced viewport shares one mesh per species and LOD, so soil shows there as a lower height and narrower crown; individual leaf-cluster thinning is in the per-tree LOD meshes, previews, billboards and exports.
- **Browser image maps.** The browser build reads empty map paths and falls back to the seeded procedural field; image maps are read from desktop paths.
- **Species soil preferences.** `soil` is a site setting on the forest; species entries have no per-species soil preference or tolerance.
- **Water flow.** The water field is a depth sample across the forest rectangle, not a flow, flood or erosion simulation.

## Snow load (unreleased)

| Feature | Desktop | CLI / MCP | Saved | Browser |
| --- | --- | --- | --- | --- |
| Snow load | Generation panel **Snow** row under **Season**: **On**, **Load** slider 0..1 (default 0.6, off by default); weight = season snow amount × load, 0 in summer and at Amount 0; bends bark and leaves down, extra sag on upward-facing leaf cards, heavy snow thins outer leaf clusters; base and roots fixed | `--snow on|off`, `--snow-load F`; MCP `snow`, `snow_on`, `snowOn`, `snow_load`, `snowLoad`; `--snow on` without an explicit season selects winter when the season carries no snow | `TreeParams.snow` skipped when default; scenes and presets round-trip it; species entries carry their own setting | Same controls and shared Rust weight; review URL `?preset=oak&season=winter&snow=1&snow-load=0.8`; wasm export `grove_snow_smoke_test()` |
| Snow load outputs | Viewport and software preview use the bent mesh and snow cover | glTF/GLB carry the bent geometry, `snow` material and `extras.grove.snow_weight`; OBJ carries `# grove_snow_weight` and `usemtl Snow`; forest GLB/OBJ report the highest weight in the stand | `forest.json` has no per-tree snow field; the plant/species setting and exported geometry carry it | Browser viewport and browser exports use the same mesh and extras |

## Large-forest performance

| Feature | App path | CLI and MCP | Exports and engine | Parity |
| --- | --- | --- | --- | --- |
| Instanced forest view | `src/renderer.rs` draws one instance buffer per species and LOD (and billboard view) with `pass.draw_indexed(..., 0..count)`; each instance stores the transform rows, tint, wind place (origin x, z and seed phase) and per-tree shape variation (height and width scale, twist, top lean, lump); the instanced WGSL vertex shader applies the shape variation locally, then the same wind, gust and zone maths as `src/wind.rs` from one 48-byte uniform per frame. The single tree in the viewport uses the same instanced path with an identity transform and neutral shape | No new flags; `grove render` previews and all exports keep using the CPU forest meshes | Exports, billboard bake, `--wind-bake` and the engine shaders are unchanged and keep the full per-tree varied meshes | **Same wind maths.** `tests/forest_perf.rs` renders the instanced path on a real GPU device and checks that the wind frame differs from the still frame and changes with time; `tests/wind_channels.rs` still covers the CPU and engine sample parity |
| Draw-call counter | `ForestScene::perf_report` reports trees, species, groups, instanced draw calls, one-per-tree draw calls, saved factor and instance bytes; the renderer records the draw calls of the last frame and the status bar shows them | n/a (tests and `bench_forest`) | n/a | **Same group model.** `tests/forest_perf.rs` requires 500 trees to draw in at most 20 calls, an order of magnitude below one call per tree |
| Incremental regeneration | A change to one species entry in the Forest panel calls `ForestScene::rebuild_tiles` with that species' 8 m tiles and a species filter; paint strokes keep using `update_instances`, which now reuses the posed copy and cache of every kept tree (moved by its old index) and builds only the new trees; a variation seed change rebuilds all affected tiles | n/a | Exports build from the same `ForestScene` trees | **Same tiles.** `tests/forest_perf.rs` checks a one-species change rebuilds exactly that species' trees, that no other tree changes, and that a paint stroke builds only its new trees; `tests/paint.rs` covers the kept trees keeping their cached meshes |
| LOD hysteresis | `ForestCamera::level_for_stable` keeps the current level inside a 12 percent band around every LOD and billboard switch threshold; `ForestScene::relevel` uses it; the first build uses the plain threshold rule | n/a | Exports pick levels by the plain distance rule | **App view only.** `tests/forest_perf.rs` moves a camera back and forth across the LOD0/1 and billboard thresholds and checks the level holds, then changes clearly beyond the band |

### What is verified

- `tests/forest_perf.rs`: the 500-tree report (draw calls fall by more than 10 times, at most 20 calls for 500 trees of one species, 500 trees each in exactly one group, instance bytes), a one-species change in 80 mixed trees rebuilds only that species' trees and tiles, a variation seed change rebuilds all 80 trees, a paint stroke builds only new trees, LOD and billboard hysteresis hold across a 5 percent wobble, a real scene relevel stays stable across a 0.5 m camera wobble, and a real GPU frame of the instanced path draws opaque pixels, changes with wind time and differs from the still frame.
- `docs/shots/forest-perf/` holds the 1440x900 and 1280x800 app screenshots (495 instanced oaks, 5 draw calls in the status bar) and `scene.json`. Both images were opened and checked.
- `docs/PERFORMANCE.md` records the measured before and after table.
- `docs/ROADMAP.md` moved the three Later items to Done.

### What is not verified here

- **Per-tree mesh variation in the viewport.** An instanced group of a species and LOD shares one canonical mesh; per-tree shape variation (height and width scale, slow twist, top lean and a branch-spread lump derived from the tree seed offset and index) is baked into its instance data and applied by the instanced vertex shader. Full per-tree variation-seed meshes (different branch counts or curves) are still built for exports, the billboard bake and the software preview, not for the instanced viewport groups.
- **Browser runtime.** The browser build compiles the same instanced pipelines and WGSL shader; the Chromium smoke test drives the Output panel bakes and downloads, not the interactive viewport.
- **Vendor GPUs.** The GPU render check ran on Mesa lavapipe (software Vulkan) in this environment, not on a hardware card.

## GPU wind and growth bake

| Capability | Desktop app | CLI, headless and MCP | Exports and engine path | Browser build |
| --- | --- | --- | --- | --- |
| GPU wind on the single tree | Single-tree viewport draws through the instanced wind pipeline and uniform; a frame writes the wind and clock, not vertices | n/a (shared renderer) | CPU pose in `src/wind.rs` and `src/wind_shader.rs` stays the reference | Same wasm viewport shader |
| Per-tree shape variation in instances | Height and width scale, twist, lean and lump in the instance data; one shared mesh and draw call per material part | n/a | Exports keep full per-tree meshes | Shared shader and instance data |
| GPU pose matches CPU pose | `SceneRenderer::debug_world_positions` reads the instanced shader's world positions back from the GPU | `tests/wind_channels.rs` holds every bark, root and leaf vertex to `wind::apply_place` within 0.1 mm | n/a | Shared shader |
| Growth animation bake | Output panel **Growth bake (glTF)** row with seconds (0.5 to 10) and **yr/s** | `--growth-bake on\|off`, `--growth-seconds`, `--growth-years-per-second`; MCP `growth_bake`, `growth_seconds`, `growth_years_per_second`; rejects OBJ | `growth` clip: one scale channel per skeleton joint, 30 keys/s, trunk first then branch order, leafy bones later, seed shifts timing, last key 1.0 | Same exporter and browser download |
| Growth bake in a forest glTF/GLB | Same **Growth bake (glTF)** row in Forest mode; wind bake is dropped with its reason in the Output log | Same flags; the CLI rejects wind bake for forests, while the app and browser drop it with the reason | One `growth` clip for the whole stand, one skin and joint set per tree, each tree growing along its own age and seed, in the per-tree and shared-mesh routes; `extras.grove.growth.trees` lists each tree's years | Same exporter |
| Wind and growth in one GLB | Both rows on in the Output panel | `--wind-bake on --growth-bake on`; MCP both flags | One skin and joint set, `wind` rotation clips and `growth` scale clip side by side | Shared exporter |
| Browser wind and growth bake | Output panel **Wind bake (glTF)** and **Growth bake (glTF)** rows, same labels and units | n/a (browser) | Downloads the same GLB: `wind` and `growth` clips on one skin, forest `growth` clip, `extras.grove.wind` and `extras.grove.growth` on the root and the clips | Same Rust bake code; `tests/browser_wind_bake_smoke.mjs` ticks both rows in Chromium, exports and reads the clip names and channel counts back from the downloaded GLB |
| A bake that cannot run | Dropped with a reason in the Output log (`drop wind bake: ...`, `drop growth bake: ...`) | CLI rejects the same request with an error; MCP returns it | The export itself still succeeds without that clip | Same drop reasons in the export log |

### What is verified

- `tests/growth_bake.rs` checks the static default, the growth clip timing
  and clamping, seed shifts, GLB scale channels, both clips in one GLB on one
  skin, the CLI flags and errors, the MCP tool schema and exports, and forest
  growth bake on three trees in both mesh routes (one skin per tree, per-tree
  end years, wind bake rejected for forests, static export unchanged).
- `tests/wind_channels.rs` checks the instanced GPU single-tree pose against
  `wind::apply_place` within 0.1 mm at three wind moments and checks that two
  trees of one instanced group differ in shape from instance data alone.
- `tests/browser_wind_bake.rs` (2 tests) checks the browser export path
  downloads a GLB with the `wind` and `growth` clips, their channel counts
  and the `extras.grove.wind` / `extras.grove.growth` blocks, and that a bake
  that cannot run (wind on a forest, either bake on OBJ) is dropped with its
  reason. `tests/browser_wind_bake_smoke.mjs` drives the real wasm build in
  Chromium: both Output rows on, glTF export clicked, downloaded GLB JSON chunk
  read back (single tree: 181 bones, `wind` 181 rotation channels, `growth`
  181 scale channels; 20-tree forest: `growth` 3620 channels over 20 trees;
  the forest wind bake and both OBJ bakes log their drop reasons).
- `docs/shots/browser-wind-bake/` holds the 1440x900 and 1280x800 shots in
  light and dark: the desktop Output panel scrolled to both bake rows on, and
  the built browser app with the same rows on, plus `scene.json`.
- `docs/shots/growth-bake/` holds the 1440x900 and 1280x800 app screenshots
  (GPU-wound single tree, Output panel with Wind bake and Growth bake on) and
  `scene.json`. Both images were opened and checked.
- `docs/GROWTH.md` records the growth bake timing, flags, GPU single-tree wind
  and proofs.

### What is not verified here

- **Browser runtime.** The browser build compiles the same shader, instance
  data and exporters; it was not driven interactively by an automated browser
  test here.
- **Vendor GPUs.** The GPU pose comparison ran on Mesa lavapipe (software
  Vulkan), not on a hardware card.
- **Wind and growth together on forests.** Forest growth bake writes the
  `growth` clip only; wind bake stays on the single-tree export, so a forest
  GLB never carries both clips.

## Instanced LOD crossfade

| Capability | Desktop app | CLI, headless and MCP | Exports and files | Browser build |
| --- | --- | --- | --- | --- |
| LOD fade control | Forest panel **LOD** section: **LOD fade** slider 0 to 0.12 (default 0.12, 0 = hard switch) | `--lod-fade 0..0.12`, out of range is an error; MCP `lod_fade` / `lodFade`; saved in scene and forest files | The blend is a viewport effect: single-LOD exports and LOD sets stay as they are | Same slider, query `?lod-fade=0.12` and wasm export `grove_lod_fade_smoke_test` |
| Band placement | Fine side `[T, T + 12%]` for the stored level and coarse side `[T - 12%, T]` inside `LOD_HYSTERESIS`, for a switch distance `T`; single-tree preview uses `[T - W, T + W]` around the switch screen height | Same `ForestParams.lod_fade` in shared forest code | n/a | Same Rust forest code |
| Dissolve | Trees inside a band send one instance to both LOD groups; the fragment shader keeps each fragment by a screen-space hash of the fade weight; the fade fills the reserved fourth slot of `GpuInstance.place` (112 bytes per tree, +112 bytes for a tree in a band) | n/a | n/a | Same WGSL shader |
| GPU proof | `tests/lod_fade.rs` reads frames back from the instanced shader at several fade weights and compares them with the noise mask: 0 mismatches | n/a | n/a | `tests/browser_lod_fade_smoke.mjs`: 4 trees in the band draw in 2 groups and 4 calls (8 calls one per tree), 896 instance bytes inside the band (112 per tree) |
| Measured cost | 120-oak benchmark at the camera with 27 trees inside a band: 3 groups and 6 draw calls with fade on and off, instance bytes 13,440 to 16,464, CPU plan 0.008 ms | n/a | n/a | n/a |

**Verified:** `tests/lod_fade.rs` (6 tests: band inside the hysteresis edges; no-pop camera sweep with the hard switch for comparison; single-tree preview; scene plan puts two levels inside a band and one outside with flat draw calls; GPU dissolve frames match the noise mask exactly; GPU single-tree path), `tests/browser_lod_fade_smoke.mjs`, full test suite, shots in `docs/shots/lod-fade/` (desktop and browser, 1440x900 and 1280x800, light and dark, plus the hard-switch pair and `scene.json`), numbers in `docs/PERFORMANCE.md`. **Limit:** the crossfade is a viewport blend and exports do not carry it, and no GPU frame time was recorded on the cloud machine (no graphics card).

## GPU seasonal transition

| Capability | Desktop app | CLI, headless and MCP | Exports and files | Browser build |
| --- | --- | --- | --- | --- |
| GPU season blend | Generation panel **Season blend** slider (0..1) next to **Season**; the season buttons animate from the old season to the chosen one over **Season blend seconds** (default 1.5 s, 0 settles at once); the viewport shows a base-density mesh and the fragment shader mixes leaf and bark tint, leaf drop and snow per frame from the wind uniform; a tree edit, a switch to Forest mode or the end of the animation settles the season on the normal seasonal mesh | `--season-blend 0..1` and `--season-blend-seconds 0..10` on `new`, `export` and `render`; MCP `season_blend` / `seasonBlend` and `season_blend_seconds` / `seasonBlendSeconds` on `new_tree`, `export` and `render_preview`; `grove render` draws the CPU reference of the mix, exports write the settled season | Scene and forest files save `season_blend` and `season_blend_seconds`; `preview_scene()` applies the mix; glTF/GLB, OBJ, LOD, billboard and forest exports write the settled season's colours, leaf drop and snow | Same scene state, shared viewport shader and query parameters (`?season-blend=0.5&season-blend-seconds=1.5`); wasm `grove_season_blend_smoke_test()`; Chromium smoke `tests/browser_season_blend_smoke.mjs` |

**Verified:** `tests/season_blend.rs` (5 tests: CPU mix reference, scene preview against the settled export, GPU readback frames that match the expected mix and leaf-drop mask at 0.25/0.5/0.75, an app animation test with unchanged mesh bytes, and CLI/MCP fields), full test suite, desktop and browser shots in `docs/shots/season-blend/` (1440x900 and 1280x800, light and dark, with `scene.json`). **Limits:** the in-viewport GPU blend runs on the single tree; Forest mode settles its season on its next rebuild; exported shaders and the software preview use the CPU season Amount mix; leaf drop is a per-pixel hash dissolve, so a leaf pixel is kept or dropped whole rather than alpha-faded.

## Related docs

- [`ENVIRONMENT.md`](ENVIRONMENT.md) — terrain, surface, light and obstacle growth controls, files, flags and proofs.
- [`INDIVIDUALS.md`](INDIVIDUALS.md) — captured individuals library, thumbnails, files, CLI, MCP and proofs.
- [`SELECTION.md`](SELECTION.md) — forest tree picking, regrow, swap, age, delete, undo/redo, files and proofs.
- [`COMPETITION.md`](COMPETITION.md) — competition over time, stand simulation, tile reuse, files, flags and proofs.
- [`DYNAMIC_ENVIRONMENT.md`](DYNAMIC_ENVIRONMENT.md) — incremental environment, obstacle, terrain and ecosystem refresh.
- [`INCREMENTAL.md`](INCREMENTAL.md) — incremental growth updates, readouts and full-rebuild cases.
- [`ECOSYSTEMS.md`](ECOSYSTEMS.md) — ecosystem density map, species preferences, competition, canopy layers, Ground cover window, flags and proofs.
- [`GROWTH.md`](GROWTH.md) — growth stages and blends, GPU wind on the single tree, the glTF growth bake, flags and proofs.
- [`ROOTS.md`](ROOTS.md) — root controls, profiles, exports, flags and proofs.
- [`WIND.md`](WIND.md) — wind controls, travelling gusts, per-zone response, flags and proofs.
- [`PERFORMANCE.md`](PERFORMANCE.md) — measured frame times, wind pose, forest cook and large-forest cost.
- [`SHADERS.md`](SHADERS.md) — node list, sockets, saving, export limits and proofs.
- [`SEASONS.md`](SEASONS.md) — season looks, overrides, files, CLI and proofs.
- [`GROWTH.md`](GROWTH.md) — growth stage looks, blend, stage spread, files, CLI and proofs.
- [`PAINT.md`](PAINT.md) — paint brush, soft edge, tiles, saved strokes, CLI and proofs.
- [`GROUND.md`](GROUND.md) — ground layer, species settings, flags, GLB materials and proofs.
- [`MATERIALS.md`](MATERIALS.md) — Surface material controls, exports, flags and proofs.
- [`AI.md`](AI.md) — command line and MCP reference.
- [`ROADMAP.md`](ROADMAP.md) — what is done and what is next.


## Shared design system (`opencodepers-ui` v0.2.0)

| Area | Result |
| --- | --- |
| Dependency | `opencodepers-ui = { git = "https://github.com/opencodepers/opencodepers-ui", tag = "v0.2.0" }`, MIT, commit `f01f0e1`; matches Grove's egui 0.38.0 (one egui in `Cargo.lock`) |
| Theme, palette, spacing, fonts | Moved onto the kit by `src/theme.rs`; `Theme::new(GROVE, Mode, Density::Dense)`, kit palette, kit fonts, `src/ember_tokens.rs` and old font assets deleted |
| Widgets | Grove `button`, `primary_button`, `preset_button`, `compact_button`, `slider_f32`/`slider_u32`, `text_field` now use kit `Button`, `Slider` and `TextInput` |
| Kept Grove's own | SpeedTree layout, two toolbar rows, panel frames/positions/splitters, custom icon set and rect-based toolbar toggles/icon buttons, graph/curve/timeline painting, plain section header, top-bar theme switch, warning/info status colours |
| Verified | Full release tests (including `tests/theme.rs` and `tests/design_system.rs`), fmt/check/clippy, desktop build, wasm32 check and `tools/build-web.sh` browser bundle; screenshots in `docs/shots/ds-wiring/` |
| Not verified | Live browser interaction (the wasm bundle is built, not driven in a browser by this repository); pixel parity with the removed Ember palette (intentionally replaced by the kit palette with GROVE accent) |

## Batch 11: AO and normal bakes, shader depth and per-LOD materials

| Capability | Desktop app | CLI, headless and MCP | Exports and files | Browser build |
| --- | --- | --- | --- | --- |
| AO and normal bakes | Materials panel **Settings > Bakes**: **Ambient occlusion**, **Normal map**, **Resolution** 64..1024, **Strength**, **Bake** button, progress lines and the "Nothing to bake" explanation | `--bake-ao`, `--bake-normal-map`, `--bake-resolution`, `--bake-strength`; MCP `bake_ao`, `bake_normal_map`, `bake_resolution`, `bake_strength`; forest exports include the bakes | Viewport and software preview use `MeshData.ao` and the resolved materials; billboards multiply AO; glTF/GLB write baked `COLOR_0`, normal PNG images, `normalTexture`, and `extras.grove.bakes`; OBJ writes baked vertex colours, MTL `norm` lines and `# grove_normal_map`; forest atlas `atlas.json` lists normal maps and bake settings | Same Rust bakes, preview and in-memory exporters; wasm `grove_bakes_smoke_test()`; review state with `render_batch11`; limits: exported PNG files are downloaded by the desktop and web export paths, and browser smoke checks the in-memory glTF document rather than a download |
| Shader depth | Shader window with 24 node kinds, 2-column palette, value/colour/normal wires, inspector rows for every new node, pan, zoom buttons, box select, Shift+click multi-select, group drag, Delete selected, **Tidy layout**, and the glTF export report showing exact and baked nodes with reasons | Graph values save in scenes, species, presets and forest files; export summaries include the shader report note; MCP accepts the same scene options | glTF/GLB carry exact colours/roughness/base colour from the evaluated graph and list exact and baked nodes with reasons; Bump is listed as baked into previews and extras; OBJ/MTL use the evaluated base colour | Same canvas and shared shader code; wasm `grove_shader_depth_smoke_test()` |
| Per-LOD materials | Materials panel **Settings > LOD materials**: LOD 0..3 tabs, **Own material for this LOD**, **Bark**/**Leaf** colour, **Roughness**, **Cards** 1..4, billboard **Tint**, **AO/normals** Own bake / From LOD 0 | `--lod-bark-colour`, `--lod-leaf-colour`, `--lod-roughness`, `--lod-leaf-cards`, `--lod-billboard-tint`, `--lod-bake-source`; MCP `lod_materials` / `lodMaterials` | Generation, viewport, software preview and billboards resolve `Materials::for_lod`; LOD set export writes each level with `for_lod(level)` plus `lod.json` material records and copies LOD 0 normal PNGs for From LOD 0 levels; forest GLB extras carry `grove.lodMaterials` and `grove.lodMaterialsBySpecies`; species and scene files round-trip the override table | Same controls, resolution, billboards and in-memory exporters; wasm `grove_lod_materials_smoke_test()` |

**Verified:** `tests/bakes.rs` (5 tests), `tests/shader_depth.rs` (8 tests), `tests/shaders.rs`, `tests/lod_materials.rs` (6 tests), `tests/import_lods.rs`, full test suite, desktop screenshots in `docs/shots/bakes/`, `docs/shots/shader-depth/` and `docs/shots/lod-materials/` (1440x900 and 1280x800, light and dark, with `scene.json`), and `tests/browser_batch11_smoke.mjs` on the wasm build. **Limits:** per-vertex AO is on CPU-generated LOD meshes; the instanced forest viewport shares one mesh per species and LOD, so individual tree AO is in the per-tree meshes, exports and billboards, not in the shared instanced group; normal maps are generated from bark bumps and leaf card shape, not baked from the node graph; tree leaf-card overrides scale the leaf keep rate; roughness overrides reach exported glTF/OBJ roughness and the preview, while the OBJ MTL has no separate per-LOD roughness parameter beyond the exported material; browser download dialogs are not driven by the smoke test.

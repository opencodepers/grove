# Grove

![An oak tree at LOD0 from the game export](docs/shots/export/lod0.png)

![The Grove window at 1440x900 in dark theme with the mature English oak, grass tufts and rocks around its base, and the Ground props controls in the Generation panel](docs/shots/oak/oak-dark-1440x900.png)

![The Grove browser app at 1280x800 in light theme with the mature English oak and the ground props around its base](docs/shots/oak/oak-browser-light-1280x800.png)

![The Grove window with the Shader window open on the bark node graph and the viewport drawing the live shader preview](docs/shots/shaders/shaders-1440x900.png)

![The Grove window with the Surface material controls and a tree that uses translucent leaves, bark bump, bark wetness and seeded plant variation](docs/shots/materials/materials-1440x900.png)

![The Grove window with the Roots section on and the procedural root system drawn in bark under the oak](docs/shots/roots/roots-1440x900.png)

![The Grove window with the Environment section on, a shorter tree bent by the terrain and the obstacle, and roots following the ground](docs/shots/environment/environment-1440x900.png)
![The Grove window with the single tree bent by GPU wind and the Output panel showing the glTF Wind bake and Growth bake rows](docs/shots/growth-bake/growth-bake-1440x900.png)

![The Grove window at 1280x800 in dark theme with the Output panel scrolled to the Wind bake and Growth bake glTF rows, both on](docs/shots/browser-wind-bake/browser-wind-bake-dark-1280x800.png)

![The Grove browser app at 1440x900 in light theme with the same Wind bake and Growth bake glTF rows on in the Output panel](docs/shots/browser-wind-bake/browser-wind-bake-web-light-1440x900.png)

![The Grove window in Forest mode with the Forest panel scrolled to the LOD section, LOD fade 0.12, and trees caught mid-crossfade between LODs](docs/shots/lod-fade/lod-fade-dark-1440x900.png)

![The Grove browser app at 1440x900 in light theme with the same 14-oak forest, LOD fade 0.12 in the Forest panel and 16 draw calls in the status bar](docs/shots/lod-fade/lod-fade-web-light-1440x900.png)


![The Grove window at 1440x900 in light theme at the halfway point of an Autumn to Winter change: Season Winter, Season blend 0.50 in the Generation panel, and the oak drawn with half-dropped leaves, mixed leaf tint and half snow](docs/shots/season-blend/season-blend-light-1440x900.png)

![The Grove window at 1280x800 in dark theme with Season blend 0.50, the same mid-blend oak and the Generation panel showing the Season blend slider](docs/shots/season-blend/season-blend-dark-1280x800.png)

![The Grove browser app at 1440x900 in light theme with Season blend 0.50 and the same mid-blend oak](docs/shots/season-blend/season-blend-web-light-1440x900.png)

![The Grove browser app at 1280x800 in dark theme with Season blend 0.50 and the mid-blend oak](docs/shots/season-blend/season-blend-web-dark-1280x800.png)

![The Grove window with a 150 year oak, the Growth window open on the age preview strip and the Age field and slider in the Growth row](docs/shots/age/age-growth-dark-1440x900.png)

![The Grove window in Forest mode with Age spread from 20 to 350 years and mixed-age oak trees](docs/shots/age/age-forest-dark-1440x900.png)

![The Grove browser app in light theme at 1280x800 with the Growth window open on the five stage previews and the age strip for a 150 year oak](docs/shots/age/age-browser-light-1280x800.png)

![The Grove window in Forest mode with a mixed forest on hills, the Ecosystem controls in the Forest panel and the Ground cover window drawing the density map and canopy layers](docs/shots/ecosystems/ecosystems-1440x900.png)

![The Grove window with the Individuals library open, showing three captured plants with software-rendered thumbnails and the capture and row controls](docs/shots/individuals/individuals-dark-1440x900.png)

![The Grove window in Forest mode with two trees selected in the viewport, the tree selection controls in the Forest panel and the status bar showing the selective rebuild count](docs/shots/selective-forest/selective-forest-dark-1440x900.png)

![The Grove window in Forest mode after adding one branch obstacle, with the status bar showing the incremental environment rebuild count of 11 of 50 trees](docs/shots/dynamic-environment/dynamic-environment-dark-1440x900.png)

![The Grove window in Forest mode with two trees selected after an age edit, showing the incremental growth rebuild count of 2 of 50 trees in the status bar](docs/shots/incremental-growth/incremental-growth-dark-1440x900.png)

![The Grove window in Forest mode with 495 instanced oak trees, wind on, and the status bar showing 5 draw calls](docs/shots/forest-perf/forest-perf-1440x900.png)

![The Grove window wired onto the opencodepers-ui design system crate with the GROVE accent and Dense density](docs/shots/ds-wiring/ds-wiring-1440x900.png)

![The Workbench specimen view in dark theme, grouped into collapsible sections with a uniform gallery grid and wide colour palette tiles](docs/shots/settings-layout/desktop-workbench-dark-1440x900.png)

![The Settings screen in dark theme with a slim Grove Settings title bar, a narrow sidebar of categories with Colour active, label and control rows and the live component preview below](docs/shots/settings-layout/desktop-settings-colour-dark-1440x900.png)

![The Grove editor window in light theme with the token-drawn panels, toolbar and viewport](docs/shots/visual-system/window-light-1440x900.png)

Grove is a free, open source procedural tree and plant generator for game foliage.
You set numbers and a seed, and Grove grows the tree for you.
You do not model every branch by hand.
It is an alternative to SpeedTree Modeler for the generator workflow.

Grove is written in Rust.
The interface uses egui and the 3D viewport uses wgpu.
It is one desktop program with no server, no account and no network call.
The license is MIT, so you can use it and its output in a commercial game.

Grove builds a tree, shows it in a real GPU viewport, poses wind on it, makes up to four levels of detail and an optional billboard, and exports meshes that you can import into Unity or Unreal.
The shaders in [`engine/`](engine/) run the same wind maths as the app, on the GPU.

**Try it in your browser:** <https://opencodepers.github.io/grove/>. The same editor, viewport and exporters run in the web build. Project page: <https://opencodepers.github.io/projects/grove.html>.

Version 0.25.0 adds ten specialised morphology engines, unified plant-authoring workspaces, 58 library species across 11 groups and reusable species traits with compatibility rules and an advanced override. Version 0.24.0 adds the universal vegetation foundation: a versioned plant graph used by both the branching tree engine and the plant forms engine, a 23-kind composable organ library, and validated data-driven species descriptors for built-in and custom species. Version 0.16.0 adds browser wind and growth bake downloads, an instanced LOD crossfade for forest trees and a GPU season blend that animates season changes without rebuilding the mesh. Version 0.15.0 adds AO and normal map bakes, deeper node shaders with 24 kinds and a full canvas, and per-LOD materials with bark and leaf colour, roughness, leaf cards, billboard tint and AO/normal bake source for each LOD level. Version 0.14.0 adds ground cover painting with the forest brush, streaming forests that hold up to 200,000 trees over 100 km² with only visible tiles holding meshes, and an ecosystem timeline that scrubs a whole stand through up to 120 years of growth, seed fall, spread and die-off. Version 0.13.0 added competition over time in forests, soil and water fields under the forest, and snow load in winter. It also grows the species library from 14 to 36 plants across seven groups, adds a branch editor that hides, moves, scales and swaps picked branches and leaf clusters, a leaf mesh editor that draws or picks a leaf outline and leaf texture and builds a real leaf mesh from it, and procedural habit controls: gravity droop, wind-swept lean, a pollard cut, a hedgerow cut and topiary ball, cone and cube shapes. Version 0.12.0 added multi-species ecosystem presets, live growth and environment controls with a timeline scrub row, incremental reuse for every former full-rebuild case, and browser Individuals that survive a reload in IndexedDB. See [`CHANGELOG.md`](CHANGELOG.md) for the full list.
Leaves are real 3D meshes, one wind moves the whole stand, the viewport switches LODs by distance, and the forest exports as one `.glb` or one mesh per tree.

## What is in 0.25.0

Pass 9 is complete in 0.25.0: ten specialised morphology engines, unified plant-authoring workspaces, open-ended species coverage across every engine and reusable species traits with compatibility rules.

![The Authoring workspace on the Plant Designer tab: software preview of Studio lavender, high-level sliders, season and colours](docs/shots/quality/authoring-designer-light-1440x900.png)

![The Morphology engines tab in the Plant architecture window with ten engines and their sample stats](docs/shots/quality/morphology-engines-light-1440x900.png)

![The Species browser filtered to Succulents: Aloe and Saguaro with software thumbnails and the Aloe detail card](docs/shots/quality/species-browser-succulent-light-1440x900.png)

- **Specialised morphology engines.** `src/tree/morphology.rs` adds the documented `MorphologyEngine` interface and ten engines: branching tree, tuft (grass and herb), rosette, frond, succulent, vine, rhizome, aquatic, colony and the legacy plant forms engine. Each has its own builder in `src/tree/forms/engines/` and fills the shared plant graph, persistence, preview and export pipeline; none calls the generic tree algorithm. The Plant architecture window has a **Morphology engines** tab. Open `?window=plant-arch&plant-arch-tab=engines`. Proof: `tests/morphology_engines.rs`, `grove_morphology_engines_smoke_test`, [`docs/MORPHOLOGY_ENGINES.md`](docs/MORPHOLOGY_ENGINES.md). Shots: `morphology-engines-*.png`, `browser-morphology-engines-*.png`.
- **Unified plant-authoring workspaces.** `src/tree/authoring.rs` holds one `AuthoringProject` with the species, plant graph, linked ecosystem instances and history. The **Authoring workspace** window (`src/ui/authoring.rs`, **Window > Authoring workspace**) connects Species Studio, Plant Designer, Procedural Graph, Custom Organ Builder and Ecosystem Designer on the same live plant, with a real software preview, shared Undo/Redo and a species-to-instance link. One workflow goes from authoring a plant to saving the species, placing it in an ecosystem, editing it there through an instance and exporting GLB, OBJ, ecosystem JSON and the project. Open `?window=authoring&authoring-tab=studio|designer|graph|organs|ecosystem`, or `--authoring-tab <tab> --authoring-demo`. Proof: `tests/authoring.rs`, `grove_authoring_smoke_test`, [`docs/AUTHORING.md`](docs/AUTHORING.md). Shots: `authoring-*.png`, `browser-authoring-*.png`.
- **Open-ended species coverage across every morphology engine.** The library has 58 built-in species in 11 groups. Fourteen new species cover all ten morphology engines with their own structure and organ combination: thirteen on the specialised engines and **Rhododendron** on the legacy `forms` engine. Each new species has an editable parameter panel, real software thumbnail, deterministic variation, season behaviour and GLB/OBJ export. The Species browser shows 58 plants; try `?window=species-browser&species-group=succulent` or `colony`. Proof: `tests/library.rs`, `tests/browser_species_smoke.mjs` (58 built, 58 thumbnails, 58 GLB and 58 OBJ in the browser). Shots: `species-browser-{succulent,colony}-*.png`, `browser-species-browser-{succulent,colony}-*.png`.
- **Reusable species traits and compatibility rules.** `src/tree/traits.rs` adds seven reusable trait groups (branching habit, growth form, leaf strategy, root strategy, reproductive structures, environmental tolerances, seasonal behaviour) with ten named presets shared across all ten morphology engines. Incompatible trait, organ and engine combinations are rejected with an actionable message; the species `advanced_override` flag accepts them as an expert choice. Traits change generation, drive ecosystem placement through their tolerances, and survive species-file round trips; older files without a trait block keep their settings. The Authoring workspace Species Studio tab has a Traits row with a preset dropdown, override checkbox and compatibility state. Proof: `tests/traits.rs`, `grove_traits_smoke_test` in Chromium, [`docs/TRAITS.md`](docs/TRAITS.md). Shots: `authoring-studio-*.png`, `browser-authoring-studio-*.png`.

**Limits in 0.25.0.** Pass 9 is complete. The authoring ecosystem instance list is separate from Forest mode scatter, but both use the same species definition. The Authoring workspace preview is a software render of the LOD 0 mesh; organ module controls there cover colour, size, count, variation and enabled state. The plant graph records topology and attachments rather than a separate growth simulation, and embedded graphs are generated cache data that can make dense-tree files large. Full details are in [`docs/MORPHOLOGY_ENGINES.md`](docs/MORPHOLOGY_ENGINES.md), [`docs/AUTHORING.md`](docs/AUTHORING.md), [`docs/TRAITS.md`](docs/TRAITS.md) and [`docs/PLANT_ARCHITECTURE.md`](docs/PLANT_ARCHITECTURE.md); shots are indexed in [`docs/shots/quality/README.md`](docs/shots/quality/README.md).

## What is in 0.24.0

![The Plant architecture window on the Plant graph tab, showing axes, segments, branch links, organs, surfaces, growth state, stable element IDs and traits for a birch](docs/shots/quality/plant-graph-light-1440x900.png)

![The Organ library tab with three attached organ modules (radial flower, berry fruit, surface details) and the 23-organ library list](docs/shots/quality/organ-library-dark-1440x900.png)

![The Species descriptor tab with a saved custom Garden bluebell species, its phenology and tolerance blocks, and the shared v2 descriptor](docs/shots/quality/species-descriptor-light-1440x900.png)

![The browser build at 1280x800 in dark theme showing the Plant graph tab for the same birch](docs/shots/quality/browser-plant-graph-dark-1280x800.png)

- **Morphology-neutral plant graph.** `src/tree/plant_graph.rs` adds `PlantGraph` version 1 for axes, segments, branch links, organ attachments, surfaces, growth state, traits and stable element IDs, kept apart from render meshes. The branching tree engine (`branching_tree`) and the plant forms engine (`plant_forms`) both fill and consume it; extra organ geometry appends to the leaf mesh at LOD 0 and 1. Scenes, species and presets round-trip the graph; old files without one migrate from their saved parameters and keep their shape, materials and scenes. Open **Window > Plant architecture** or use `?window=plant-arch&plant-arch-tab=graph` in the browser. Proof: `tests/plant_architecture.rs`, `grove_plant_graph_smoke_test`. Shots: `plant-graph-*.png` and `browser-plant-graph-*.png`.
- **Composable organ library.** `src/tree/organs.rs` adds 23 organ definitions over 23 kinds: stems, trunks, branches, roots, simple and compound leaves, needles, scales, grass blades, fronds, flowers, petals, inflorescences, fruits, cones, seed heads, thorns, spines, tendrils, rhizomes, stolons, bark and surface details. Every organ has its own parameters, variation, material slots, geometry rules and compatible hosts, attaches to plant axes and surfaces, edits and removes in the Organ library tab, saves and reloads in scenes, species and presets, and exports with real triangles in GLB/OBJ. Open the tab or use `?window=plant-arch&plant-arch-tab=organs&organ-demo=1`; desktop flags `--plant-arch-tab organs --organ-demo`. Proof: `tests/plant_architecture.rs`, `grove_organ_library_smoke_test`. Shots: `organ-library-*.png` and `browser-organ-library-*.png`.
- **Data-driven species definitions.** `src/tree/species_def.rs` validates and versions the shared species descriptor format (v2): morphology, organ modules, generator settings, parameter ranges, environmental tolerances, growth behaviour, phenology, variation, materials and the plant graph. All 44 built-in library species and custom species use the same format; v1, unversioned and partial species migrate without losing materials or shape. In the Species descriptor tab, create a custom species from the live plant, save it, reopen it from the saved list, edit phenology, tolerances and growth, apply it, copy share JSON and place it in a mixed ecosystem with oak. Desktop files save to `grove_species/<id>.species.json`; the browser uses `localStorage` (`grove_custom_species_v2`). CLI: `grove species list`, `grove species save <file> --species-library <id>`, and `grove new --forest-species grove_species/<id>.species.json:40 --forest-species oak.species.json:60 --out mixed.json`. Review URL: `?window=plant-arch&plant-arch-tab=species&custom-species-demo=1&mixed-forest=1`; desktop flags `--plant-arch-tab species --custom-species-demo --mixed-forest-demo`. Proof: `tests/plant_architecture.rs`, `grove_species_descriptor_smoke_test`, `tests/browser_plant_arch_smoke.mjs`. Shots: `species-descriptor-*.png` and `browser-species-descriptor-*.png`.

**Limits in 0.24.0.** Specialised morphology engines and unified plant-authoring workspaces remain unchecked for the next batch. The graph records engine output topology and organ attachments rather than running a separate growth simulation, and some editors still act on engine meshes. Extra organ modules render at LOD 0 and 1 only. Embedded graphs are generated cache data and can make dense-tree files large. Custom species stay local to the desktop folder or browser origin storage. Full details and the JSON format are in [`docs/PLANT_ARCHITECTURE.md`](docs/PLANT_ARCHITECTURE.md); shots are indexed in [`docs/shots/quality/README.md`](docs/shots/quality/README.md).

## What is in 0.23.0

![Real height fog in an oak stand: far trunks sink into a low fog layer at their bases while the crowns above stay clear](docs/shots/quality/fog-height-light-1440x900.png)

![Leaf vein and bark relief geometry close-up: raised midribs and secondary veins on the leaves and displaced bark plates that break the trunk silhouette](docs/shots/quality/relief-closeup-light-1440x900.png)

![The same height fog in the browser build at 1280x800 in dark theme](docs/shots/quality/browser-fog-height-dark-1280x800.png)

![The same relief close-up in the browser build at 1280x800 in light theme](docs/shots/quality/browser-relief-closeup-light-1280x800.png)

- **Real height fog.** `fog_optical_depth` and `fog_colour_at` integrate optical depth along the view ray through `density(h) = density0 * exp(-(h - h0) / falloff)` (analytic exponential-height integral). **Fog density** (0 to 0.15 per metre), **Fog height** (base height, -20 to 30 m), **Fog falloff** (0.2 to 40 m), **Fog distance** (5 to 500 m) and **Fog colour** live in Properties > Lighting / Sky; the fog colour warms toward the sun. The same maths runs in the viewport shader (`fog_shape`, `fog_optical_depth`, `fog_colour_at` in `src/renderer.rs`), the software preview and software render, the headless render, the browser viewport and the billboard bake (`bake_with_settings_look`). Proof: `tests/fog.rs` (4 tests), `tests/browser_fog_smoke.mjs`; shots `fog-height-*.png` and `browser-fog-height-*.png`.
- **Leaf veins as geometry.** `append_vein_geometry` in `src/tree/leaf.rs` builds a raised midrib strip and two secondary vein pairs (24 triangles, 33 vertices per leaf) along the blade normals, scaled by **Vein relief** (`leaf_vein_relief`, 0 to 0.01 m, default 0.002 m). It is built at LOD 0 and 1 and turns off at LOD 2 and above (`leaf_vein_relief` 0). Proof: `tests/geometry_relief.rs`, `tests/browser_relief_smoke.mjs`; shot `relief-closeup-*.png`.
- **Bark relief as geometry.** `src/tree/relief.rs` mirrors the WGSL bark depth pattern on the CPU and displaces trunk and branch rings along their normals by `min(height, radius * 0.6) * (bark_relief_value - 0.35)`, bounded to 0.65 of the height; **Relief height** (`bark_relief_height`, 0 to 0.1 m, default 0.02 m) and **Subdivision** (`bark_relief_subdiv`, 0 to 3, default 2) are in the trunk Properties and clamp to the tube radius so twigs keep their rings. The shader grain stays on top. Both reliefs reach the viewport, software render, glTF/GLB (displaced mesh), OBJ/MTL and the browser, and round-trip in scenes, species and presets.
- **Browser review URL trap fixed.** `src/review_url.rs` guards every review URL parameter: unknown or missing ecosystem preset, species, forest file or preset falls back to the default scene with a status-bar note (`Review URL: Unknown ecosystem preset "…". Showing the default scene.`), numbers clamp into range and unknown strings fall back. Every embedded path was audited; no panic or wasm trap. Proof: `tests/review_url.rs` (7 tests), `tests/browser_review_smoke.mjs`.
- **Quality set and limits in 0.23.0.** `docs/shots/quality/` adds the height-fog stand and the relief close-up at 1440x900 and 1280x800 in light and dark, desktop and browser; see [`docs/shots/quality/README.md`](docs/shots/quality/README.md). Limits: the leaf vein geometry is a raised midrib and two secondary pairs, not the full tertiary net, and forest instance meshes turn the vein strips off to keep large stands inside browser and test memory (single-tree view, exports and billboard bakes keep them); trees bending around an obstacle keep bark subdivision at 1 so rings stay clear of the obstacle; bark displacement follows the bark depth pattern at ring vertices, so fine cracks remain shader detail; the base height formula raises density at ground level as h0 rises; height fog is analytic and does not include scattering by volumetric light shafts or occlude the sun; the browser shots come from the software WebGL2/wasm build in headless Chromium.

- **Leaf detail at close range.** Leaves get a procedural midrib and secondary veins swept to follow the leaf outline, with vein depth relief and a normal tilt so the veins catch the sun; **Vein depth** sits in Properties. **Leaf curl**, **Cup** and **Twist** in Generation now bend every blade, with seeded size, angle and twist variance; **Leaf size**, **Density**, **Size var** and **Angle var** drive the crown. Leaves are smaller and more numerous per twig by default, and translucency and edge thinning follow the sun and sky light. Shots: `tree-closeup-*.png`, `plant-hibiscus-*.png`.
- **Bark that reads on a close trunk.** `bark_at` gives every bark type its own pattern: **Plates** (blocky slabs with vertical fissures and horizontal splits), **Vertical fissures** (long ridges with deep grooves) and **Horizontal rings** (stacked bands and fibres). Knots are raised collars with a dark sunken eye and grain swirling around them; crevices darken with the **Bark depth** control. The new **Bark pattern** buttons and **Bark depth** live in Properties and in the Generation trunk settings; a highlight ceiling keeps close bark brown in direct sun. Shots: `tree-closeup-*.png`, `jungle-scene-*.png`.
- **Sky and ground horizon.** The sky gradient is smooth from horizon to zenith, the ground darkens with distance and blends into the exact horizon sky colour with no hard band, and distant trees fade into the height fog. **Fog density**, **Fog height**, **Fog falloff** and **Fog distance** in Properties > Lighting drive the height fog. Shots: `tree-closeup-*.png`, `jungle-scene-*.png`, `forest-scene-*.png`.
- **Per-species leaf colour.** Every species has its own **Base colour**, **Hue variance** and **Translucency** palette, editable in Properties > Leaf palette and saved in scene and species files. Banana and areca read lime-green; tree fern, monstera, calathea and hibiscus sit darker and less yellow. Shots: `plant-hibiscus-*.png`, `jungle-scene-*.png`.
- **Plant fill.** **Leaf fill** scales leaf count up, leaf size down and the random leaf gap away, and the hibiscus, red ti and cane builders grow extra nodes, side shoots and twiglets with leaves when fill rises. The hibiscus stands full with no bare twig gaps; `docs/shots/quality/plant-hibiscus-light-1440x900.png` is restored beside the dark, 1440x900 and 1280x800 versions.
- **Canopy variance.** **Crown variance** gives every tree a seeded branch spread, crown width and height, leaf clump rhythm along the twigs and twig length; two trees of the same species and different seeds no longer share a crown silhouette. It is saved in the project and reached by the Fronds node in the Generation graph.

## What is in 0.21.0

![A hibiscus close-up: warm red-orange petals with a yellow throat and yellow stamens on every shoot tip, mid-green veined leaves with lighter edges on a mossy, leaf-littered soil floor](docs/shots/quality/plant-hibiscus-1440x900.png)

![A magnolia trunk and lower crown close up in the Jungle look: bark ridges, furrows, cracks and moss at the foot, veined leaves and warm light shafts through the air](docs/shots/quality/tree-closeup-light-1440x900.png)

![A monstera in the Jungle lighting shot: a warm sun shaft through the air, glossy split leaves with a dry stem, small stones and leaf litter on the soil](docs/shots/quality/lighting-jungle-light-1440x900.png)

![The full Tropical jungle scene with light shafts, layered canopy and a hazy horizon that blends into the sky](docs/shots/quality/jungle-scene-light-1440x900.png)

![The vegetation bush and its ground: grass tufts, clover, rosettes, moss, leaf litter and small stones under the Jungle sky](docs/shots/quality/vegetation-bush-light-1440x900.png)

- **Real bark material.** The bark shader (`bark_at` in `src/renderer.rs`) builds trunk bark from long plates and furrows, hairline and cross cracks, knots with a dark eye and a raised collar, dark and light blotches, pale lichen flecks and moss patches that grow thickest at the damp foot and fade up the trunk. The height becomes a relief normal and the shader tints the moss and darkens the knot eye. A floor on the bark gain keeps thin stems brown instead of black. Shots: `tree-closeup-*.png`, `jungle-scene-*.png`, `plant-banana-*.png`.
- **Per-plant variation from the seed.** The form builders now take their own trunk curve, lean, taper, spread, droop, frond count and leaf size from the plant's seed, on top of the existing variation ranges, so neighbouring palms, bananas and rosettes never share a silhouette.
- **Brighter leaves with age and canopy depth.** Form-built leaves carry a baked canopy shade from 0.50 at the foot to 1.0 at the top. The leaf shader uses it for deeper shade low in the plant and a lighter, slightly yellower young-leaf tint at the crown tips, lifts the ambient fill with the canopy, keeps a wind-independent sky fill floor so no leaf goes black, lightens the matte back face and adds the leaf-to-stem ambient occlusion at the blade root. Leaf albedo gain is 1.55. Shots: `plant-hibiscus-*.png`, `plant-monstera-*.png`, `vegetation-bush-*.png`.
- **Blooms that read as flowers.** Petals enter the leaf shader with a negative shade flag and use the bloom colour directly (the bloom tints are now linear petal colour divided by the linear leaf colour): warm red-orange petals with a yellow throat and yellow stamens, lit on the front and the back with no back-face darkening and a bright warm fill floor, so no bloom is dark or clipped. Shots: `plant-hibiscus-*.png`, `plant-red_ti-*.png`.
- **A real shadow map for sun shadows.** A shadow pass draws the visible casters into a 2048 x 2048 colour target with 16-bit packed depth (works on desktop and on the browser WebGL2 build, which cannot sample depth textures), and a nine-tap PCF lookup gives leaf shadows across the trunk, crown shadows and curved contact shadows on the soil and soft shadows under every plant. The existing **Shadow strength** and **Shadow softness** sliders drive it. Shadows are skipped in Wireframe, Transparent and Studio or when Shadow strength is 0. Shots: `lighting-golden-*.png`, `tree-closeup-*.png`, `lighting-jungle-*.png`.
- **Sun shafts that are cut by the canopy and have a warm core.** The volumetric shaft pass now tests every march sample against the shadow map (`sun_ray_open`), so air glows only where the sun reaches it: beams emerge from canopy gaps and thin under a closed crown. The beam pattern is a fan of narrow wedges around the sun direction with a slow bend, and the densest columns lift toward a warm pale core. The Light shafts, Shaft length, Shaft width and Shaft colour controls are unchanged. Shots: `lighting-jungle-*.png`, `jungle-scene-*.png`, `tree-closeup-*.png`, `browser-jungle-shafts-light-1440x900.png`.
- **Ground detail and haze.** The soil adds soft grain, moss patches, two layers of curled leaf-litter flakes, two sparse layers of small dark stones with a dome and a dark rim, and a grit normal. Ground haze mixes fully into the sky colour at that elevation, and the fog colour is converted to linear light before the grade, so the horizon keeps its colour instead of washing out. The Jungle preset has a hazy green-teal horizon and matching fog. Shots: `plant-hibiscus-*.png`, `vegetation-bush-*.png`, `lighting-jungle-*.png`, `tree-closeup-*.png`.
- **Shots and browser in step.** `docs/shots/quality/` has the new `tree-closeup-*` shot and fresh renders of the lighting shots, eight plant close-ups, `vegetation-bush-*`, `jungle-scene-*` and `snow-*` at 1440x900 and 1280x800, light and dark, plus fresh browser shots (`browser-lighting-*`, `browser-vegetation-*`, `browser-jungle-shafts-*`, `browser-snow-*`, `browser-crisp-text-*`) captured from the rebuilt `dist-web`. Docs: [`docs/LIGHTING.md`](docs/LIGHTING.md), [`docs/ROADMAP.md`](docs/ROADMAP.md).
- **Limits in 0.21.0.** The bark is a procedural shader pattern on the bark mesh, not a scanned texture, and knots are painted hashes with a relief normal, not modelled lumps, so a very close trunk still reads as a shader material. The shadow map is one fixed 2048 x 2048 map fitted to the visible frustum with nine-tap PCF: it is not ray traced, a caster outside the fitted box casts no shadow, and leaf shadow dapples blur out with distance. The ambient occlusion pass still needs a depth texture and is skipped on the browser WebGL2 build. The light shafts are a screen-angle fan of wedges cut by the shadow map, not a ray-traced volume, so their positions do not map one-to-one to a single leaf gap. Petals are still smooth-grid blooms with a painted gradient and a plain stamen column. The ground is still a flat plane with a procedural soil, the leaf pictures are still procedural images cut by alpha, and the software preview and exports keep the plain look.

## What is in 0.20.0

![A monstera close-up: bent, cupped leaves with a fold along the midrib, dark matte backs and a soft soil floor fading into the sky](docs/shots/quality/plant-monstera-1440x900.png)

![A hibiscus shrub with five-petal red-orange blooms on short stalks at the shoot tips and an open yellow stamen column](docs/shots/quality/plant-hibiscus-1440x900.png)

![Red ti: crimson leaves and small three-bloom sprays at the cane tips, with no floating flower](docs/shots/quality/plant-red_ti-1440x900.png)

![The Jungle scene with volumetric light shafts through the canopy, the ground fading into the sky at the horizon](docs/shots/quality/jungle-scene-light-1440x900.png)

![The Lighting panel with the Jungle preset: Light shafts, Shaft length, Shaft width and Shaft colour over a backlit monstera](docs/shots/quality/lighting-jungle-light-1440x900.png)

- **Hibiscus and red ti blooms as real petal geometry.** A new flower model in `src/tree/flower.rs` builds each bloom from five cupped petal grids with a slight twist, a reflexed tip and a darker throat that fades to the petal colour, with a five-sided yellow stamen column and a knobbed tip. Every bloom sits on its own short bark stalk that starts exactly at the shoot tip (hibiscus, one bloom at every shoot tip plus one at each stem crown) or the cane tip (red ti, three smaller blooms per cane), and the bloom geometry is appended into the leaf mesh at every LOD, so it exports and fades like the rest of the plant. No bloom is a leaf card and none floats off a branch end. Shots: `plant-hibiscus-1440x900.png`, `plant-red_ti-1440x900.png`, `vegetation-bush-*.png`.
- **Leaf depth.** Every leaf blade is now bent through a per-vertex displacement, and its vertex normal is the exact slope of the bent blade: a fold along the midrib, a cup across each half, a droop down the length and a curl at the tip, all turning about the midrib as the blade twists. The back face is darkened and matte (no sheen, no pale grey-green, and the light that passes through the blade keeps a back-lit underside deep green instead of black), every leaf carries its own value and hue shift, and a gentle rim glow brightens where light passes through the blade edge. The monstera close-up reads as a plant with volume instead of cut-outs. Shots: `plant-monstera-1440x900.png`, `plant-calathea-1440x900.png`, `plant-banana-1440x900.png`.
- **Ground and horizon.** The white speckle is gone from the soil: the ground texture is soft clods, mottled loam, moss and litter with a few dark root crumbs, and no pale dots or pebbles. A distance haze fades the ground into the sky gradient colour of that view direction (the same `sky_gradient` the sky pass draws), so the horizon is a soft blend into the sky colour instead of a hard line. Shots: `jungle-scene-light-1440x900.png`, `vegetation-bush-light-1440x900.png`, `plant-monstera-1440x900.png`.
- **True volumetric light shafts.** Light shafts are a real pass through the air now: a full-screen pass after the scene marches each view ray in world space through a soft sunlit beam field across the sun, up to the beam length or the ground plane, with soft edges, a near-lens fade, an exponential distance fade and interleaved-gradient-noise dither so the 16 steps never band; each pixel mixes warm sunlit air (the shaft colour) over the frame, so the beams show against dark foliage and do not blow out the pale sky. It needs no depth texture, so the desktop viewport and the browser build draw the same beams. It is off by default and on in the **Jungle** preset. The controls are **Light shafts** (strength), **Shaft length**, **Shaft width** and **Shaft colour** in the Lighting panel (desktop and browser), `--light-shafts`, `--light-shaft-length`, `--light-shaft-width`, `--light-shaft-colour` on the CLI and in the review URL, `light_shafts` / `light_shaft_length` / `light_shaft_width` / `light_shaft_colour` in MCP (camelCase too), and they are saved in `scene.json`. Shots: `lighting-jungle-light-1440x900.png`, `jungle-scene-light-1440x900.png`, `browser-jungle-shafts-light-1440x900.png`. Docs: [`docs/LIGHTING.md`](docs/LIGHTING.md).
- **Limits in 0.20.0.** The petals are smooth shaded grids with a painted colour gradient, not a scanned bloom, and the stamen column is a plain yellow five-sided column, so a flower seen dead-on still reads as a stylised hibiscus. Leaf blades bend per vertex on their ear-clipped outline, so a very close leaf edge still reads as straight segments between outline points. Red ti leaves that face the camera with their underside read dark maroon (the matte back face), so the red ti close-up is a darker plant than the leaf fronts under the crown. The light shafts are a noise field in the air and do not test against leaves, so they pass over the canopy as light veils instead of being cut into separate god rays by every gap; they read best against dark foliage and nearly vanish against the pale sky near the horizon. The ground is still a flat plane, the leaf pictures are still procedural images cut by alpha, and the small software preview and exports keep the plain look.

## What is in 0.19.0

![A monstera close-up: glossy split heart leaves with a pale midrib and side veins, bent and curled, on a soil forest floor](docs/shots/quality/plant-monstera-1440x900.png)

![A hibiscus shrub with deep green veined leaves and red-orange five-petal blooms](docs/shots/quality/plant-hibiscus-1440x900.png)

![The Lighting section with the Jungle preset and Light shafts on over a monstera, under a ray-based sky gradient with a warm horizon glow](docs/shots/quality/lighting-jungle-light-1440x900.png)

- **Leaves at close range.** Every species leaf picture is now 512x512 and drawn without the old per-pixel hash grain, so the pale speckle is gone. Each species has its own outline: monstera keeps its heart with pointed basal lobes, deeper splits that stay joined along the midrib and four fenestrations; broadleaf (hibiscus, elephant ear) gets a basal fold, a saw-toothed edge and a drawn-out tip; banana gets a wide paddle with a drawn tip, heavier cross veins and wind tears; areca and tree-fern pinnae are drawn-out lanceolate blades with lobed edges; calathea keeps its feather bands, red ti its crimson blade, clover its heart and chevron. Every blade has a pale tapering midrib with a dark groove beside it and side veins drawn into the picture (curved veins, a vein into every monstera split, parallel veins, veinlets, a fan from the base for clover), with smooth colour drift inside one leaf, darker margins, rare yellow flecks and bronze and yellow leaf accents per plant. The leaf atlas normal map builds vein relief with a gentler slope and a mid-tone cut-out, back faces are a darker matte green, and the translucency glow, sheen and gloss highlight are smaller and fade with the leaf albedo, so no face reads pale or white. Leaves bend along their length: droop, tip curl, a cupped blade, a twist toward the tip, and a normal that follows the twist and the droop slope; species-builder leaves are solid blades with real thickness. Close-ups are framed so the leaves fill the viewport. Shots: `docs/shots/quality/plant-*-1440x900.png`, `docs/shots/quality/vegetation-bush-*.png`.
- **Hibiscus blooms and a fuller banana crown.** Hibiscus carries red-orange five-petal blooms of about 8 to 11 cm (about half the leaf length) with a yellow stamen column at the stem tips and shoot tips, riding the leaf atlas with a strong red tint and the red-boosted atlas variant. Banana carries 12 to 22 fronds in two ranks with wider blades (aspect 0.48) that arch out less steeply. Red ti reads as upright canes of crimson and burgundy lance leaves; clover reads as a low carpet of heart leaflets with fan veins and a chevron. Shots: `plant-hibiscus-1440x900.png`, `plant-banana-1440x900.png`, `plant-red_ti-1440x900.png`, `plant-clover-1440x900.png`.
- **Sky, light shafts, clean jungle lighting.** The sky follows the real horizon: the uniform carries the view ray of the screen and `sky_fs` turns it into a world direction, so the horizon colour sits just above the ground line and the zenith colour fills the sky above it, with a warm glow low in the sky on the sun side. Horizon colour, sky colour, sky brightness and sun colour all change the visible sky. **Light shafts** is a new Lighting control (`Look.light_shafts`, 0 to 1; slider in the panel, `light_shafts` / `lightShafts` in MCP, `light-shafts` in the CLI and the review URL, saved in `scene.json`): off by default, on (1.0) in the **Jungle** sky preset; warm sun bands follow the light direction across ground, bark and leaves by scaling the lit colour, with a soft sun glow in the sky, and they need no depth texture so desktop and browser draw the same beams. The washed-out blur in `lighting-jungle` was a pale ground-prop boulder a hand's width from the lens (the renderer has no depth blur): the shot now runs with Rock scatter 0, grass density 0.35 and the camera on the sun side. Leaf specular now fades with the leaf albedo and the **Bush** preset uses a deeper leaf colour, so the pale speckled bush shot reads as a deep green shrub with visible midribs. Shots: `docs/shots/quality/lighting-*.png`, `vegetation-bush-*.png`, `docs/LIGHTING.md`.
- **Limits in 0.19.0.** The leaf pictures are still procedural images cut by alpha, not scanned textures. The light shafts are a shader pattern of warm bands on surfaces plus a sky glow, not a volumetric march through the canopy air. The hibiscus petals are leaf-atlas cards with the leaf outline and veins, tinted red, not a separate petal model; the banana close-up is a young plant (4 years), so the crown is smaller than a mature stand. The soil floor is still a flat plane (hill heightfields keep wire terrain). The viewport supersamples at 2x only while the doubled side fits in 2048 pixels. The Tropical jungle stand is a stylised match of the reference. The review URL is browser-only; the panel, CLI and MCP expose the same values everywhere.

## What is in 0.18.0

![A golden-hour oak with warm low sun on the bark and leaves and the Lighting section open](docs/shots/quality/lighting-golden-light-1440x900.png)

![A monstera close-up: split heart leaves on long petioles over a soil forest floor](docs/shots/quality/plant-monstera-1440x900.png)

![The tropical jungle stand: banana, areca and tree-fern canopy over monstera, calathea, red ti and clover on a soil forest floor, grid off](docs/shots/quality/jungle-scene-light-1440x900.png)

- **Leaves read as leaves.** Each tropical species carries its own procedural leaf picture with an alpha silhouette, midrib, veins and colour variation (`builtin:leaf_*`, in `src/tree/leaf_shape.rs`); the viewport renders at 2x supersampling when a side doubled fits in 2048 pixels, so leaf cutouts, silhouettes and post edges are smoothed; every leaf card gets its own small normal tilt, and the leaf shader adds a view-dependent specular sheen on top of the existing gloss and translucency. Shots: `docs/shots/quality/plant-*.png`.
- **Real plant builders.** `TreeParams.species_builder` gives each tropical species its own builder: monstera (rosette of long petioles with big split heart leaves), calathea (banded oval leaves on short stems), banana (pseudostem of sheathing petioles with a crown of arching paddle blades), areca palm (clumping ringed canes with arching fronds of paired pinnae), tree fern (fibre trunk with a crown of arching fronds), red ti (cane with crimson lance leaves), hibiscus (branching shrub with heart leaves and five-petal blooms) and clover (trifold carpet with bloom heads). Close-ups: `docs/shots/quality/plant-monstera-1440x900.png`, `plant-calathea-1440x900.png`, `plant-banana-1440x900.png`, `plant-areca_palm-1440x900.png`, `plant-tree_fern-1440x900.png`, `plant-red_ti-1440x900.png`, `plant-hibiscus-1440x900.png`, `plant-clover-1440x900.png`.
- **Soil floor, rocks and ground cover.** Flat ground in the viewport draws a procedural soil forest floor (loam, leaf litter, moss, grit, pebbles) lit and graded with the look; grass tufts carry more, wider, arching blades so they read as clumps, clover patches and rosettes sit among them, and boulders keep their noise-carved shape with an embedded base. Shots: `docs/shots/quality/vegetation-bush-*.png`.
- **Jungle scene from the reference.** The `Tropical jungle` preset grows on flat ground with an understory-heavy mix, and the `jungle-scene` shots render it at density 28 on 24 x 24 m (130 plants) with the grid off, a warm sun-from-above look, green bounce, light fog and red ti accents. Shots: `docs/shots/quality/jungle-scene-*.png`.
- **Golden hour and the review URL.** The golden-hour shot lights the tree again with the warm low sun, and the browser review URL accepts every look value (`sun-softness`, `sun-colour`, `sky-colour`, `horizon-colour`, `sky-brightness`, `ambient-colour`, `ground-bounce`, `gamma`, `shadow-softness`, `fog-colour` besides the keys it already read; colours are `r,g,b` triples). Docs: [`docs/LIGHTING.md`](docs/LIGHTING.md).
- **Limits in 0.18.0.** The soil floor is a flat plane: a hill heightfield still draws its wire terrain instead. The leaf pictures are procedural 256 x 256 images cut by alpha, not scanned textures. The viewport supersamples at 2x only while the doubled side fits in 2048 pixels; larger viewports fall back to 1x. The Tropical jungle stand is grown from Grove plant builders and is a stylised match of the reference, not a photographic one. The snow crust remains a shader and vertex lift, not a simulation. The review URL is browser-only; the panel, CLI and MCP expose the same values everywhere.

## What is in 0.17.0

![A winter oak with a thick white snow crust on its branches beside the Lighting section](docs/shots/quality/snow-winter-light-1440x900.png)

![The tropical jungle stand: palm and banana canopy over tree ferns, monstera, calathea and red ti on the heightfield grid](docs/shots/quality/jungle-scene-light-1440x900.png)

- **Lighting and look controls.** The **Lighting** section of the Generation panel (desktop and browser) has a real live control for every value: **Time of day** (drives sun, sky and ambient together), **Sky** preset (Clear, Golden hour, Overcast, Jungle, Studio, Night), **Backdrop** (Sky gradient, Studio neutral, Dark viewport), **Sun colour**, **Sun elevation**, **Sun azimuth**, **Sun intensity**, **Sun softness**, **Sky colour**, **Horizon colour**, **Sky brightness**, **Ambient intensity**, **Ambient colour**, **Ground bounce**, **Exposure**, **Contrast**, **Gamma**, **Saturation**, **Shadow strength**, **Shadow softness**, **Fog density**, **Fog height**, **Fog falloff**, **Fog distance** and **Fog colour**. The look saves with the plant or scene (`look` in `scene.json`), clamps every value and reaches the viewport shader, previews and exports. The viewport shows leaf translucency and a back-lit glow, rim light on leaf edges, soft shadows and contact shadows; the default look is a finished daylight scene. CLI `--time-of-day`, `--sky-preset`, `--backdrop`, `--sun-*`, `--sky-*`, `--horizon-colour`, `--ambient-*`, `--ground-bounce`, `--exposure`, `--contrast`, `--gamma`, `--saturation`, `--shadow-*`, `--fog-*`; MCP the same names in snake_case and camelCase; review URL `?time-of-day=18&sky-preset=golden_hour&backdrop=studio_neutral&lighting-open=1`. Proof: `tests/look.rs`, `tests/quality_batch13.rs`, `tests/browser_quality_smoke.mjs`; docs in [`docs/LIGHTING.md`](docs/LIGHTING.md); shots in [`docs/shots/quality/`](docs/shots/quality/).
- **Real snow crust.** Snow is real thickness on branches, twigs and leaf clusters: a white crust with soft noisy edges, a bright top and blue shade below, thicker on flat and windward faces, shaded by the scene sun and shadows. Evergreen plants keep dark needles and hold snow on top; deciduous trees show bare twigs. It works in the viewport, software preview, browser, glTF/GLB (its own snow primitive with `COLOR_0`), OBJ (`SnowBark`, `SnowLeaves`, `usemtl Snow`) and billboards; the snow load bend in `src/tree/snow.rs` is unchanged. Shots: `docs/shots/quality/snow-winter-*.png` and `snow-evergreen-*.png`.
- **Vegetation beauty and detail.** Four new leaf shapes (**Broad**, **Split**, **Frond**, **Palm**), per-leaf bend and cup, leaf gaps, gloss and translucency; eight new species (monstera, banana, areca palm, tree fern, calathea, red ti, hibiscus, clover) for 44 across seven groups; the **Tropical jungle** ecosystem preset; rebuilt ground cover (curved five-row grass blades with colour variation, clover patches, rosettes, lumpy grounded rocks) with **Grass density**, **Rock scatter** and **Ground colour** controls. Close-ups: `docs/shots/quality/plant-*.png`; jungle scene: `docs/shots/quality/jungle-scene-*.png`.
- **Limits in 0.17.0.** The snow crust is a vertex lift and shader crust (and CPU twin for preview, exports and billboards), not a snow simulation: it does not slide off or pile deeper over time, and the snow load bend is still the existing spring. The Forest viewport floor is the heightfield grid (the ground materials and grass/rock scatter are single-tree props). The Tropical jungle stand is grown from Grove plant builders and is stylised, not a photographic match of the reference. The review URL exposes a subset of look values; every value is in the panel, CLI and MCP. Crisp text depends on the OS scale factor; on Windows at 100%, 125% and 150% sizes are whole physical pixels.
- **Crisp UI text.** Font sizes snap to whole physical pixels at 100%, 125% and 150% scaling, dithering is off in desktop and browser, and the Output panel's long **Path** field stays inside the panel with a leading-ellipsis end. Shots: `docs/shots/quality/crisp-text-*.png`.

## What is in 0.16.0

- **Browser wind and growth bake.** The browser build runs the same Rust bake code as the desktop app and downloads the baked GLB: the single-tree GLB carries the `wind` rotation clip and the `growth` scale clip on one skin, and the forest GLB carries the `growth` clip for every tree. The root node and each clip carry `extras.grove.wind` (`seconds`, `fps`, `keys`, `bones`, `loop`) and `extras.grove.growth` (`seconds`, `lifespan`, `growth_rate`, `start_year`, `end_year`, `years_per_second`, `years`, plus `trees` on a forest). The Output panel shows the same **Wind bake (glTF)** (seconds and fps) and **Growth bake (glTF)** (seconds and yrs/s) rows in the browser as on desktop. A bake that cannot run for the row or mode, like wind on a forest, is not an error: the export log says why it was dropped (`drop wind bake: ...`, `drop growth bake: ...`). Proof: `tests/browser_wind_bake.rs` (2 tests) and the Chromium smoke `tests/browser_wind_bake_smoke.mjs`; shots in [`docs/shots/browser-wind-bake/`](docs/shots/browser-wind-bake/).
- **Instanced LOD crossfade.** Forest trees no longer pop when their LOD changes: the **LOD** section of the Forest panel has a **LOD fade** slider (0 to 0.12, default 0.12), and a tree inside the band dissolves by a screen-space noise hash between its outgoing and incoming LOD. The band sits inside the existing 12 percent hysteresis edges (fine side `[T, T + 12%]`, coarse side `[T - 12%, T]` for a switch distance `T`), so 0 restores the hard switch. A tree inside a band sends one instance to both LOD groups in the same instanced draw calls; the fade weight uses the reserved fourth slot of the 112-byte instance, so trees outside a band cost the same bytes as before. CLI `--lod-fade`, MCP `lod_fade` / `lodFade`, review URL `?lod-fade=0.12`. Proof: `tests/lod_fade.rs` (6 tests) and the Chromium smoke `tests/browser_lod_fade_smoke.mjs`; numbers in [`docs/PERFORMANCE.md`](docs/PERFORMANCE.md); shots in [`docs/shots/lod-fade/`](docs/shots/lod-fade/). Limit: the crossfade is a viewport blend; single-LOD exports and LOD set files do not carry it.
- **GPU seasonal transition.** Changing season animates smoothly instead of jumping: season buttons start a GPU blend from the old season to the new one, the **Season blend** slider (0 to 1, next to **Season** in the Generation panel) scrubs it by hand, and the viewport shader mixes leaf and bark tint, leaf drop and snow per frame from the wind uniform without rebuilding or re-uploading the mesh. CLI `--season-blend` and `--season-blend-seconds`, MCP `season_blend` / `seasonBlend` and `season_blend_seconds` / `seasonBlendSeconds`, review URL `?season-blend=0.5`; glTF and other exports always write the settled season. Proof: `tests/season_blend.rs` (5 tests, including GPU readback frames that match the expected mix and leaf-drop mask and an app test that the mesh bytes do not change) and the Chromium smoke `tests/browser_season_blend_smoke.mjs`; shots in [`docs/shots/season-blend/`](docs/shots/season-blend/). Limit: the in-viewport blend runs on the single tree; Forest mode and exported shaders settle the season, and the software preview draws the CPU mix.

## What is in 0.15.0

![The Grove window with the Materials panel Settings tab showing the Bakes group with AO and normal map on, resolution 256 px and bake progress lines](docs/shots/bakes/bakes-light-1440x900.png)

- **AO and normal map bakes.** The **Bakes** group in the Materials panel **Settings** sub-tab has **Ambient occlusion**, **Normal map**, **Resolution** (64 to 1024 px), **Strength**, a **Bake** button, progress lines and a "Nothing to bake" explanation. AO bakes per-vertex values that darken cavities and the dense crown in the viewport, software preview, billboards, glTF/GLB (`COLOR_0`, `extras.grove`) and OBJ; normal maps bake bark ridges and leaf card shape to real PNG files (`<stem>_bark_normal.png`, `<stem>_leaf_normal.png`) written next to every export, referenced by the exported materials and listed in the export report and forest atlas `atlas.json`. CLI `--bake-ao`, `--bake-normal-map`, `--bake-resolution`, `--bake-strength`; MCP `bake_ao`, `bake_normal_map`, `bake_resolution`, `bake_strength`. Proof in `tests/bakes.rs`; shots in [`docs/shots/bakes/`](docs/shots/bakes/). Limits: AO is per-vertex on generated LOD meshes, not on the shared instanced group meshes, and normal maps come from bark bumps and leaf card shape rather than the node graph.

![The Grove window with the Shader window open on a 24-kind bark graph with Mapping, Noise, Ambient Occlusion, Object Random, Height Gradient, Bump and a selected Color Ramp node whose stops show in the inspector](docs/shots/shader-depth/shader-depth-light-1440x900.png)

- **Shader depth.** Node shaders now have 24 kinds: **Mapping/UV**, **Curvature**, **Ambient occlusion** (reads the baked AO), **Object/random** per plant, **Height gradient** in metres, **Color ramp** with stops, **Add**, **Multiply**, **Power**, **Clamp**, **Separate colour**, **Combine colour** and **Bump** feeding the normal, with value, colour and normal wires. The glTF export report states which nodes export exactly and which are baked, each with its reason. The Shader canvas adds pan, zoom, box select, Shift+click multi-select, group drag, Delete selected and **Tidy layout**; graphs round-trip through scenes, species, presets and forest files. Proof in `tests/shader_depth.rs` and `tests/shaders.rs`; docs in [`docs/SHADER_GRAPH.md`](docs/SHADER_GRAPH.md); shots in [`docs/shots/shader-depth/`](docs/shots/shader-depth/). Limits: the Bump node affects previews and extras, not exported normal maps.

![The Grove window with the LOD materials group showing LOD 1 selected with its own bark and leaf colour, roughness 0.82, one leaf card and AO/normals from LOD 0](docs/shots/lod-materials/lod-materials-light-1440x900.png)

- **Per-LOD materials.** Each LOD level (0 to 3) has its own row in **Materials > Settings > LOD materials**: **Own material for this LOD**, **Bark** and **Leaf** colour, **Roughness**, **Cards** (1 to 4), billboard **Tint** and **AO/normals** source (**Own bake** or **From LOD 0**). Generation, the viewport, software preview, billboards, LOD set export (each LOD file plus `lod.json` material records) and the forest GLB carry the values, and Unity and Unreal importers keep working. CLI `--lod-bark-colour`, `--lod-leaf-colour`, `--lod-roughness`, `--lod-leaf-cards`, `--lod-billboard-tint`, `--lod-bake-source`; MCP `lod_materials` / `lodMaterials`. Proof in `tests/lod_materials.rs`; shots in [`docs/shots/lod-materials/`](docs/shots/lod-materials/). Limit: per-LOD leaf card counts on tree forms scale the leaf keep rate, so the count is approximate on dense trees.

## What is in 0.14.0

![The Grove window in Forest mode with the PAINT section on Ground and painted flowers across the stand](docs/shots/ground-paint/ground-paint-light-1440x900.png)

- **Ground cover painting with the forest brush.** The **PAINT** section of the Forest panel has a **Trees** / **Ground** target row; with **Ground** the brush keeps Add/Erase, radius, density, scale and rotation and picks a **Ground species** (Grass, Flowers, Moss, Ferns or Bushes). Add places the species along the stroke with the same soft falloff as trees, Erase thins it out deterministically, and one drag is one undo step. Strokes store in `ground_paint_strokes` in scenes, presets and `forest.json`, replay on load, draw as `ground_<kind>` viewport groups and GLB nodes, and work in the desktop app and the browser. Review URL `?mode=forest&paint-target=ground&ground-species=flowers&ground-paint-demo=1`; browser smoke `tests/browser_ground_paint_smoke.mjs`. Proof in `tests/ground_paint.rs`; docs in [`docs/PAINT.md`](docs/PAINT.md) and [`docs/GROUND.md`](docs/GROUND.md); shots in [`docs/shots/ground-paint/`](docs/shots/ground-paint/).

![The Grove window with 20,000 trees under streaming, only visible tiles built](docs/shots/streaming/streaming-light-1440x900.png)

- **Streaming large forests.** The **STREAMING** section of the Forest panel turns on a stream-tile index (32 m tiles by default, 8 to 64 m, view distance 50 to 2,000 m) and raises the forest limits to 200,000 trees over 10 km a side (100 km²). Only tiles in the camera frustum hold meshes; a camera move enters and leaves tiles and reuses the trees that stay, a paint or tree edit rebuilds only the stream tiles covering the touched 8 m paint tiles, and the status bar and panel show the live visible-tile and tree counts. The GLB and `forest.json` exports stream tile by tile into one merged model (`tile_<x>_<z>_tree_...` nodes, ground written once, atomic rename), and the CLI export uses that path when streaming is on. Review URL `?mode=forest&streaming=1&streaming-tile=32&streaming-view=80&forest-count=20000&forest-width=1200&forest-depth=1200&forest-spacing=0&forest-cluster=0&forest-seed=41`; browser smoke `tests/browser_streaming_smoke.mjs`. Proof in `tests/streaming.rs` and `tests/streaming_export.rs`; docs in [`docs/STREAMING.md`](docs/STREAMING.md); measured numbers in [`docs/PERFORMANCE.md`](docs/PERFORMANCE.md); shots in [`docs/shots/streaming/`](docs/shots/streaming/).

![The Grove window with the ecosystem timeline at year 25 of 50 and the scrub bar above the growth scrub bar](docs/shots/ecosystem-timeline/timeline-year-25-light-1440x900.png)

- **Ecosystem timeline.** The **ECOSYSTEM TIMELINE** section of the Forest panel and the viewport scrub bar run a whole stand through 1 to 120 years of growth, seed fall, spread and die-off, with **Play**, **Step**, **Reset/Year 0**, and sliders for Years, Year, Seed fall, Spread and Die-off. The yearly simulation is deterministic from the forest seed and settings, shaded trees grow slower, mature trees drop children around them, old and crowded trees die out, and tree ages drive the existing growth stage curve. `forest.json` writes a top-level `timeline` block, scenes and presets round-trip it, and the timeline works in the desktop app and the browser. Review URL `?mode=forest&timeline=1&timeline-year=25&timeline-years=50&timeline-seed-fall=0.5&timeline-spread=12&timeline-die-off=0.35`; browser smoke `tests/browser_timeline_smoke.mjs`. Proof in `tests/ecosystem_timeline.rs` and `tests/timeline_app.rs`; docs in [`docs/TIMELINE.md`](docs/TIMELINE.md); shots in [`docs/shots/ecosystem-timeline/`](docs/shots/ecosystem-timeline/).

## What is in 0.13.0

![The Grove window in Forest mode with the COMPETITION group in the Forest panel and a thinned oak stand](docs/shots/competition-over-time/competition-on-light-1440x900.png)

- **Competition over time in forests.** The **COMPETITION** group in the Forest panel has **On**, **Strength** (0 to 1), **Shading** (0 to 1) and **Die-out** (0 to 1) sliders, and the species editor has a **Shade tol.** field (0 to 1). Trees close together in the same canopy layer shade each other from the existing forest seed, ages and canopy layers: the smaller tree grows slower, dies out past its threshold and leaves more room and light to the survivors. The result is deterministic for the seed and settings and reuses the existing 8 m tile rebuild when one tree or one age changes. It reaches the viewport, software render, billboards, glTF/GLB, `forest.json` (per-tree `survival` and `shade`, `survivors` count and `competition` block) and the browser build. Off by default, so old forests look the same. CLI/MCP flags: `--competition on|off`, `--competition-strength`, `--competition-shading`, `--competition-die-out`, `--competition-tolerance`; MCP `competition`, `competition_strength`, `competition_shading`, `competition_die_out`, `competition_tolerance`. Review URL `?mode=forest&competition=1&competition-strength=0.85&competition-shading=0.9&competition-die-out=0.2&forest-count=24&forest-width=26&forest-depth=26&forest-spacing=0.55&forest-age=45&forest-seed=41`. Proof in `tests/competition.rs`; browser smoke in `tests/browser_competition_smoke.mjs`; docs in [`docs/COMPETITION.md`](docs/COMPETITION.md); shots in [`docs/shots/competition-over-time/`](docs/shots/competition-over-time/).

![The Grove window in Forest mode with the SOIL & WATER group in the Forest panel, the field preview and a shallower stand](docs/shots/soil-water/soil-preview-light-1440x900.png)

- **Soil and water fields under the forest.** The **SOIL & WATER** group in the Forest panel turns on a soil depth, soil quality and water table field from a seeded procedural field (its own **Seed** and **Scale**) or three greyscale image maps, with sliders for every range, map path fields and a small **Preview** map (Depth, Quality or Water) that reuses the Ground cover density drawing. Shallow (under 0.25 m), poor or dry (water table over 0.6 m) ground slows growth, lowers final height, thins whole leaf clusters and stops trees past 0.08 m depth or 2.5 m water table; deep rich wet ground stays full. Off by default, so old forests look the same. `forest.json` writes a root `soil` block and per-tree `depth`, `quality`, `water_table`, `growth_speed`, `height_factor`, `leaf_density` and `stopped`; scenes, presets and forest files round-trip the settings. Per-tree LOD meshes, the software preview, billboards and glTF/GLB carry the scaled, leaf-thinned geometry, roots still follow the terrain, and the instanced viewport shows the lower height and narrower crown. CLI/MCP flags: `--soil on|off`, `--soil-seed`, `--soil-scale`, `--soil-depth-min/max`, `--soil-quality-min/max`, `--soil-water-min/max`, `--soil-depth-map`, `--soil-quality-map`, `--soil-water-map`; MCP `soil`, `soil_seed`, `soil_scale`, `soil_depth_min/max`, `soil_quality_min/max`, `soil_water_min/max`, `soil_depth_map`, `soil_quality_map`, `soil_water_map`. Review URL `?mode=forest&soil=1&soil-seed=41&soil-scale=18&soil-depth-min=0.08&soil-depth-max=1.8&soil-quality-min=0.2&soil-quality-max=0.9&soil-water-min=0.35&soil-water-max=2.2&soil-preview=quality&forest-count=10&forest-width=20&forest-depth=20&forest-age=42&forest-seed=41`. Proof in `tests/soil_water.rs`; browser smoke in `tests/browser_soil_water_smoke.mjs`; docs in [`docs/SOIL_WATER.md`](docs/SOIL_WATER.md); shots in [`docs/shots/soil-water/`](docs/shots/soil-water/).

![The Grove window with the Snow row in the Generation panel and a snow-loaded winter oak](docs/shots/snow-load/snow-on-light-1440x900.png)

- **Snow load.** The **Snow** row in the Generation panel sits under **Season** with an **On** switch and a **Load** slider (0 to 1, default 0.6). Snow gathers on upward-facing branches and leaf cards and bends them down proportional to the weight, the season's snow amount times the load; upward-facing leaf cards sag extra, heavy snow droops the crown and thins the outer leaf clusters, and the trunk base and roots stay fixed. The weight is 0 in summer and at season Amount 0, and the load is off by default, so old plants look the same. It reaches the viewport, software preview, billboards, glTF/GLB (bent geometry, `snow` material, `extras.grove.snow_weight`) and OBJ (`# grove_snow_weight` comment and `usemtl Snow`); scenes and presets round-trip the setting. CLI/MCP flags: `--snow on|off`, `--snow-load`; MCP `snow`, `snow_load`. Review URL `?preset=oak&season=winter&season-amount=1&snow=1&snow-load=0.8`. Proof in `tests/snow_load.rs`; browser smoke in `tests/browser_snow_smoke.mjs`; docs in [`docs/SNOW_LOAD.md`](docs/SNOW_LOAD.md); shots in [`docs/shots/snow-load/`](docs/shots/snow-load/).

![The Grove window with the Habit section in Properties and the oak clipped into a topiary ball on a bare stem](docs/shots/procedural-forces/habit-ball-dark-1440x900.png)

- **More procedural forces: gravity droop, wind-swept lean and clipped habit forms.** The **Habit** section in **Properties** sets **Gravity droop** (0 to 1, outer branches and leaves hang down), **Wind sweep** (0 to 1), **Wind dir** (0 to 360 degrees) and a **Clip form**: **None**, **Pollard**, **Hedge**, **Ball**, **Cone** or **Cube**, with **Cut height** / **Hedge height** / **Stem height** (0.6 to 12 m) and **Half width** / **Clip radius** (0.3 to 6 m). Pollard cuts the trunk and regrows a dense head, the hedge clips the plant into a leafy box, and the topiary shapes clip the crown into a ball, cone or cube on a bare stem. `TreeParams.habit` is skipped when empty, round-trips in scene, species and preset files, and the shaped mesh reaches the viewport, software render, billboard bake, glTF/GLB, OBJ/MTL and forest meshes. Each edit is one undo step. `set_param` keys are `habit_gravity_droop`, `habit_wind_sweep`, `habit_wind_direction`, `habit_clip`, `habit_clip_height` and `habit_clip_radius` with `habit.droop`, `force.wind` and `habit.clip` style aliases. Review URLs (`?species-library=oak&habit-clip=ball&habit-height=1.2&habit-radius=1.4`), `render_ui --habit-...` and `render_procedural_forces` open a habit state. Proof in `tests/procedural_forces.rs`; browser smoke in `tests/browser_forces_smoke.mjs`; docs in [`docs/PROCEDURAL_FORCES.md`](docs/PROCEDURAL_FORCES.md); shots in [`docs/shots/procedural-forces/`](docs/shots/procedural-forces/).

![The Grove window with the Leaf mesh editor open on a drawn star leaf with the Veined texture applied to the oak, the built-in shapes atlas, texture swatches and two saved library shapes](docs/shots/leaf-mesh-editor/leaf-editor-drawn-dark-1440x900.png)

- **Leaf mesh editor: draw or pick a leaf outline and texture.** Open it from **Window > Leaf mesh editor** or the **Leaf mesh editor…** button in the **Leaf** page **Shape** header. Draw a closed outline in **Point**, **Curve**, **Lasso** or **Edit** mode on a 316 px canvas, start from any of the eight built-in shapes in the atlas, and pick **Species**, **Classic leaf**, **Veined**, **Gold** or **Frost** for the leaf texture. The editor reads out points, triangles per leaf and leaf area; **Apply to species** builds the real leaf mesh from the outline on the current plant as one undo step (with **Remove custom leaf** and redo), and **Save to library** keeps shapes in `grove_leaves/` on the desktop or browser storage in the web build. `TreeParams.custom_leaf` and the picked texture save in scene and species files and reach the viewport, software render, billboard bake, glTF/GLB, OBJ/MTL and the leaf atlas. Review URLs (`?window=leaf-editor&leaf-drawn=star&leaf-texture=veined&leaf-apply=1`), `render_ui --leaf-editor ...` and `render_leaf_mesh_editor` open a leaf editor state. Proof in `tests/leaf_mesh_editor.rs`; browser smoke in `tests/browser_leaf_mesh_smoke.mjs`; docs in [`docs/LEAF_MESH_EDITOR.md`](docs/LEAF_MESH_EDITOR.md); shots in [`docs/shots/leaf-mesh-editor/`](docs/shots/leaf-mesh-editor/).

![The Grove window with the Branch editor open on a moved and scaled branch of the oak, with the move and scale sliders and the Undo and Redo buttons](docs/shots/branch-overrides/branch-editor-dark-1440x900.png)

- **Branch editor: hand-placed branch and leaf overrides.** In **Properties > Branch editor**, press **Branch tool** and click any generated branch or leaf cluster in the viewport. **Hide branch** / **Hide leaves** removes it, **Move X/Y/Z** shifts it up to 3 m per axis, **Scale** goes from 0.25x to 3x, and **Leaf mesh** swaps a cluster's species leaf for a real leaf mesh of another shape (or back). A moved branch carries its whole subtree and its leaves; a leaf cluster edit reaches only that cluster's leaves. **Reset override** and **Clear all** drop edits, every action is one undo step with redo, and the trunk and main stems stay unpickable. Overrides save in scene, species and preset files and in `forest.json`, and are respected by the viewport, software render, billboard bake, glTF/GLB, OBJ and the forest. Review URLs (`?branch-tool=1&branch-pick=branch:2&branch-offset=0.7,0.35,0.15&branch-scale=1.3`) and `render_ui --branch-tool ...` open a branch editor state. Proof in `tests/branch_overrides.rs`; browser smoke in `tests/browser_branch_overrides_smoke.mjs`; docs in [`docs/BRANCH_EDITOR.md`](docs/BRANCH_EDITOR.md); shots in [`docs/shots/branch-overrides/`](docs/shots/branch-overrides/).

![The Grove window with the Species browser open, the Palm family filter and the Windmill Palm preview](docs/shots/species-library/species-browser-palms-dark-1440x900.png)

- **Species library to 36 plants.** The built-in library now holds 36 species across seven groups: 16 trees, 2 palms, 5 shrubs, 3 climbers, 4 grasses, 4 ground plants and 2 flowers. New trees are **English Elm, Sweet Chestnut, Norway Spruce, Silver Fir, European Larch, Atlas Cedar, Lawson Cypress, Olive and Magnolia**; new palms are **Coconut Palm and Windmill Palm**; new shrubs are **Common Juniper and Boxwood**; climbers are **Ivy, Bramble and Honeysuckle**; grasses and ground plants are **Reeds, Bamboo, Marram grass, Bluebell and Wood sorrel**; and the new flower is **Thistle**. A new `climber` plant form twines up a support and trails out at the top, and palms, shrubs, climbers and flowers can build every leaf as a real leaf mesh. Two new leaf shapes join the atlas: **Lance** and **Sawtooth**. The Species browser has search, a family dropdown, group filter buttons, real software thumbnails for every species and a live preview. Proof in `tests/library.rs` and the browser smoke in `tests/browser_species_smoke.mjs`; docs in [`docs/SPECIES.md`](docs/SPECIES.md); shots in [`docs/shots/species-library/`](docs/shots/species-library/).

## What is in 0.12.0

- **Multi-species ecosystem presets.** Pick one of five built-in presets (**Oak woodland**, **Hedgerow**, **Birch stand**, **Meadow edge**, **Conifer slope**) in the Forest panel, press **Load**, and the whole stand grows at once: several species with shares, canopy, understory, shrub and ground layers, clustering, exclusions and a site fit on light, slope and moisture. Edit the mix or the site fit and press **Save** to keep a named preset in `grove_ecosystems/`; the same seed gives the same forest. The preset, ecosystem settings and per-species light and layer save in scenes, presets and `forest.json` and reach exports. CLI `grove ecosystem list|save|build`, MCP `list_ecosystems`, `save_ecosystem`, `build_ecosystem`. Docs in [`docs/ECOSYSTEMS.md`](docs/ECOSYSTEMS.md); shots in [`docs/shots/ecosystems/`](docs/shots/ecosystems/).
- **Live growth and site conditions.** The **Live growth** window holds **Age**, **Max age**, **Growth rate**, **Light**, **Moisture**, **Nutrients**, **Temperature** and **Slope limit**. While a slider moves the viewport previews the result at once (**Live preview**); release settles a rebuild (**Settled rebuild**). The growth scrub row at the bottom of the viewport has **Play growth**, **Pause growth** and **Step** and walks seed to old age on the timeline; **Age spread** gives a forest mixed ages. Proof tests in `tests/live_growth.rs`; shots in [`docs/shots/live-growth/`](docs/shots/live-growth/).
- **Incremental updates for every former full-rebuild case.** Layout, variation, growth multiplier, LOD, billboard, sculpt, material and season changes reuse stored generator output where they can. A wholesale change runs one full pass and says **Full pass (wholesale change)** in the status bar. A 500-tree test fails if the incremental path is slower than a full rebuild by more than 20 percent; numbers in [`docs/PERFORMANCE.md`](docs/PERFORMANCE.md), docs in [`docs/INCREMENTAL.md`](docs/INCREMENTAL.md).
- **Browser Individuals survive a reload.** Captured individuals store in IndexedDB with a localStorage mirror and fallback. After a page reload you can list, open, rename, delete and place them back, and import or export the whole library as one file. Local-first, no account. Docs in [`docs/INDIVIDUALS.md`](docs/INDIVIDUALS.md).

## What is in 0.11.0

- **Captured individuals gallery.** Capture the single plant or a selected forest tree into a named Individuals library with a real-generator software thumbnail. Open, edit, rename, delete or place an entry back into a forest; files are versioned JSON in `grove_individuals/`. CLI `grove individual save|list|open`, `--individual-capture N`, MCP `save_individual`, `list_individuals`, `open_individual`, `rename_individual`, `delete_individual`; the browser keeps entries in IndexedDB with a localStorage fallback so they survive a reload. Docs in [`docs/INDIVIDUALS.md`](docs/INDIVIDUALS.md).
- **Selective forest editing.** Pick trees with click, Shift+click or Shift+drag, then regrow with a new seed, swap species, set an age override or delete only those trees. Edits rebuild the 8 m tiles that hold them and report the count; undo and redo work per action; selection and actions save in scenes, presets, forest files and `forest.json`, and exports match the viewport. CLI `grove forest regrow|swap|delete|age|select`, MCP `select_trees`, `regrow_trees`, `swap_trees`, `delete_trees`, `age_trees`. Docs in [`docs/SELECTION.md`](docs/SELECTION.md).
- **Dynamic environment updates.** Moving, adding or removing a root or branch obstacle, or editing terrain, sun, temperature, slope limit or an ecosystem field, refreshes only the trees whose result changes; far trees keep their exact mesh bytes. The status bar and Forest panel show the rebuilt count and a **Full rebuild** button forces a clean pass. Docs in [`docs/DYNAMIC_ENVIRONMENT.md`](docs/DYNAMIC_ENVIRONMENT.md).
- **Incremental growth updates.** Age, max age, growth rate, stage, blend and site growth speed refresh without regenerating trees whose resolved stage and blend stay the same; a three-tree age change in a 500-tree forest runs under 100 ms. Full-rebuild cases are named in the panel hover text and docs. Docs in [`docs/INCREMENTAL.md`](docs/INCREMENTAL.md); measured numbers in [`docs/PERFORMANCE.md`](docs/PERFORMANCE.md).
- **Rough edges.** Foxglove and wild garlic petal colours reach glTF/GLB `COLOR_0` and OBJ vertex colours plus MTL; batch `species` jobs accept a species library id; the variation tab lists the shipped presets from `examples/variations/` and the built-in Woodland mix.

## What is in 0.10.0

- **Species library and plant families.** A **Species** browser with search, family filters, thumbnails from the real generator and a live preview, holding fourteen built-in plants: seven trees, three shrubs, three grasses and ground plants and one flower. New plant forms `shrub`, `ground` and `flower` build in the viewport, the headless render, glTF/GLB/OBJ exports and the browser build. See [`README.md`](#species-library-and-plant-families) and the screenshots in [`docs/shots/library/`](docs/shots/library/).
- **Genetic variation and named presets.** Variation amount, crown spread, leaf colour and mutation sit beside the seed. Named presets save, load, edit and delete, and forests and the instanced viewport show four real shape and colour variants per species and LOD. See the screenshots in [`docs/shots/variation-presets/`](docs/shots/variation-presets/).
- **Sculpting on trunks and branches.** Push/Pull, Smooth, Pinch and Inflate brushes with radius, strength, falloff, symmetry and mirror. A brush ring follows the cursor, each drag is one undo step, and dabs save in the scene and reach the viewport, the render, the exports and the browser build. See the screenshots in [`docs/shots/sculpt/`](docs/shots/sculpt/).
- **Command line batch mode.** `grove batch <manifest.json>` builds and exports species, scenes and populations with no window, in parallel, with progress lines, a summary and errors that name each failed job. See the samples in `examples/batch/` and the transcript in [`docs/shots/batch/`](docs/shots/batch/).

## What is in 0.9.0

- **Mature English oak look.** The built-in **Oak** preset is a lush, realistic mature English oak: five branch levels, about 18,500 small oak leaves on real 3D leaf meshes with the **Oak** leaf shape (a lobed outline with a midrib fold), about 14 m tall and 14 m wide at full size. Leaves carry baked canopy shade (darker inside the crown, lighter at the tips) and small colour and size variation, bark carries colour and roughness variation with ridge relief and a soft ground shadow, and the renderer adds leaf translucency and subsurface light for the canopy. Node graphs, zones, curves, wind and exports go up to five branch levels. See the screenshots in [`docs/shots/oak/`](docs/shots/oak/).
- **Ground props.** Grass tufts and rocks sit around the base of every tree. The **Props** checkbox on the Roots row turns them on or off; the **Ground props** controls in the Generation panel set the grass species (**Meadow**, **Fescue**, **Bent**, **Sedge**), count, radius and height and the rock species (**Limestone**, **Sandstone**, **Granite**, **Slate**), count, radius and size, with one seed. Props save in the scene, draw in the desktop viewport and the browser, and export in the headless render and in OBJ (`GroundGrass`, `GroundRocks`) and glTF/GLB (`ground_grass`, `ground_rocks`, with `COLOR_0` variation). See [`docs/GROUND.md`](docs/GROUND.md) and the screenshots in [`docs/shots/oak/`](docs/shots/oak/).
- **Adaptive growth with temperature and soil.** Growth speed for an age now also reads the air **Temperature** (15 °C neutral, -30 to 45 °C) and the soil type at the tree's place (soil, sand, rock, snow): cold and heat slow growth, sand, rock and snow slow it more than soil, and forest trees read the surface under each tree. The **Temperature** row sits in the Environment section; CLI takes `--env-temperature`, MCP takes `env_temperature`. See [`docs/GROWTH.md`](docs/GROWTH.md).
- **Age spread row fix.** In Forest mode the Growth row has an **Age spread** checkbox on its own line and, when it is on, an **Ages** line with **Youngest age** and **Oldest age** fields that read in full at 1440x900 and 1280x800.
- **Growth window previews in the browser.** The Growth window in the browser build draws the five stage previews and the 0 to max age strip with the software preview again, so the previews and clicking an age work there as on the desktop.
- **Growth bake in forest glTF/GLB.** The growth bake now works for forests as well: one `growth` animation, one skin and joint set per tree, and each tree grows along its own age and seed, with the per-tree year range in `extras.grove.growth.trees`. Wind bake stays on the single-tree export only. See [`docs/GROWTH.md`](docs/GROWTH.md).

## What is in 0.8.0

- **Visual system: three token tiers, type scale and primitives.** `src/ui/tokens.rs` owns every colour, radius, border, spacing step, shadow and motion curve in three tiers: Tier 1 core scales (13-step neutral and status ramps), Tier 2 semantic roles (surface, ink, border, focus, status, density) and Tier 3 component tokens (one block per primitive). `src/ui/typography.rs` is a ten-role scale on Source Sans 3, Inter with tabular digits and Source Code Pro. `src/ui/kit/` builds every primitive from Tier 3 only: text and numeric inputs, select, combobox, checkbox, radio, switch, slider with value box, colour and gradient fields, segmented controls, tab bars, tables and property grids, split panes, drawers, flying panels, badges, pills, tooltips, toasts, dialogs, confirm dialogs, menus, empty and loading states, each with default, hover, active, focus, disabled, error, empty and loading states over the Dense and Comfortable scales. Tab reaches every control with a visible focus ring, arrows move inside lists and sliders, Enter or Space activates, Escape closes overlays, and modals trap focus and return it to the opener. The real panels, studio tab bars, menus, shader window and export panel use the kit. **Window → Workbench** shows every primitive in the active theme and density in sixteen collapsible sections, each with one uniform gallery grid and one cell size, using only the Full Spectrum tokens, and **Window → Settings** opens the live Settings screen in the reference project-settings layout: a slim "Grove Settings" title bar with **Reset to defaults**, a fixed narrow sidebar (Appearance, Colour, Shape, Spacing, Components), a search field, collapsible category sections with label-left and control-right rows, and the live component preview in its own section below. Every category fits at 1280x800 and 1440x900 at 100 % and 125 % type, and only the right pane scrolls. Colours, density, spacing, shape and component variants change the real interface and are saved. See [`docs/THEME.md`](docs/THEME.md), [`docs/SETTINGS-UI.md`](docs/SETTINGS-UI.md), the audit in [`docs/AUDIT.md`](docs/AUDIT.md) and the screenshots in [`docs/shots/settings-layout/`](docs/shots/settings-layout/) and [`docs/shots/visual-system/`](docs/shots/visual-system/).
- **Shared design system (`opencodepers-ui`).** The `opencodepers-ui` crate, pinned at git tag `v0.2.0` (commit `f01f0e1`), stays the source of the GROVE accent identity and the installed kit theme; Grove's token system feeds it and draws the primitives itself. The SpeedTree Modeler layout, two toolbar rows, panel positions, custom icons and hand-drawn panel chrome stay Grove's own. See [`docs/DESIGN_SYSTEM.md`](docs/DESIGN_SYSTEM.md) and the screenshots in [`docs/shots/ds-wiring/`](docs/shots/ds-wiring/).
- **Light and dark themes.** The whole interface switches between light and dark.
- **Theme switch in the top bar.** Change the theme from the top bar.
- **Saved theme choice.** Grove remembers the chosen theme between runs and starts in dark.

## What Grove does today

- **Mature English oak look.** The built-in **Oak** preset grows a lush, realistic mature English oak: five branch levels, about 18,500 small oak leaves on real 3D leaf meshes with the **Oak** leaf shape, about 14 m tall with a 14 m wide dense crown at full size. Leaves carry baked canopy shade (darker inside the crown, lighter at the tips) and small colour and size variation, bark carries colour and roughness variation with ridge relief and a soft ground shadow, and the renderer adds leaf translucency and subsurface light for the canopy. Node graphs, zones, curves, wind and exports go up to five branch levels. See the screenshots in [`docs/shots/oak/`](docs/shots/oak/).
- **Ground props.** Grass tufts and rocks sit around the base of every tree. The **Props** checkbox on the Roots row turns them on or off; the **Ground props** controls in the Generation panel set the grass species (**Meadow**, **Fescue**, **Bent**, **Sedge**), count, radius and height and the rock species (**Limestone**, **Sandstone**, **Granite**, **Slate**), count, radius and size, with one seed. Props save in the scene, draw in the desktop viewport and the browser, and export in the headless render and in OBJ (`GroundGrass`, `GroundRocks`) and glTF/GLB (`ground_grass`, `ground_rocks`, with `COLOR_0` variation). See [`docs/GROUND.md`](docs/GROUND.md) and the screenshots in [`docs/shots/oak/`](docs/shots/oak/).
- **Large-forest performance: instancing, incremental rebuilds and LOD hysteresis.** The forest view draws every copy of a species at one LOD from one instance buffer with one instanced draw call per material part. The instance data holds each tree's transform, tint and wind phase (ground origin and seed), and the vertex shader bends every tree in the wind from one small uniform; a 495-tree forest of one oak species costs 5 draw calls. Changing one species entry, the variation seed or a paint stroke rebuilds only the affected trees, using the 8 m tile map; the status bar shows the tree count, draw calls and trees rebuilt. LODs switch by distance with a 12 percent hysteresis band, so a camera that moves back and forth across a switch distance does not flicker, and the billboard takes over at the far distance. Inside that band trees crossfade between their outgoing and incoming LOD with a pixel dissolve: the **LOD fade** slider in the Forest panel sets the band width from 0 (hard switch) to 0.12 of the switch distance, 0.12 by default. Proof tests are in `tests/forest_perf.rs` and `tests/lod_fade.rs`; measured before and after in [`docs/PERFORMANCE.md`](docs/PERFORMANCE.md); screenshots in [`docs/shots/forest-perf/`](docs/shots/forest-perf/).
- **Procedural roots.** Plants grow a tap root, lateral roots and branching fine roots under the trunk. The **Roots** section of the Generation panel has **On** / **Off**, **Levels**, **Spread**, **Depth**, **Spread angle**, **Length ratio** and **Ground depth**, a ground obstacle list with **Add** / **Remove** (centre, radius, height) and **Tap root**, **Lateral roots** and **Fine roots** tabs, each with **Count**, **Angle**, **Taper**, **Spread** and **Depth**; roots off keeps the classic plant. Trees and bushes grow the full system, grass tufts and ferns grow a small fibrous mat and the palm grows a shallow spread. Roots follow the ground (deep near the centre, shallow at the rim), fade to thin tips, bend around the obstacle list and stop at the ground plane depth, use the bark material, wind and seasonal colour, and export in OBJ and glTF/GLB as their own `Roots` / `roots` node with bark material. Settings save in scenes, species, presets and forest files; CLI (`--roots`, `--root-levels`, `--root-spread`, `--root-depth`, `--root-obstacle` and the generator flags) and MCP take the same fields. Docs in [`docs/ROOTS.md`](docs/ROOTS.md). See screenshots in [`docs/shots/roots/`](docs/shots/roots/).
- **Environment-aware growth.** Trees react to terrain, light and obstacles. A heightmap image or procedural terrain (`Flat`, `Procedural`, `Image`) gives elevation, slope and a surface type (`Soil`, `Rock`, `Sand`, `Snow`): steep slopes slow growth and stop it past **Slope limit**, roots follow the terrain surface and snow shortens the season. A sun direction (**Sun azimuth**, **Sun height**) and a sky visibility test against the plant's own tubes stretch shaded branches and thin low dark ones, scaled by **Light response strength**. The root obstacle list also bends the trunk and branches with the same push-away rule (**Branch obstacles**). Every setting sits in the **Environment** section of the Generation panel, saves in scenes, species, presets and forest files and exports in `forest.json`; CLI (`--environment`, `--env-*`) and MCP take the same fields. Old scenes load neutral. The **Temperature** row in the section sets the air temperature (-30 to 45 °C, 15 °C neutral) and the terrain's surface type under the tree sets its soil, and with the environment on the slope, sun, temperature and soil at the tree's place scale how fast it grows for its age, so two trees of the same age look different. Docs in [`docs/ENVIRONMENT.md`](docs/ENVIRONMENT.md). See screenshots in [`docs/shots/environment/`](docs/shots/environment/).
- **Ecosystems and natural distribution.** Five built-in multi-species **ecosystem presets** (**Oak woodland**, **Hedgerow**, **Birch stand**, **Meadow edge**, **Conifer slope**) build a whole layered stand from shares, canopy/understory/shrub/ground layers, clustering, exclusions and a light, slope and moisture site fit; edit and save them as `grove_ecosystems/*.ecosystem.json`, or use `grove ecosystem list|save|build` and the MCP ecosystem tools. Forest mode also places trees by an **elevation band**, a **slope limit**, a **moisture map**, **exclusion areas** (circles and rectangles) and a **distribution mask** image, combined into a density map that the cluster and spacing rules read. Every species entry has its own elevation, slope and moisture ranges, so a mixed forest sorts species onto the ground; a **competition** spacing floor thins crowded trees and every tree gets a canopy layer (emergent, canopy, understory, ground) from its height. The **ECOSYSTEM** section of the Forest panel edits every field and the **Ground cover** window draws the density map and the layer dots. CLI (`--eco`, `--eco-*`), MCP (`eco_*`), forest files and `forest.json` carry every field. Docs in [`docs/ECOSYSTEMS.md`](docs/ECOSYSTEMS.md). See screenshots in [`docs/shots/ecosystems/`](docs/shots/ecosystems/).
- **Eight plant presets.** Oak, pine, birch, palm, bush, grass tuft, fern and dead tree. Each is a full set of parameters with its own bark and leaf color. Click one, then keep editing.
- **A generator, not a modeler.** Zones for the trunk, each branch level and the leaves. Numbers for height, radius, taper, curve and lean; branch count, angle, length, taper, spacing and children; leaf density, size and aspect; the sides and segments of the tubes.
- **Editable node graph.** Tiles for the trunk, each branch level, the fronds and the leaf mesh, with links the generator reads. Add, delete, link and cut nodes. The tree follows at once.
- **Curves.** A bend curve and a taper curve on the trunk, and a taper curve and a bend curve for each branch level. Any number of points.
- **Forces.** Bend, twist and gravity, each with its own strength and a curve that weights it from the root to the crown.
- **Pruning and knots.** Remove branches that grow below a height or from wood that is too thin, and leave a stub where a pruned branch was.
- **Resolution and levels of detail.** 1 to 4 LODs from one tree, with the screen height where each level takes over, and a triangle count for each level.
- **Stronger wind.** Wind has two gust terms: a pulse gust and a **travelling gust**, a slow waveset that rolls over the ground at **Gust speed** along the wind with a sharp envelope and a wavelength of **Gust length**, so a crest reaches forest trees one after another and each bends as it arrives. Every zone row in the Generation panel (Trunk, Branches 1 to 5, Leaves) has its own **Sway**, **Flutter** and **Phase** response; a zero sway keeps the zone still. The same maths runs in the viewport, the software preview, the forest view, the billboard bake, the baked wind clip, `src/wind_shader.rs`, the Unity shader, the Unreal material and `engine/wind_samples.json`. Wind samples carry UV4 (sway response, flutter response); CLI takes `--gust-strength`, `--gust-length`, `--gust-speed` and `--wind-zone zone:sway:flutter:phase`; MCP takes `gust_strength`, `gust_length`, `gust_speed` and `wind_zones`. Docs in [`docs/WIND.md`](docs/WIND.md); screenshots in [`docs/shots/wind-gusts/`](docs/shots/wind-gusts/).
- **Materials.** Bark, frond and leaf rows with a color, a tiling and an image slot. A leaf atlas, cutouts, a back material, leaf meshes, displacements and rules. A **Surface** group adds leaf translucency, subsurface look, bark bump, bark wetness and seeded per-plant colour variation, shared by the viewport, preview, billboards and exports.
- **A wgpu viewport.** Lit, unlit, wireframe, normals and alpha cutout modes, a ground grid, ambient occlusion, a collision proxy and seasonal leaf colour, density and snow.
- **Undo and redo.** Scene edits, zone edits, graph edits and paint strokes.
- **Species and presets.** Save a plant once as a named species file and load it in the app, the CLI, MCP or Forest mode. The species list shows the eight built-in presets and your saved species together. Three example species are in `examples/species/`. Scenes save the whole plant as JSON.
- **Mixed forests.** Forest mode builds from a list of species, each with its own share, scale range, LOD cap, billboard switch and colour tint. Density, a spacing floor, cluster strength and cluster size shape the stand, and position jitter, rotation, scale and tilt add natural variation from the forest seed. The Forest panel lists each species with its share and compact add, remove and edit controls. Forest export writes `forest.glb`, `forest.obj` and a companion `forest.json`, with the species in every tree node name. CLI and MCP take a forest file or repeated `--forest-species`, and both `render` commands draw a forest headless. See screenshots in `docs/shots/forest-species/`.
- **Variation.** One species makes many individual plants. A species holds a variation seed and a small range for trunk height, trunk radius, branch angle, branch count, foliage size, lean and twist. Use **Previous** and **Next** in the Variation panel to step through individuals, or **Row of 4** to see four side by side. The seed mode is **Fixed seed** or **Random per plant**. Forest mode applies the same ranges per tree and stays reproducible from the forest seed. CLI and MCP take `--variation-seed`, `--individual`, `--seed-mode` and the forest options.
- **Reusable presets.** Save a plant, a forest or a whole project under a name and load it again with its materials, leaf settings, seeds and camera. One versioned JSON format holds all three kinds and embeds every species it needs, so it works on another machine; old species files and old plant presets still load. The compact Preset library sits at the top of the Generation panel, with built-in examples first and saved presets below; save, load, rename, delete and Reset all work there without covering Materials. Browser builds show the built-in and in-tab saved presets, and Save downloads the preset file. Screenshots are in `docs/shots/presets/`.
- **Texture atlas baker.** Forest mode bakes every bark texture into one bark atlas and every leaf texture into one leaf atlas. Tiles pack with padding that repeats the edge pixels, so mipmaps do not bleed between tiles. Every tree's UVs move into its tile, and the baked forest writes one `bark` material and one `leaves` material with the two atlas images, `atlas.json` and `forest.json`. Press **Bake atlas** in the Output panel to bake the current forest with progress lines and a Forest atlas window, run `grove atlas forest.json --out folder`, or add `--atlas on` to a forest `export`. The plain export is unchanged when you do not bake. See screenshots in `docs/shots/atlas/`.
- **Seasons.** Give a tree, a species or a forest a season. Spring, Summer, Autumn and Winter each set leaf colour tints, leaf density, bark tint and a snow amount; Winter drops most leaves and adds snow to upward-facing leaf cards and branches. A per-season colour override lets an oak and a maple differ in autumn. The **Season** row at the top of the Generation panel has Spring, Summer, Autumn and Winter, an **Amount** slider from 0 (the previous season) to 1 (the selected season) and a **Season window** that shows the same tree in all four seasons side by side with the real renderer. The viewport, glTF/GLB, OBJ/MTL, billboards and browser build show the same season, and season fields save in species, presets, scenes and `forest.json`. CLI: `grove render --season autumn --season-amount 0.7`; docs in [`docs/SEASONS.md`](docs/SEASONS.md). See screenshots in `docs/shots/seasons/`.
- **GPU wind and growth bake.** The single-tree viewport bends through the same instanced GPU wind shader and uniform as the forest, so it is not re-posed on the CPU or re-uploaded each frame; `tests/wind_channels.rs` holds the GPU pose to the CPU reference in `src/wind.rs` within 0.1 mm. Instanced forest groups bake per-tree shape variation (height and width scale, twist, lean and branch-spread lump) into their instance data, keeping one shared mesh and draw call per material part. **Growth bake (glTF)** in the Output panel, `grove export --growth-bake on --growth-seconds N [--growth-years-per-second N]` and MCP `growth_bake` / `growth_seconds` / `growth_years_per_second` add a `growth` clip that grows the skeleton from birth along the age curve (fast when young, slow when old) and the branch order (leaf-bearing bones open later, timing shifted by the seed) beside the `wind` clip in one GLB. Each second of the clip is N years; the default spreads the whole life over the clip, the clip ends at the plant's age when it has one (else the lifespan), and the Output row shows a `Year 0 → N yr` readout. Forest glTF/GLB export bakes growth too: one `growth` animation, one skin and joint set per tree, and each tree follows its own age and seed, with the per-tree year range in `extras.grove.growth.trees`; wind bake stays on the single-tree export only. Docs in [`docs/GROWTH.md`](docs/GROWTH.md). See screenshots in [`docs/shots/growth-bake/`](docs/shots/growth-bake/).
- **Browser wind and growth bake.** The browser build shares the **Wind bake (glTF)** and **Growth bake (glTF)** rows with desktop and runs the same bake code, then downloads the GLB with the `wind` and `growth` clips on one skin, the forest `growth` clip, and the `extras.grove` wind and growth blocks. A bake that cannot run on that row or mode, like wind on a forest or either bake on OBJ, is dropped with its reason in the export log. See [`docs/GROWTH.md`](docs/GROWTH.md) and the screenshots in [`docs/shots/browser-wind-bake/`](docs/shots/browser-wind-bake/).
- **Growth stages and age.** Each species has a lifespan (**Max age**, default 400 years) and a growth rate. Type an **Age** in years (for example 150) or drag its slider and the tree moves smoothly through Seedling, Sapling, Young, Mature and Old on a curve that is fast when young and slow when old; the caption names the stage and its age range. Seedling, Sapling, Young, Mature and Old change the real generator inputs: trunk height and girth, branch levels, angles, taper, branch count and length, leaf size and density, crown spread and the root flare. Old grows a thicker trunk with a stronger root flare, fewer larger branches and sparse foliage; Mature is the unchanged reference. The **Growth** row in the Generation panel has the five stages, a **Blend** slider to the next older stage, the **Age** field and slider, **Max age** and **Rate**, and in Forest mode an **Age spread** checkbox on its own line with an **Ages** line holding **Youngest age** and **Oldest age** fields to give each tree its own age from the forest seed; the **Stage spread** slider still works when no age is set. The **Growth window** shows the same species at all five stages side by side with the real renderer (the software preview in the browser build) and an age strip from 0 to max age; a bar at the bottom of the viewport scrubs the age in years. Age, lifespan, growth rate and age spread save in species, presets, scenes, forest files and `forest.json`; `forest.json` and GLB node names (`tree_0001_oak_age150`) carry each tree's age. With an environment or ecosystem on, slope, sun, shade, moisture, crowding, air temperature (**Temperature** field, 15 °C neutral) and the soil type at the place (soil, sand, rock, snow) scale each tree's growth speed for the same age. CLI: `--age`, `--max-age`, `--growth-rate`, `--age-spread`; MCP `age`, `max_age`, `growth_rate`, `age_spread`. Docs in [`docs/GROWTH.md`](docs/GROWTH.md). See screenshots in `docs/shots/growth/` and `docs/shots/age/`.
- **Vegetation painting.** In Forest mode a soft-edge brush places and removes trees on the ground. **Add** and **Erase** modes, radius, density, scale, rotation and a species picker; the brush ring shows the radius and the soft edge. One drag is one stroke and one undo step. Strokes save in scenes, presets, forest files and `forest.json`, replay on load, and only touch the 8 m tiles under the brush. Docs in [`docs/PAINT.md`](docs/PAINT.md). See screenshots in `docs/shots/paint/`.
- **Ground ecosystems.** A ground layer under a forest grows grasses, flowers, moss, ferns and bushes from a saved seed and saved species settings. **Density**, **Height**, **Colour** variation, **Patches** and **Clearings** sit in the **Ground** row of the Generation panel; the same seed and settings give the same ground every time. The layer saves in scenes, presets, forest files and `forest.json`, and the forest GLB carries one ground node, mesh and material per kind with colour variation. CLI and MCP take `--ground`, `--ground-seed`, `--ground-density`, `--ground-height`, `--ground-color`, `--ground-patches` and `--ground-clearings`. Docs in [`docs/GROUND.md`](docs/GROUND.md). See screenshots in [`docs/shots/ground/`](docs/shots/ground/).
- **Advanced bark and leaf materials.** The **Surface** group in the Materials Settings sub-tab sets **Leaf translucency**, **Subsurface**, **Bark bump**, **Bark wetness**, **Plant variation** and **Variation seed**. The viewport, the software preview, the billboards, the glTF/GLB exports (tinted colours plus an `extras.grove` block), the OBJ/MTL exports and the forest GLB all read the same values. CLI and MCP take `--leaf-translucency`, `--subsurface`, `--bark-bump`, `--bark-wetness`, `--material-variation` and `--material-seed`. Docs in [`docs/MATERIALS.md`](docs/MATERIALS.md). See screenshots in [`docs/shots/materials/`](docs/shots/materials/).
- **Exports.** OBJ with MTL, glTF or GLB, a LOD set with a `lod.json` manifest, a billboard, wind samples, a collision proxy and a baked forest atlas.
- **Engine support.** A Unity URP shader and an Unreal 5 material that bend the tree with the wind data inside the mesh.

## Visual system

Every colour, radius, border, spacing step and motion curve in Grove comes from
three token tiers in `src/ui/tokens.rs`:

- **Tier 1 — core scales.** A 13-step neutral ramp and five status ramps
  (accent, success, warning, danger, info) with `R0` to `R1000` steps, plus
  radii, border widths, the 4 px spacing scale, z-layers, motion and
  elevation. Raw colour values exist only here; `tests/tokens.rs` fails if a
  widget module hard-codes a colour.
- **Tier 2 — semantic tokens.** Surface, ink, border, focus, status and
  density roles, derived from Tier 1 and never named after a widget. Every
  ink-on-surface pair meets WCAG AA contrast in both light and dark.
- **Tier 3 — component tokens.** One block per primitive (button, input,
  select, menu, tab, table, toast, dialog, tooltip and the rest), derived from
  Tier 2.

Ten type roles sit on three faces: Source Sans 3 for the interface, Inter
with tabular digits for numbers and tables, Source Code Pro for paths and raw
code. **Dense** (22 px controls) and **Comfortable** are runtime density
scales; light and dark are a runtime theme switch. The primitive library in
`src/ui/kit/` implements every control, overlay and layout piece with all of
its states and keyboard rules, and the panels use it. Full details are in
[`docs/THEME.md`](docs/THEME.md).

The specimen view (**Window → Workbench**) shows every primitive in every
state, light and dark, dense and comfortable, with token names beside each
group. **Window → Settings** opens the Workbench as the real Settings screen:
theme, density, accent and status colours, radius, border weight, spacing and
the button, toggle, tag and panel header styles change the live interface at
once and are saved to the platform config file on desktop and to
`localStorage` in the browser; each row and the header have Reset, and the
Workbench button in the header opens the specimen gallery. Details are in
[`docs/SETTINGS-UI.md`](docs/SETTINGS-UI.md). The visual audit with the defects found and fixed is in
[`docs/AUDIT.md`](docs/AUDIT.md).

![The Workbench specimen view in light theme at 1280x800](docs/shots/visual-system/workbench-light-1280x800.png)

![The Grove editor window in dark theme at 1280x800](docs/shots/visual-system/window-dark-1280x800.png)

![The Grove editor window in light theme at 1440x900](docs/shots/visual-system/window-light-1440x900.png)

![The Grove editor window in dark theme at 1440x900](docs/shots/visual-system/window-dark-1440x900.png)

## Build and run on Windows

### What you need

- Windows 10 or 11, 64-bit.
- The stable Rust toolchain, version 1.85 or newer. The crate uses edition 2024.
- The MSVC linker: install the Visual Studio Build Tools and select **Desktop development with C++**.
- A graphics driver with Vulkan or DirectX 12. wgpu uses one of them.

Grove has no other system dependency.
The leaf image and the shaders are inside the repository. The interface fonts come bundled in the `opencodepers-ui` dependency.

### Commands

```bat
rustup default stable-msvc
cargo run --release
```

The first build takes several minutes.
Later builds are fast.

To build and then start the program yourself:

```bat
cargo build --release
target\release\grove.exe
```

The window opens at 1440 by 880 pixels and can shrink to 1000 by 620.

### Checks

```bat
cargo fmt --check
cargo test --all-targets
```

The tests build a headless wgpu device, so they need a graphics driver but no window.
The interface tests use `egui_kittest` and click real widgets at 1600x900 and at 1280x720.

### Helper programs

The `tools/` folder holds small programs that make the documentation images and the measurements.
Each one is a separate binary:

```bat
cargo run --release --bin render_ui -- light docs/images/readme/hero.png --size 1600x900
cargo run --release --bin measure 1600 900
cargo run --release --bin bench_wind
```

`render_presets`, `render_forms`, `render_lods`, `render_growth`, `render_billboard`, `render_gpu`, `render_wind`, `render_seasons`, `render_stages`, `render_age`, `render_paint`, `render_ground`, `render_materials`, `render_ds_wiring`, `wind_samples`, `make_examples` and `bench_incremental` work the same way.
`render_ui` and `render_presets` draw the app without a window.

## Interface tour

Grove follows the SpeedTree Modeler layout: Generation and Properties on the left, the scene in the middle, Materials and Output on the right, and the Timeline at the bottom.
All three splits can be dragged.

### Generation and Properties

![The Generation panel with the node graph, and the Properties panel below it](docs/images/readme/generation-properties.png)

**Generation** starts with the zone list: the trunk, each branch level and the leaves, with **New**, **Duplicate** and **Delete**.
Below it is the node graph. Each tile is real: delete the fronds and the leaves stop, delete the leaf mesh and the leaf triangles stop, and the trunk is refused with a reason. **+ Add** adds a branch level, fronds or a leaf mesh. **Actions** holds delete, cut link, tidy, fit, undo and redo. The gear opens the settings of the selected tile. Drag from an output port to an input port to link two tiles. Click a link and press Delete to cut it. Drag empty canvas to pan and use the wheel to zoom. Tile places are saved in the scene.

**Properties** holds the **Actions** row (Global properties…, Export…, New…, Open…, Randomize), then the block for the selected zone, then forces, pruning, resolution, the seed, the curves, the segments, the billboard and the wind wizard.

### Viewport and toolbar

![The toolbar rows, the viewport with its overlays, and the status strip](docs/images/readme/viewport-toolbar.png)

The toolbar has five groups: **Mode** (Generator, Node, Freehand), **Edit** (Add, Visibility, Season, LOD), **Scene** (Scene Objects, Wind, Light), **View** (Render, Show, Gizmo, Zoom) and **Post** (AO, Collision, Shade).

Orbit with the left mouse button, pan with the right or middle button, and zoom with the wheel.

Four overlays sit on the viewport: the polygon box at the top left with the real counts of the current mesh, the axis gizmo at the top right, the crop marks marked `High` and `Low`, and the status strip with the thread count, the build time, the draw time and the camera distance.

### Materials and Output

![The Materials page with its maps, and the Output log below it](docs/images/readme/materials-output.png)

**Materials** has a tab bar for Materials, Material Sets, Meshes, Masks, Displacements and Rules.
On the Materials page you pick or add a material, see the preview, and edit its color, tiling and map slot.
The 4x4 atlas grid picks the leaf cell, or **Whole** uses the whole image.
The renderer, the OBJ writer and the glTF writer read the same material table, so the export matches the viewport.

**Output** is the app's own log.
Type the export folder, then run a row: **OBJ**, **glTF**, **LOD set**, **Billboard**, **Wind samples** or **Collision**.
**Export all** runs every row in order on a worker thread.
The log takes **Clear** and **Copy**.

### Timeline

![The Timeline below the viewport, with the Wind panel open](docs/images/readme/timeline.png)

The Timeline plays the wind clip.
The transport has start, previous frame, play or pause, next frame, end and loop.
Drag the track to scrub. The curve shows the gust shape over the loop, from the same wind function as the viewport.
**Current**, **End** and **Playback FPS** set the clock. **Wind strength** changes the wind at once, and **Growth speed** runs the growth preview while the clip plays.
**Wind panel…** opens the full wind controls.

## Curves

![The curve editors in the Properties panel](docs/images/readme/curves.png)

- The **bend curve** shapes the trunk over its height, from 0 at the root to 1 at the top. Set **Bend** in degrees and **Shape** beside it, or edit the curve directly.
- The **taper curve** sets the trunk radius over its height, from the base radius to the top fraction.
- Each branch level has its own **taper curve** and **bend curve**, from the base of a branch to its tip.
- Click the graph to add a point, drag a point to move it, and right-click a middle point to remove it.
- The arrow keys nudge the selected point by 0.02. Hold Shift for 0.1.
- **Reset curve**, **Reset taper** and **Reset straight** put a curve back to its default.

## Forces, pruning and knots

![The Forces section and the Pruning and Knots controls](docs/images/readme/forces.png)

Each force has a switch, a strength and a curve by height, which weights the force from the root to the crown.

| Force | Strength | What it does |
| --- | --- | --- |
| Bend | -4 to 4 m, plus a direction from 0 to 360 degrees | Leans the whole tree. |
| Twist | -90 to 90 degrees | Turns the tree around its own axis, more towards the top. |
| Gravity | -90 to 90 degrees | Droops every branch. The triangle count does not change. |

**Pruning** removes growth that a real pruned tree would not have.

| Control | Range | What it does |
| --- | --- | --- |
| Prune growth | on or off | Turns the two limits below on. |
| Below height | 0 to 20 m | Removes branches that start below this height. |
| Under radius | 0 to 0.5 m | Removes branches that grow from wood thinner than this. |
| Knots | on or off | Leaves a stub where a pruned branch was. |
| Knot size | 0.02 to 0.6 m | Sets the length of that stub. |

![The Pruning, Knots and Resolution sections](docs/images/readme/pruning-knots.png)

**Habit** sits between **Forces** and **Pruning** in **Properties**. **Gravity droop** (0 to 1) lowers the outer crown and leaves the centre and trunk. **Wind sweep** (0 to 1) leans the trunk and flags the crown in the **Wind dir** direction (0 to 360 degrees). **Clip form** cuts the plant into **Pollard** (a cut trunk with a regrown head), **Hedge** (a leafy box) or a topiary **Ball**, **Cone** or **Cube** on a bare stem; the height row (0.6 to 12 m) and radius row (0.3 to 6 m) change their labels to match the form. The controls shape the generated mesh, so every output follows. Details and measurements are in [`docs/PROCEDURAL_FORCES.md`](docs/PROCEDURAL_FORCES.md); shots in [`docs/shots/procedural-forces/`](docs/shots/procedural-forces/).

## Resolution and levels of detail

Every tree is built into 1 to 4 levels of detail.
All levels come from the same generated structure, so they are reductions of one tree, not different trees.
LOD0 is the full tree.

| Control | Range | What it does |
| --- | --- | --- |
| LOD count | 1 to 4 | How many levels the tree is built into. |
| LOD 1 at | 0 to 1 | Screen height where LOD1 takes over. |
| LOD 2 at | 0 to 1 | Screen height where LOD2 takes over. |
| LOD 3 at | 0 to 1 | Screen height where LOD3 takes over. |

The section also prints the numbers of the last build: the triangle count of the whole tree and the time it took, in milliseconds.
In Forest mode, trees inside a LOD switch band crossfade between the two levels instead of switching hard; **LOD fade** in the Forest panel sets the band width from 0 to 0.12 of the switch distance (0 switches hard, 0.12 is the default).
The default oak is 246,846 triangles and the default pine is 38,062 triangles at LOD0.

**Billboard** has **Planes** (1 to 3) and **Casts a shadow**.
The billboard is the last level of the export: Grove bakes the full tree into one image (or a 4- or 8-view atlas) and builds crossed quads that use it, so the last level is a few triangles.
In the Output panel, **Billboard views** (1, 4 or 8) and **Atlas** (512, 1024 or 2048 px height) set the bake. One view is the default and writes the same single image as before. Four or eight views pack the tree from 90 or 45 degree steps into a row-major atlas and write the angles into `lod.json` and the GLB extras; the generated engine scripts contain the nearest-view lookup.

## Wind

The wind moves the tree without changing its shape.
The motion is a pure function of the tree, the settings and the time, so the same time always gives the same pose.

| Control | Range | What it does |
| --- | --- | --- |
| Strength | 0 to 1 | How far the tree moves. 0 gives the still tree. |
| Direction | 0 to 360 degrees | The direction on the ground. 0 is +X. |
| Speed | 0.05 to 3 | How fast the sway runs. |
| Gust frequency | 0.1 to 3 | How quickly the gusts come and go. |
| Gust strength | 0 to 1 | How far the gusts rise above the steady wind. |
| Trunk sway | 0 to 2 | Scales the trunk lean only. |
| Leaf flutter | 0 to 2 | Scales the leaf card flutter only. |
| Pause wind | button | Holds the clock where it is. |

The trunk leans as one piece, each branch sways about its own pivot with its own phase, and leaf cards move most and flutter.

The export bakes the wind into the mesh as data, so the tree also moves inside an engine.
Every vertex carries four weights in three extra UV sets:

| glTF attribute | Holds | Scale |
| --- | --- | --- |
| `TEXCOORD_1` | sway, phase | 0 to 1, and 0 to 2π radians |
| `TEXCOORD_2` | pivot.x, pivot.z | metres, model space |
| `TEXCOORD_3` | pivot.y, trunk | metres, and 0 to 1 |

All values are float32 and none is quantized, so keep mesh compression off on import.

### What the engine side must set

The app and the engine shader must use the same seven numbers.
Copy them from the Wind panel:

| In the app | In Unity and Unreal |
| --- | --- |
| Strength | Wind Strength / `GroveStrength` |
| Speed | Wind Speed / `GroveSpeed` |
| Direction, in degrees | Wind Direction / `GroveDirection`, as a unit vector |
| Gust strength | Gust Amount / `GroveGustAmount` |
| Gust frequency | Gust Scale / `GroveGustScale` |
| Trunk sway | Trunk Sway / `GroveTrunkStrength` |
| Leaf flutter | Leaf Flutter / `GroveFlutterStrength` |

Two things cannot match exactly:

- **Time.** The app's clock starts at 0 when the app starts. `_Time.y` and the Unreal `Time` node start at level load. To compare one frame, pass the app time in place of `_Time` or the Time node.
- **Pause.** A GPU shader cannot pause. Feed the time from a parameter and stop adding to it, or set the strength to 0.

The travel constants are fixed at the same values on both sides: 0.55 m of tip travel, 0.07 m of leaf flutter, 0.03 m of trunk lean and 0.12 m of arc dip at strength 1.
The test `cargo test --test wind_channels` checks the shader maths against [`engine/wind_samples.json`](engine/wind_samples.json) to 1 mm.

## Presets and example scenes

The Presets list shows the eight built-in presets:

| Preset | Form | Shape |
| --- | --- | --- |
| Oak | Tree | Mature English oak: short thick trunk, wide dense crown of small oak leaves (about 14 m tall at full size). |
| Pine | Tree | Tall narrow spire, short branches near the top. |
| Birch | Tree | Two slim pale trunks with a light, airy crown. |
| Palm | Palm | A bare ringed trunk with a crown of long drooping fronds. |
| Bush | Bush | A low clump of many stems with clustered foliage and no single trunk. |
| Grass tuft | Grass | Many thin curved blades from one point, light enough to scatter by the hundred. |
| Fern | Fern | Arching fronds with small leaflets rising from one root point. |
| Dead tree | Tree | Bare crooked limbs, no leaves. |

The palm, bush, grass tuft and fern use their own plant builders. Zones, branches, pruning and knots hide for them in Properties and the Generation panel, while the shape controls, LODs, billboards, wind bake and export still work. The form screenshots are in [`docs/shots/forms/`](docs/shots/forms/).

A built-in plant preset sets the shape and the two colors. The seed still varies each result: **Randomize** or **Dice** grows a new version of the same shape.
**Reset to preset** in the Properties panel puts the selected built-in or loaded library preset back.

`examples/` holds two ready scenes: [`oak_scene.json`](examples/oak_scene.json) and [`pine_scene.json`](examples/pine_scene.json).
Open one with **Open…** in the Properties panel or with **File**.

**Preset library** at the top of the Generation panel saves a plant, a forest or a project as one reusable `.preset.json` file and loads it back with its materials, leaf settings, seeds and camera. Built-in examples sit at the top of the list and saved presets below; rename and delete work on saved rows. A loaded preset can be reset from the Properties panel, and **Load preset file…** opens old species files and old plant presets too.
The CLI and MCP also read and write the same presets: `grove preset save out.preset.json --kind forest ...`, `grove preset list`, and `--preset-file out.preset.json` for `new`, `export` and `render`.

## Seasons

![The same oak in Spring, Summer, Autumn and Winter, drawn by the real renderer](docs/shots/seasons/season-comparison.png)

Open the **Season** row at the top of the Generation panel, or the Season menu in the toolbar, and pick Spring, Summer, Autumn or Winter. The **Amount** slider blends from the previous season (0) to the selected one (1). **Season window** shows the same tree in all four seasons side by side, drawn by the real wgpu viewport pipeline; the window in the app also shows the selected season and blend.

Season colours multiply the base leaf and bark colours; leaf density multiplies the base leaf density; Winter snow lands on upward-facing leaf cards and branches. Per-season `season_colors` overrides let species differ (an oak and a maple in autumn). The season carries through to the viewport, software render, billboards, glTF/GLB (a `snow` material and snowy primitives when snow is present) and OBJ/MTL (`Snow` material). Species, scene, preset and forest files keep the season and palette, and a forest species can override them.

Under the Season row, the **Snow** row turns snow load on and sets how much of the season's snow becomes weight on the geometry (**Load**, 0 to 1). Snow bends branches and leaf cards down, heavy snow droops the crown and thins the outer leaves, and the weight is 0 in summer and at Amount 0. Details are in [`docs/SNOW_LOAD.md`](docs/SNOW_LOAD.md).

```sh
grove render tree.json --season autumn --season-amount 0.7 --out oak.png
grove export tree.json --format glb --season winter --out oak_winter.glb
```

Season looks, the blend, overrides, file fields and parity between desktop, CLI, exports and the browser are in [`docs/SEASONS.md`](docs/SEASONS.md) and [`docs/PARITY.md`](docs/PARITY.md). Screenshots at 1440x900 and 1280x800 are in [`docs/shots/seasons/`](docs/shots/seasons/).

## Growth stages and age

![An oak at 150 years of a 400 year life, with the Growth window open on the age preview strip and the Age field and slider in the Growth row](docs/shots/age/age-growth-dark-1440x900.png)

Each species has a lifespan (**Max age**, default 400 years) and a growth rate (default 1). Type an **Age** such as 150 in the **Growth** row of the Generation panel or drag its slider: the tree moves smoothly through Seedling, Sapling, Young, Mature and Old on an age curve that is fast when young and slow when old, and the caption shows the stage name and its age range. The **Growth window** shows the five stages side by side and an age strip from 0 to max age; the bar at the bottom of the viewport scrubs the age in years. Pick a stage button or the **Blend** slider as before; both write the age of that stage and blend.

In Forest mode **Age spread** gives each tree an age from the forest seed between **Youngest age** and **Oldest age**, so a stand has saplings next to old trees; `forest.json` and GLB node names (`tree_0001_oak_age150`) carry each tree's age. With the Environment section or the Ecosystem layer on, slope, sun exposure, shade from larger neighbours, soil moisture and crowding scale each tree's growth speed for the same age, so two trees of the same age on different ground look different. With both off the speed is 1 and old forests do not move.

![The same oak at Seedling, Sapling, Young, Mature and Old, drawn by the real renderer](docs/shots/growth/growth-comparison.png)

A stage changes the generator itself: trunk height and base radius, taper and root flare, branch levels, split angles, branch count and length, crown spread, and leaf card size and count. Old gets a thicker trunk with a stronger root flare, fewer but larger branches and sparse foliage. Mature is the unchanged output, so existing plants do not move. Stages, ages and ages spread travel through the viewport, software render, billboards, LODs, atlases, glTF/GLB, OBJ and forest exports, and per-tree and per-species ages and stages save in species, scenes, presets, forest files and `forest.json`.

```sh
grove render tree.json --age 150 --out oak_150.png
grove export tree.json --format glb --age 320 --max-age 500 --out oak_320.glb
grove new --preset oak --age-spread 20,350 --forest --out mixed_ages.json
grove export tree.json --format glb --growth-bake on --growth-seconds 5 --growth-years-per-second 80 --out oak_grow.glb
```

Age, the curve, Adaptive growth, forest Age spread, file fields and parity between desktop, CLI, exports and the browser are in [`docs/GROWTH.md`](docs/GROWTH.md) and [`docs/PARITY.md`](docs/PARITY.md). Screenshots at 1440x900 and 1280x800 in light and dark are in [`docs/shots/age/`](docs/shots/age/) and [`docs/shots/growth/`](docs/shots/growth/).

## The mature English oak

![The Grove window at 1440x900 in dark theme with the mature English oak, ground props around its base and the Ground props controls in the Generation panel](docs/shots/oak/oak-dark-1440x900.png)

![The Grove window at 1440x900 in light theme with the mature English oak, ground props and the Ground props controls](docs/shots/oak/oak-light-1440x900.png)

![The Grove window at 1280x800 in dark theme with the mature English oak, ground props and the Ground props controls](docs/shots/oak/oak-dark-1280x800.png)

![The Grove window at 1280x800 in light theme with the mature English oak, ground props and the Ground props controls](docs/shots/oak/oak-light-1280x800.png)

![The mature English oak with grass tufts and rocks from the headless render](docs/shots/oak/oak-render-1440x900.png)

The built-in **Oak** preset at its default settings is a mature English oak: 13.8 m tall with a 13.9 m wide dense crown, five branch levels, 246,846 triangles and 262,118 vertices at LOD0, and about 18,500 small oak leaves on real 3D leaf meshes with the **Oak** leaf shape. Twigs and leaves reach the crown edge. Each leaf carries a baked canopy shade (brighter at the crown edge, darker inside) and small colour and size variation, the bark carries colour and roughness variation with ridge relief, the renderer adds leaf translucency and subsurface light, and the ground shadow is soft.

The headless render (`grove render`), the glTF/GLB and OBJ exports and the browser build draw the same look. Node graphs, zones, curves, wind and exports go up to five branch levels.

The browser build:

![The Grove browser app at 1440x900 in dark theme with the mature English oak and ground props](docs/shots/oak/oak-browser-dark-1440x900.png)

![The Grove browser app at 1440x900 in light theme with the mature English oak and ground props](docs/shots/oak/oak-browser-light-1440x900.png)

![The Grove browser app at 1280x800 in dark theme with the mature English oak and ground props](docs/shots/oak/oak-browser-dark-1280x800.png)

![The Grove browser app at 1280x800 in light theme with the mature English oak and ground props](docs/shots/oak/oak-browser-light-1280x800.png)

## Ground props

Around a single tree, Grove scatters grass tufts and rocks on the ground at the trunk base. **Props** on the Roots row opens the **Ground props** controls in the Generation panel.

| Control | What it does |
| --- | --- |
| **Ground props** | **On** / **Off** turns the props on or off; **Settings** hides the controls without turning the props off |
| Grass species | **Meadow grass** (default), **Tall fescue**, **Bent grass** or **Wood sedge** |
| Rock species | **Limestone** (default), **Sandstone**, **Granite** or **Slate** |
| Seed | One scatter seed, 0 to 999,999, default 7: the same seed and settings give the same ground |
| Grass tufts, Grass radius, Grass height | Tuft count (0 to 400, default 260), patch radius (default 5.6 m) and tuft height (default 0.50 m) |
| Rocks, Rock radius, Rock size | Rock count (0 to 60, default 18), scatter radius (default 5.8 m) and base size (default 0.62 m) |

The default scene grows 260 meadow grass tufts and 18 limestone rocks around the tree base. The props save in the scene (`ground_props`), show in the desktop viewport and the browser build, are drawn by the headless render and app previews, and export in glTF/GLB (`ground_grass` and `ground_rocks` nodes with `COLOR_0` colours) and OBJ (`GroundGrass` and `GroundRocks` materials). Details are in [`docs/GROUND.md`](docs/GROUND.md), proof tests in `tests/ground_props.rs`, and screenshots in [`docs/shots/oak/`](docs/shots/oak/).

## Vegetation painting

![The Paint section of the Forest panel, with the brush ring on the ground at 1280x800](docs/shots/paint/paint-1280x800.png)

In Forest mode, open the **PAINT** section at the top of the Forest panel and press **Paint**. A primary drag on the viewport ground paints trees with a soft-edge brush; right drag or middle drag pans the camera. **Add** places trees of the picked species, with its own **Radius**, **Density**, **Scale** and **Rotation**. **Erase** removes trees under the brush, thinning out toward the rim because pressure falls from 1 at the centre to 0 at the edge. The species picker lists the current tree or every entry in a mixed forest. The brush ring and its inner soft-edge ring are drawn on the ground under the pointer.

Every drag is one stroke and one undo step: **Undo** / **Redo** in the Paint section or the normal Undo / Redo keys. Strokes are saved in scenes, presets, forest files and `forest.json`, and opening the file again replays the strokes to the same painted forest. Painting works on an 8 m tile map: a stroke only reads and writes the tiles under the brush, keeps the built meshes of trees on untouched tiles, and builds only the new trees. `forest.json` also carries the full forest block, so the exported file can be loaded again as a forest file. The viewport and file replay are shared by the desktop and browser builds.

```sh
grove export --species oak --forest-file painted.json --format glb --out forest.glb
grove render --species oak --forest-file painted.json --out painted.png
```

Brush controls, the falloff formula, tile updates, file fields and parity between desktop, CLI, exports and the browser are in [`docs/PAINT.md`](docs/PAINT.md) and [`docs/PARITY.md`](docs/PARITY.md). Screenshots at 1440x900 and 1280x800 are in [`docs/shots/paint/`](docs/shots/paint/).

## Ground ecosystems

![The Ground row of the Generation panel and a forest with ground cover at 1280x800](docs/shots/ground/ground-1280x800.png)

In Forest mode the **COMPETITION** group in the Forest panel turns competition over time on and off. **Strength** sets how strongly shade slows the smaller tree, **Shading** sets how strongly same-layer neighbours shade each other and **Die-out** sets the shade a tree can take before it dies; **1** turns die-out off. The species editor's **Shade tol.** field raises or lowers a species' threshold. Close same-layer trees compete from the forest seed and ages, the smaller one stays smaller or dies, and survivors have more room. `forest.json` writes `survival` and `shade` for every scatter tree, including the trees that died. Details and measurements are in [`docs/COMPETITION.md`](docs/COMPETITION.md); shots in [`docs/shots/competition-over-time/`](docs/shots/competition-over-time/).

In Forest mode the **SOIL & WATER** group in the Forest panel sits under Competition. **On** turns on a soil depth, soil quality and water table field from the seeded procedural field (**Seed**, **Scale**) or three greyscale image maps (**Depth map**, **Quality map**, **Water map**; black is the minimum, white the maximum, and for water black is the shallowest, wettest table). **Depth min/max** (0.25 to 3 m), **Quality min/max** (0 to 1) and **Water min/max** (0 to 5 m below ground) set the ranges. **Preview** switches the small heat map between Depth, Quality and Water; red is 0 and green is 1, and for Water green is a shallow, wet table. Shallow, poor or dry ground slows growth, keeps the tree shorter and thinner, and stops it on the worst ground. Details are in [`docs/SOIL_WATER.md`](docs/SOIL_WATER.md); shots in [`docs/shots/soil-water/`](docs/shots/soil-water/).

In Forest mode the **Ground** row in the Generation panel grows a ground layer under the trees: grasses, flowers, moss, ferns and bushes. Press **On** or **Off**, type a **Seed**, and set **Density**, **Height**, **Colour** variation, **Patches** and **Clearings**. Every kind has its own share, seed, size and base colour in the forest block's `ground_layer.species` list, and the same seed and settings always give the same ground. The layer sits on the flat or heightfield forest ground and saves in scenes, presets, forest files and `forest.json`.

The forest GLB carries the ground in the same file with one node, mesh and material per kind (`ground_grass`, `ground_flowers`, `ground_moss`, `ground_ferns`, `ground_bushes`) and `COLOR_0` colour variation. Both the normal and shared-mesh routes and the browser export include it. The viewport draws each kind in its own colour and the desktop and browser builds share the generator.

```sh
grove new --preset oak --forest --ground on --ground-seed 321 --out wood.json
grove export --species oak --forest-file wood.json --format glb --out forest.glb
grove render --species oak --forest-file wood.json --out wood.png
```

Ground settings, species fields, CLI and MCP flags and parity between desktop, CLI, exports and the browser are in [`docs/GROUND.md`](docs/GROUND.md) and [`docs/PARITY.md`](docs/PARITY.md). Screenshots at 1440x900 and 1280x800 are in [`docs/shots/ground/`](docs/shots/ground/).

## Advanced bark and leaf materials

![The Materials Surface controls and the shaded tree at 1280x800](docs/shots/materials/materials-1280x800.png)

Open **Materials**, the **Settings** sub-tab and the **Surface** group. **Leaf translucency** lets light pass through the leaves, **Subsurface** sets their subsurface look, **Bark bump** draws ridge relief, **Bark wetness** darkens the bark with a cool sheen, and **Plant variation** with **Variation seed** adds a small seeded colour shift to the bark and leaves. The same seed and amount always give the same colours, and old scenes load with the neutral defaults.

The values save with the scene materials and reach every output: the wgpu viewport, the software preview from `grove render`, the billboard bake, the single-tree glTF/GLB, the forest GLB and the OBJ/MTL pair. glTF materials carry an `extras.grove` block with `leafTranslucency`, `subsurface`, `barkBump`, `barkWetness`, `materialVariation` and `materialSeed`; bark wetness also lowers the bark roughness. OBJ materials write the tinted `Kd` colours plus `# grove_` lines. The desktop and browser builds share the renderer, preview and exporters.

```sh
grove new --species examples/species/meadow_oak.species.json \
  --leaf-translucency 0.6 --subsurface 0.4 \
  --bark-bump 0.5 --bark-wetness 0.3 \
  --material-variation 0.4 --material-seed 2718 --out oak.json
grove export oak.json --format glb --out oak.glb
grove render oak.json --out oak.png
```

Surface controls, export fields, CLI and MCP flags and parity between desktop, CLI, exports and the browser are in [`docs/MATERIALS.md`](docs/MATERIALS.md) and [`docs/PARITY.md`](docs/PARITY.md). Screenshots at 1440x900 and 1280x800 are in [`docs/shots/materials/`](docs/shots/materials/).

## Node shader system

![The Shader window with the bark node graph and the live viewport preview at 1280x800](docs/shots/shaders/shaders-1280x800.png)

Open **Materials**, the **Shader** sub-tab and pick **Bark**, **Leaf** or **Snow**. The **Shader** window is a node canvas: add nodes from the palette (**Colour**, **Texture**, **Noise**, **Gradient**, **Mix**, **Fresnel**, **Translucency**, **Normal**, **Roughness**, **Snow**), drag nodes to move them, and drag a wire from an output socket to a matching input socket on another node. The selected node's values are under the canvas, and Delete removes the selected wire or node. Every edit updates the viewport live, and the billboards bake again from the new graph.

Graphs save with the scene, species, preset and forest files. glTF export is exact when **Base Colour** comes straight from a **Colour** node and **Roughness** from a constant **Roughness** node. Every other reachable node is baked to a sensible base colour and roughness and listed as a drop with its reason: in `extras.grove.shader` on the glTF material, in `# grove_shader` lines in the OBJ material library, and in the export report shown in the Shader sub-tab, the Shader window, the CLI output, the Output log and the browser export log. Nothing is dropped silently.

```sh
grove new --preset oak --shader-preset bark --shader-colour 0.7,0.3,0.2 \
  --shader-roughness 0.4 --shader-noise 0.5 --out oak.json
grove export oak.json --format glb --out oak.glb --shader-target leaf --shader-preset leaf
grove render oak.json --out oak.png --shader-preset snow
```

The browser build has the same canvas, live preview and export report from the same Rust code. Node list, sockets, saving, export limits and proof tests are in [`docs/SHADERS.md`](docs/SHADERS.md); parity is in [`docs/PARITY.md`](docs/PARITY.md). Screenshots at 1440x900 and 1280x800 are in [`docs/shots/shaders/`](docs/shots/shaders/).

## Species library and plant families

Grove ships a **Species** browser with 36 built-in plants across seven groups. The trees are **English Oak, Ash, Beech, Birch, Scots Pine, Maple, Willow, English Elm, Sweet Chestnut, Norway Spruce, Silver Fir, European Larch, Atlas Cedar, Lawson Cypress, Olive and Magnolia**; the palms are **Coconut Palm and Windmill Palm**; the shrubs are **Hawthorn, Hazel, Gorse, Common Juniper and Boxwood**; the climbers are **Ivy, Bramble and Honeysuckle**; the grasses are **Meadow grass, Reeds, Bamboo and Marram grass**; the ground plants are **Fern, Wild garlic, Bluebell and Wood sorrel**; and the flowers are **Foxglove and Thistle**. Each species has its own branching habit, trunk taper, root flare, real leaf mesh, bark and leaf colours, season palette, default variation and its own list of parameters in the Properties panel.

Open the browser with **Species…** in the Properties panel (or **Open Species browser…** in the species panel). It has a search field, a **Family** dropdown for every family in the library, group filter buttons for **All** and the seven groups, thumbnails for every species rendered from the real generator and software renderer, and a live preview of the highlighted plant. Click a thumbnail or **Use this species** to build it in the viewport. Every species renders in the viewport, the headless render, the forest and the glTF/GLB/OBJ exports, and the browser build shares all of that code. The browser is part of the desktop app and the WebAssembly build. Details are in [`docs/SPECIES.md`](docs/SPECIES.md).

```text
grove species list --library
grove new --species-library scots_pine --out pine.json
grove species save foxglove.species.json --species-library foxglove
grove export --species-library willow --format glb --out willow.glb
grove render --species-library birch --out birch.png
```

The plant forms are `tree`, `grass`, `fern`, `bush`, `palm`, `shrub`, `ground`, `flower` and the new `climber`. The command line, MCP tools, species files, scenes and forest species entries accept them. The leaf shapes are `oval`, `heart`, `maple`, `needle`, `fan`, `oak` and the new `lance` and `sawtooth`. Screenshots of the 36-species browser are in [`docs/shots/species-library/`](docs/shots/species-library/); the earlier fourteen-species shots are in [`docs/shots/library/`](docs/shots/library/).

## Genetic variation and named presets

Each species shares its character while individual plants differ in height, trunk radius, crown spread, branch angle, branch count, leaf size and **leaf colour**. The **Variation** panel and window add **Variation amount** (0 to 2, scaling every range at once), **Crown spread**, **Leaf colour** and **Mutation** beside the seed, seed mode, individual index and **Row of 4** controls. The variation seed, individual index and mutation seed the draw, so the same inputs always give the same plant.

Save the current controls as a named preset with **Save preset** in the Variation panel. Named presets live in `grove_variations/<slug>.variation.json`; the shipped example is `examples/variations/woodland_mix.variation.json`. Pick a preset to load it, change the ranges and click **Update** to overwrite it, or click **Delete**. In the browser the preset lives in the tab list and downloads as a file. Scenes store the preset name beside their own copy of the variation, so a scene reopens with the same values.

In Forest mode the variation draw gives each tree its own geometry and leaf colour. The instanced viewport builds four shape and colour variants per species and LOD from that draw, so a forest is never one mesh repeated with only a scale change.

```text
grove variation list
grove variation save wide_grove.variation.json --name "Wide grove" --species-library oak \
  --amount 1.3 --crown-spread 0.2 --leaf-color 0.24 --mutation 0.08 --variation-seed 321
grove new --species-library birch --variation-preset "Woodland mix" --out wood.json
grove export --variation-file wide_grove.variation.json --format glb --out wide.glb
```

Proof tests are in `tests/variation.rs`. Screenshots are in [`docs/shots/variation-presets/`](docs/shots/variation-presets/); browser shots are in [`docs/shots/web/batch4/`](docs/shots/web/batch4/).

## Sculpting on trunks and branches

**Sculpt** in the toolbar (or **Sculpt tool** in the Properties panel) turns the viewport drag into a brush stroke on the bark mesh. The four brushes are **Push/Pull**, **Smooth**, **Pinch** and **Inflate**. The panel sets the **Radius**, **Strength**, **Falloff** (Smooth, Linear or Sharp), **Symmetry** and the **X** or **Z** mirror axis. A ring at the cursor shows the brush size on the surface, with an inner ring where the falloff starts.

Each drag is one undo step. **Undo** and **Clear** sit beside the dab count. Sculpt dabs are saved in `params.sculpt` in the scene file, so a reloaded plant keeps its shape; the viewport, headless render and glTF/OBJ exports all use the sculpted bark mesh. During a drag the app applies the dabs to cached unsculpted LODs instead of rebuilding the plant. Sculpting works in Single mode in the desktop app and the browser build. Proof tests are in `tests/sculpt.rs`; screenshots are in [`docs/shots/sculpt/`](docs/shots/sculpt/); browser shots are in [`docs/shots/web/batch4/`](docs/shots/web/batch4/).

## Batch generation from the command line

`grove batch <manifest.json>` builds and exports many jobs with no window, in parallel, and prints one progress line per finished job, a summary and a per-job error naming every job that failed. A manifest has `version: 1` and a `jobs` list. Job kinds are `species` (a species file path or a built-in preset id), `scene` (a scene JSON file) and `population` (a species list, count, width, depth, seed and optional share per entry, written as one model and a `forest.json`). Paths resolve relative to the manifest folder.

```text
grove batch examples/batch/manifest.json
```

The sample manifest `examples/batch/manifest.json` builds three species to glTF, and `examples/batch/population.json` shows a population job. The exit code is non-zero when any job fails. Proof tests are in `tests/batch.rs` and `tests/library.rs`; the sample run transcript and a failing-job example are in [`docs/shots/batch/`](docs/shots/batch/).

## Export to Unity and Unreal

Type an export folder in the Output panel and run a row, or press **Export…** in the Properties panel to run all rows.

| Row | What it writes |
| --- | --- |
| OBJ | An OBJ and an MTL, with the bark and leaf images copied next to the model. |
| glTF | A `.glb`, or a `.gltf` with a `.bin` file, with the images embedded. |
| LOD set | One GLB per level, named `<stem>_LOD0.glb` and so on, plus `lod.json`. |
| Billboard | `<stem>_billboard.glb`: the crossed quads with the baked image or view atlas inside. |
| Wind samples | `wind_samples.json`: the vertices and times that check a shader. |
| Collision | A GLB of the collision proxy. |
| Forest atlas | A forest `.glb` or `.obj` with one `bark` material and one `leaves` material, `<stem>_bark_atlas.png`, `<stem>_leaf_atlas.png`, `atlas.json` and `forest.json`. The **Bake atlas** button in the Output panel bakes the current forest and opens the Forest atlas window. `grove atlas forest.json --out folder` and `grove export ... --atlas on` do the same with no window. |

`lod.json` lists the file, the triangle count and the screen height of each level:

```json
{
  "version": 1,
  "lods": [
    { "file": "tree_LOD0.glb", "triangles": 246846, "screen_size": 1.0 }
  ]
}
```

The list has one entry per level, and the billboard entry also carries `"kind": "billboard"` and a `billboard` object with the atlas grid, cell UVs and view angles.
Run `grove import-lods lod.json --engine unity --out GroveLodGroup.cs` (or `--engine unreal` for a Python script) to turn the manifest into an editor script that builds the LOD group with those thresholds and contains the billboard angle lookup.
The CLI also takes `grove export tree.json --format lod --out lods/ --billboard-views 4 --billboard-atlas 1024` (views 1, 4 or 8; atlas 512, 1024 or 2048).
See [`docs/ENGINE-IMPORT.md`](docs/ENGINE-IMPORT.md).

The glTF export can bake the Grove wind into a looping `wind` animation on a small bone chain, so the tree sways in a viewer or engine with no shader:

```sh
grove export tree.json --format glb --out oak.glb --wind-bake on --wind-seconds 4 --wind-fps 30
```

The bake is off by default, so the plain `grove export tree.json --format glb --out oak.glb` writes the same static file as before. In the window, tick **Wind bake (glTF)** in the Output panel before running the glTF row. Each trunk and branch tube gets one bone, and the clip stores rotation keys only.

Units are metres and Y is up.
Inside each LOD file the root node is named `LOD0`, `LOD1` and so on, with `bark` and `leaves` children, and the meshes and materials have the same names.
Leaves are double sided with alpha masking.

- **Unity:** install Unity glTFast for `.glb` support, import the LOD files, set **Mesh Compression** to **Off**, and use the `Grove/Tree Wind (URP)` shader in [`engine/unity`](engine/unity). Assign the bark material to `bark` and the leaf material to `leaves`, with alpha cutoff 0.5 and culling off. The billboard uses the leaf material.
- **Unreal 5:** import the GLB files with the Interchange glTF importer, check that UV0 to UV3 are present, and add one Material Expression Custom node with [`GroveWind.ush`](engine/unreal/GroveWind.ush) wired to World Position Offset. Put `GroveUnitScale` at 100 because Unreal works in centimetres. Use Masked blend for the leaves with opacity mask clip 0.5, and tick Two Sided.

Both engine READMEs give the full steps, the parameter list and the things that cannot match.

## Performance

The triangle, vertex and file size numbers are for the 0.9.0 oak and pine meshes, without ground props, measured from the release build on the default scenes. The build time, wind pose and frame times were measured on the 0.8.0 oak and pine with `tools/measure` and `tools/bench_wind` on one Windows PC with an Intel Iris Xe integrated card and the Vulkan backend at 1600x900; the 0.9.0 oak is much larger, so they are not re-measured here.

| Measure | Oak | Pine |
| --- | --- | --- |
| Triangles, LOD0 (0.9.0) | 246,846 | 38,062 |
| Vertices, LOD0 (0.9.0) | 262,118 | 36,901 |
| Build time, full tree (0.8.0) | 1.5 ms | 0.9 ms |
| Wind pose, one frame (0.8.0) | 0.34 ms | 0.13 ms |

| Measure | Value |
| --- | --- |
| Frame time, Lit, 1600x900, oak (0.8.0) | 1.48 ms |
| Frame time, Wireframe, 1600x900, oak (0.8.0) | 1.84 ms |
| Frame time, Alpha Cutout, 1600x900, oak (0.8.0) | 0.86 ms |
| Ambient occlusion pass, 1600x900 (0.8.0) | 0.25 to 0.54 ms |
| OBJ and MTL (0.9.0) | 36.44 MB |
| glTF binary (0.9.0) | 19.74 MB |
| LOD set, 4 files (0.9.0) | 43.48 MB |
| Billboard (0.9.0) | 0.32 MB |

The build time covers the whole tree, including every LOD.
The wind pose cost is the CPU work only: it rebuilds the posed mesh and excludes the vertex buffer upload and the draw.
The full table, the methods and the software-rendering baseline are in [`docs/PERFORMANCE.md`](docs/PERFORMANCE.md).

## Roadmap

See [`docs/ROADMAP.md`](docs/ROADMAP.md) for the full roadmap. The next items are:

- A complete interface redesign focused on usability, clarity and workflow, keeping advanced controls accessible without overwhelming new users.
- A Unity and Unreal importer that reads `lod.json` and builds the LOD group.
- Bake a wind cycle into glTF animations, so an engine can play it with no code.
- More billboard views, so the last level looks right from every direction.
- More plant forms: palms, ferns, grasses, bushes and other vegetation.
- A reusable species system for creating, editing and saving procedural vegetation definitions.

## Limits

- **The app poses the wind on the CPU.** It moves the vertices each frame and uploads them again. There is no vertex-shader wind, no cloth and no collision, so leaves can pass through branches and the ground.
- **The baked wind is a bone approximation.** The glTF `wind` clip stores one rotation per bone, so fine leaf flutter and the exact bend of each tube are close but not the same as the CPU wind or the wind shaders. The clip loops by repeating its first key at the end.
- **No engine shader was compiled here.** There is no Unity and no Unreal on the machine that writes the code. The maths is checked against the sample file to 1 mm, but the Unity shader and the Unreal material are untested in their editors.
- **The billboard is one fixed view.** Crossed quads with a front image. It does not turn to face the camera, so from an angle it looks narrower than the tree.
- **The LOD import is script only.** `grove import-lods` writes a Unity C# or Unreal Python editor script from `lod.json`; there is still no `.unitypackage` and no `.uasset`, and the scripts were not run inside a Unity or Unreal editor when they were written. They also do not create wind materials or collision.
- **The viewport draws LOD0.** Levels are for the export and the counts, not for distance switching in the app.
- **Painting updates trees, not the ground.** Painted trees follow the ground height and slope limits, but the brush does not sculpt terrain. At the 5000-tree limit a stroke only resamples brush tiles, yet combining the draw groups still visits every tree.
- **The ground layer is GLB only and still.** Ground plants export in the forest GLB (not OBJ), do not move in wind, and their per-kind shares, sizes, seeds and colours are edited in the `ground_layer.species` file list rather than in the Ground row. A very large forest uses a coarser ground spacing.
- **No roots below ground.** The trunk has a flared base only.
- **Forest billboards are per species, not per tree.** Each species in a mixed forest gets its own baked billboard image and its own viewport materials, but every tree of that species shares the one atlas. The plant library is the eight built-in presets plus your own preset files.
- **The camera and the display mode are not saved** in the scene file.
- **Preset files embed species data, not texture images.** A preset carries its species definitions, colours, material settings and texture paths, but image files must travel with it or be loaded again on another machine.
- **No shadow map.** The ground shadow is a blob, and the viewport has no MSAA.
- **The Season window previews are desktop only.** The browser build shows the selected season in the viewport and browser exports carry it, and the Growth window draws its stage previews and age strip in the browser, but the Season window there explains that its previews render on the desktop build.
- **The measurements come from one card.** The frame times are from an Intel Iris Xe. Another GPU will give other numbers.
- **A custom leaf is one outline per plant.** Every leaf of that plant uses the same drawn outline and one texture preset; the editor takes 3 to 96 points and offers the species texture plus four built-in textures, with no freehand texture painting or arbitrary leaf images. The browser shape library lives in browser storage; the desktop files in `grove_leaves/` move shapes between machines.
- **Soil leaf thinning is in the per-tree meshes, not the instanced viewport.** The instanced viewport shares one mesh per species and LOD, so soil there shows as a lower height and a narrower crown; the thinned leaf clusters are in per-tree LOD meshes, the software preview, billboards and exports. Image maps are desktop file paths, and the browser build falls back to the seeded procedural field. The soil field is a site setting on the forest, without per-species soil preferences, and the water table is a depth sample, not a flow simulation.
- **Snow load is a baked winter pose.** Snow bends bark and leaf cards once at build time from the season's snow amount times the Load slider; it does not simulate snowfall over time, melting, branch breakage or spring recovery, and it does not change the snow colour (the season's `snow` material value stays in charge). Outer leaves thin by cluster hash. In the instanced forest viewport all trees of one species share one loaded mesh; species with their own snow settings get their own pose in the per-tree meshes, previews, billboards and exports.
- **Habit controls are a baked pose and a cut of the current plant.** Gravity droop and wind sweep shape the generated mesh once at build time; the Wind window and wind bake still animate it separately, and the habit controls add no gusts. The clip forms cut the current species' crown into the shape and do not grow a dedicated hedge or topiary species; leaf cards at very thin tips shrink and clipped branch wood is drawn as thin twigs.

## Contributing

Contributions are welcome. Read [`CONTRIBUTING.md`](CONTRIBUTING.md) first.

- The tests are `cargo test --all-targets`, and formatting is `cargo fmt --check`.
- [`docs/CONTROLS.md`](docs/CONTROLS.md) lists every control and the state it is in.
- [`docs/WIND.md`](docs/WIND.md) explains the wind weights and the formulas.
- [`docs/ENVIRONMENT.md`](docs/ENVIRONMENT.md) explains environment-aware growth: terrain, surfaces, light response, branch obstacles, files, flags and proofs.
- [`docs/SNOW_LOAD.md`](docs/SNOW_LOAD.md) explains snow load: the Snow row, the bend and thinning rules, what each export carries, flags and proofs.
- [`docs/ECOSYSTEMS.md`](docs/ECOSYSTEMS.md) explains multi-species ecosystem presets, the light/slope/moisture site fit, density map, species preferences, competition, canopy layers, Ground cover window, CLI and MCP tools, flags and proofs.
- [`docs/GROWTH.md`](docs/GROWTH.md) and [`docs/ENVIRONMENT.md`](docs/ENVIRONMENT.md) explain the Live growth window, growth scrub row, site conditions (light, moisture, nutrients, temperature, slope limit) and adaptive growth.
- [`docs/GROWTH.md`](docs/GROWTH.md) also covers age in years, adaptive growth, GPU wind on the single tree, per-tree instance shape variation and the glTF growth animation bake.
- [`docs/SEASONS.md`](docs/SEASONS.md) explains the season looks, blends, overrides and files; [`docs/GROWTH.md`](docs/GROWTH.md) explains the growth stages, blend, forest spread and files; [`docs/PAINT.md`](docs/PAINT.md) explains the paint brush, soft edge, tiles and saved strokes; [`docs/GROUND.md`](docs/GROUND.md) explains the ground layer, species settings, flags and GLB materials; [`docs/PARITY.md`](docs/PARITY.md) records what each surface supports.
- [`docs/PERFORMANCE.md`](docs/PERFORMANCE.md) has the numbers and how to reproduce them.
- [`docs/DESIGN_SYSTEM.md`](docs/DESIGN_SYSTEM.md) explains the `opencodepers-ui` dependency at tag `v0.2.0`, what moved onto the kit, and what stays Grove's own.
- A control either works or is absent. Do not add a greyed-out button without a reason.

## License

MIT. See [`LICENSE`](LICENSE).

Grove is not affiliated with SpeedTree or Unity Technologies. SpeedTree is a trademark of its owner, and Unity is a trademark of Unity Technologies.

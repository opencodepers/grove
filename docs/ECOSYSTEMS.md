# Ecosystems and natural distribution

## Multi-species ecosystem presets

One ecosystem preset builds a complete stand from several species at once.
`EcosystemPreset` (`src/tree/ecosystem_preset.rs`) stores a seed, area size,
density, spacing, clustering, tilt, terrain hills, the environment site
conditions, an `Ecosystem` block and a species **mix**. Each mix entry has:

| Field | Meaning |
| --- | --- |
| `species` | Species library id, such as `oak`, `hawthorn` or `meadow_grass`. |
| `share` | Relative share of the mix, 0 to 1000. Shares are normalised. |
| `layer` | Layer tag: `canopy`, `understory`, `shrub` or `ground`. |
| `scale_min`, `scale_max` | Size range of the trees of this species. |
| `light_range` | Sun exposure band the species fits, 0 (deep shade) to 1 (full sun). |
| `slope_range` | Ground slope band in degrees the species fits. |
| `moisture_range` | Soil moisture band the species fits, 0 to 1. |
| `lod`, `billboards`, `tint` | Render settings for the species. |
| `definition` | Embedded species definition, so the preset needs no files elsewhere. |

`EcosystemPreset::build(seed)` returns a `ForestParams` ready for the forest
scene. Overrides passed to `build(Some(seed))` replace the preset seed. The
same seed and preset always give the same trees.

### Built-in presets

`ecosystem_preset::builtin_presets()` ships five presets:

| Preset | What it builds |
| --- | --- |
| **Oak woodland** | Open mature oak, beech and ash canopy with hawthorn and hazel below, meadow grass, wild garlic and foxglove on the ground, a hilly floor and a sunny clearing cut out by an exclusion circle. |
| **Hedgerow** | A long narrow hedgerow: willow and birch standards over hawthorn, hazel and gorse, with grasses and flowers at the foot and a gap cut out by a rectangle. |
| **Birch stand** | A bright pioneer birch stand on rolling ground with a few Scots pines, a hawthorn and hazel layer, ferns and grass, and a circular clearing. |
| **Meadow edge** | An open meadow with scattered birch and hawthorn at its edge, gorse shrubs and a rich grass, wild garlic and foxglove ground layer around a rectangular open area. |
| **Conifer slope** | Scots pine on a hill slope with birch in the hollows, gorse, ferns and grass, sorted by light, slope and moisture with a slope limit and a circular clearing. |

### In the app

The **ECOSYSTEM** section of the Forest panel has the **Preset** combo box
(built-ins first, then saved presets marked `(saved)`), a name field, **Load**
and **Save**, and a status line. **Load** builds the whole forest, switches to
Forest mode, sets the scene seed and growth values, and reports the tree and
species count. **Save** writes the current forest as
`grove_ecosystems/<slug>.ecosystem.json` on the desktop, or adds it to the tab
list and downloads the file in the browser.

Edit the mix in the species rows of the Forest panel: **Share**, **Scale**,
**LOD**, **Billboards**, **Tint**, **Elev**, **Slope**, **Moist**, **Light**
and **Layer** (**Auto**, **Canopy**, **Under**, **Shrub**, **Ground**). Edit
the **ECOSYSTEM** settings below for exclusions, competition spacing and the
site fit, then press **Save**. The layer tags are separate from the height
layers of the Ground cover window: a tree's `ForestSpecies::layer` is its place
in the preset mix, while the height layer comes from its final height.

### Files

- Saved presets live in `grove_ecosystems/<slug>.ecosystem.json` and are
  versioned JSON (`version: 1`) with the full mix and embedded species.
- Scenes, reusable presets and forest files carry the resulting
  `ForestParams`: `forest.species[]` with `share`, `layer`, `light_range`,
  `elevation_range`, `slope_range`, `moisture_range`, and `forest.ecosystem`.
- `forest.json` exports the per-tree `layer` and the top-level `ecosystem`
  block so exported forest data keeps the preset settings.
- Old files without these fields load with neutral defaults (`layer: null`,
  `light_range: [0, 1]`).

### CLI and MCP

- `grove ecosystem list` lists the built-ins and saved presets in
  `grove_ecosystems/` with their mix summary.
- `grove ecosystem save` saves a preset from flags: `--name`, `--seed`,
  `--density`, `--cluster-strength`, `--cluster-size`, `--spacing`,
  `--eco-spacing`, `--width`, `--depth`, repeated `--eco-exclude-circle` and
  `--eco-exclude-rect`, and repeated `--species ID:SHARE:LAYER`. Use `--from`
  with a scene or forest file, or `--preset NAME`, to start from an existing
  forest or preset. `--out FILE` writes an exact path.
- `grove ecosystem build` builds a saved or built-in preset: `--dir`,
  `--seed`, `--out` and `--name`.
- MCP: `list_ecosystems`, `save_ecosystem` and `build_ecosystem`.

## Natural distribution

Forest mode can distribute trees like a landscape rather than a grid: an
elevation band, a slope limit, a moisture map, exclusion areas and a
distribution mask combine into one density map that the existing cluster and
spacing scatter reads. Each species entry carries its own elevation, slope and
moisture ranges, so a mixed forest sorts species onto the ground where they
fit. A competition spacing floor thins crowded trees, and every tree gets a
canopy layer from its height for layered forest structure.

Code: `src/tree/ecosystem_preset.rs` (presets and mix),
`src/tree/ecosystem.rs` (`Ecosystem`, `Exclusion`, `EcosystemField`,
`thin_competition`, `CanopyLayer`), `src/tree/forest.rs` (`scatter_instances`,
`ForestSpecies` preferences, `layers`, `layer_counts`), `src/ui/panels.rs`
(Forest panel Ecosystem section), `src/ui/shell.rs` (Ground cover window).
Screenshots: `docs/shots/ecosystems/` (1440x900 and 1280x800), with
`presets-<theme>-<size>.png` for the preset picker and Oak woodland, plus
`scene.json`. Tools: `cargo run --release --bin render_ecosystems` and
`cargo run --release --bin render_ecosystem_presets`.

## Settings

`Ecosystem` sits on `ForestParams::ecosystem`. The default is off and neutral:
old forests scatter exactly as before.

| Setting | Field | Range | Default | What it does |
| --- | --- | --- | --- | --- |
| Ecosystem | `on` | on / off | off | Master switch for the settings below. |
| Elevation min | `elevation_min` | -1000 to 1000 m | -1000 | Lowest ground elevation a tree may stand on. |
| Elevation max | `elevation_max` | -1000 to 1000 m | 1000 | Highest ground elevation a tree may stand on. |
| Slope limit | `slope_limit` | 0 to 90 deg | 90 | Steepest ground slope a tree may stand on. |
| Moisture min | `moisture_min` | 0 to 1 | 0 | Driest ground a tree may stand on. |
| Moisture max | `moisture_max` | 0 to 1 | 1 | Wettest ground a tree may stand on. |
| Light min | `light_min` | 0 to 1 | 0 | Darkest sun exposure a tree may stand on; 0 is deep shade, 1 full sun. |
| Light max | `light_max` | 0 to 1 | 1 | Brightest sun exposure a tree may stand on. |
| Moisture map | `moisture_map` | image path | empty | Greyscale moisture map; empty uses a seeded field. |
| Mask | `mask` | image path | empty | Distribution mask: white allows, black removes, grey is a density chance. |
| Exclusions | `exclusions` | up to 32 areas | empty | Circles (`center`, `radius`) and rectangles (`center`, `size`) where no tree lands. |
| Competition | `spacing` | 0 to 20 m | 0 | Spacing floor in metres; trees closer than this thin out. 0 turns it off. |

Elevation ranges swap if reversed; moisture is clamped to 0..1.

**Per-species preferences** (`ForestSpecies`): `elevation_range` (default
`[-1000, 1000]`), `slope_range` (default `[0, 90]`), `moisture_range` (default
`[0, 1]`), `light_range` (default `[0, 1]`) and the optional mix `layer`
(`None` or `Canopy`, `Understory`, `Shrub`, `Ground`). When all entries are
neutral the scatter takes the old exact path. In the Forest panel, the species
edit block has **Elev**, **Slope**, **Moist**, **Light** and **Layer** rows.

The Forest panel's **ECOSYSTEM** section has **Ecosystem** and **Terrain
growth** switches and the **Ground cover** button, then **Elevation** min/max,
**Slope limit**, **Moisture** min/max, **Competition**, **Mask**, **Moisture
map**, an **Exclusions** list with **+ Circle** / **+ Rect**, editable fields
and a remove button, and when Terrain growth is on the terrain, slope limit,
snow shorten, light and branch obstacle controls. Terrain growth is the forest
copy of the environment settings (`ForestParams::environment`).

## The density map

`EcosystemField::from_forest` reads the terrain, the maps and the settings:

- **Terrain.** When the forest environment terrain is Flat and the ground is
  the heightfield, the hill parameters become a procedural terrain (same
  heightfield the viewport draws); otherwise the environment terrain
  (`flat`, `procedural` or `image`) is used. Elevation and slope come from the
  same `TerrainField` the growth system uses.
- **Moisture.** A map image sampled bilinearly across `Environment.map_size`
  metres (clamped at the edges), or a smooth seeded field from the forest seed
  when the path is empty.
- **Distribution mask.** A greyscale image across `Environment.map_size`
  metres. White (1) always allows a tree, black (0) never does, and a grey
  value is the chance an attempt is accepted. Outside the image the mask is 0.
- **Exclusions.** `Exclusion::Circle { center, radius }` and
  `Exclusion::Rect { center, size }` (axis-aligned, `size` is width and depth);
  a point inside any area is excluded.
- **General band.** `ground_allows(x, z)` checks exclusions, the slope limit
  and the elevation band; `density_at(x, z)` multiplies those with the general
  moisture band and the mask value and is what the Ground cover window draws:
  0 (red) to 1 (green).

## Scatter with ecosystems

`scatter_instances` keeps its jittered grid, retry loop, cluster field and
spacing rule. When `EcosystemField::is_active()` is true (the ecosystem is on,
or any species preference is narrower than neutral) each candidate attempt
also:

1. must pass `ground_allows` (exclusions, slope limit, elevation band);
2. with the ecosystem on, must pass the general moisture band and the light
   band (`light_min` to `light_max` on `terrain.sun_exposure`), and passes the
   mask with chance `mask_value(x, z)` (values at or above 0.999 always pass);
3. when the species list is not empty, picks a species by share among the
   entries whose own `elevation_range`, `slope_range`, `moisture_range` and
   `light_range` fit at that place (`fits_with_light`); a place where no
   species fits is skipped and another spot is tried.

Because a candidate that fails tries another spot (up to 64 attempts), trees
are placed on allowed ground where it exists rather than dropped; a fully
black mask leaves no trees at all. The same forest seed gives the same trees.

**Competition.** After scatter, when the ecosystem is on and `spacing` is above
zero, `thin_competition` keeps trees in scatter order and removes any later
tree closer than the floor to a kept tree (spatial hash, squared distance).
Tree indices are renumbered so the ground cover layers, paint tiles and
exports stay consistent.

**Canopy layers.** `CanopyLayer::for_height(height)` maps a tree's height in
metres to a layer:

| Layer | Height | Colour in the window |
| --- | --- | --- |
| Emergent | 12 m and up | yellow |
| Canopy | 4 m to 12 m | green |
| Understory | 1.2 m to 4 m | blue |
| Ground | below 1.2 m | tan |

`ForestScene::layers`, `layer_counts` and `tree_height_at` expose the layers;
a tree's height is its mesh height times its instance scale (after stage,
season and terrain-growth effects).

## Ground cover window

The **Ground cover** button in the Forest panel's ECOSYSTEM section opens a
floating window over the viewport. It draws the density map across the forest
area as a 48-column red-to-green grid (exclusions and blocked ground show as
dark red), every placed tree as a dot coloured by canopy layer, the layer
counts, and a legend with the height bounds. It reads the same
`EcosystemField`, `ForestScene::layers` and instances the scatter uses. When
the ecosystem is off the density is 1 everywhere and the window says so.

## Files, CLI and MCP

- `Ecosystem` and the species preferences save in scenes, presets, forest
  files and `forest.json` (`forest.ecosystem` and `forest.species[].*_range`);
  old files load neutral.
- CLI on `new`, `export`, `render`, `atlas`, `species save` and `preset save`:
  `--eco on|off`, `--eco-elevation-min`, `--eco-elevation-max`,
  `--eco-slope-limit`, `--eco-moisture-min`, `--eco-moisture-max`,
  `--eco-moisture-map PATH`, `--eco-mask PATH`, repeatable
  `--eco-exclude-circle x,z,radius`, repeatable
  `--eco-exclude-rect x,z,width,depth`, `--eco-spacing`. Any `--eco-*` option
  switches the scene into Forest mode unless `--forest off`.
- MCP on `new_tree`, `export`, `render_preview`, `preset_save`: `eco`,
  `eco_elevation_min`, `eco_elevation_max`, `eco_slope_limit`,
  `eco_moisture_min`, `eco_moisture_max`, `eco_moisture_map`, `eco_mask`,
  `eco_exclusions` (objects with `shape`: `circle` (`center`, `radius`) or
  `rect` (`center`, `size`)) and `eco_spacing`.

## Proof tests

`tests/ecosystem_presets.rs` (9 tests): built-in preset names and mixes, the
layer tags, every built-in building a forest with the expected species, the
same seed giving the same trees, light and slope site fit sorting the mix,
exclusions and clustering, save and load round trip of a preset, scene and
`forest.json` carrying the preset data, and CLI `ecosystem list|save|build`
plus the MCP tools.

`tests/ecosystems.rs` (8 tests):

- `the_neutral_ecosystem_keeps_the_old_scatter`: neutral defaults, an open
  ecosystem giving the same trees, old files loading neutral, neutral species
  preferences keeping the plain scatter.
- `trees_never_land_inside_exclusion_areas`: circle and rectangle rules, zero
  density inside, no tree inside, and the open forest does have trees inside.
- `a_slope_limit_removes_trees_from_the_slope`: every placed tree on ground at
  or under the limit, the density map zero on steep ground, and steep ground
  holds trees without the limit.
- `an_elevation_band_and_species_bands_sort_the_species`: general band, then
  two species with low/high bands, each tree only where its species fits and
  both species present from one seed.
- `a_moisture_map_and_a_distribution_mask_shape_the_density`: a moisture map
  with species moisture preferences, a seeded moisture field fallback, a half
  mask keeping trees only where mask > 0, and a fully black mask leaving none.
- `competition_spacing_thins_crowded_trees`: the rule keeps earlier trees, and
  a 5 m floor on 300 trees in 30 m leaves fewer than 80 with every pair at
  least 5 m apart and indices renumbered.
- `canopy_layers_follow_tree_height`: thresholds, labels, colours, and a built
  forest of four species giving exactly one layer per species with counts.
- `ecosystems_save_in_forest_files_forest_json_cli_and_mcp`: file round trip,
  `forest.json` fields, CLI flags, MCP schemas and `new_tree`.

## Limits

- Moisture and mask images are file paths: the browser build reads the same
  fields but cannot load local files, so it falls back to the seeded moisture
  field and the mask is 0 (no trees) when a mask path is set.
- Exclusions are circles and axis-aligned rectangles on the ground plane; the
  mask and moisture are sampled across `Environment.map_size` metres.
- Competition is a spacing floor thinning after scatter, not a growth
  simulation; layers come from final height, not species identity.
- A failed attempt retries elsewhere, so a partial mask or exclusion band
  moves trees rather than reducing the requested count, unless the allowed
  area is too small for the attempts.
- Presets embed species definitions and cannot load a new local species file in
  the browser; the layer tag on a mix entry labels the mix and does not change
  the height-based canopy layer of the Ground cover window.
- The light band reads the terrain sun exposure; with the terrain flat and the
  sun height high the exposure is nearly uniform, so light sorting is strongest
  on hilly presets such as Conifer slope.

## Ecosystem timeline

A whole ecosystem preset can run through years with growth, spread, seed fall
and die-off. Turn on **ECOSYSTEM TIMELINE** in the Forest panel or drag the
viewport scrub bar to see the stand at any year from 0 to 120. The scrub is
deterministic from the forest seed and settings, and the simulation is plain
yearly data capped at 1,200 living trees. Docs in
[`TIMELINE.md`](TIMELINE.md); proof in `tests/ecosystem_timeline.rs` and
`tests/timeline_app.rs`.

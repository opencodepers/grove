# Ecosystems and natural distribution

Forest mode can distribute trees like a landscape rather than a grid: an
elevation band, a slope limit, a moisture map, exclusion areas and a
distribution mask combine into one density map that the existing cluster and
spacing scatter reads. Each species entry carries its own elevation, slope and
moisture ranges, so a mixed forest sorts species onto the ground where they
fit. A competition spacing floor thins crowded trees, and every tree gets a
canopy layer from its height for layered forest structure.

Code: `src/tree/ecosystem.rs` (`Ecosystem`, `Exclusion`, `EcosystemField`,
`thin_competition`, `CanopyLayer`), `src/tree/forest.rs` (`scatter_instances`,
`ForestSpecies` preferences, `layers`, `layer_counts`), `src/ui/panels.rs`
(Forest panel Ecosystem section), `src/ui/shell.rs` (Ground cover window).
Screenshots: `docs/shots/ecosystems/` (1440x900 and 1280x800) plus
`scene.json`. Tool: `cargo run --release --bin render_ecosystems`.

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
| Moisture map | `moisture_map` | image path | empty | Greyscale moisture map; empty uses a seeded field. |
| Mask | `mask` | image path | empty | Distribution mask: white allows, black removes, grey is a density chance. |
| Exclusions | `exclusions` | up to 32 areas | empty | Circles (`center`, `radius`) and rectangles (`center`, `size`) where no tree lands. |
| Competition | `spacing` | 0 to 20 m | 0 | Spacing floor in metres; trees closer than this thin out. 0 turns it off. |

Elevation ranges swap if reversed; moisture is clamped to 0..1.

**Per-species preferences** (`ForestSpecies`): `elevation_range` (default
`[-1000, 1000]`), `slope_range` (default `[0, 90]`) and `moisture_range`
(default `[0, 1]`). When all entries are neutral the scatter takes the old
exact path. In the Forest panel, the species edit block has **Elev**, **Slope**
and **Moist** min/max rows.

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
2. with the ecosystem on, must pass the general moisture band, and passes the
   mask with chance `mask_value(x, z)` (values at or above 0.999 always pass);
3. when the species list is not empty, picks a species by share among the
   entries whose own `elevation_range`, `slope_range` and `moisture_range` fit
   at that place; a place where no species fits is skipped and another spot is
   tried.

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

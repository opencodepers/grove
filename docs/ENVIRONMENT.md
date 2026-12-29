# Environment-aware growth

Grove trees can react to the ground they stand on, the sun above them and the
obstacles around them. Every setting lives in the **Environment** section of the
Generation panel, in scenes, species, presets, forest files, `forest.json`, the
CLI and MCP. The default has **Environment** off: old scenes load and build the
classic tree, vertex for vertex.

Code: `src/tree/environment.rs` (settings, terrain, surface, light, growth
scale), `src/tree/generator.rs` and `src/tree/roots.rs` (where growth reads it).
Screenshots: `docs/shots/environment/` (1440x900 and 1280x800) plus
`scene.json`. Tool: `cargo run --release --bin render_environment`.

## Settings

| Setting | Field | Range / values | Default | What it does |
| --- | --- | --- | --- | --- |
| On | `on` | on / off | off | Master switch. Off is neutral. |
| Terrain | `terrain` | `flat`, `procedural`, `image` | `flat` | Height source. |
| Heightmap | `heightmap` | image path | empty | Heightmap image for `image` terrain (PNG, JPEG, GIF). White is high; missing files fall back to flat. |
| Height | `height_scale` | 0 to 80 m | 6 | Elevation range of the terrain either side of zero. |
| Wavelength | `wavelength` | 2 to 400 m | 36 | Hill spacing of the procedural terrain. |
| Map size | `map_size` | 2 to 400 m | 60 | World size an image heightmap covers. |
| Surface | `surface` | `soil`, `rock`, `sand`, `snow` | `soil` | Plain surface type. |
| Rock slope | `rock_slope` | 2 to 90 deg | 32 | Slope where soil turns to rock. |
| Snow line | `snow_line` | 0 to 1 | 0.72 | Height fraction where soil turns to snow. |
| Sand level | `sand_level` | 0 to 1 | 0 | Height fraction below which soil turns to sand. 0 turns it off. |
| Slope limit | `slope_limit` | 2 to 90 deg | 38 | Growth slows on a slope and stops past this limit. |
| Snow shorten | `snow_shorten` | 0 to 1 | 0.5 | How much a snow surface shortens the season. |
| Light | `light_on` | on / off | on | Light-aware growth. |
| Light response | `light_strength` | 0 to 1 | 0.6 | How strongly shade stretches branches and thins low ones. |
| Sun azimuth | `sun_azimuth` | 0 to 360 deg | 120 | Sun compass direction; 0 is +X, 90 is +Z. |
| Sun height | `sun_elevation` | -10 to 90 deg | 45 | Sun height above the horizon. |
| Branch obstacles | `obstacle_bend` | on / off | on | Bend the trunk and branches around the root obstacle list. |
| Light level | `light` | 0 to 1 | 0.5 | Site sun exposure for growth speed; 0.5 is neutral, brighter grows faster. |
| Moisture | `moisture` | 0 to 1 | 0.5 | Site soil moisture for growth speed; 0.5 is neutral. |
| Nutrients | `nutrients` | 0 to 1 | 0.5 | Site soil nutrients for growth speed; 0.5 is neutral. |

The Generation panel has an **Environment** checkbox on the **Roots** row
(off by default; it adds no height when off, so the node graph keeps its
room). With it on, the Environment controls appear under the Roots section:
**On**; **Terrain** (Flat / Procedural / Image), **Heightmap** (for Image),
**Height**, **Wavelength**, **Map size**; **Surface** (Soil / Rock / Sand /
Snow); **Slope limit**, **Snow shorten**; **Light** and **Branch obstacles**;
**Light response**, **Sun azimuth** and **Sun height** when Light is on. Roots
and Environment scroll together in their own area of the panel so both stay
reachable.

## Terrain-aware growth

`TerrainField` gives the elevation `height(x, z)`, the slope
`slope_degrees(x, z)` (central differences) and the surface `surface(x, z)`:

- **Procedural:** three summed sine waves with the terrain wavelength and the
  plant seed as phase, scaled by Height. The same seed and settings always give
  the same hills.
- **Image:** a greyscale image read through `ScalarMap` (`image::open` to luma),
  bilinear, mapped across Map size metres; outside the map the terrain is flat.
- **Flat:** height 0, slope 0, the plain Surface everywhere.

`Environment::surface_for(slope, height_fraction)` is the whole surface rule:
slope at or above **Rock slope** is rock; soil at or above **Snow line** is
snow; soil at or below **Sand level** is sand; anything else is the plain
surface.

**Growth scale.** `GrowthEnv` reads the terrain at the plant's place
(`TreeParams::place`, the tree's world position in a forest, `[0, 0]` for a
single tree):

- slope up to **Slope limit**: `1 - 0.8 * slope / limit`, so growth slows as
  the ground steepens;
- slope past **Slope limit**: growth stops (`0.05`);
- snow surface: multiplied by `1 - 0.45 * snow_shorten`, the shorter season
  also carries fewer leaves.

The generator scales trunk height, branch length and leaf density by that
factor. A steeper slope or a snow surface gives a shorter tree; a slope past
the limit gives a stub.

**Roots follow the surface.** Root spine points add the terrain height
difference at their own place (`GrowthEnv::surface_offset`) to the depth curve,
then settle between the surface and the ground depth. The anchor at the trunk
base stays at the trunk; every point out along the root follows the ground.

## Light-aware growth

The sun is `Environment::sun_direction`: azimuth and elevation as a unit vector.
`GrowthEnv` keeps a list of occluder spheres recorded from the tubes the plant
has grown so far (trunk and finished branches, at most 160). `shade_at(point)`
casts five rays (the sun ray and four in a 0.38 cone) and returns the blocked
fraction, 0 in full sun to 1 fully blocked. The test is against the plant's own
geometry only.

- **Shaded branches stretch longer:** `shaded_length_multiplier(shade, strength)
  = 1 + 0.6 * strength * shade`, and a child branch starts longer when its
  parent's start is shaded.
- **Low darkened branches die back:** `branch_dies_back(shade, height_fraction,
  strength)` is true when the branch starts below 30 percent of the crown and
  `shade * strength >= 0.45`; the branch is skipped.
- Both scale by **Light response strength**; strength 0 gives the classic tree.

## Branch obstacles

The ground obstacle list from roots (`Roots.obstacles`, centre x/z, radius,
height) now also bends the trunk and branches when **Branch obstacles** is on.
The rule is the roots' push-away rule in `GrowthEnv::push_out`: a point inside
an obstacle cylinder radius (plus the tube radius and 0.04 m clearance) is
pushed out to the surface, the step is shortened and the spine curves around
it. For branches and the trunk the obstacle height is metres above the ground;
for roots it stays metres below. A tree with no obstacles is unchanged.

## Saves, files, CLI and MCP

- `TreeParams.environment` and `ForestParams.environment` (serde default, so
  old files load with neutral defaults) in scenes, species (`generator` key,
  kept for every plant form), presets and forest files.
- `forest.json` carries the forest environment block in `forest.environment`.
- Forest trees read `ForestParams.environment` at their own place; the single
  tree reads `TreeParams.environment` at `[0, 0]`.

CLI flags (`new`, `export`, `render`, `atlas`, `species save`, `preset save`):
`--environment on|off`, `--env-terrain flat|procedural|image`, `--env-heightmap
PATH`, `--env-height-scale`, `--env-map-size`, `--env-wavelength`,
`--env-surface soil|rock|sand|snow`, `--env-rock-slope`, `--env-snow-line`,
`--env-sand-level`, `--env-slope-limit`, `--env-temperature`, `--env-snow-shorten`,
`--env-light on|off`, `--env-light-strength`, `--env-sun-azimuth`,
`--env-sun-elevation`, `--env-obstacle-bend on|off`.

MCP (`new_tree`, `export`, `render_preview`, `preset_save`): `environment`,
`env_terrain`, `env_heightmap`, `env_height_scale`, `env_map_size`,
`env_wavelength`, `env_surface`, `env_rock_slope`, `env_snow_line`,
`env_sand_level`, `env_slope_limit`, `env_temperature`, `env_snow_shorten`, `env_light`,
`env_light_strength`, `env_sun_azimuth`, `env_sun_elevation`,
`env_obstacle_bend` (camelCase spellings are accepted too).

The **Live growth** window puts **Light**, **Moisture**, **Nutrients**,
**Temperature** and **Slope limit** beside **Age**, **Max age** and **Growth
rate**. Slider moves preview the change in the viewport at once and release
settles the rebuild; see [`GROWTH.md`](GROWTH.md) for the live preview and the
growth scrub row. Light, moisture and nutrients scale growth speed by
`0.55 + 0.9 * value` (0.5 gives 1.0, 1 gives 1.45, 0 gives 0.55), and
temperature keeps its cold/hot curve with a 0.10 to 1.5 overall clamp. The
same fields live in `Environment`, so scenes, species, presets, forest files
and `forest.json` carry them.

## Proof tests

`tests/environment.rs` (9 tests):

- `the_default_environment_is_neutral_and_old_scenes_load_it`: default is off
  and neutral; an old scene without the block loads neutral; a species and a
  forest file round-trip the block.
- `a_steeper_slope_gives_shorter_growth`: a slope past the limit stops growth
  and gives a much shorter tree; a gentler slope slows growth smoothly and the
  growth scale is monotonic in slope.
- `surface_types_follow_slope_and_elevation`: the surface rule, plain surfaces
  on flat ground and rocky slopes on the procedural field.
- `a_snow_surface_shortens_the_season`: snow gives a smaller growth scale, a
  shorter tree and fewer leaves than soil.
- `roots_follow_the_terrain_surface`: every root point stays between the
  surface and the ground depth, matches the terrain height and moves from flat.
- `a_shaded_branch_stretches_and_a_low_dark_branch_dies_back`: the stretch and
  die-back rules, sky visibility with an occluder on the sun ray, open sky
  unshaded, and generated trees that change with the light settings and the sun
  direction.
- `an_obstacle_bends_the_trunk_and_branches_clear_of_it`: no bark vertex inside
  the obstacle cylinder inside its height band, branches press against its
  side, and turning Branch obstacles off changes the tree.
- `cli_and_mcp_take_the_environment_settings`: the CLI flags reach the scene
  and forest, species save keeps the block, MCP schemas document the fields and
  `new_tree` applies them.
- `forest_environment_shapes_species_and_exports_to_forest_json`: a forest with
  the environment on grows shorter trees and `forest.json` carries the block.

## Dynamic updates on a built forest

Editing an obstacle, terrain height, slope limit, sun, temperature or an
ecosystem field on a built forest refreshes only the trees whose result
changes; every other tree keeps its existing mesh bytes. The status bar and
Forest panel show the rebuilt count, and **Full rebuild** forces a clean pass.
Obstacles are stored in world space, so moving one only touches trees within
its reach. See [`DYNAMIC_ENVIRONMENT.md`](DYNAMIC_ENVIRONMENT.md) for the full
table and `docs/PERFORMANCE.md` for timings.

## Limits

- The terrain is a surface under the plant, not scene geometry; obstacles are
  cylinders, not meshes.
- Heightmap and moisture images are file paths: the browser build reads the
  same fields but cannot load local image files, so it falls back to flat or
  the seeded field.
- The light test runs against the plant's own tubes only, not neighbours.
- Editing the settings on a single plant regrows that plant. On a forest, the
  incremental refresh in `DYNAMIC_ENVIRONMENT.md` keeps unchanged trees.

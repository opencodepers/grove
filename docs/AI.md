# Grove for AI agents

Grove runs with no window from the command line, and as an MCP server over
stdio. No command opens a window, needs a GPU, or opens a network port.

Build the binary first:

```sh
cargo build --release --bin grove
```

## Command line

Every command prints one short result line and exits with code 0. On failure
it prints one line that starts with `Error:` and exits with code 1.

| Command | What it does |
| --- | --- |
| `grove presets` | List the eight built-in plant presets with a one-line description. |
| `grove preset list [--dir DIR]` | List reusable presets: built-in plant, forest and project examples, then saved presets in `grove_presets/`. |
| `grove preset save <file> --kind plant|forest|project --name "Name"` | Save a reusable preset. Sources: `--preset`, `--species`, `--scene`, `--preset-file` or repeated `--forest-species` with the forest and seed options. Forest presets embed their species list and materials. |
| `grove species list` | List the eight built-in presets and the saved species files. `--dir <folder>` reads one folder instead of `grove_species/` and `examples/species/`. |
| `grove species save <file> --preset oak --name "Meadow oak"` | Save a species file. The plant comes from `--preset` (default `oak`), `--scene <scene.json>` or `--species <file>`. `--seed` overrides the base seed. `--seed-mode fixed|random` saves how each plant picks its seed, and `--variation-seed N` sets the whole-plant variation seed. |
| `grove new --preset-file woodland.preset.json --out forest.json` | Build a scene from a reusable plant, forest or project preset. |
| `grove new --preset oak --seed 42 --out tree.json` | Write a new scene file. Presets: `oak`, `pine`, `birch`, `palm`, `bush`, `grass`, `fern`, `dead`. Set `form=tree|grass|fern|bush|palm` to switch the plant builder. `--seed` is optional. `--season spring|summer|autumn|winter` and `--season-amount 0..1` set the season saved in the scene. `--season-blend 0..1` and `--season-blend-seconds 0..10` set the saved season blend and its animation time. `--stage seedling|sapling|young|mature|old`, `--stage-blend 0..1` and `--stage-spread 0..1` set the growth stage saved in the scene. |
| `grove new --species examples/species/meadow_oak.species.json --out tree.json` | Write a scene from a species file. `--seed` is optional. `--variation-seed N`, `--individual N` and `--seed-mode fixed|random` pick one individual plant. |
| `grove set tree.json trunk.height=12 seed=7 spread=0.6` | Change one or more parameters in a scene file and save it. |
| `grove export tree.json --format glb --out oak.glb` | Export with the app's own writers. Formats: `glb`, `obj`, `lod`, `billboard`. Add `--wind-bake on --wind-seconds 4 --wind-fps 30` to bake the looping `wind` animation into a `glb` or `gltf`. Use `--species <file>` or `--preset-file <file>` instead of a scene file to export a species or a reusable preset directly. A mixed forest GLB carries one bark and leaf material pair per species. `--variation-seed N`, `--individual N` and `--seed-mode fixed|random` pick one individual. Add `--forest --forest-seed N --forest-count N` to export a forest `glb` or `obj` with per-tree variation. A mixed forest takes `--forest-file <json>` or repeated `--forest-species FILE[:SHARE]`, plus `--forest-density N`, `--forest-width M`, `--forest-depth M`, `--forest-spacing M`, `--forest-cluster 0..1`, `--forest-cluster-size M` and `--forest-tilt DEG`. Forest export also writes `forest.json` next to the model with per-tree species, position, rotation and scale, the `paint` brush and `paint_strokes`, and the full `forest` block (with `ground_layer`) so it loads again as a forest file; GLB node names carry the species, and GLB ground nodes carry `ground_<kind>` materials. Add `--atlas on` (with `--atlas-padding` and `--atlas-size`) to bake the forest into one bark atlas and one leaf atlas and write one material pair instead of one pair per species. `--season spring|summer|autumn|winter` and `--season-amount 0..1` apply a season to the export (snow adds a `snow` material or `Snow` material). `--season-blend 0..1` and `--season-blend-seconds 0..10` are accepted for parity with `new` and `render`, but exports always write the settled season. `--stage seedling|sapling|young|mature|old`, `--stage-blend 0..1` and `--stage-spread 0..1` apply a growth stage and forest stage spread to the export. `--leaf-translucency`, `--subsurface`, `--bark-bump`, `--bark-wetness`, `--material-variation` and `--material-seed` set the Surface material values on the export. |
| `grove atlas forest.json --out folder` | Bake every bark and leaf texture of a forest into one atlas per type, remap every tree's UVs into its tile, and write `forest.glb` (or `--format obj`), `forest_bark_atlas.png`, `forest_leaf_atlas.png`, `atlas.json` and `forest.json`. Takes the same `--species`, `--preset`, `--preset-file` and forest options as `export`. Options: `--atlas-size 128..8192` (default 4096) and `--atlas-padding 0..64` (default 8). A forest with no bark or leaf texture and a single-tree scene both fail with a plain reason. |
| `grove render tree.json --out oak.png --size 1280x800 --mode lit` | Draw a preview PNG with the software renderer, with no window. `--species <file>` renders a species directly and `--preset-file <file>` renders a reusable preset; project presets use their saved camera only in the app, while the headless renderer frames the scene. `--variation-seed N`, `--individual N` and `--seed-mode fixed|random` pick one individual. Add `--forest` (with the same forest options as `export`) to draw a whole forest headless. `--season spring|summer|autumn|winter` and `--season-amount 0..1` draw the selected season, for example `grove render tree.json --season autumn --season-amount 0.7 --out autumn.png`. `--season-blend 0..1` and `--season-blend-seconds 0..10` draw the CPU mix of the blend, for example `grove render tree.json --season winter --season-blend 0.5 --out mid.png`. `--stage seedling|sapling|young|mature|old`, `--stage-blend 0..1` and `--stage-spread 0..1` draw the selected growth stage, for example `grove render tree.json --stage mature --stage-blend 0.4 --out oak_stage.png`. |
| `grove import-lods /path/to/lod.json --engine unity --out GroveLodGroup.cs` | Read a `lod.json` and write a Unity C# or Unreal Python editor script that builds the LOD group from the imported meshes. Engines: `unity`, `unreal`. |
| `grove --mcp` | Run the MCP server over stdio. |
| `grove --help` | Print the command summary. |

Notes:

- `lod` writes `<stem>_LOD0.glb`, ... and `lod.json`. `--out` can be a folder
  (the folder name is the stem) or a file path such as `oak.glb` (the parent
  folder is used, `oak` is the stem).
- `billboard` writes one `.glb` with the baked billboard quads and texture.
- `glb` and `gltf` stay static by default. `--wind-bake on` adds one bone per
  bark tube and a looping `wind` rotation clip. `--wind-seconds` defaults to 4
  and `--wind-fps` defaults to 30.
- `import-lods` reads the `lod.json` that `export --format lod` writes, embeds
  its real file names, screen sizes and billboard flag in the generated
  script, and needs `--engine` and `--out`. See [`ENGINE-IMPORT.md`](ENGINE-IMPORT.md).
- `render` accepts `--mode lit` (the default). The software renderer uses no
  GPU.
- Forest files, scenes and presets may hold `paint` (the brush: `mode`,
  `radius`, `density`, `scale`, `rotation`, `species`) and `paint_strokes`
  (one object per drag with its seed and ground `points`). The app's Paint
  tool writes them; `--forest-file` on `export`, `render` and `atlas` replays
  them, and the same seed gives the same painted forest. Strokes change only
  the tiles under the brush, and a file without strokes keeps the old forest.
- `forest.json` written by an export lists the painted `trees` and also
  carries `paint`, `paint_strokes` and the full `forest` block. The exported
  `forest.json` loads again as a forest file with `--forest-file` and replays
  the strokes.
- The forest block holds the ground layer as `ground_layer`: `on`, `seed`,
  `density` (0 to 1), `height` (0.2 to 2.5), `color_variation` (0 to 1),
  `patches` (0 to 1), `clearings` (0 to 1) and `species`, one entry per kind
  (`grass`, `flowers`, `moss`, `ferns`, `bushes`) with `share`, `seed`, `size`
  and `color`. An empty `species` list means the five defaults. The same seed
  and settings give the same ground. CLI flags `--ground on|off`,
  `--ground-seed`, `--ground-density`, `--ground-height`, `--ground-color`
  (or `--ground-colour`), `--ground-patches` and `--ground-clearings` work on
  `new`, `export`, `render` and `atlas`; any ground flag other than
  `--ground off` puts the scene in Forest mode. MCP `new_tree`, `export`,
  `render_preview` and `save_preset` take `ground`, `ground_seed`,
  `ground_density`, `ground_height`, `ground_color`, `ground_patches` and
  `ground_clearings`. Forest GLB exports add one `ground_<kind>` node, mesh
  and material per kind with `COLOR_0` colour variation; OBJ forest exports do
  not include the ground layer.
- Materials hold the Surface values `leaf_translucency`, `subsurface`,
  `bark_bump`, `bark_wetness`, `material_variation` and `material_seed`
  (defaults 0, 0, 0, 0, 0 and 1). The same fields work as CLI flags
  `--leaf-translucency`, `--subsurface`, `--bark-bump`, `--bark-wetness`,
  `--material-variation` and `--material-seed` on `new`, `export`, `render` and
  `atlas`; MCP `new_tree`, `export`, `render_preview` and `save_preset` take
  `leaf_translucency`, `subsurface`, `bark_bump`, `bark_wetness`,
  `material_variation` and `material_seed` (camelCase spellings accepted for
  the multi-word names). When any Surface value differs from its default, the
  glTF/GLB bark and leaf materials carry an `extras.grove` block with
  `leafTranslucency`, `subsurface`, `barkBump`, `barkWetness`,
  `materialVariation` and `materialSeed`; OBJ writes `# grove_` comment lines
  and tinted `Kd` colours. Bark wetness lowers the glTF bark roughness.
- Materials hold node shader graphs in `shaders` (`bark`, `leaf`, `snow`),
  each with `target`, `nodes` and `links`. Nodes are flattened objects with an
  `id`, `pos` and `type` plus their values; links have `from`, `from_socket`,
  `to` and `to_socket`. An empty set is not written. CLI flags `--shader-preset
  bark|leaf|snow`, `--shader-graph FILE`, `--shader-target bark|leaf|snow`,
  `--shader-colour R,G,B` (or `--shader-color`, or `#rrggbb`),
  `--shader-roughness 0..1` and `--shader-noise 0..1` work on `new`, `export`,
  `render` and `atlas`; MCP `new_tree`, `export`, `render_preview` and
  `preset_save` take `shader_graph`, `shader_target`, `shader_preset`,
  `shader_colour`, `shader_roughness` and `shader_noise` (camelCase and
  `shader_color` accepted). Every export prints the shader export report: one
  summary line per graph and one `drop <label> (<node>): <reason>` line per
  node that glTF cannot carry. glTF materials carry the report in
  `extras.grove.shader` with the full graph, baked `baseColorFactor` and
  `roughnessFactor`; OBJ writes `# grove_shader` report comments. Details are in
  `docs/SHADERS.md`.
- A species file is JSON with `version`, `name`, `form`, `seed` (`mode` and
  `value`), `variation`, `generator` (the `TreeParams` settings, including
  leaf geometry) and `materials`. Unknown fields are ignored and missing fields
  take defaults. Only the fields that apply to the form are saved, so a grass
  file has no branch, level, zone or force fields. Old files with extra fields
  still load. `examples/species/` has a tree, a palm and a grass tuft.
- `variation` holds a whole-plant `seed` and a range per shape setting:
  `trunk_height`, `trunk_radius`, `branch_angle`, `branch_count`,
  `foliage_size`, `lean` and `twist`. Ranges are fractions from 0 to 0.5 and
  default to 0 when missing. Lean uses a 15 degree full swing and twist uses a
  30 degree full swing. Seed `mode` is `fixed` (one seed for every plant) or
  `random` (each individual gets its own seed from the base seed, the
  variation seed and the individual index). The same seed and index always
  give the same plant.
- `grove species list` and MCP `list_species` show the built-in presets first,
  then the saved species in `grove_species/` and `examples/species/`.

### Parameter names

`set` takes `key=value` pairs. Use dotted names such as `trunk.height`,
`trunk.radius`, `trunk.lean`, `crown.spread`, `leaf.size`, `leaf.density`,
`leaf.spread`, `leaf.shape`, `leaf.kind`, `leaf.form`, `leaf.placement`,
or the field names from `TreeParams` such as `seed`, `spread`, `trunk_height`,
`branch_count`, `leaf_density`. Values are clamped to the same ranges as the
sliders.

## MCP server

`grove --mcp` speaks MCP over stdio: one JSON-RPC 2.0 message per line, no
port and no network. This client snippet uses the built binary path:

```json
{
  "mcpServers": {
    "grove": {
      "command": "/workspace/chats/0742f3af3173562c4bdf223c/grove/target/release/grove",
      "args": ["--mcp"]
    }
  }
}
```

Change the `command` path if your checkout is in another folder.

### Tools

| Tool | Arguments | Returns |
| --- | --- | --- |
| `list_presets` | none | Eight lines of preset ids, names and descriptions. |
| `preset_list` | optional `dir` | Built-in reusable presets and saved presets in the library folder. |
| `preset_save` | `out`, optional `name`, `kind`, `preset_file`, seed and forest options | Saves the plant, forest or project in memory as a reusable preset file. |
| `list_species` | optional `dir` | Built-in presets and saved species files. |
| `save_species` | `out`, optional `name`, optional `seed`, optional `seed_mode`, optional `variation_seed` | Saves the plant in memory as a species file. |
| `load_species` | `path`, optional `variation_seed`, optional `individual`, optional `seed_mode` | Loads a species file into memory as the current plant. |
| `new_tree` | `preset`, `species` or `preset_file`, optional `seed`, `out`, `variation_seed`, `individual`, `seed_mode`, `season`, `season_amount`, `season_blend`, `season_blend_seconds`, `stage`, `stage_blend`, `stage_spread`, `forest`, `forest_seed`, `forest_count`, `forest_species`, `forest_file`, `forest_density`, `forest_spacing`, `forest_cluster`, `forest_cluster_size`, `forest_tilt`, `leaf_translucency`, `subsurface`, `bark_bump`, `bark_wetness`, `material_variation`, `material_seed`, `shader_graph`, `shader_target`, `shader_preset`, `shader_colour`, `shader_color`, `shader_roughness`, `shader_noise` | Plain text. Keeps the tree in memory; `out` also saves the scene. |
| `set_param` | `key`, `value`, optional `path` | Plain text. Edits the tree in memory, or the scene at `path` and saves it. |
| `get_params` | optional `path` | The tree parameters as JSON text. |
| `export` | `format`, `out`, optional `path`, optional `species`, `preset_file`, `variation_seed`, `individual`, `seed_mode`, `season`, `season_amount`, `season_blend`, `season_blend_seconds`, `stage`, `stage_blend`, `stage_spread`, `forest`, `forest_seed`, `forest_count`, `forest_species`, `forest_file`, `forest_density`, `forest_spacing`, `forest_cluster`, `forest_cluster_size`, `forest_tilt`, `leaf_translucency`, `subsurface`, `bark_bump`, `bark_wetness`, `material_variation`, `material_seed`, `shader_graph`, `shader_target`, `shader_preset`, `shader_colour`, `shader_color`, `shader_roughness`, `shader_noise` | Plain text with the output path, counts and the shader export report (every dropped node with its reason). Forest export writes `forest.json` next to the model. |
| `render_preview` | `out`, optional `size`, optional `mode`, optional `path`, optional `species`, `preset_file`, `variation_seed`, `individual`, `seed_mode`, `season`, `season_amount`, `season_blend`, `season_blend_seconds`, `stage`, `stage_blend`, `stage_spread`, `forest`, `forest_seed`, `forest_count`, `forest_species`, `forest_file`, `forest_density`, `forest_spacing`, `forest_cluster`, `forest_cluster_size`, `forest_tilt`, `leaf_translucency`, `subsurface`, `bark_bump`, `bark_wetness`, `material_variation`, `material_seed`, `shader_graph`, `shader_target`, `shader_preset`, `shader_colour`, `shader_color`, `shader_roughness`, `shader_noise` | Plain text with the output path. A forest scene or mixed forest draws headless. |
| `load_scene` | `path` | Plain text summary. Loads the scene into memory. |
| `save_scene` | `out` (or the loaded path) | Plain text with the saved path. |

The server keeps one scene in memory, so `new_tree` or `load_scene` comes
before `set_param`, `get_params`, `export`, `render_preview` and `save_scene`
when they have no `path` argument. Tool failures return `isError: true` with
one plain line of text.

## Competition over time flags

Forest competition over time is off by default. The flags work on `new`,
`export`, `render`, `atlas` and MCP `new_tree`, `export`, `render_preview`, and
any of them switches the scene to Forest mode.

| Flag | MCP (snake_case) | Range | Default | Meaning |
| --- | --- | --- | --- | --- |
| `--competition on|off` | `competition` | on / off | off | Turn the stand simulation on. |
| `--competition-strength F` | `competition_strength` | 0..1 | 0.60 | How strongly shade slows the smaller tree. |
| `--competition-shading F` | `competition_shading` | 0..1 | 0.60 | How strongly close same-layer neighbours shade each other. |
| `--competition-die-out F` | `competition_die_out` | 0..1 | 0.55 | Shade a tree can take before it dies. 1 turns die-out off. |
| `--competition-tolerance F` | `competition_tolerance` | 0..1 | 0.50 | Default species shade tolerance. |

Species files carry `competition_tolerance` per species. `forest.json` gains
root `survivors` and `competition`, and every scatter tree carries `survival`
and `shade` (dead trees keep `survival: false`). Review URL:
`?mode=forest&competition=1&competition-strength=0.85&competition-shading=0.9&competition-die-out=0.2&forest-count=24&forest-width=26&forest-depth=26&forest-spacing=0.55&forest-age=45&forest-seed=41`.

## Soil and water flags

Soil and water fields are off by default. The flags work on `new`, `export`,
`render`, `atlas` and MCP `new_tree`, `export`, `render_preview`, and any of
them switches the scene to Forest mode.

| Flag | MCP (snake_case) | Range | Default | Meaning |
| --- | --- | --- | --- | --- |
| `--soil on|off` | `soil` | on / off | off | Turn the soil and water field on. |
| `--soil-seed N` | `soil_seed` | integer | 7 | Seed of the procedural field. Image maps ignore it. |
| `--soil-scale M` | `soil_scale` | 4..200 | 28 | Feature size of the procedural field, in metres. |
| `--soil-depth-min F` / `--soil-depth-max F` | `soil_depth_min` / `soil_depth_max` | 0.05..3 | 0.25 / 1.8 | Soil depth range, in metres. |
| `--soil-quality-min F` / `--soil-quality-max F` | `soil_quality_min` / `soil_quality_max` | 0..1 | 0.25 / 0.9 | Soil quality range. |
| `--soil-water-min F` / `--soil-water-max F` | `soil_water_min` / `soil_water_max` | 0..5 | 0.35 / 2.4 | Water table depth range below ground, in metres. Shallow is wet. |
| `--soil-depth-map PATH` | `soil_depth_map` | path | empty | Greyscale depth map (black shallow, white deep). |
| `--soil-quality-map PATH` | `soil_quality_map` | path | empty | Greyscale quality map (black poor, white rich). |
| `--soil-water-map PATH` | `soil_water_map` | path | empty | Greyscale water table map (black shallow/wet, white deep/dry). |

`forest.json` gains a root `soil` block and, on every tree, a `soil` object
with `depth`, `quality`, `water_table`, `growth_speed`, `height_factor`,
`leaf_density` and `stopped`. Review URL:
`?mode=forest&soil=1&soil-seed=41&soil-scale=18&soil-depth-min=0.08&soil-depth-max=1.8&soil-quality-min=0.2&soil-quality-max=0.9&soil-water-min=0.35&soil-water-max=2.2&soil-preview=quality&forest-count=10&forest-width=20&forest-depth=20&forest-age=42&forest-seed=41`.

## Snow load flags

Snow load is off by default. `--snow on` bends branches and leaf cards down
by the season's snow amount times the load; the weight is 0 in summer and at
season Amount 0. Without an explicit `--season` or `--season-amount`,
`--snow on` selects winter when the current season carries no snow.

| Flag | MCP | Range | Default | Meaning |
| --- | --- | --- | --- | --- |
| `--snow on|off` | `snow`, `snow_on`, `snowOn` | on / off | off | Turn the snow load on. |
| `--snow-load F` | `snow_load`, `snowLoad` | 0..1 | 0.6 | How much of the season's snow becomes weight on the geometry. |

glTF/GLB files state the weight in `extras.grove.snow_weight`; OBJ files
write `# grove_snow_weight` in the header.

## Worked example: an oak from seed 42

Make the oak, change its height and spread, export a GLB and render a preview:

```sh
grove new --preset oak --seed 42 --out oak.json
grove set oak.json trunk.height=12 spread=0.6
grove export oak.json --format glb --out oak.glb
grove render oak.json --out oak.png --size 1280x800 --mode lit
```

The `set` line prints `Set trunk.height=12, spread=0.6 in oak.json and saved.`
The export writes `oak.glb`. The render writes `oak.png` at 1280x800 in Lit
mode, with no window and no GPU.

The same flow over MCP:

1. `tools/call` `new_tree` with `{"preset": "oak", "seed": 42, "out": "oak.json"}`
2. `tools/call` `set_param` with `{"key": "trunk.height", "value": 12}`
3. `tools/call` `set_param` with `{"key": "spread", "value": 0.6}`
4. `tools/call` `export` with `{"format": "glb", "out": "oak.glb"}`
5. `tools/call` `render_preview` with `{"out": "oak.png", "size": "1280x800", "mode": "lit"}`

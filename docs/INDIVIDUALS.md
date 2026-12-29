# Individuals gallery

Capture one named plant or forest tree, keep it in a library, and open it again
as a single tree. Each entry stores every generator value, seed, age, stage,
sculpt dab and material, plus a thumbnail drawn from the real generator with
the software preview renderer. The same code runs in the desktop app and in the
browser build.

## Capture

- **Single tree:** open the **Individuals** window with **Window → Individuals**
  (or the library button on the top bar), type a name, then press **Capture
  current plant**. The plant on screen is saved with its variation values, age,
  stage, materials and any sculpt dabs.
- **Forest tree:** switch to Forest mode, use **Select** in the viewport to pick
  a tree (click, Shift+click, or Shift+drag a box), then press **Capture
  selected tree** in the Individuals window, the Forest panel selection row, or
  the **Capture tree** button. The tree keeps its varied generator values,
  resolved stage and blend, materials and `species_id`.
- **CLI:** `grove individual save out.individual.json --species-library oak
  --name "Old oak" --variation-seed 12 --individual 2`, or capture a tree from
  a forest scene with `grove individual save tree.individual.json --forest
  forest.json --tree 3`. Add `--individual-capture 3` to `new`, `export`,
  `render` or `preset save` to replace the scene with tree 3 as one plant.
  When the output path does not end in `.json`, `grove individual save`
  treats it as a library folder.
- **MCP:** `save_individual` / `capture_individual` take a name and optional
  `dir`; the current scene (single plant or selected forest tree) is captured.
  `new_tree` also accepts `variation_seed`, `individual` and `seed_mode`.
- **Browser:** capture, library entries, thumbnails and open/rename/delete work
  in the tab. Entries live in tab memory until the page is closed; **Save**
  downloads one `.individual.json` file.

## Library files

Each entry is a versioned JSON file (`version: 1`) in `grove_individuals/`:

| Field | Meaning |
| --- | --- |
| `version` | Format version, currently 1. |
| `name` | Display name. |
| `species_id`, `species_name` | Library id (when known) and display name. |
| `variation_seed` | Seed of the variation values. |
| `age`, `lifespan`, `growth_rate` | Growth values, with `stage` and `stage_blend` resolved. |
| `growth` | Wind and growth appearance settings. |
| `params` | Every generator value, including roots, obstacles, environment, season, sculpt dabs and `place` at the origin. |
| `materials` | Bark, leaf and snow materials. |

A PNG thumbnail (`<slug>.png`) sits beside the JSON. Old files without newer
fields load with defaults; unknown future versions are refused.

## Open, rename, delete, place back

The Individuals window lists every entry with its thumbnail, species, seed and
age. Buttons on each row:

- **Open** loads the entry as the single plant on screen, including its
  variation values, age, stage, materials and species id.
- **Rename** changes the display name; the file is rewritten under a matching
  slug. **Delete** removes the JSON and its PNG.
- **Place in forest** adds the entry to the current forest mix as a one-tree
  species share, so it can be scattered with the rest of the stand.

**CLI:** `grove individual list [--dir grove_individuals]` and `grove individual
open FILE [--out scene.json]` open one entry as a scene.

**MCP:** `list_individuals`, `open_individual`, `rename_individual` and
`delete_individual` work on a `name` (or `path`) and optional `dir`.

## Limits

- The browser cannot write to `grove_individuals/` on disk. Entries stay in tab
  memory, and the library is empty after a reload until files are opened again.
- Thumbnails come from the CPU software preview renderer, not the GPU viewport.
  They match the generator shape and material colours.
- Captured obstacles and terrain are stored relative to the tree place (the
  origin), so a captured tree reopens with the same local obstacle bend.

## Proof

- `tests/individuals.rs`: capture from a single tree and from a forest tree,
  round trip through JSON, list, rename, delete, open and place back, and the
  `--individual-capture` CLI option.
- `tests/rough_edges.rs` and `tests/mcp.rs` cover the MCP tools.
- Screenshots: `docs/shots/individuals/` at 1440x900 and 1280x800, light and
  dark (`individuals-<theme>-<size>.png`).

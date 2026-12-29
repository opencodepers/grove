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
  in the tab. Each write goes to IndexedDB (database `grove_individuals_db`,
  store `individuals`) and mirrors to `localStorage` under
  `grove_individuals_library_v1`. Entries survive a page reload. If IndexedDB
  is blocked or empty, the localStorage mirror is the fallback. **Save**
  downloads one `.individual.json` file. **Export library** downloads the whole
  library as one `.library.json` file; **Import library** loads one back and
  merges its entries.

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

## Whole-library file

`IndividualLibrary` is versioned JSON (`format: "grove.individuals"`,
`version: 1`, `individuals: [...]`), written by `export_individuals_library_ui`
and read by `import_individuals_library_ui` on desktop, and by
`export_individuals_library_file` / `import_individuals_library_file` for
paths on the command line. Older files without `version` load as version 1;
files from a newer version are refused.

## Browser storage

The browser build keeps the library in IndexedDB through small inline JS
bridges in `src/web.rs` (`grove_idb_load`, `grove_idb_put`,
`grove_idb_remove`). Every write also updates the localStorage mirror; on
startup the app reads IndexedDB first and falls back to localStorage when
IndexedDB is unavailable or empty. Rename rewrites the entry under the same
stable id, delete removes it from both stores, and place back adds it to the
forest mix. No account, no network.

## Limits

- The browser cannot write to `grove_individuals/` on disk. Entries live in
  IndexedDB plus the localStorage mirror in that browser profile, so another
  browser or a cleared profile does not have them; use **Export library** and
  **Import library** to move a library between profiles as one file.
- Thumbnails come from the CPU software preview renderer, not the GPU viewport.
  They match the generator shape and material colours.
- Captured obstacles and terrain are stored relative to the tree place (the
  origin), so a captured tree reopens with the same local obstacle bend.

## Proof

- `tests/individuals.rs`: capture from a single tree and from a forest tree,
  round trip through JSON, list, rename, delete, open and place back, and the
  `--individual-capture` CLI option.
- `tests/individual_library.rs`: whole-library file round trip, open, rename,
  delete and place back after a simulated reload, and refusal of invalid or
  newer files.
- `tests/browser_individuals_smoke.mjs`: browser smoke test against the built
  `dist-web` app with Playwright: capture two individuals, reload the page,
  list them, open one, rename it, place it back in the forest, export and
  import the library file, and delete one.
- `tests/rough_edges.rs` and `tests/mcp.rs` cover the MCP tools.
- Screenshots: `docs/shots/individuals/` at 1440x900 and 1280x800, light and
  dark (`individuals-<theme>-<size>.png`).

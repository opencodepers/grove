# Selective forest editing

Pick one or more forest trees in the viewport, then change only those trees.
Every other tree keeps its stable key, mesh and bytes. The same actions work in
the desktop app, the browser build, the CLI and MCP.

## Picking trees

Switch to Forest mode and choose **Select** in the viewport tool row:

- **Click** a tree to select only that tree.
- **Shift+click** adds or removes one tree.
- **Shift+drag** draws a selection rectangle around every tree inside it.
- Plain drag still orbits the camera. **Clear** drops the selection.

Selected trees draw a highlight in the viewport and the Forest panel selection
row shows `<n> of <total> selected`. Picking uses the real viewport picking
ray against tree bounds, so occluded trees behind nearer trunks pick the
nearest hit.

## Actions

| Action | Effect | Rebuild |
| --- | --- | --- |
| **Regrow** | Gives the selected trees fresh seeds from the forest seed and the action history. Shape, foliage and variation change; nothing else moves. | Only the selected trees. |
| **Swap** | Replaces the selected trees with another species from the forest list or a species library id. The library definition is embedded in the saved action. | Only the selected trees. |
| **Age** | Sets an age override in years on the selected trees, or **Clear age** removes it. Resolved stage and blend follow the age curve. | Only trees whose resolved stage or blend changes. |
| **Delete** | Removes the selected trees from the instance list. Other trees keep keys, places and meshes. | Only the deleted trees leave; no other tree rebuilds. |
| **Capture tree** | Saves the first selected tree to the Individuals library. | None. |

Each action rebuilds the 8 m world tiles (`paint::TILE_SIZE = 8.0`) that hold
the edited trees, and the request reports how many trees were rebuilt. The
status bar and Forest panel show the last note, for example **Regrow: rebuilt 2
of 500 trees in 2 tiles**. **Undo** and **Redo** step through actions one at a
time; a new action clears the redo stack.

## Saved state

- The selection is saved as `selected_trees` in scenes, presets and forest files.
  Stable tree keys identify trees across save and reload.
- Actions are saved as `tree_actions` in the order made (`Regrow { seed_offset
  }`, `Swap { species, name, definition }`, `Age { age }`, `Delete`).
- `instances(&forest)` replays selection-independent actions, so the viewport,
  exports (`glTF`, `GLB`, `OBJ`, forest atlas) and `forest.json` always show the
  same trees as the screen.
- Layout fields (count, size, spacing, species shares, seed) resample the
  scatter; actions then apply to the keys of the new scatter. Change the layout
  first for a new stand.

## CLI and MCP

```
grove forest regrow forest.json --trees 1,4 [--seed N] [--out forest.json]
grove forest swap   forest.json --trees 1,4 --species-library birch
grove forest swap   forest.json --trees 1,4 --species-index 0
grove forest delete forest.json --trees 1,4
grove forest age    forest.json --trees 1,4 --age 25 | --clear-age
grove forest select forest.json --trees 1,4
```

Tree lists take display indices such as `1,4,7` or a JSON array. A scene input
is updated in place unless `--out` names another file; a plain forest parameter
file is written as JSON.

MCP tools: `select_trees`, `regrow_trees`, `swap_trees`, `delete_trees` and
`age_trees`. Each takes `trees` (string list or array); `regrow_trees` takes an
optional `seed`, `swap_trees` takes `species_library` or `species_index`, and
`age_trees` takes `age` or `null` to clear it.

## Proof

- `tests/selective_regeneration.rs`: instances and actions, regrow/swap/age/
  delete without touching other trees, save and reload in scenes, presets and
  forest files, exports and `forest.json` matching the viewport, undo/redo, and
  a headless GPU app pick/select/regrow/swap/delete/undo/redo round trip.
- `tests/mcp.rs`: the MCP selection and action tools with saved state and export.
- Screenshots: `docs/shots/selective-forest/` at 1440x900 and 1280x800, light
  and dark.

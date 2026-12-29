# Dynamic environment updates

Edit an environment, terrain, obstacle, sun, temperature, slope limit or
ecosystem field on a built forest and Grove refreshes the scene tree by tree.
Only trees whose result actually changes are generated again; every other tree
keeps its existing mesh, posed copy and cache.

## How the refresh decides

For every tree, `ForestScene::refresh` builds a small signature from:

- the instance geometry: species, definition, position, rotation, scale, tilt
  and tree seed;
- the generator shape values that do not depend on the environment;
- the resolved stage, blend, age and material set;
- the environment result at the tree place: local terrain height, slope, snow
  or surface, light and the nearby obstacle list;
- the growth settings that scale the mesh.

If the signature is unchanged, the tree's `TreeMesh` is reused byte for byte.
If it differs, the tree alone is regenerated with the real generator. A tree
that leaves the scatter (thinned by an ecosystem edit) is removed; its
neighbours with the same key and place keep their mesh, while a neighbour whose
candidate had to move re-rolls and rebuilds.

The refresh returns `ForestRefresh { trees_rebuilt, tiles, ms }`. The app shows
the count in the status bar and in the Forest panel, for example **Environment
edit: rebuilt 4 of 120 trees in 2 tiles**, and keeps the old mesh for every
other tree.

## What rebuilds what

| Edit | Result |
| --- | --- |
| Move, add or remove a root or branch obstacle | Trees within the reach of the old or new obstacle rebuild; far trees stay byte-identical. Obstacles are stored in world space; the generator receives them relative to each tree origin. Root obstacles bend roots, branch obstacles bend the trunk and branches when **Branch obstacles** is on. |
| Terrain height or hill settings | Trees whose local ground height, slope or surface changes rebuild. |
| Slope limit, snow, surface | Trees whose slope or surface changes rebuild. |
| Sun direction, light strength | Trees whose light value changes rebuild. |
| Temperature | With a fixed stage the mesh does not change and the site growth speed readout updates without a rebuild. With an age override, trees whose adaptive stage or blend changes rebuild. |
| Ecosystem field: elevation, slope, moisture, mask, exclusions and competition | Trees that fall outside the new field are removed, trees whose surviving place changes rebuild, and unchanged survivors keep their mesh. |

A **Full rebuild** button in the Forest panel ignores the incremental path once
and regenerates every tree from the generator. Use it when you want a clean
re-derivation after many edits, or after changing settings the incremental path
does not compare (see below).

## Where a full rebuild is still needed

The incremental path compares the fields listed above. These changes still
resample or rebuild the whole forest:

- forest layout: tree count, area width and depth, density, spacing, cluster
  strength and size, tall tilt, mixed-species shares and ordering;
- variation settings, growth multiplier, LOD count and billboard settings;
- a sculpt stroke or paint stroke (these update their own affected tiles
  instead, but a changed sculpt from a scene reload rebuilds);
- a different species definition or material set.

The hover text on the Forest panel note and **Full rebuild** button says this
in the app.

## Browser and desktop

The same `ForestScene::refresh` runs in the desktop app and the browser build;
there is no separate browser path. CLI exports and `forest.json` always build
from the current forest values, so they match the viewport after any edit.

## Proof

- `tests/dynamic_environment.rs`: adding and removing an obstacle counts only
  trees in range; moving one obstacle rebuilds the trees near the old or new
  place and keeps far trees byte-identical; terrain, sun, temperature, slope
  limit and ecosystem edits rebuild only what changes and keep survivors.
- `docs/PERFORMANCE.md` has the measured refresh and full-build times.
- Screenshots: `docs/shots/dynamic-environment/` at 1440x900 and 1280x800,
  light and dark.

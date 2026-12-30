# Streaming large forests

A streaming forest holds tree positions in an index of **stream tiles** and
builds meshes only for the tiles the camera can see. Turning streaming on
raises the forest limits from 5,000 trees and 1,600 m a side to **200,000
trees** and **10 km a side (100 km²)**. Streaming is off by default, so old
forests look and load the same.

## Stream tiles and paint tiles

- A **stream tile** is a square of ground `Tile size` meters a side, 32 m by
  default (8 to 64 m in the **STREAMING** section of the Forest panel). Stream
  tiles live in `src/tree/streaming.rs`.
- The **8 m paint tiles** from vegetation painting stay as they are. An edit
  finds its 8 m tiles, then rebuilds only the stream tiles that cover them.
- `StreamingForest::new` indexes every placed tree into its tile by position.
  Indexing builds no mesh: tests index 20,000 trees in well under a second.
- `StreamingForest::update_for_camera` tests each tile's ground box and height
  box against the camera frustum and the `View dist` range, and returns the
  tiles that entered and left the resident set. Only resident tiles hold
  meshes.

## Viewport

The app keeps one `StreamingForest` index and one built `ForestScene` that
holds only the trees of the resident tiles.

- The first build calls `ForestScene::build_streaming_with_variation_and_materials`,
  which builds only the trees in the visible tiles.
- A camera move or a forest edit calls `refresh_streaming_scene`, which uses
  `ForestScene::refresh_visible(..., Some(&resident))`. Trees that stay in view
  and do not change keep their meshes; only new or changed trees are built.
- A paint or tree edit touches the 8 m tiles under the brush, updates the
  stream tiles that cover them from the paint tile map, and refreshes the
  scene for the resident trees only.
- The **STREAMING** section of the Forest panel has **On** / **Off**, **Tile
  size** and **View dist** sliders and the live line
  `Visible tiles: R of T · trees built: N of M`. The status bar shows the same
  line while streaming. The forest tree count and width/depth sliders allow
  the full 200,000 trees and 10 km while streaming is on.

## Export

`export_forest_glb_streaming` writes a streaming forest tile by tile:

1. It splits the stand into stream tiles in sorted tile order.
2. For each tile it builds that tile's trees at LOD0, builds a one-tile glTF
   document, renames the tree nodes with a `tile_<x>_<z>_` prefix and merges
   its nodes, meshes, accessors, buffer views and buffer into one document.
3. Materials are merged by name, so the merged file holds one copy of each
   material. The ground layer is written once, from the first tile.
4. The merged document is written to a temporary `.glb.tmp` file and renamed
   into place, so a failed export leaves no partial model.

Only one tile's tree meshes are alive at a time. The report
(`StreamingExport`) gives the tile count, tree count, the most trees alive at
once, the file size and the tile order. `export_forest_json_streaming_with`
writes the matching `forest.json` in the same tile order, so neither output
needs the whole forest built at once.

The CLI and app export use the streaming path automatically when the forest
has streaming on, the LOD is 0 and no grown or shared-mesh bake is requested.

## Browser

The browser build shares the same streaming code. Review URL options:

`?mode=forest&streaming=1&streaming-tile=32&streaming-view=80&forest-count=20000&forest-width=1200&forest-depth=1200&forest-spacing=0&forest-cluster=0&forest-seed=41`

`grove_streaming_smoke_test()` in the wasm module checks a mixed-size stand:
only visible tiles are resident, a camera move enters and leaves tiles, and a
small Add dab touches one stream tile.

## What is verified

- `tests/streaming.rs`: indexing 20,000 trees into tiles with no meshes,
  frustum culling keeping only tiles in view, camera moves entering and
  leaving tiles deterministically, a paint stroke touching only the stream
  tiles under the brush, and settings clamp and round-trip.
- `tests/streaming_export.rs`: the streaming GLB export is valid glTF 2.0
  (every index resolves, every buffer view fits, node names are unique and
  carry the tile prefix), holds the same trees as a plain LOD0 export, writes
  the ground layer once, and the app builds only visible tiles, switches
  tiles on a camera move and keeps a small edit to few paint tiles.
- Numbers for the 20,000-tree run are in [`PERFORMANCE.md`](PERFORMANCE.md).
- Screenshots and `scene.json` are in [`docs/shots/streaming/`](shots/streaming/).

## Limits

- Streaming indexes and culls trees; tree generation itself still runs on the
  CPU for each visible tree. With a very long view distance many tiles are in
  view and the build cost grows.
- The timeline simulation runs on the whole stand before streaming tiles are
  cut, and is capped at 1,200 living trees.
- Streaming export writes the trees at LOD0 tile by tile; it does not merge
  adjacent tiles into bigger meshes.

## Browser note

The browser build uses the same streaming code, but a single WebGPU buffer is
capped at 256 MB there. A very dense or very long view can put more leaf
vertices in one buffer than that: 20,000 trees over 1,200 m with an 80 m view
distance (about 140 visible trees) fits, while a 120 m view of a 400 m stand
did not. Shorten the view distance or the tree count in the browser if a
review URL fails to load.

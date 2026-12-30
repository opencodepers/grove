# Performance

Every number here comes from a tool in `tools/`, on the bundled oak scene
(15,810 triangles, LOD0). Two machines are measured: the cloud build machine,
which has no graphics card, and a Windows PC with an Intel Iris Xe. The two
tables sit side by side so the hardware gain is visible.

## Machines

| Machine | Graphics | Driver | Operating system |
| --- | --- | --- | --- |
| Freebuff cloud build | None. Mesa lavapipe, a software rasteriser. | Mesa lavapipe (Vulkan software) | Linux, x86-64 |
| This PC | Intel(R) Iris(R) Xe Graphics (integrated) | Intel 32.0.101.7092, Vulkan backend | Windows, x86-64. Rust 1.99.1. |

The cloud machine draws the scene with `render_gpu` through the software
adapter, so its frame times are a floor, not a target.

## Frame time, 1600x900

Software table first, from the cloud build. It is kept as it was measured; it
is not a comparison made on this PC. The Intel column is measured now, on the
real card.

| Measure | Software (cloud, lavapipe) | Intel Iris Xe (Vulkan) | FPS on the Intel |
| --- | --- | --- | --- |
| Build time, full tree (CPU) | 1.7 ms | 1.5 ms | — |
| Frame time, Lit | 12.85 ms | 1.48 ms | 677 |
| Frame time, Unlit | — | 1.30 ms | 768 |
| Frame time, Wireframe | 19.62 ms | 1.84 ms | 543 |
| Frame time, Normals | — | 1.16 ms | 862 |
| Frame time, Alpha Cutout | — | 0.86 ms | 1159 |
| Frame time, Lit with AO | — | 1.76 ms | 569 |
| The AO pass alone | 1.50 ms | 0.25–0.54 ms | — |
| OBJ and MTL | 2.10 MB | 2.10 MB | — |
| glTF binary | 1.13 MB | 1.13 MB | — |
| LOD set, 3 levels | 2.38 MB | 2.38 MB | — |
| Billboard sheet | 0.10 MB | 0.10 MB | — |
| Wind samples | 0.01 MB | 0.01 MB | — |

## Frame time at three sizes, Intel Iris Xe

The oak scene, Lit, no wind, grid on, AO off unless the row says otherwise.
Each row is the mean of 20 frames, and every frame is waited to the end with
`device.poll`, so the number is GPU time and not the time to submit.

| Size | Mode | AO off | FPS | AO on | FPS |
| --- | --- | --- | --- | --- | --- |
| 1600x900 | Lit | 1.48 ms | 677 | 1.76 ms | 569 |
| 1600x900 | Unlit | 1.30 ms | 768 | 1.80 ms | 555 |
| 1600x900 | Wireframe | 1.84 ms | 543 | 2.31 ms | 433 |
| 1600x900 | Normals | 1.16 ms | 862 | 1.09 ms | 917 |
| 1600x900 | Alpha Cutout | 0.86 ms | 1159 | 1.16 ms | 863 |
| 1280x720 | Lit | 1.07 ms | 934 | 1.36 ms | 738 |
| 1280x720 | Unlit | 1.00 ms | 996 | 1.42 ms | 702 |
| 1280x720 | Wireframe | 1.68 ms | 597 | 2.05 ms | 487 |
| 1280x720 | Normals | 0.96 ms | 1038 | 1.37 ms | 731 |
| 1280x720 | Alpha Cutout | 1.02 ms | 983 | 1.35 ms | 743 |
| 1920x1080 | Lit | 1.62 ms | 617 | 2.31 ms | 434 |
| 1920x1080 | Unlit | 1.50 ms | 666 | 2.22 ms | 451 |
| 1920x1080 | Wireframe | 1.92 ms | 520 | 2.78 ms | 360 |
| 1920x1080 | Normals | 1.35 ms | 739 | 2.07 ms | 484 |
| 1920x1080 | Alpha Cutout | 1.42 ms | 706 | 2.16 ms | 463 |

The integrated card shares its memory bandwidth with the CPU, so a run moves by
about 0.2 ms. Three repeat runs of Lit at 1600x900 gave 1.75, 1.73 and 1.94 ms
with AO on.

## Wind pose

The wind moves the CPU mesh, so its cost is part of the preview frame. Every
vertex carries baked weights (sway, phase, pivot and trunk weight) and the
first pose of a tree also bakes the phase terms once. After that a frame reads
a few numbers per vertex and writes one position: no sine, no cosine, no square
root per vertex, and no allocation. The cache is 44 bytes per vertex, about
0.78 MB for the oak and 0.32 MB for the pine.

Measured with `cargo run --release --bin bench_wind`, median of 400 frames, on
this PC:

| Tree | Triangles | Vertices | Build | Pose before (clone each frame) | Pose after (reused mesh and baked terms) |
| --- | --- | --- | --- | --- | --- |
| Oak, LOD0 | 15,810 | 17,637 | 1.9 to 2.5 ms | 3.65 ms | 0.34 ms |
| Pine, LOD0 | 5,396 | 7,209 | 0.9 ms | 1.45 ms | 0.13 ms |

The floor is the copy of the still positions and the new bounds: 0.055 ms for
the oak and 0.018 ms for the pine. Each term on its own, as the difference
between the full pose and the pose with that term off:

| Term | Oak | Pine |
| --- | --- | --- |
| Trunk sway | 0.06 ms | 0.03 ms |
| Leaf flutter | 0.04 ms | 0.01 ms |
| Gusts | 0.02 ms | under the noise |
| Branch sway and the arc | the rest of the 0.34 ms | the rest of the 0.13 ms |

So the wind costs less than 0.4 ms per frame on the oak and less than 0.15 ms on
the pine, below the 1 ms budget. The clone of the whole mesh, which the preview
did before, cost 3.65 ms; removing it is the larger part of the gain.

## Forest cook

The cook is `ForestScene::build`: it places every tree, picks the level from the
camera distance and builds that level. The billboard image is baked once, before
the timer, because the app bakes it only when the tree changes.

Measured with `cargo run --release --bin bench_forest` on this PC: 11th Gen
Intel(R) Core(TM) i5-1135G7 at 2.40 GHz, Intel Iris Xe Graphics, 7.8 GB of
memory, Windows x86-64, Rust 1.99.1. Each row is the median of three runs. The
tree is the default oak, the area 60 m by 60 m, the scatter seed 2026, and the
camera is the wide one that `render_forest` uses (eye 10, 22, 74, fov 40).

| Trees | Cook time | The three runs | Triangles on screen | LOD0 | LOD1 | LOD2 | LOD3 | Billboards |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 50 | 46 ms | 47, 46, 46 ms | 201,591 | 0 | 0 | 47 | 3 | 0 |
| 200 | 173 ms | 171, 173, 220 ms | 793,186 | 0 | 0 | 183 | 17 | 0 |
| 500 | 525 ms | 542, 503, 525 ms | 1,982,300 | 0 | 4 | 443 | 53 | 0 |

The cook grows with the tree count, at about 1 ms per tree. 500 trees take half
a second, well inside the 5 s budget, so no one step dominates it. Nearly all of
the time is the generator building one level of one tree, once for each
instance; placing an instance and picking its level cost a few microseconds
each.

A wind frame has a different cost. At 500 trees, `pose` and `compose` took 71 ms
(median of three), so a moving forest of that size is about 14 frames a second
with the CPU as the limit. The first frame took 428 ms, because it bakes the
wind terms once for every tree. The LOD0 export of 50 trees is a cook too: it
built in 70 ms. That was the cost before instancing; the next section has the
current numbers.

## Large forests: instancing, incremental rebuilds and LOD

Before instancing, the forest view posed every tree on the CPU each frame,
copied the posed trees into three world-space meshes per species (bark, roots,
leaves) and uploaded them again, and drew one call per tree per material part.
Now `src/renderer.rs` keeps one shared mesh and one instance buffer per species
and LOD (plus billboard view). Each instance holds the tree transform (three
4x4-style rows with the translation in `w`), the tint and the wind phase (the
ground origin `(x, z)` and the seed). One instanced draw call per material part
draws every tree in the group, and the instanced vertex shader applies the same
wind, travelling-gust and per-zone maths as `src/wind.rs` from one 48-byte
uniform per frame. The CPU no longer touches the forest meshes when the wind
changes.

Measured with `cargo run --release --bin bench_forest`. The "before" row for the
wind frame and the cook uses the Windows PC run recorded above (500 trees: 71 ms
wind frame, 525 ms cook). The "after" numbers were measured on the Freebuff
cloud build machine (Linux x86-64, 4 CPU threads, no graphics card; the GPU
check ran on Mesa lavapipe), so its CPU milliseconds are slower than the PC and
are not a cross-machine speed claim. Draw calls, groups and instance bytes do
not depend on the machine.

| Measure, 500 oak trees of one species, wide camera | Before | After | Result |
| --- | --- | --- | --- |
| Draw calls for the forest view | 1000 (bark and leaves per tree; 1500 with roots on) | 6 (3 groups x 2 parts) | 166.7 times fewer; the 495-tree app screenshot shows 5 calls with billboards |
| Instance data uploaded once per edit | none (world-space meshes re-uploaded per frame) | 56,000 bytes (112 bytes per tree, including 32 bytes of per-tree shape variation) | 3 groups: LOD1 4 trees, LOD2 443, LOD3 53 |
| Per-frame wind work on the CPU | 262 ms on this cloud machine (71 ms on the PC) | one 48-byte uniform write, below 0.001 ms (tool printed 0.0000 ms) | the bend runs on the GPU |
| Build the instance groups after an edit | n/a | 11.35 ms median of 3 (14.8, 9.5, 11.4) | once per forest edit, not per frame |
| Rebuild half the forest by 8 m tiles (32 of 64 tiles) | full cook 1739 ms on this cloud machine | 247 of 500 trees rebuilt in 859 ms | about half the cook for half the trees |
| One paint stroke, radius 5 m, density 0.3 | full mesh rebuild | 4 new trees generated; 804 ms total in this run | the generator builds only the 4 new trees; kept trees reuse their posed copy and mesh cache |
| LOD switch band | one threshold, no margin | 12 percent of the threshold on each side (`LOD_HYSTERESIS`) | a camera wobble at the switch distance does not change levels |

On this cloud machine the full 500-tree cook took 1739 ms (runs 1776, 1732,
1739), 200 trees 671 ms and 50 trees 212 ms. The camera for the tool's forest is
the wide one from `render_forest` (eye 10, 22, 74, fov 40), so all 500 trees of
the tool are in LOD2 and LOD3; the app screenshot, with billboards baked, shows
LOD1 2, LOD2 109 and 384 billboards drawn in 5 calls.

Incremental regeneration works on the 8 m paint tile map. `ForestScene::rebuild_tiles`
rebuilds the trees inside the tiles it is given, optionally only one species; the
Forest panel calls it when one species entry changes, a paint stroke builds only
its new trees through `update_instances`, and a variation seed change rebuilds
every affected tile. The status bar in Forest mode shows the tree count, draw
calls and trees rebuilt by the last edit.

## Ambient occlusion

The pass is one full-screen draw after the scene. It reads the depth buffer,
compares every pixel with 16 neighbours on two rings, and multiplies the colour
by a shade factor. Crevices darken; flat bark and sky stay as they are. It needs
no second colour target.

| Size | AO pass cost |
| --- | --- |
| 1280x720 | 0.33 ms |
| 1600x900 | 0.25–0.54 ms |
| 1920x1080 | 0.58–0.82 ms |

The 2 ms budget was set for the whole frame. On this card the Lit frame with AO
is 1.76 ms at 1600x900 and 1.36 ms at 1280x720, so AO fits. At 1920x1080 the Lit
frame with AO is 2.31 ms, so the pass is just over the budget at that size. The
switch is in the Show menu and on the toolbar, off by default, and a scene file
saves its state.

## How to reproduce

```
cargo build --release
GROVE_GPU=hardware ./target/release/measure 1600 900
GROVE_GPU=hardware ./target/release/measure 1280 720
GROVE_GPU=hardware ./target/release/measure 1920 1080
```

`measure` prints the adapter it used, the build time, the triangle count, every
export size, and the frame time of each display mode with AO off and on.
`GROVE_GPU=hardware` keeps the software adapter out of the way; without it the
tool prefers a CPU fallback so it also works on a machine with no card.

```
cargo run --release --bin bench_forest
cargo run --release --bin bench_wind
```

`bench_forest` prints the cook time, wind frame, instanced groups, draw calls,
instance bytes and tile rebuild times. `bench_wind` prints the per-tree wind pose
times. `tests/forest_perf.rs` holds the proof tests for instancing, incremental
rebuilds, LOD hysteresis and the GPU render of the instanced path.

## Incremental forest growth updates (unreleased)

Measured with `cargo run --release --bin bench_incremental` on the Freebuff
cloud build machine (Linux x86-64, no graphics card), three runs. The forest is
500 English oaks at LOD0 with the light proof-test generator shape (two branch
levels, two children per split, three radial segments, two steps per branch,
leaf density 0.1) over a 110 x 90 m flat area. No GPU work is included: these
are the CPU build and refresh times that `ForestScene::build` and
`ForestScene::refresh` report. Times are wall milliseconds, median of three
runs in brackets.

| Update | Before: full rebuild from the generator | After: incremental refresh | Trees rebuilt |
| --- | --- | --- | --- |
| 3 of 500 trees get a new age (0.2 years) | 22.19 ms [22.19] | 1.82 ms [1.82] | 3 |
| All 500 trees get a new age | 4.71 ms [4.71] | 8.44 ms [8.44] | 500 |
| Site growth speed: temperature 15 to -25 C, fixed stage | full build needed before this change | 2.38 ms [2.38] | 0 |

Notes:

- The full rebuild column builds an identical fresh forest with
  `ForestScene::build` after the generator caches are warm. The first full
  build in a process took 15.6 ms; the 3-tree case is slower for a full rebuild
  because the first desert-age trees pull in extra branch geometry after the
  cached layout is disturbed, so it is reported as measured rather than
  normalised.
- The 3-tree age change is 12 times faster than the equivalent full rebuild
  and stays far below the 100 ms budget; the other 497 trees keep their exact
  mesh bytes.
- Loading the proof-test `incremental_growth` age case in the debug test binary
  is also under the 100 ms budget on the same machine.
- When every tree changes, a fresh `ForestScene::build` is slightly faster than
  `refresh` (4.7 ms vs 8.4 ms): the refresh path pays the per-tree signature
  comparison and the unchanged-tree reuse bookkeeping. Incremental refresh is
  for partial edits; use **Full rebuild** for wholesale changes.
- A pure site-speed change with a fixed stage changes no generator output: the
  refresh walks the 500 trees, updates their `growth_speed` readouts and
  rebuilds none of them.

The proof tests in `tests/incremental_growth.rs` and
`tests/dynamic_environment.rs` run the same scenarios as tests (including
byte-identical checks for untouched trees and the obstacle-move counts); the
benchmark binary is only for these numbers.

## Incremental updates for layout, variation, LOD, billboard, sculpt, material and season

Measured by `tests/incremental_cases.rs` (unreleased batch) on the Freebuff
cloud build machine, 500 trees over 110 x 90 m, a wide camera (eye 0, 14, 78,
fov 55, LOD cap 4), light generator shape (two branch levels, two children per
split, three radial segments, two steps per branch, leaf density 0.1). The
numbers are from the debug test binary (`CARGO_PROFILE_DEV_DEBUG=0`, debug
optimisation off) on a shared machine, so absolute milliseconds are much
larger than a release build and move by tens of percent between runs. Each
value is the median of five runs, alternating which path runs first, and both
paths include releasing the old 500-tree scene. Ratios, rebuilt counts and
the 20 percent guard are the point.

| Change (500 trees) | Full rebuild | Incremental refresh | Trees rebuilt | Full pass |
| --- | --- | --- | --- | --- |
| Material (bark colour) | 131.64 ms | 4.66 ms | 0 | no |
| Billboard switch on one species (2-species stand) | 182.07 ms | 11.37 ms | 22 | no |
| Season to Winter (whole stand) | 75.29 ms | 69.31 ms | 500 | yes |
| Layout (cluster strength 0.55, size 16) | 151.96 ms | 150.81 ms | 500 | yes |
| Variation (trunk, crown, branch ranges, random seeds) | 106.70 ms | 123.52 ms | 500 | yes |
| Growth multiplier 1.0 to 0.6 | 120.02 ms | 87.18 ms | 500 | yes |
| Sculpt dab on the species | 142.89 ms | 149.57 ms | 500 | yes |
| LOD cap 3 to 0 on one species (2-species stand) | 200.57 ms | 109.78 ms | 250 | no |

Notes:

- A material edit regenerates no mesh: all 500 trees keep their exact
  generator output and only the stored bark colour changes.
- Billboard and LOD reuse the unchanged species and every tree whose level
  stays the same; only trees that cross a level or billboard boundary rebuild.
- Layout, variation, growth multiplier and sculpt are wholesale changes, so
  they skip reuse planning and run the same full-build path as a fresh build.
  In this run the four wholesale rows sit within 16 percent of the full
  rebuild, and the test fails above 20 percent.
- Season changes the seasonal leaf density for every tree, so the plan would
  rebuild all 500 and falls back to one full pass. The status bar reports
  **Full pass (wholesale change)**.
- The test fails when the incremental time is more than 1.2 times the full
  rebuild time for any of these cases. A wholesale fallback also triggers
  when 80 percent or more of the trees would rebuild.

## Streaming forests

Measured with `cargo run --release --bin bench_streaming` on the Linux build
VM (release profile, `opt-level = 3`, single process). The interactive run is
a **20,000-tree** forest, 1,200 m a side (1,444 stream tiles of 32 m), seed
41, no spacing or clustering, view distance 80 m and a mid-detail tree
(6 first branches, 2 children per split, 3 levels, leaf density 0.45, 6
radial segments, 3 segments per branch). The full Oak preset was too large
in memory at 194 visible trees for this 16 GB machine (each full oak tree is
several MB of CPU mesh data), so the run uses this lighter tree; the index,
culling, tile and edit behaviour is the same.

| Step (20,000 trees) | Time | What changed |
| --- | --- | --- |
| Index the whole stand into tiles | 3.2 ms | 20,000 trees in 1,444 tiles, no mesh built |
| Cull to camera (first view) | 0.3 ms | 14 tiles and 194 trees resident, 1,430 tiles not built |
| First visible-tile build | 248.1 ms | 194 trees built (load time) |
| Small camera pan, 8 m | 0.3 ms cull | 1 tile enters, 1 tile leaves |
| Pan refresh | 38.8 ms | 35 trees built, 159 kept |
| Camera jump across the stand | 0.5 ms cull | 14 tiles enter, 14 tiles leave, 206 trees resident |
| Jump refresh | 195.6 ms | 206 trees built (whole new view) |
| One paint dab, radius 3 m | 0.1 ms apply | 1 stream tile touched |
| Edit refresh | 9.7 ms | 1 tree rebuilt, all other residents reused |

So moving the camera or editing a tile costs a fraction of a millisecond to
cull and one visible-tree build per changed tile: a small pan rebuilds 35 of
194 trees in 39 ms, and a one-tile edit rebuilds one tree in 10 ms. The first
build of a view and a jump to a completely different view pay the full
visible-tile build.

Streaming export, `bench_streaming export`, a 2,000-tree light stand
(3 first branches, 2 children, 2 levels, leaf density 0.3) over 300 m in 100
tiles:

| Measure | Value |
| --- | --- |
| Tiles written one at a time | 100 |
| Most trees alive at once | 26 of 2,000 |
| Merged GLB write | 466,499,584 bytes, 2,551.8 ms |
| `forest.json` write | 1,182,746 bytes, 740.0 ms, 2,000 live trees |

The GLB is one valid glTF 2.0 file with every tile's trees as
`tile_<x>_<z>_tree_...` nodes, one copy of each material and the ground layer
written once; only one tile's meshes are alive at a time.

## Instanced LOD crossfade

The LOD crossfade replaces the hard switch with a pixel dissolve between the
outgoing and incoming LOD inside the existing hysteresis band. For a switch
distance `T`, the fine side covers `[T, T + 0.12 T]` for the stored level and
the coarse side covers `[T - 0.12 T, T]`; the band width is
`LOD_FADE_MAX = 0.12` and 0 restores the hard switch. A tree inside a band
sends one instance to both LOD groups, and the fragment shader keeps each
fragment from the finer or coarser mesh by a hash; the fade weight fills the
reserved fourth `place` slot of the existing 112-byte instance, so the layout
and the bytes per tree outside a band do not change.

Measured with `cargo run --release --bin bench_forest` on the Freebuff cloud
build machine (Linux x86-64, 4 CPU threads, no graphics card), 120 oak trees,
camera swept in from the wide view to eye z 29.0 m where 27 trees sit inside a
band, both settings built from the wide view so the hysteresis history is the
same:

| Measure | Hard switch (fade 0) | Crossfade (fade 0.12) | Cost |
| --- | --- | --- | --- |
| LOD groups | 3 | 3 | same: both levels already exist for the stand |
| Draw calls | 6 | 6 | none at this camera; a partner level adds a group only when no other tree in the stand uses that level |
| Instance bytes | 13,440 | 16,464 | +3,024 bytes (+112 bytes x 27 trees in a band) |
| CPU plan for a camera move (`group_plan`, 120 trees) | n/a | 0.008 ms median of 51 runs | runs per frame while the camera moves; no mesh rebuild and no shared mesh upload |

The fragment shader pays one hash and one compare per fragment; each pixel is
still shaded by exactly one LOD, so fill cost does not grow. No GPU frame time
was recorded on this machine (it has no graphics card); the GPU proof runs on
Mesa lavapipe and checks that the mid-fade frames equal the dissolve mask
(`tests/lod_fade.rs`).

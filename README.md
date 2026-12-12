# Grove

Grove is a free, open source (MIT) desktop app that grows procedural trees and plants.
It is an alternative to SpeedTree for the generator workflow: you set parameters and a seed, and Grove builds the tree for you.
You do not model every branch by hand.

Milestone 1 built the generator, the wgpu viewport and the exports.
Milestone 2 added six shape presets, saveable presets, native file dialogs and textures inside the exports.
Milestone 3 added wind: a stiff trunk with branches and leaves that sway, gust and flutter.
Milestone 4 makes the trees game-ready: 1 to 4 LODs from one tree, a triangle count for every level, and a GLB set with a `lod.json` manifest.
Milestone 5 adds the last level: a baked billboard with two crossed quads and one texture, exported as a real mesh inside the LOD set, plus [engine instructions](docs/ENGINES.md) for Unity and Unreal 5.
Milestone 6 proves the real wgpu renderer without a window: `render_gpu` draws through the same pipelines and shaders as the viewport into an offscreen texture, and [docs/images/gpu](docs/images/gpu) compares its images with the software preview.
Milestone 7 adds growth: one slider takes a tree from a sapling at 0 to the full tree at 1, and wind, LODs and the billboard all work on the grown shape.
Milestone 8 skins the interface like Adobe Spectrum, with a light and a dark theme, the bundled Source Sans 3 font and the same layout as before.
Milestone 9 moves the interface into a pure `ui::build` function and draws it offscreen with `egui_wgpu`, so the light and dark skins can be seen without a window.
Milestone 10 fixes the grey polygon that appeared on the ground grid at 1280x720, puts the export button and the theme switch in a fixed strip at the bottom of the right panel, and tests the mouse and the scene round trip headless with `egui_kittest`.
For what version 0.1.0 contains, the measured numbers and the honest gaps, read [the release notes](docs/RELEASE_NOTES.md).
Milestone 11 bakes the wind into the exported meshes as three extra UV sets, and adds a Unity URP shader in [engine/unity](engine/unity) and an Unreal 5 material guide in [engine/unreal](engine/unreal) that run the same maths as the app. See [Wind](docs/WIND.md).

## What it does

- **Six presets.** Oak, pine, birch, palm, bush and dead tree. Each is a full parameter set with its own colors, and each looks clearly different. Click one, then keep editing.
- **Viewport (wgpu).** Orbit with the left mouse button, pan with the right button (or the middle button), zoom with the scroll wheel. Shaded and wireframe display. A ground grid helps you judge scale and the root position.
- **Generator, not a modeler.** Trunk height, base radius, taper, curve, lean and stem count. Branch count, branch start height, split angle, spread, children per split, length ratio, levels, crown taper, droop and gnarl. Leaf density, card length and card width. Mesh quality for the tubes.
- **Seed control.** A seed makes every result repeatable. The **Randomize seed** button changes only the seed.
- **Wind.** Strength, speed, direction, gust strength and gust frequency, plus their own strength dials for the trunk sway and the leaf flutter. The trunk bends a little, branches bend more, and leaves move most and flutter out of phase. Motion is a pure function of time, so a frame is always the same. Pause holds the pose. The exported meshes carry the wind as three UV sets, so the tree also moves inside Unity and Unreal. See [Wind](docs/WIND.md).
- **Growth.** A slider from 0 to 1. At 0 the tree is a sapling with a short thin stem, a few short limbs and a small crown; at 1 it is the full tree. Limbs appear from the bottom up and the crown fills as the value rises. Growth is a pure function of the value and the seed, and growth 1 is exactly the tree from before this milestone. See [Growth](#growth).
- **Spectrum skin.** A light and a dark theme from the Adobe Spectrum tokens, with Source Sans 3 bundled in the app. The layout, panels, sections, controls and labels do not move. The export button and the theme switch sit in a fixed strip at the bottom of the right panel, so they stay on screen at 1280x720 while the section above them scrolls. See [Interface](#interface).
- **Offscreen UI images.** The same `ui::build` function runs in the window and in `render_ui`, which draws the interface with `egui_wgpu` and writes a PNG. See [Interface](#interface).
- **Live updates.** The tree grows again while you drag a slider. Wind plays on its own at full frame rate. The top bar shows the triangle count and the time of the last generation.
- **Two materials.** Bark is a tapered tube mesh. Leaves are flat cards that follow their branch. Both have a color and an optional PNG/JPEG texture. A leaf texture with transparency gives leaf-shaped cards. **Clear textures** removes both at once.
- **Levels of detail.** Choose 1 to 4 LODs. Every level is a lighter view of the same tree. The right panel always shows the triangle count of each level, so you can check a budget. See [Levels of detail](#levels-of-detail).
- **Export.** OBJ plus MTL, and glTF 2.0 as `.glb` or `.gltf` with a `.bin` sidecar. Exports always use the still pose, not the wind pose on screen, and every vertex carries the wind as data so the tree moves in the engine.
  - glTF/GLB embed the bark and leaf images in the buffer. The root node is `LOD0`, with `bark` and `leaves` meshes and materials.
  - OBJ copies the images next to the model and writes `map_Kd`, plus `map_d` for the leaf alpha.
- **Billboard.** A toggle adds a baked billboard as the last level. Grove renders the full tree from the front with its software renderer, saves the image with alpha, and builds two quads that cross at right angles. The quads cover the LOD0 height and width exactly, and the image is inside the exported GLB. It is 4 triangles.
- **Game export.** One GLB per LOD into a folder, named `tree_LOD0.glb`, `tree_LOD1.glb` and so on, a `tree_billboard.glb` when the billboard is on, and a small `lod.json` with the triangle count and switch screen size of each level.
- **Renderer check without a window.** `render_gpu` draws a tree through the same wgpu pipelines as the viewport, into an offscreen texture, and writes a PNG. It works on a machine with no display and can use a software Vulkan adapter.
- **Engine instructions.** [docs/ENGINES.md](docs/ENGINES.md) gives the steps for Unity 6 (with Unity glTFast) and Unreal 5.9: import, LOD group, switch sizes, bark and leaf materials, and alpha for the leaves and the billboard.
- **Scenes.** Save and open the whole tree as plain JSON with a version field (`"version": 1`), including parameters, material settings and the growth value.
- **Own presets.** Save the current tree as a preset file and load it again later. Preset files hold the parameters and the two colors, not texture paths. Saved presets appear under the six built-ins in the panel, and the list refreshes when you save a new one. Files in `grove_presets/` are found at startup and with the **Refresh** button.
- **File dialogs.** Buttons open the system file dialog. The typed path field still works, and the buttons use the typed path when you do not browse.
- **Offline.** One process. No server, account or network call.

## Presets

These images are software renders of each preset, made without a GPU by `tools/render_presets.rs`. The tool also exports each preset to OBJ.

| Oak | Pine | Birch |
| --- | --- | --- |
| ![Oak](docs/images/presets/oak.png) | ![Pine](docs/images/presets/pine.png) | ![Birch](docs/images/presets/birch.png) |
| Short thick trunk, wide heavy crown. | Tall narrow spire, short branches near the top. | Two slim pale trunks, light airy crown. |

| Palm | Bush | Dead tree |
| --- | --- | --- |
| ![Palm](docs/images/presets/palm.png) | ![Bush](docs/images/presets/bush.png) | ![Dead tree](docs/images/presets/dead.png) |
| Bare stem, crown of large drooping fronds. | Low clump of five stems, foliage to the ground. | Bare crooked limbs, no leaves. |

The seed varies each preset. Click **Randomize seed** to grow a new version of the same shape.

## Levels of detail

Every tree can have 1 to 4 LODs. All levels come from the same generated structure, so they are reductions of one tree, not different trees. LOD0 is the full tree.

- Higher levels cut the tube sides (9, 6, 4 and 3 for the oak).
- LOD2 and LOD3 drop the outermost branch levels, but keep the limbs that set the height or the crown edge.
- The leaf card count falls (all cards, 70%, 48% and 30%), and the kept cards get slightly bigger to fill the gaps.
- The trunk, its position, the height and the crown width stay close to LOD0.

| LOD | Oak triangles | Pine triangles |
| --- | --- | --- |
| 0 | 15,810 | 5,396 |
| 1 | 13,402 | 3,778 |
| 2 | 5,866 | 2,462 |
| 3 | 2,260 | 1,914 |

These sheets show LOD0 to LOD3 with one fixed camera. Each panel is 400 by 500 pixels.

![Oak LOD0 to LOD3](docs/images/lod/oak.png)
![Pine LOD0 to LOD3](docs/images/lod/pine.png)

The right panel shows the triangle count of every level and a **LOD count** slider from 1 to 4. The count is saved in the scene file. The viewport shows LOD0 with wind.

### Billboard

The **Billboard (last level)** toggle adds a billboard after the last LOD, as SpeedTree does. It bakes the full tree into one image and builds two quads that cross at right angles, 4 triangles in total.

- The bake is a software render of the front of LOD0. No GPU is needed.
- Leaf cards use the alpha of the leaf texture when one is set, so the silhouette follows the leaves, not the card rectangles.
- The image has an alpha mask. Colour is copied into the transparent border, so a filtered or mipmapped texture shows no dark fringe around the leaves.
- The quads take the LOD0 bounds, so the billboard is exactly as tall and as wide as the tree. It is 4 triangles.
- The texture is inside `tree_billboard.glb`, in a material named `billboard` with alpha mode `MASK` and cutoff 0.5, double sided.
- The stats panel shows the triangle count of the billboard beside the LOD counts.

These sheets show LOD0 and the billboard from the same orthographic front camera, 320 by 500 pixels per panel. The bake uses the same projection, so the two silhouettes line up. They are made by `tools/render_billboard.rs`.

![Oak LOD0 and billboard](docs/images/billboard/oak.png)
![Pine LOD0 and billboard](docs/images/billboard/pine.png)

With a leaf texture, the leaf alpha shapes the billboard silhouette. Without one, the leaf cards are solid, and the billboard silhouette is the outline of the card cluster, which is what LOD0 shows too.

A crossed billboard is built for a face-on camera. Seen from 45 degrees, both quads are at an angle and the tree looks narrower than LOD0. Engines that turn billboards toward the camera avoid this; the exported mesh is fixed. [docs/ENGINES.md](docs/ENGINES.md) gives the options.

### Game export

**Export LOD set (GLB)** writes one file per LOD into the folder of the typed path (the **…** button picks a folder), the billboard file when the toggle is on, and a manifest:

```json
{
  "version": 1,
  "lods": [
    { "file": "tree_LOD0.glb", "triangles": 15810, "screen_size": 1.0 },
    { "file": "tree_LOD1.glb", "triangles": 13402, "screen_size": 0.6 },
    { "file": "tree_LOD2.glb", "triangles": 5866, "screen_size": 0.3 },
    { "file": "tree_LOD3.glb", "triangles": 2260, "screen_size": 0.15 },
    { "file": "tree_billboard.glb", "triangles": 4, "screen_size": 0.075, "kind": "billboard" }
  ]
}
```

`screen_size` is the fraction of the viewport height at which that level becomes active. LOD0 starts at 1.0, and every level after it halves. The billboard has its own value (0.075 after four LODs), so an engine switches to it at that size. Without a billboard, LOD3 is the last level and is used below 0.15. These values are a starting point for a Unity or Unreal LOD group, not an automatic switch.

Inside each LOD file the root node is named `LOD0`, `LOD1`, ... and has up to two children, `bark` and `leaves`. The meshes and materials use the same names. The billboard file has one node, mesh and material, all named `billboard`, and its texture is inside the file. The single-file **Export glTF** button still exists and uses `LOD0` as its root node.

## Growth

The **Growth** slider in the right panel goes from 0 to 1. At 0 the tree is a sapling: a short, thin stem with a few short limbs and a small crown. At 1 it is the full tree. In between the stem gets taller and thicker, limbs appear from the bottom up, and the crown fills.

Growth is a pure function of the value and the seed. The generator builds the full tree once and then makes it younger, so the same value always gives the same tree, and growth 1 is exactly the tree the app showed before this milestone. Growth is not part of the preset parameters: a preset starts at 1. It is saved in the scene file.

Wind, LODs and the billboard all work on a grown tree: the wind pose is applied to the grown shape, and the LOD set and billboard are built from it.

These sheets use one fixed adult camera, so the sapling is small in the frame. The first image of each pair is the software preview; the second is the same sheet through the wgpu renderer.

![Oak growth](docs/images/growth/oak.png)
![Oak growth through wgpu](docs/images/growth/oak_gpu.png)
![Pine growth](docs/images/growth/pine.png)
![Pine growth through wgpu](docs/images/growth/pine_gpu.png)

LOD2 of the oak at growth 0.4, software and wgpu:

![Oak LOD2 at growth 0.4](docs/images/growth/oak_lod2.png)

Rebuild the sheets with:

```sh
cargo run --release --bin render_growth
```

## Interface

The interface follows the SpeedTree Modeler 10 layout: three columns with
draggable splitters, and two stacked panels in the left and right columns. The
skin is the Adobe Spectrum token set in [docs/UI.md](docs/UI.md); the layout is
the modeler's.

- **Left, 316 px.** **Generation** on top: the node graph of the current tree.
  It shows the trunk, each branch level, the fronds and the leaf mesh as tiles,
  the links between them, and the node count. Every tile is real: deleting the
  fronds turns the leaves off, deleting the leaf mesh turns the triangles off,
  and the trunk is refused with a reason. `+ Add` adds a branch level, fronds or
  a leaf mesh. Drag from an output port to an input port to link two tiles, and
  click a link then press Delete to cut it. The generator reads the links, so an
  unlinked branch level stops being generated. A refused link says why in the
  Output log. The gear opens the settings of the selected tile: branch count,
  angle, length and taper for a branch level, density and size for the fronds.
  Ctrl+Z undoes and Ctrl+Shift+Z redoes. `Actions` holds Delete, Cut, Tidy graph,
  Undo and Redo. Tile places are saved in the scene file. Drag empty canvas to
  pan, wheel to zoom. **Properties** below: the sections Edit, Actions,
  File and Help, each a two-column grid of wide buttons.
- **Centre.** The scene tab strip with the file name and its close X, two
  toolbar rows (Mode, Edit, Scene, View, Post), the viewport, and the
  **Timeline**.
- **Right, 450 px.** **Materials** on top: the tab bar, the material row, the
  preview, the Settings sub-tab and the map grid. **Output** below: the app's
  own log.

The viewport carries four overlays: the polygon box at the top left with the
real counts from the current mesh, the axis gizmo at the top right, the crop
marks with `High` and `Low`, and the status strip with the thread count, the
last compute time, the draw time and the camera distance.

Every splitter drags, and each panel's X hides it. The **Window** menu brings a
hidden panel back, so nothing can be lost. Panel sizes are clamped and kept for
the session.

### Controls that work

| Where | Control | What it does |
| --- | --- | --- |
| Generation | `+ Add` | Menu: branch level, fronds, leaf mesh. The tree follows. |
| Generation | `Actions` | Menu: Delete selected node, Cut selected link, Tidy graph, Undo, Redo. |
| Generation | `Randomize` | Reseeds the tree. |
| Generation | gear | Opens the settings of the selected tile. |
| Materials | Atlas | A 4x4 grid of leaf cells and Whole. Click a cell to use it. |
| Materials | rows | Bark, Frond and Leaf card, each with a colour, a tiling and a map slot. |
| Materials | map slot | Opens the list of images in `assets/`. |
| Timeline | transport | Start, previous frame, play or pause, next frame, end, loop. |
| Timeline | track | Drag to scrub the wind clip. |
| Timeline | curve | The gust shape over the loop, from the same wind function as the viewport. |
| Properties | `Wind wizard…` | Direction, strength and gust, with a live preview and Copy to engine samples. |
| Generation | canvas | Click selects, drag moves, port drag links, Delete cuts or removes, Ctrl+Z undoes, empty space pans, the wheel zooms. |
| Timeline | `Wind panel…` | Opens the Wind panel: strength, direction, speed, gusts, trunk sway, leaf flutter and pause. |
| Properties | Global properties… | Opens the scene settings: presets, growth, LOD count, billboard, materials, textures, file path, save, open, export, frame tree. |
| Properties | Randomize | Reseeds the tree. |
| Properties | Export… | Runs the LOD export. |
| Properties | New… | Resets to a new empty scene. |
| Properties | Open… | Opens a scene file. |
| Properties | Documentation… | Opens the README. |
| Toolbar | Wind | Turns the wind off and on. |
| Toolbar | Light | Turns the key light off and on. |
| Toolbar | Gizmo | Shows and hides the axis gizmo. |
| Toolbar | LOD | Shows the last LOD in the viewport. |
| Toolbar | Renderer | Switches between the GPU and the software renderer. |
| Toolbar | Generator / Node / Freehand | Disabled: there is one generator mode. |
| Toolbar | Add, Visibility, Season, Scene Objects, Show, Zoom, Collision, Shade | Disabled with a reason on hover. |
| Toolbar | AO | Turns the depth-based ambient occlusion pass off and on. |
| Timeline | Transport | Plays, pauses, steps and rewinds the wind clock. |
| Timeline | Current, End, Playback FPS | Set the clock and the frame rate. |
| Timeline | Wind strength | Changes the wind at once. |
| Timeline | Growth speed | Runs the growth preview while playing. |
| Timeline | `Wind panel…` | Opens the Wind panel with every wind control. |
| Materials | Material row | Picks, adds, deletes and saves a material. |
| Materials | Settings | Shows the real fields: colour, variations, atlas, max resolution. |
| Materials | Map grid | Shows the real generated maps; empty slots carry a reason. |
| Output | Clear | Empties the log. |
| Window | Panels, theme, wind settings, global properties | Restores a panel or opens a window. |

### Controls drawn disabled, and why

| Control | Reason on hover |
| --- | --- |
| Lighting | Grove has one key light and one fill; the toolbar Light toggle turns it off and on. |
| Window properties | Grove has one window. |
| Video tutorials… | There are no videos. |
| Forum… | There is no forum. |
| Shop for models… | Grove generates trees; it does not sell them. |
| Material Sets, Meshes, Masks, Displacements, Rules | Grove has one material set. |
| Two-sided, Season | The shader draws leaves two-sided already and has no season tint. |
| Atlas name, Scale, Max resolution, Make New Set… | Grove bakes no atlas. |
| Map slots with no map | That map is not generated. |

The font is Source Sans 3 Regular and Semibold, bundled in `assets/fonts/` with
the SIL Open Font License in `assets/fonts/OFL.txt`. Grove never downloads a
font at run time. If the bundled bytes are not a font, it keeps the system UI
font.

| Light | Dark |
| --- | --- |
| ![Grove light](docs/images/ui/light.png) | ![Grove dark](docs/images/ui/dark.png) |

| Light, 1280x720 | Dark, 1280x720 |
| --- | --- |
| ![Grove light at 1280x720](docs/images/ui/light-1280x720.png) | ![Grove dark at 1280x720](docs/images/ui/dark-1280x720.png) |

The images come from the same `ui::build` function the window uses. `render_ui`
builds an `egui::Context`, runs the UI, tessellates it, and draws it with
`egui_wgpu::Renderer` into an offscreen texture through the existing adapter
path. The state is a used app: oak preset, 3 LODs, wind on, a leaf texture and a
scene path.

```sh
cargo run --release --bin render_ui -- light docs/images/ui/light.png --size 1600x900
cargo run --release --bin render_ui -- dark docs/images/ui/dark.png --size 1600x900
cargo run --release --bin render_ui -- light docs/images/ui/light-1280x720.png --size 1280x720
cargo run --release --bin render_ui -- dark docs/images/ui/dark-1280x720.png --size 1280x720
```

Options: `--preset pine`, `--lod 2`, `--theme dark`, `--size 1280x720`,
`--texture PATH` and `--file PATH`.

## Wind

The wind is part of the app and of the generator API. `generate_at(params, wind, time)` returns the tree at `time` seconds. `generate(params)` returns the still tree. The motion is a pure function of time and the tree: there is no clock and no random call inside the animation step, so the same time always gives the same vertices.

| Oak | Palm |
| --- | --- |
| ![Oak wind](docs/images/wind/oak.gif) | ![Palm wind](docs/images/wind/palm.gif) |
| 8 frames, 0 to 1.75 s, the cam fixed. | 8 frames, 0 to 1.75 s, the cam fixed. |

How the motion is built:

- **Stiff trunk.** All trunk points share one phase and a small weight (0 to 0.14). The trunk bends as one pole and does not ripple.
- **Branches bend more.** Each branch has its own phase and a weight that grows along the branch and with the branch level. A child starts with the parent's weight and phase at the joint, so the joint stays closed.
- **Twigs and leaves move most.** Leaf cards have the largest weight, plus a small faster flutter. Each card is a little out of phase with its branch.
- **Gusts.** A slow pulse and a faster ripple, both set by gust amount and gust scale, change the push over time.

Wind settings:

| Parameter | Range | What it does |
| --- | --- | --- |
| Strength | 0 to 1 | How far the tree moves. 0 gives the still tree, exactly. |
| Speed | 0.05 to 3 | How fast the sway runs. |
| Direction | 0 to 360 degrees | Ground direction the wind pushes toward. 0 is +X, 90 is +Z. |
| Gust amount | 0 to 1 | How much the push pulses. 0 is steady. |
| Gust scale | 0.1 to 3 | How quickly the gusts come and go. |

Exports use the still pose, with the wind baked in as data: every vertex carries its branch pivot, sway weight, phase and trunk weight in `TEXCOORD_1`, `TEXCOORD_2` and `TEXCOORD_3`. The app, the [Unity URP shader](engine/unity) and the [Unreal 5 material](engine/unreal) run the same maths on that data, so the tree moves in the engine too.

| Channel | Holds | Scale |
| --- | --- | --- |
| `TEXCOORD_1` | sway, phase | 0 to 1, and 0 to 2π radians |
| `TEXCOORD_2` | pivot.x, pivot.z | metres, model space |
| `TEXCOORD_3` | pivot.y, trunk | metres, and 0 to 1 |

All three are float32 and none is quantized. The full layout, the formulas to write your own shader, and the sample set that proves the three implementations agree are in [docs/WIND.md](docs/WIND.md).

## Build and run

You need Rust 1.85 or newer (the crate uses edition 2024).

```sh
cargo build --release
cargo run --release
```

To run Grove from the built binary:

```sh
./target/release/grove
```

On Linux you need a working graphics driver (Vulkan, or another wgpu backend), an X11 or Wayland session, and a desktop portal (`xdg-desktop-portal`) for the file dialogs.
On Windows and macOS, run the same commands; the dialogs use the native pickers there.

Run the checks:

```sh
cargo fmt --check
cargo test --all-targets
```

### Rebuild the preset images

```sh
cargo run --release --bin render_presets
```

The tool grows each preset, exports it to OBJ in the temp folder, software-renders it and writes `docs/images/presets/*.png`. It needs no GPU and no window.

### Render LOD sheets

```sh
cargo run --release --bin render_lods
```

The tool writes `docs/images/lod/oak.png` and `docs/images/lod/pine.png`, each with LOD0 to LOD3 side by side and one fixed camera.

### Render the billboard check

```sh
cargo run --release --bin render_billboard
```

The tool bakes the oak and the pine billboard, then renders LOD0 and the billboard from the same front camera into `docs/images/billboard/oak.png` and `docs/images/billboard/pine.png`. It prints the height, width, triangle count and texture size of each billboard. It needs no GPU and no window.

### Check the wgpu renderer without a window

```sh
cargo run --release --bin render_gpu -- oak 1280 800 out.png
cargo run --release --bin render_gpu -- oak 1280 800 docs/images/gpu/oak_wind.png --wind 0.8
cargo run --release --bin render_gpu -- oak 1280 800 docs/images/gpu/oak_lod2.png --lod 2
cargo run --release --bin render_gpu -- --docs
```

The tool builds the tree, draws it through the real wgpu pipeline that the viewport uses, and reads the pixels back from an offscreen texture. It needs no window, surface or display. `--wind` sets the wind strength at time 1.0 s, `--lod` picks a reduced tree, and `--docs` rebuilds the sheets in `docs/images/gpu/`.

It tries a software adapter first, then any adapter. On a machine without a GPU, install a software Vulkan driver such as Mesa lavapipe and point `VK_ICD_FILENAMES` at its `lvp_icd.json`. If no adapter exists, the tool stops and prints `No GPU adapter ...` and what to install. It does not fall back to the software renderer.

These sheets show the software preview on the left and the wgpu render of the same tree and camera on the right:

![Oak, software and GPU](docs/images/gpu/oak.png)
![Palm, software and GPU](docs/images/gpu/palm.png)
![Oak with wind, software and GPU](docs/images/gpu/oak_wind.png)
![Oak LOD2, software and GPU](docs/images/gpu/oak_lod2.png)

They were made on this build machine with Mesa lavapipe 25.2.8, which is Vulkan on the CPU (llvmpipe), because the machine has no GPU. A real GPU runs the same code and draws the same scene. The two renderers use different light formulas, so the brightness is not identical and the wgpu image is a little darker. The camera, framing, shape, leaf placement and colour hue agree, and the tree occupies exactly the same pixel rectangle in both panels.

### Benchmark a wind frame

```sh
cargo run --release --bin bench_wind
```

The tool builds LOD0 of the oak, times 30 single wind frames and 10 batches of 10 frames, and prints the medians. The numbers and the machine are in [docs/PERFORMANCE.md](docs/PERFORMANCE.md).

### Render wind frames

```sh
cargo run --release --bin render_wind -- 8 4
```

The arguments are the frame count and the frames per second, both optional (default 8 and 4). The tool renders the oak and the palm at times `frame / fps`, writes `docs/images/wind/<tree>_<frame>.png`, and builds `docs/images/wind/oak.gif` and `docs/images/wind/palm.gif` from the frames. Each frame is also exported to OBJ in the temp folder. The camera is fixed to the still tree's bounds, so you can compare frames.

### Write the wind sample set

```sh
cargo run --release --bin wind_samples
```

The tool writes `engine/wind_samples.json`: 24 vertices with wind settings and times, each with the offset the app gives it. Any shader can be checked against it. `cargo test --test wind_channels` fails if the file is stale or if the CPU copy of the shader maths is more than 1 mm from the app. [docs/WIND.md](docs/WIND.md) explains the layout and the formulas.

## Using Grove

1. Click a preset, or set the parameters yourself.
2. Drag in the viewport to look at the tree from all sides.
3. Optional: set bark and leaf colors on the right, or type the path of a PNG/JPEG and press **Load**. The **…** button opens a file dialog. **Clear textures** removes both images.
4. Set the **Growth** slider. 0 is a sapling, 1 is the full tree. A preset always starts at 1.
5. Set the wind sliders. The tree sways in real time. Set strength to 0 for a still tree.
6. Set the **LOD count** in the right panel and read the triangle count of each level there. Turn on **Billboard (last level)** to add the baked billboard; its triangle count then appears in the same table.
7. Set a file path, then **Save scene**, **Export OBJ + MTL**, **Export glTF** or **Export LOD set (GLB)**. The **…** button next to each action opens a dialog and runs the action on the chosen file or folder.
8. **Save preset** stores the current shape and colors as a `.json` preset; **Load preset** brings it back. User presets also appear in the panel under the six built-ins.

### Parameters

| Group | Parameter | Range |
| --- | --- | --- |
| Trunk | Height | 2 to 20 m |
| Trunk | Base radius | 0.05 to 1 m |
| Trunk | Taper (top radius as a fraction of the base) | 0.02 to 1 |
| Trunk | Curve | -1 to 1 |
| Trunk | Lean | -45 to 45 degrees |
| Trunk | Stems | 1 to 5 |
| Branches | Branches from trunk | 0 to 24 |
| Branches | Branch start (height fraction) | 0.05 to 0.95 |
| Branches | Split angle | 5 to 85 degrees |
| Branches | Spread | 0 to 1 |
| Branches | Children per split | 0 to 3 |
| Branches | Length ratio | 0.3 to 0.9 |
| Branches | Levels | 1 to 4 |
| Branches | Crown taper | 0 to 1 |
| Branches | Droop | 0 to 1 |
| Branches | Gnarl | 0 to 1 |
| Leaves | Density | 0 to 1 |
| Leaves | Card length | 0.05 to 2 m |
| Leaves | Card width (fraction of length) | 0.05 to 1 |
| Mesh quality | Tube sides | 3 to 12 |
| Mesh quality | Segments per branch | 2 to 8 |
| Wind | Strength | 0 to 1 |
| Wind | Speed | 0.05 to 3 |
| Wind | Direction | 0 to 360 degrees |
| Wind | Gust amount | 0 to 1 |
| Wind | Gust scale | 0.1 to 3 |
| Growth | Growth | 0 to 1 |
| Export | LOD count | 1 to 4 |

Loaded scene values are clamped to the allowed ranges, so a hand-edited file cannot crash the generator.

### File formats

- **Scene JSON.** `{"version": 1, "params": {...}, "materials": {...}, "wind": {...}, "lod_count": 4, "growth": 1.0}`. Unknown keys are ignored; missing keys get the defaults, so older scene files still load and a scene without `growth` opens as a full tree. Other version numbers are rejected with a clear message.
- **Preset JSON.** `{"version": 1, "name": "...", "params": {...}, "bark_color": [...], "leaf_color": [...]}`. Texture paths are not saved.
- **OBJ.** Units are meters, Y is up. `Bark` and `Leaves` are separate objects with a shared material library. Texture coordinates are flipped to the OBJ convention. Images are copied next to the file.
- **glTF 2.0.** Units are meters, Y is up. The root node is `LOD0` with child nodes `bark` and `leaves`; the two meshes and the two materials have the same names. `leaves` is double sided with alpha masking. Images are embedded. A `.glb` path writes one binary file; a `.gltf` path writes JSON plus a `.bin` file.
- **LOD manifest.** `lod.json` has `version: 1` and a `lods` array. Each entry has `file`, `triangles` and `screen_size` (viewport height fraction where that level starts to draw; LOD0 is 1.0 and each level halves). The billboard entry also has `"kind": "billboard"` and its own switch size.
- **Billboard GLB.** Two crossed quads, one mesh and one material, both named `billboard`, with one embedded PNG texture. Units are meters, Y is up. Alpha mode `MASK`, cutoff 0.5, double sided.

## Tests

`cargo test --all-targets` covers:

- the same seed gives the same tree;
- a different seed gives a different tree;
- the triangle count grows with the level count;
- every vertex, normal and UV is finite, including extreme parameter values, and normals are unit length;
- the scene JSON round trip, the version field, and rejection of a newer version;
- all six presets generate valid, finite trees, use their seed, and have the expected differences: pine taller and narrower, bush low and wide, palm leaves only in the crown, dead tree bare, birch with two stems;
- preset files round trip, and applying one keeps the expected parameters and colors;
- randomizing the seed changes no other parameter;
- the exported OBJ loads back with the `tobj` loader, two objects and both materials, and its texture maps and copied images exist;
- the exported `.glb` and `.gltf` load back with the `gltf` loader, with the `bark` and `leaves` meshes, two lowercase materials, the same vertex and triangle counts, finite positions, the `LOD0` root node and two embedded images;
- every preset has four non-increasing LODs, every level keeps the trunk, LOD0 is exactly the normal tree, and LOD3 has less than half the triangles of LOD0;
- for the oak and the pine, every LOD keeps its height and crown width within 10% of LOD0;
- the LOD set writes one GLB per level plus `lod.json`; each file loads back with the right `LODn` node, `bark` and `leaves` meshes and materials, and a triangle count that matches both the manifest and the mesh;
- the billboard of the oak and the pine is two crossed quads (4 triangles), its texture has both opaque and transparent pixels, and no transparent pixel next to a leaf is black (no fringe);
- the billboard uses the leaf texture alpha: a leaf image with a transparent half cuts the baked silhouette, so it has fewer opaque pixels than solid cards;
- the billboard height and both crown widths match LOD0 within 10%, and its texture is 512 pixels high;
- the billboard GLB exists and loads, has one embedded PNG, the `billboard` node, mesh and material, alpha mask at 0.5, double sided, and 4 triangles;
- with a billboard, `lod.json` lists it last with `kind: billboard`, 4 triangles and its own screen size (0.075, below LOD3's 0.15), and every LOD before it has a larger screen size;
- growth 1 gives exactly the full tree, and the same growth value and seed give the same tree;
- growth 0 is smaller in height and crown and has fewer triangles than the full tree;
- branch and leaf counts rise with growth and never fall, checked in steps from 0 to 1;
- a grown LOD set exports one GLB per level plus the billboard, and the billboard matches the grown LOD0;
- the wind pose applies to a grown tree and is repeatable;
- the light and dark themes have every documented colour, type size, spacing and control size;
- the themes differ in background, text, accent and selection, and agree in type, spacing and controls;
- every palette colour is in the Spectrum token list;
- the bundled font is Source Sans 3 and its licence text is shipped;
- the UI function runs headless with no panic;
- the offscreen renderer makes a non-blank image of the asked size;
- the light and dark images differ;
- the Export button and the Window menu are on screen at 1280x720, above the bottom edge;
- a click on the Window menu's theme items changes the theme, and a click on a preset in Global properties selects it and loads its values;
- a drag on the Wind strength slider moves the value and leaves the name beside it in place;
- Tab reaches the Wind toggle and Enter presses it;
- at 1600x900 and at 1280x720, every splitter drags and resizes its panel, and no panel is drawn outside the window;
- each panel's X hides it and the Window menu brings it back;
- the Wind toggle turns the wind off and on, and the Wind strength and Growth speed sliders change their settings;
- the Timeline play button advances the wind clock;
- the polygon box shows the mesh's real triangle total;
- an oak scene saved to a file and loaded into a second app state gives the same tree back;
- a scene round trip keeps the growth value, and a scene without the field loads as 1;
- the same seed and time give the same wind pose, and a different time gives a different pose;
- wind strength 0 gives exactly the still tree;
- leaf travel is more than four times the trunk travel, and the trunk moves less than 0.12 m;
- the frame time list is even (0, 0.25, ... 1.75 s for 8 frames at 4 fps), each frame is finite and differs, and the software preview draws a different image for a wind frame;
- a missing texture makes the export fail with an error instead of writing a broken file;
- the viewport shader parses and validates with naga;
- the headless wgpu render returns an image of the asked size with content in it, and the leaf alpha leaves transparent holes in the crown;
- a render with no adapter returns a clear "No GPU adapter" message instead of an image;
- a dense tree of over 15,000 triangles is generated in a short time.

## Performance

The tree is generated on the CPU and uploaded to the GPU when a parameter changes.
The top bar shows the last generation time, which covers the build of all LODs.

- **Static generation:** a 21,850 triangle test tree in 1.27 ms (Milestone 3 measurement).
- **Wind pose, oak LOD0:** 1.11 ms for one frame, 12.30 ms for 10 frames in a row (1.23 ms per frame).
- **Preset sizes:** about 2,200 triangles for the palm up to 22,700 for the birch.

The machine, the tree and the full method are in [docs/PERFORMANCE.md](docs/PERFORMANCE.md). The wind number is CPU only: it builds a new posed mesh. It excludes the GPU upload and drawing. A Mesa lavapipe software adapter can now draw the scene offscreen, but this machine has no display and no hardware GPU, so no frame rate was measured.

## Not done yet

- **Growth is a still shape.** The slider sets one tree; there is no animation from sapling to adult over time.
- **Wind runs on the CPU.** The app deforms the vertices each frame and re-uploads the vertex buffer. There is no vertex-shader wind and no cloth or collision, so leaves can pass through branches and the ground.
- **Wind is not in the exports.** OBJ and glTF hold the still tree. There is no baked animation and no skeleton.
- **No local wind zones** or per-branch wind overrides.
- **The billboard is one fixed view.** Two crossed quads with one front image. It does not turn to face the camera, and it has no side views, so from an angle it looks narrower than the tree. There is no leaf atlas and no view-dependent impostor. High LODs still use sparse leaf cards, so LOD3 of the oak looks thin up close.
- **The viewport shows LOD0 only.** LODs are for export and for the stats table; the app does not switch levels by distance.
- **The LOD thresholds are advice.** `lod.json` lists `screen_size`, and [docs/ENGINES.md](docs/ENGINES.md) gives the steps, but there is no Unity or Unreal importer script, no `.unitypackage` and no `.uasset`. You build the LOD group by hand once. The Unreal step that imports a GLB as an LOD level was not tested in an engine.
- **The billboard bake uses the still tree.** It does not follow the wind and it is not rebuilt into an animation.
- **Wind runs on LOD0 only.** A wind pose of a lower LOD was not measured or exposed.
- **No roots below ground.** The trunk has a flared base only.
- **No leaf atlas.** Every leaf card uses the same 0 to 1 UV square, so one leaf image covers every card. Leaves are plain quads until you load a texture with alpha.
- **One tree per scene.** No forest, no plant library beyond the six presets.
- **No undo/redo.** Parameters are live; there is no history.
- **The camera and display mode are not saved** in the scene file; only the tree parameters and materials are.
- **Preset files do not store textures.** They store colors only. Load the image again after you move a preset to another machine.
- **No MSAA in the viewport**, and no shadow map. The shader uses one directional light plus a simple sky ambient term.
- **Only Linux was built and tested here.** The code uses portable crates (eframe, egui, wgpu, rfd), but the Windows and macOS builds were not run, and no Grove window was opened on this headless machine.
- **Dialogs on Linux need a desktop portal.** Without one, the dialog buttons do nothing. The typed path field still works.

## Roadmap

- Animate growth over time, from a sapling to a mature tree.
- Move the wind to the vertex shader, so the CPU does not re-upload the tree each frame.
- Bake the wind cycle into glTF animations for game engines.
- An eight-view billboard atlas, so the last level looks right from every direction.
- A Unity and Unreal importer script that reads `lod.json` and builds the LOD group.
- A larger plant library: shrubs, grasses, conifers and more broadleaf forms.
- Sculpting on the generated trunk.
- A SpeedTree-like export for game engines: camera-facing billboards, collision, and material setup from a preset.

## Materials, display modes and the timeline

The Materials panel lists the materials the tree uses: Bark, Frond and Leaf card.
Each row has a colour, a tiling number and a map slot, and the Atlas grid picks
the leaf cell. The renderer, the OBJ writer and the glTF writer all read the same
material table, so the export matches the viewport.

The **Shade** button in the toolbar opens the display modes: Lit, Unlit,
Wireframe, Normals and Alpha Cutout. A stats line at the bottom left of the
viewport shows the mode, the triangle count, the node count and the frame time.

The Timeline panel plays the wind clip. The track scrubs, the curve shows the
gust shape over the loop, and the playhead reads in seconds and frames. The wind
wizard in the Properties column sets direction, strength and gust, and
**Copy to engine samples** rewrites `engine/wind_samples.json` from the same
settings the viewport uses.

## What Grove does now

- Builds a tree from a preset or from numbers, and shows it in a real 3D viewport.
- Edits the tree from a node graph: every tile is structural, links are editable,
  and the graph and the Properties panel share one set of values.
- Plays the wind on a timeline, with a gust curve and a wind wizard.
- Sets the materials: colour, tiling, a map slot and the leaf atlas cell.
- Draws five display modes and a live stats line.
- Exports OBJ, glTF, a LOD set, a billboard sheet and the wind samples, on a
  worker thread, with a log.
- Saves and loads scenes, with undo and redo.
- Seasons: Spring, Summer, Autumn and Winter change the leaf tint and density,
  and the exports carry the seasonal colour.
- A collision proxy: one tapered box for the trunk and one per branch level.
- Curve editors: a bend curve over the trunk height and a taper curve for the
  trunk, plus a taper curve and a bend curve for each branch level. A curve takes any number of
  points: drag one, nudge it with the arrow keys, click the graph to add a point
  and right-click a middle point to remove it.
- Per-level branch numbers: each branch level can keep its own count, angle and
  length, with a switch that falls back to the shared numbers.
- Three leaf mesh kinds: cards, crossed planes, and a folded mesh leaf.

## What it does not do yet

- A bend curve works per level, not per branch: every branch of a level bends by
  the same curve, scaled by its own droop.
- A Windows binary has to be built on Windows; a Linux build cannot ship as one.
- No hand-made link re-route: a link is made and cut, not dragged to a new port.
- The ground shadow is a blob, not a shadow map, and it does not follow the light.
- One atlas image: the 4x4 grid cuts the bundled leaf image, it does not ship a
  real 16-leaf atlas.
- No file dialog: the map slots list the files in `assets/`, and the export
  folder is typed as text.
- Ambient occlusion is one extra depth-based pass over the depth buffer. It
  costs 1.50 ms on the software rasteriser and 0.25 to 0.54 ms on a real card,
  so the AO toggle is off by default and turns it on. See
  [docs/PERFORMANCE.md](docs/PERFORMANCE.md).
- The collision proxy is tapered boxes, not the render mesh.

## Numbers

Measured on the bundled oak scene. Machine: the Freebuff cloud VM, Linux, x86-64,
no GPU, so the frame times come from a software rasteriser and are a floor.

| Measure | Value |
| --- | --- |
| Build time, full tree | 1.7 ms |
| Triangles | 15,810 |
| Frame time, Lit, 1600x900 | 12.85 ms |
| Frame time, Wireframe, 1600x900 | 19.62 ms |
| OBJ and MTL | 2.10 MB |
| glTF binary | 1.13 MB |
| LOD set, 3 levels | 2.38 MB |
| Billboard sheet | 0.10 MB |
| Wind samples | 0.01 MB |

The full table is in [docs/PERFORMANCE.md](docs/PERFORMANCE.md).

## Where things live

| Folder | What is in it |
| --- | --- |
| `src/` | The app: `main.rs`, `app.rs` (state and actions), `ui/` (shell, panels, widgets), `renderer.rs`, `theme.rs`, `tree/` (generator, presets, growth, LODs, billboard), `wind.rs` and `export/`. |
| `engine/` | The Unity and Unreal shaders and `wind_samples.json`. |
| `assets/` | The bundled fonts and the leaf texture. |
| `docs/` | The markdown files, with the images in `docs/images/` grouped by topic. |
| `tests/` | The integration tests. |
| `tools/` | The render and bench binaries. |
| `examples/` | One oak scene and one pine scene, ready to open. |

The files a new contributor opens first:

| File | Why |
| --- | --- |
| `src/tree/generator.rs` | The tree: structure, growth, LODs and the node graph. |
| `src/tree/model.rs` | Every parameter and its default. |
| `src/app.rs` | The state and the actions the interface calls. |
| `src/ui/shell.rs` | The three columns, the toolbar and the viewport. |
| `src/ui/panels.rs` | The five panels and the node canvas. |
| `src/theme.rs` | The Spectrum colours, type and sizes. |
| `tests/shell.rs` | How the interface is tested at both sizes. |

## License

MIT. See [LICENSE](LICENSE).

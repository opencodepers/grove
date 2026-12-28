# Wind

Wind moves the tree without changing its shape. The triangles, the build time
and the exports stay the same; only the vertex positions move. The motion is a
pure function of the tree, the wind settings, the tree's place on the ground,
its seed and the time, so a frame is always the same frame.

The wind maths in `src/wind.rs` is the one source of truth. The viewport, the
forest view, the software preview, the billboard wind channels, the baked glTF
wind clip, `src/wind_shader.rs`, the Unity shader, the Unreal material and the
sample file `engine/wind_samples.json` all follow it.

## The Wind panel

Open it from **Timeline → Wind panel…** or the wizard. It holds every wind
control:

| Control | Range | What it does |
| --- | --- | --- |
| Pause wind / Play wind | — | Holds or runs the wind clock. The pose stays where it is. |
| Wind on | on or off | Turns the wind off and puts the tree back straight. |
| Strength | 0 to 1 | How far the whole tree moves. |
| Direction | 0 to 360 degrees | The wind direction on the ground plane. |
| Speed | 0.05 to 3 | How fast the sway runs. |
| Gust frequency | 0.1 to 3 | How quickly the pulse gusts come and go. |
| Gust amount | 0 to 1 | How far the pulse gusts rise above the steady wind. |
| Gust strength | 0 to 1 | How far the travelling gust bends the tree. 0 turns it off. |
| Gust length | 2 to 120 m | Wavelength of the travelling gust along the wind. |
| Gust speed | 0 to 60 m/s | How fast the travelling gust moves over the ground. |
| Trunk sway | 0 to 2 | Scales the trunk lean only. 0 keeps the trunk straight. |
| Leaf flutter | 0 to 2 | Scales the leaf card flutter only. 0 holds the cards stiff. |

The Forest panel's **Wind** group has the same sliders. The panel also prints
the cost of the last pose, in milliseconds, and the vertex count.

## What moves, and why

Each vertex carries six baked channels: a **sway** weight (0 at a branch base,
1 at its tip), a **phase** (one per branch, so branches do not move together), a
**pivot** (the point its branch hangs from), a **trunk** weight (0 at the
ground, 1 at the crown) and the **sway response** and **flutter response** of
its zone (0 to 1, 1 is full).

- The trunk leans by the trunk weight. It is slow and has no branch phase. Its
  own dial, Trunk sway, scales only this term.
- Each branch sways about its pivot, by its sway weight, its zone response and
  its own phase. A branch base stays put; a tip travels most.
- A vertex dips below the sway line by how far it is out from its pivot, so a
  branch bends instead of sliding.
- Leaf cards add a faster flutter on top, slightly ahead of their branch, and
  each corner of a card moves differently. Leaf flutter scales only this term.
- A **gust** has two parts: a slow pulse and faster ripple over seconds (Gust
  amount and Gust frequency) and a **travelling gust**.

### The travelling gust

A slow waveset moves along the wind direction over the ground plane:

- The main wave has a wavelength of **Gust length** metres and travels at
  **Gust speed** metres per second, so a crest crosses one wavelength in
  `Gust length / Gust speed` seconds.
- Two more waves make the set: one longer (0.57×) and one shorter (2.3×), plus
  a gentle cross-wind bow so the front is not a straight line. The tree seed
  shifts the waves by a quarter turn, so close trees do not peak together.
- A sharp smoothstep envelope keeps only the crests, so a gust is a short push
  and not a steady hum. At the crest it adds `1.5 × Gust strength` to the bend.

Each tree is posed at its own ground origin `(x, z)` and its own seed, so in
the forest view the crest reaches trees one after another and each tree bends
as it arrives. The single tree in the viewport stands at the origin with its
plant seed, and the software preview uses the same place, so `generate_at`
matches the viewport.

### Per-zone response

Every zone row in the Generation panel (Trunk, Branches 1 to 5, Leaves) has
three wind numbers in its Properties section:

| Field | Range | What it does |
| --- | --- | --- |
| Sway | 0 to 1 | Multiplies the branch sway (and, on the Trunk zone, the whole-tree lean) of this zone. |
| Flutter | 0 to 1 | Multiplies the leaf flutter of this zone. |
| Phase | -180 to 180 degrees | Shifts the zone's wind phase, so its branches move out of step with the others. |

A zero Sway keeps the zone still: the generator bakes zero response on every
vertex of that zone, and a zero Trunk Sway also zeroes the whole-tree lean on
every part of the tree. A zero Flutter stops only the flutter; the zone still
sways. The channels are baked into the mesh (UV4) and into the wind skeleton
bones, so the viewport, forest view, software preview, billboard cards, wind
bake, exported meshes and the engine shaders all use them.

## Speed

The preview does not run the full maths per vertex. The first pose of a tree
bakes the phase terms of every vertex once (44 bytes per vertex, about 0.78 MB
for the oak). A frame after that is arithmetic only: no sine, no cosine, no
square root per vertex, and no allocation. The travelling gust is evaluated
once per tree per frame.

Medians of 400 frames from `cargo run --release --bin bench_wind`:

| Tree | Triangles | Pose before | Pose after |
| --- | --- | --- | --- |
| Oak, LOD0 | 15,810 | 3.65 ms | 0.34 ms |
| Pine, LOD0 | 5,396 | 1.45 ms | 0.13 ms |

Each term on its own: trunk sway 0.06 ms, leaf flutter 0.04 ms, gusts 0.02 ms
on the oak. See [Performance](PERFORMANCE.md) for the full table.

## In Unity and Unreal

The exported meshes carry the channels: `TEXCOORD_1` is (sway, phase),
`TEXCOORD_2` is the pivot on the ground plane, `TEXCOORD_3` is (pivot height,
trunk weight) and `TEXCOORD_4` is (sway response, flutter response). The
shaders in [engine/unity](../engine/unity) and [engine/unreal](../engine/unreal)
use ten values: strength, speed, direction, gust amount, gust scale, gust
strength, gust length, gust speed, trunk sway and leaf flutter. They also take
the tree origin `(x, z)` and seed for the travelling gust. Copy them from the
Wind panel; each README lists the exact input order.

Two things cannot match, and the engine READMEs say so:

- **Time.** The app's clock starts at 0 when the app starts; the engine's clock
  starts at level load. To compare a still, pass the app time in place of
  `_Time` / the Time node.
- **Pause.** A GPU shader cannot pause. Drive the time from a parameter and
  stop adding to it, or set Strength to 0.
- **CPU bounds.** The engine moves vertices on the GPU only, so collision and
  physics see the still tree. The app moves the real mesh, so its bounds follow
  the wind.

## CLI and MCP

The options work on `new`, `export`, `render`, `atlas`, `species save` and
`preset save`:

| CLI flag | MCP field | Meaning |
| --- | --- | --- |
| `--gust-strength F` | `gust_strength` | Travelling gust strength, 0 to 1. |
| `--gust-length M` | `gust_length` | Travelling gust wavelength in metres, 2 to 120. |
| `--gust-speed MPS` | `gust_speed` | Travelling gust speed in metres per second, 0 to 60. |
| `--wind-zone NAME:SWAY:FLUTTER:PHASE` (repeatable) | `wind_zones: [{ "zone", "sway", "flutter", "phase" }]` | Per-zone response. NAME is `trunk`, `leaves` or `branch1` to `branch4`; use `-` in the CLI to keep a value. |

Example: `grove new --preset oak --gust-strength 0.8 --gust-length 18 --gust-speed 9.5 --wind-zone branch1:0.25:0.4:-45 --out gusty.json`.
Gust settings save in the scene's `wind` block; zone responses save in
`params.zones` and travel with species, presets, scenes and forest files.

## Proof

- `tests/wind_gusts.rs`: the travelling gust is a sharp envelope that moves at
  Gust speed and changes with Gust length and Gust strength; the same time and
  seed give the same pose; a forest bends tree by tree as the crest reaches
  each tree; zone sway and flutter scale linearly and a zero response keeps the
  zone still; phase offsets shift the motion; the billboard bake and the baked
  wind clip follow the gusts and zones; CLI and MCP round-trip the settings.
- `tests/wind_channels.rs`: CPU copy of the shader maths equals the app within
  1 mm on every sample, the mesh carries UV4, the Unity and Unreal blocks match
  byte for byte, and the sample file is fresh.
- Screenshots of a forest at three gust times are in
  [`docs/shots/wind-gusts/`](shots/wind-gusts/) with `scene.json`; all three
  were opened and checked.

## Limits

- **One gust origin.** The travelling gust uses one wind direction and one
  ground plane; hills, shelter from other trees and terrain height are not
  modelled.
- **No turbulence.** The waveset is three sine waves and an envelope, not a
  simulation; two gusts can overlap only as the waveset adds them.
- **Engine-side origin.** One material shares one Tree Origin and Tree Seed.
  Per-tree gusts in an engine need per-instance material values; use
  `wind_samples.json` and the shader functions to check your own wiring.
- **No Unity or Unreal editor run.** The engine files are checked against the
  app by the sample set and the shared-block test, not compiled by Unity or
  Unreal on this machine.

# Wind

Wind moves the tree without changing its shape. The triangles, the build time
and the exports stay the same; only the vertex positions move. The motion is a
pure function of the tree, the wind settings and the time, so a frame is always
the same frame.

## The Wind panel

Open it from **Timeline → Wind panel…**. It holds every wind control:

| Control | Range | What it does |
| --- | --- | --- |
| Pause wind / Play wind | — | Holds or runs the wind clock. The pose stays where it is. |
| Wind on | on or off | Turns the wind off and puts the tree back straight. |
| Strength | 0 to 1 | How far the whole tree moves. |
| Direction | 0 to 360 degrees | The wind direction on the ground plane. |
| Speed | 0.05 to 3 | How fast the sway runs. |
| Gust frequency | 0.1 to 3 | How quickly the gusts come and go. |
| Gust strength | 0 to 1 | How far the gusts rise above the steady wind. |
| Trunk sway | 0 to 2 | Scales the trunk lean only. 0 keeps the trunk straight. |
| Leaf flutter | 0 to 2 | Scales the leaf card flutter only. 0 holds the cards stiff. |

The panel also prints the cost of the last pose, in milliseconds, and the
vertex count. The same wind strength slider sits in the Timeline, and the Wind
wizard gives a compass dial for the direction.

## What moves, and why

Each vertex carries four baked weights: a **sway** weight (0 at a branch base,
1 at its tip), a **phase** (one per branch, so branches do not move together), a
**pivot** (the point its branch hangs from) and a **trunk** weight (0 at the
ground, 1 at the crown).

- The trunk leans by the trunk weight. It is slow and has no branch phase. Its
  own dial, Trunk sway, scales only this term.
- Each branch sways about its pivot, by its sway weight and its own phase. A
  branch base stays put; a tip travels most.
- A vertex dips below the sway line by how far it is out from its pivot, so a
  branch bends instead of sliding.
- Leaf cards add a faster flutter on top, slightly ahead of their branch, and
  each corner of a card moves differently. Leaf flutter scales only this term.
- A gust is a slow pulse and a faster ripple over seconds. Gust strength sets
  how far it rises; Gust frequency sets how fast it comes and goes.

The constants are 0.55 m tip travel, 0.07 m leaf flutter, 0.03 m trunk lean and
0.12 arc dip at strength 1. They are the same in the app, the Unity shader and
the Unreal material.

## Speed

The preview does not run the full maths per vertex. The first pose of a tree
bakes the phase terms of every vertex once (44 bytes per vertex, about 0.78 MB
for the oak). A frame after that is arithmetic only: no sine, no cosine, no
square root per vertex, and no allocation.

Medians of 400 frames from `cargo run --release --bin bench_wind`:

| Tree | Triangles | Pose before | Pose after |
| --- | --- | --- | --- |
| Oak, LOD0 | 15,810 | 3.65 ms | 0.34 ms |
| Pine, LOD0 | 5,396 | 1.45 ms | 0.13 ms |

Each term on its own: trunk sway 0.06 ms, leaf flutter 0.04 ms, gusts 0.02 ms
on the oak. See [Performance](PERFORMANCE.md) for the full table.

## In Unity and Unreal

The exported meshes carry the weights: `TEXCOORD_1` is (sway, phase),
`TEXCOORD_2` is the pivot on the ground plane, `TEXCOORD_3` is (pivot height,
trunk weight). The shaders in [engine/unity](../engine/unity) and
[engine/unreal](../engine/unreal) use seven values: strength, speed,
direction, gust amount, gust scale, trunk sway and leaf flutter. Copy all seven
from the Wind panel.

Two things cannot match, and the engine READMEs say so:

- **Time.** The app's clock starts at 0 when the app starts; the engine's clock
  starts at level load. To compare a still, pass the app time in place of
  `_Time` / the Time node.
- **Pause.** A GPU shader cannot pause. Drive the time from a parameter and
  stop adding to it, or set Strength to 0.
- **CPU bounds.** The engine moves vertices on the GPU only, so collision and
  physics see the still tree. The app moves the real mesh, so its bounds follow
  the wind.

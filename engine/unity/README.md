# Grove wind for Unity (URP)

Written for **Unity 6 LTS (6000.3) with Universal RP 17**. The same files
compile on Unity 2022.3 with URP 14.

## Files

| File | What it is |
| --- | --- |
| `GroveWind.hlsl` | The wind maths. One function, no Unity dependencies. |
| `GroveTree.shader` | A URP ShaderLab file with a forward pass and a shadow caster. |

## What the mesh carries

The GLB has four extra UV sets. Every value is float32. Nothing is quantized,
so keep mesh compression off on import.

| glTF attribute | Unity channel | Holds | Scale |
| --- | --- | --- | --- |
| `TEXCOORD_0` | `mesh.uv` | leaf and bark image | 0 to 1 |
| `TEXCOORD_1` | `mesh.uv2` | `x` = sway, `y` = phase | sway 0 to 1, phase 0 to 2π radians |
| `TEXCOORD_2` | `mesh.uv3` | `x` = pivot.x, `y` = pivot.z | metres, model space |
| `TEXCOORD_3` | `mesh.uv4` | `x` = pivot.y, `y` = trunk | metres, trunk 0 to 1 |
| `TEXCOORD_4` | `mesh.uv5` | `x` = sway response, `y` = flutter response | 0 to 1 per zone; 0 keeps a zone still |

- **sway** is how far along its branch the vertex sits. 0 at the branch base,
  1 at the tip. It sets how far the vertex travels.
- **phase** is the branch's own offset in the wind. Two branches with
  different phases do not move together.
- **pivot** is the point the branch hangs from, in model space. The shader
  bends the vertex about this point, so the branch base stays put.
- **trunk** is the vertex height as a fraction of the tree. 0 at the ground,
  1 at the top. The whole tree leans by it.
- **sway response** and **flutter response** are the zone's wind multipliers,
  baked from the Generation panel zone rows. 0 keeps the zone still (a zero
  trunk response also holds the whole-tree lean back).

## Import

1. Install the glTF importer. Unity 2022.3 has no built-in `.glb` support.
   Use `com.unity.cloud.gltfast` (OpenUPM or the package manager). Unity's
   glTFast keeps `TEXCOORD_1`, `TEXCOORD_2`, `TEXCOORD_3` and `TEXCOORD_4` as
   `uv2`, `uv3`, `uv4` and `uv5`.
2. Import `tree_LOD0.glb` to `tree_LOD3.glb` and `tree_billboard.glb`.
3. In each model importer set **Normals: Import**, **Tangents: Calculate**,
   **Mesh Compression: Off**, **Read/Write: Off**.
4. Copy `GroveWind.hlsl` and `GroveTree.shader` into the project.

## Materials

Make two materials from the `Grove/Tree Wind (URP)` shader:

| Property | Bark | Leaves | Billboard |
| --- | --- | --- | --- |
| Base Map | bark image | leaf image | billboard image |
| Is Leaf Mesh | 0 | 1 | 1 |
| Cull | Back | Off | Off |
| Alpha Cutoff | 0 | 0.5 | 0.5 |

`Is Leaf Mesh = 1` turns on the leaf flutter and lights both faces of a card.
The billboard mesh holds only the two crossed quads, so give it the leaf
material.

Assign the bark material to the `bark` mesh and the leaf material to the
`leaves` mesh. The LOD meshes need the same two materials, so each LOD is a
mesh with two sub-meshes.

## Wind parameters

| Property | Range | Default | Same as in the app |
| --- | --- | --- | --- |
| Wind Strength | 0 to 1 | 0.5 | Wind → Strength |
| Wind Speed | 0.05 to 3 | 1 | Wind → Speed |
| Wind Direction | 0 to 360 | 45 | Wind → Direction, in degrees |
| Gust Amount | 0 to 1 | 0.35 | Wind → Gust amount |
| Gust Scale | 0.1 to 3 | 1 | Wind → Gust frequency |
| Gust Strength | 0 to 1 | 0.35 | Wind → Gust strength |
| Gust Length | 2 to 120 | 12 | Wind → Gust length (metres) |
| Gust Speed | 0 to 60 | 6 | Wind → Gust speed (metres per second) |
| Tree Origin | x, z metres | 0, 0 | Tree ground position; one shared material uses 0, 0 |
| Tree Seed | 0 to 1 | 0 | Tree phase in turns; 0, 0 for a single tree |
| Trunk Sway | 0 to 2 | 1 | Wind → Trunk sway |
| Leaf Flutter | 0 to 2 | 1 | Wind → Leaf flutter |

The time comes from `_Time.y`, so the tree moves on its own once the game
starts. To make two trees move out of step, give them different `phase` values
in the mesh; that is already baked per branch.

The travel constants are fixed at the app's values at the top of
`GroveWind.hlsl`: 0.55 m tip travel, 0.07 m leaf flutter, 0.03 m trunk lean,
0.12 arc dip. If you change one, change it in the app and in the Unreal file
too, then run `cargo test --test wind_channels`.

`GroveWindOffset` takes these values in this order: position, UV1, UV2, UV3,
UV4, isLeaf, direction, strength, speed, gust amount, gust scale, gust
strength, gust length, gust speed, tree origin (x, z), tree seed, trunk sway,
leaf flutter, time. The trunk sway and the leaf flutter each scale their own
term and nothing else: 0 turns that term off, 2 doubles it. The travelling
gust adds `1.5 * gust strength` at its crest, with the same waveset in the app,
the Unity shader and the Unreal material.

## To match the preview

Set these values the same on both sides and the tree moves the same way:

1. **Width and height** of the window do not matter; the wind is in object
   space.
2. **Strength, Speed, Direction, Gust Amount, Gust Scale, Gust Strength, Gust
   Length, Gust Speed, Trunk Sway, Leaf Flutter**: copy the ten numbers from
   the app's Wind panel. Set Tree Origin and Tree Seed to the tree's place on
   the ground to see the travelling gust move through a stand.
3. **Time**: the app's clock starts at 0 when the app starts. `_Time.y` starts
   at 0 when the level loads. They drift apart at once. To compare one frame,
   pass the app time in place of `_Time.y` (a float property, for example
   `_GroveTime`) and set it to the value under the Timeline playhead.
4. **Pause**: the app's Pause button holds the clock. A shader cannot pause on
   its own, so feed `_GroveTime` from a script and stop adding to it, or set
   Strength to 0 to stand the tree still.

## What the shader does with the billboard

The billboard is two crossed quads. Each corner carries sway 0 and trunk 0 at
the bottom, and sway 1 and trunk 1 at the top. The pivot is on the ground under
the trunk. So the card leans as one piece: the base stays on the ground and the
crown moves about a third of the full tip travel. The leaf flutter is on, so
the card does not look stiff.

## Checks

- Enter play mode. The tree must move. With strength 0 it must stand still.
- Turn the sun. The shadow must move with the tree, because the shadow caster
  bends the same way.
- Set a material to Cull Off and look from inside the crown. The leaf cards must
  show from both sides with correct light.
- Switch LODs with the camera. The tree must not jump: all LODs use the same
  maths and the same phase per branch.

## Limits

- The wind moves the vertices on the GPU. The CPU copy of the mesh stays at
  the rest pose, so a collider, a physics body or a CPU-side bounds check sees
  the still tree, not the moving one. The app moves the real mesh, so its
  bounds follow the wind. This is a difference you cannot remove with a shader.
- The normals are not turned with the wind, so the light on a branch is a
  little wrong at full strength. The app turns nothing either: it moves the
  positions only, so both sides match on this.
- The app's look (its simple light, its bark and leaf colours) is not the Unity
  look. A match here means the motion, not the shading.
- Nothing here was opened in the Unity editor. There is no Unity on the machine
that writes this code, so the shader is untested against a real compiler. The
maths itself is tested against the app to 1 mm by `cargo test --test
wind_channels` and the file `engine/wind_samples.json`.

# Grove wind for Unreal 5

Written for **Unreal Engine 5.9**; it needs 5.3 or later for the Custom node
inputs used here, and it runs on the Interchange glTF importer. It uses only a
Material Expression Custom node, so it needs no plugin and no engine source
build.

## Files

| File | What it is |
| --- | --- |
| `GroveWind.ush` | The wind maths, ready to paste into a Custom node. |

## What the mesh carries

The GLB has four extra UV sets. Every value is float32 and nothing is
quantized.

| glTF attribute | Unreal UV index | Holds | Scale |
| --- | --- | --- | --- |
| `TEXCOORD_0` | UV0 | leaf and bark image | 0 to 1 |
| `TEXCOORD_1` | UV1 | `x` = sway, `y` = phase | sway 0 to 1, phase 0 to 2π radians |
| `TEXCOORD_2` | UV2 | `x` = pivot.x, `y` = pivot.z | metres, model space |
| `TEXCOORD_3` | UV3 | `x` = pivot.y, `y` = trunk | metres, trunk 0 to 1 |
| `TEXCOORD_4` | UV4 | `x` = sway response, `y` = flutter response | 0 to 1 per zone; 0 keeps a zone still |

- **sway** is how far along its branch the vertex sits. 0 at the branch base,
  1 at the tip.
- **phase** is the branch offset in the wind, in radians. Branches with
  different phases do not move together.
- **pivot** is the point the branch hangs from, in model space in metres. The
  vertex bends about it, so the branch base stays put.
- **trunk** is the vertex height as a fraction of the tree. 0 at the ground,
  1 at the top. The whole tree leans by it.
- **sway response** and **flutter response** are the zone's wind multipliers.
  0 keeps the zone still; a zero trunk response also holds the lean back.

## Import

1. Drag `tree_LOD0.glb` to `tree_LOD3.glb` and `tree_billboard.glb` into the
   Content Browser. Keep the default Interchange glTF settings.
2. Open the Static Mesh and check the UV tab. You must see UV0, UV1, UV2, UV3
   and UV4.
3. **Check the V flip.** Some importers flip the second value of every UV set
   (`v` becomes `1 - v`). To test it, look at UV1: the phase must sit between 0
   and 6.283, and UV3.y must be 0 at the ground and 1 at the top. If the phase
   is negative or the trunk weight is 1 at the base, the import flipped V. Add
   this Custom node in front of each UV node:
   ```hlsl
   return float2(UV.x, 1.0 - UV.y);
   ```
   The flip is its own undo, so this one node fixes all four sets.

## Material set-up

1. Make a new Material. Set **Blend Mode** to `Masked` for the leaves and
   `Opaque` for the bark. Leave **Shading Model** at `Default Lit`.
2. Add one **Material Expression Custom** node. Set **Output Type** to
   `CMOT Float 3` and paste the whole of `GroveWind.ush` into **Code**.
3. Give the node these inputs, in this order:

| Custom node input | Wire it to | Type |
| --- | --- | --- |
| `PositionLocal` | `WorldPosition` → `TransformPosition` (Source: World, Dest: Local) | Float 3 |
| `UV1` | `TexCoord` with Coordinate Index 1 | Float 2 |
| `UV2` | `TexCoord` with Coordinate Index 2 | Float 2 |
| `UV3` | `TexCoord` with Coordinate Index 3 | Float 2 |
| `UV4` | `TexCoord` with Coordinate Index 4 | Float 2 |
| `Time` | `Time` node, output 0 (seconds) | Float |
| `GroveUnitScale` | `ScalarParameter` **GroveUnitScale**, default 100 | Float |
| `GroveDirection` | `VectorParameter` **GroveDirection**, default `0.7071, 0, 0.7071` (45 degrees) | Float 3 |
| `GroveStrength` | `ScalarParameter` **GroveStrength**, default 0.5, slider 0 to 1 | Float |
| `GroveSpeed` | `ScalarParameter` **GroveSpeed**, default 1, slider 0.05 to 3 | Float |
| `GroveGustAmount` | `ScalarParameter` **GroveGustAmount**, default 0.3, slider 0 to 1 | Float |
| `GroveGustScale` | `ScalarParameter` **GroveGustScale**, default 1, slider 0.1 to 3 | Float |
| `GroveGustStrength` | `ScalarParameter` **GroveGustStrength**, default 0.35, slider 0 to 1 | Float |
| `GroveGustLength` | `ScalarParameter` **GroveGustLength**, default 12, slider 2 to 120 | Float |
| `GroveGustSpeed` | `ScalarParameter` **GroveGustSpeed**, default 6, slider 0 to 60 | Float |
| `GroveOrigin` | `VectorParameter` **GroveOrigin** (x, z metres), default 0, 0 | Float 2 |
| `GroveSeed` | `ScalarParameter` **GroveSeed**, default 0, slider 0 to 1 | Float |
| `GroveTrunkStrength` | `ScalarParameter` **GroveTrunkStrength**, default 1, slider 0 to 2 | Float |
| `GroveFlutterStrength` | `ScalarParameter` **GroveFlutterStrength**, default 1, slider 0 to 2 | Float |
| `GroveIsLeaf` | `ScalarParameter` **GroveIsLeaf**, 0 for bark and 1 for leaves | Float |

4. Connect the Custom node output to **World Position Offset**.
5. For the leaves, connect the image alpha to **Opacity Mask** and set
   **Opacity Mask Clip Value** to 0.5. Tick **Two Sided**.
6. For the billboard, use the leaf material. The card hangs from the ground
   under the trunk, so it leans as one piece.

`GroveUnitScale` is 100 because Unreal works in centimetres while the baked
pivot and the travel constants are in metres. If your import keeps a 100× actor
scale instead of converting the mesh, the local position is already in metres:
set it to 1.

## Parameters

| Parameter | Range | Default | Same as in the app |
| --- | --- | --- | --- |
| GroveStrength | 0 to 1 | 0.5 | Wind → Strength |
| GroveSpeed | 0.05 to 3 | 1 | Wind → Speed |
| GroveDirection | unit vector on the ground | 45 degrees | Wind → Direction, in degrees |
| GroveGustAmount | 0 to 1 | 0.3 | Wind → Gust strength |
| GroveGustScale | 0.1 to 3 | 1 | Wind → Gust frequency |
| GroveGustStrength | 0 to 1 | 0.35 | Wind → Gust strength (travelling) |
| GroveGustLength | 2 to 120 | 12 | Wind → Gust length (metres) |
| GroveGustSpeed | 0 to 60 | 6 | Wind → Gust speed (metres per second) |
| GroveOrigin | x, z metres | 0, 0 | Tree ground position; one shared material uses 0, 0 |
| GroveSeed | 0 to 1 | 0 | Tree phase in turns; 0, 0 for a single tree |
| GroveTrunkStrength | 0 to 2 | 1 | Wind → Trunk sway |
| GroveFlutterStrength | 0 to 2 | 1 | Wind → Leaf flutter |

The travel constants are fixed at the app's values at the top of
`GroveWind.ush`. If you change one, change it in the app and in the Unity file
too, then run `cargo test --test wind_channels`.

## To match the preview

1. Copy the ten numbers from the app's Wind panel into the `Grove...`
   parameters: strength, speed, direction (degrees, then build the unit
   vector), gust amount, gust scale, gust strength, gust length, gust speed,
   trunk strength and flutter strength. Set GroveOrigin and GroveSeed to the
   tree's place to see the travelling gust move through a stand.
2. **Time.** The app's clock starts at 0 when the app starts; the `Time` node
   starts at the level load. To compare one frame, replace the `Time` node with
   a `ScalarParameter` named **GroveTime** and set it to the value under the
   app's playhead. To compare the motion, leave the `Time` node in place: the
   maths is the same, only the start of the clock differs.
3. **Pause.** The Wind panel's Pause button holds the clock. A material cannot
   pause on its own: feed **GroveTime** from a Blueprint or a Material Parameter
   Collection and stop adding the delta, or set `GroveStrength` to 0.
4. **Direction.** The app stores degrees on the ground plane, 0 along +X. Feed
   `GroveDirection` the unit vector `(cos d, 0, sin d)`; the second node in the
   list above is a ready `VectorParameter`.

## Checks

- Put the tree in a level. It must move with no Blueprint and no tick.
- With GroveStrength at 0 it must stand still.
- The shadow must follow the tree. World Position Offset runs in the shadow
  passes too.
- Switch LODs with a `Screen Size` LOD group. The tree must not jump.

## Limits

- World Position Offset moves the vertex on the GPU only. The CPU copy stays at
  the rest pose, so collision, physics and any CPU bounds check see the still
  tree. The app moves the real mesh, so its bounds follow the wind. No material
  can close this gap.
- The app's look is not the Unreal look. A match here means the motion, not the
  shading.
- Nothing here was opened in the Unreal editor. There is no Unreal on the
  machine that writes this code, so the Custom node is untested against the
  Unreal shader compiler.
- The maths is tested against the app to 1 mm by `cargo test --test
  wind_channels`, with the sample file `engine/wind_samples.json`.
- World Position Offset does not turn the normals, so the light on a bending
  branch is slightly wrong at full strength.
- Do not use Nanite on these meshes unless you tick **Evaluate World Position
  Offset** in the asset details, and expect it to cost more.

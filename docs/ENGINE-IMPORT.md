# Engine import: build the LOD group from `lod.json`

Grove writes an LOD set as one GLB per level plus `lod.json`. The
`import-lods` command reads that manifest and writes an editor script with the
real values from it: file names, screen sizes, triangle counts and the
billboard flag. Drop the script into Unity or Unreal and run one menu item or
one Python call to build the LOD chain.

The command works on the desktop build of Grove, not in the browser build.

## What `lod.json` holds

Grove writes this schema (`LOD_MANIFEST_VERSION = 1`):

```json
{
  "version": 1,
  "lods": [
    { "file": "tree_LOD0.glb", "triangles": 15810, "screen_size": 1.0 },
    { "file": "tree_LOD1.glb", "triangles": 5250, "screen_size": 0.6 },
    { "file": "tree_LOD2.glb", "triangles": 1310, "screen_size": 0.3 },
    { "file": "tree_LOD3.glb", "triangles": 330, "screen_size": 0.15 },
    {
      "file": "tree_billboard.glb",
      "triangles": 4,
      "screen_size": 0.075,
      "kind": "billboard",
      "billboard": {
        "views": 4,
        "columns": 2,
        "rows": 2,
        "atlas_width": 744,
        "atlas_height": 1024,
        "cell_width": 372,
        "cell_height": 512,
        "angles_degrees": [0.0, 90.0, 180.0, 270.0],
        "layout": "row-major from top-left; cell 0 is the top-left",
        "angle_convention": "camera azimuth in degrees around +Y from +Z toward +X: atan2(camera.x - tree.x, camera.z - tree.z)",
        "cell_uv": [[0.0, 0.0, 0.5, 0.5], [0.5, 0.0, 1.0, 0.5], [0.0, 0.5, 0.5, 1.0], [0.5, 0.5, 1.0, 1.0]],
        "world_width": 8.4,
        "world_height": 15.0
      }
    }
  ],
  "collision": "tree_collision.glb"
}
```

The `billboard` object is optional. Old manifests and the default 1-view export
omit it or write one cell at angle 0.

| Field | Required | Meaning |
| --- | --- | --- |
| `version` | no | Manifest version. Grove writes `1`; any other value is rejected. |
| `lods` | yes | Non-empty list of levels, from near to far. |
| `lods[].file` | yes | Plain file name inside the `lod.json` folder: `<stem>_LOD0.glb`, `<stem>_LOD1.glb`, ... and `<stem>_billboard.glb`. |
| `lods[].triangles` | no | Triangle count of that level. Only copied into the script comments and arrays. |
| `lods[].screen_size` | yes | Screen height fraction where that level takes over, from `1.0` for LOD0 down. For four LODs Grove writes `1.0, 0.6, 0.3, 0.15`, then `0.075` for the billboard. |
| `lods[].kind` | no | `"billboard"` marks the last, crossed-quads level. Absent or any other value means a mesh LOD. |
| `lods[].billboard` | no | Atlas layout and camera angles for a billboard entry: `views`, `columns`, `rows`, `atlas_width`, `atlas_height`, `cell_width`, `cell_height`, `angles_degrees`, `layout`, `angle_convention`, `cell_uv` and the world size of one view. |
| `collision` | no | File name of the collision proxy, e.g. `tree_collision.glb`. Copied into a comment; not part of the LOD chain. |

Each LOD GLB has a root node named `LOD0`, `LOD1`, ... in its file, with
`bark` and `leaves` children. The billboard GLB has a `billboard` root and
material. Units are metres and Y is up. Unreal works in centimetres, so use
`GroveUnitScale = 100` in the wind material as described in
[`engine/unreal/README.md`](../engine/unreal/README.md).

The screen sizes map to the engines like this:

- **Unreal** stores, per LOD, the size at which that LOD is in use. Its values
  are the manifest values directly: `1.0, 0.6, 0.3, 0.15, 0.075`.
- **Unity** stores, in each LOD entry, the height where that level switches to
  the next one. Each Unity threshold is therefore the next manifest entry's
  `screen_size`; the last entry gets `0.0`, which keeps the lowest level
  visible instead of culling it: `0.6, 0.3, 0.15, 0.075, 0.0`.

## Billboard views and angle lookup

The billboard export has three view counts and three atlas heights:

| Control | Choices | Default |
| --- | --- | --- |
| Billboard views | 1, 4, 8 | 1 |
| Atlas | 512, 1024, 2048 (total atlas height in pixels) | 512 |

The **Output** panel has these controls; both the desktop and browser builds
use them. On the command line they are `--billboard-views` and
`--billboard-atlas`:

```sh
grove export tree.json --format lod --out lods/ --billboard-views 4 --billboard-atlas 1024
grove export tree.json --format billboard --out tree_billboard.glb --billboard-views 8 --billboard-atlas 1024
```

A 1-view billboard is the old single front image, unchanged. Four views are
90 degrees apart in a 2x2 atlas. Eight views are 45 degrees apart in a 4x2
atlas. Cells are stored row-major from top left, and the width of a cell
follows the tree shape. Each cell covers the same world width (`max(x, z)`) and
height as the tree, so every direction lines up when the cell changes.

Every cell has a camera azimuth in degrees around +Y, from +Z toward +X. The
front view (angle 0) is seen from +Z, angle 90 from +X, and so on. To pick the
cell nearest a camera in the billboard's local space:

```
yaw = degrees(atan2(camera.x - billboard.x, camera.z - billboard.z))
cell = index of the angle in angles_degrees with the smallest wrapped |yaw - angle|
```

The atlas is packed row-major. With `columns` and `rows`, the cell rectangle is
`u0 = (cell % columns) / columns`, `v0 = (cell / columns) / rows`, `u1 = u0 + 1/columns`,
`v1 = v0 + 1/rows`, with V running down from the top. The same data is in
`lod.json` and in the billboard GLB's `extras.grove_billboard`. The GLB material
uses `KHR_texture_transform` to show cell 0 by default.

The generated Unity C# script contains `GroveBillboardCell(cameraPosition,
billboardTransform)` and `GroveBillboardUv(cell)`, plus the columns, rows and
angle array from the manifest. In a runtime `LateUpdate`, call the lookup, then
set the billboard material's texture scale and offset (for example
`mainTextureScale` and `mainTextureOffset`; Unity's texture V origin is
bottom-left, so use `offset.y = 1 - v - dv`).

The generated Unreal Python script contains the same angle array and
`grove_billboard_cell(local_x, local_z)` / `grove_billboard_uv(cell)` helpers
for editor scripts. Unreal Python runs in the editor only, so use the same
formula in a Material: pass the camera offset in billboard local space (front
+Z, right +X), take `atan2(x, z)`, pick the nearest angle, and sample the atlas
with that cell's UV offset and scale (or use a Material Parameter Collection
set from Blueprint each frame). The Python helper and the shader must use the
same angle list from `lod.json`.

## Generate the script

Build Grove with `cargo build --release --bin grove`, or use an existing
release binary.

```sh
grove import-lods /path/to/lod/lod.json --engine unity --out GroveLodGroup.cs
grove import-lods /path/to/lod/lod.json --engine unreal --out grove_import_lods.py
```

Options:

- `--engine unity` or `--engine unreal` (required).
- `--out <file>` (required). Parent folders are created when missing.

On success the command prints one line, for example
`Wrote Unity importer for 5 LODs (tree) to GroveLodGroup.cs.`
On a bad manifest or bad option it prints `Error: ...` and exits with code 1.
The generator embeds no placeholders: the script is ready to run once the
listed GLB files are imported.

## Unity

1. Install Unity glTFast in the project so `.glb` files import as models.
2. Import the exported GLB files (`tree_LOD0.glb`, ..., `tree_billboard.glb`)
   into any folder under `Assets/`. Keep **Mesh Compression** off, as in
   [`engine/unity/README.md`](../engine/unity/README.md).
3. Run the generator:
   ```sh
   grove import-lods /path/to/lod/lod.json --engine unity --out Assets/Editor/GroveLodGroup.cs
   ```
4. In Unity, run **Tools > Grove > Build LOD Group (tree)**. The set name in
   the menu comes from the files (the stem before `_LOD0`).
5. The script creates a root named `tree LOD Group` in the open scene, with
   one child per level (`LOD0`, `LOD1`, ... and `Billboard`) and an
   `LODGroup` component whose thresholds are the shifted manifest screen
   sizes above. It selects the new root so it can be dragged into a prefab.

Notes:

- The script searches the whole `Assets/` tree for a file whose name matches
  each manifest entry. If one is missing it logs the list and changes nothing.
- Re-running the menu item creates a new root; delete the old root first.
- Billboard material: the billboard GLB carries its own baked material, so it
  uses it automatically; on the billboard renderer you can also use the leaf
  material as described in the engine README.
- The class name includes the set stem, so scripts for different trees can
  live in the same project. Do not generate two scripts for the same stem
  into the same project; they would define the same class.

## Unreal

1. Enable the **Python Editor Script Plugin** (and the glTF/Interchange import
   support). Import `tree_LOD0.glb` and the other LOD GLBs into the Content
   Browser under `/Game` (any subfolder works; the script searches
   `/Game` recursively). Keeping the source GLBs on disk too: the script
   calls `import_lod` with their paths.
2. Run the generator:
   ```sh
   grove import-lods /path/to/lod/lod.json --engine unreal --out grove_import_lods.py
   ```
   The script stores the export folder as `GROVE_SOURCE_DIR`, made absolute.
   If you move the GLB files later, edit that one line.
3. In Unreal, run **Tools > Execute Python Script...** and pick the generated
   file, or paste `exec(open(r"/path/to/grove_import_lods.py").read())` in the
   Python console.
4. The script finds the StaticMesh named after `tree_LOD0` (searched under
   `/Game`), turns off **Auto Compute LOD Distances** when the property is
   available, removes old extra LODs, imports each remaining GLB as LOD1..N
   with `StaticMeshEditorSubsystem.import_lod`, sets the screen sizes with
   `set_lod_screen_sizes` to the manifest values, and saves the asset.

Notes:

- The base mesh must be imported first under `/Game`; the script finds it by
  asset name. If there are duplicate names, it uses the first in package order
  and logs a warning.
- The billboard becomes the last LOD of the same StaticMesh. Check its
  material slot in the Static Mesh Editor: LODs share the base mesh's material
  slots, so the billboard's single section may need the billboard material
  assigned explicitly.
- If `set_lod_screen_sizes` fails, the script stops and prints the full array
  so you can enter the values under **LOD Settings > Screen Size** with
  **Auto Compute LOD Distances** off.

## Missing or bad fields

The importer checks the manifest before writing anything, and its error names
the level and field:

| Problem | What happens | What to do |
| --- | --- | --- |
| `screen_size` missing | Error: `field 'screen_size' is missing in LOD N` | Re-export the LOD set from Grove, or add the value by hand (`1.0`, `0.6`, `0.3`, `0.15` for four LODs, `0.075` for the billboard). |
| `file` missing | Error: `field 'file' is missing in LOD N` | Add the GLB file name. |
| `file` contains a path or is empty | Error: `field 'file' ... must be a plain file name inside the lod.json folder` | Put the GLB beside `lod.json` and use only its file name. |
| `triangles` missing | Accepted; the count is shown as "triangle count not listed" and the array value is `0` | Nothing; the count is informational only. |
| `kind` missing | Accepted; the level is treated as a mesh LOD | Nothing. Add `"kind": "billboard"` only on the billboard entry. |
| `billboard` missing or bad | Accepted when missing (single front view, angle 0); invalid JSON in the object is an error naming the LOD | Re-export the LOD set, or add the `billboard` object shown above. |
| `collision` missing | Accepted; no collision comment is written | Nothing; collision is not part of the LOD chain. |
| `lods` missing or empty | Error: `field 'lods' is missing or not a list` or `has no entries` | Export an LOD set from Grove. |
| `screen_size` outside 0..1, not a number, or not smaller than the previous level | Error naming the level | Fix `lod.json`: levels must run near to far with strictly smaller sizes. |
| `version` present but not 1 | Error: `unsupported version` | Use a manifest from this Grove version, or remove `version` after checking it matches the schema above. |

## Limits

No Unity or Unreal editor was available on the machine that built this tool.
The generated Unity C# and Unreal Python were compiled and checked as text
and by the Rust test suite, but the scripts have not been run inside the
editors. The Unreal script uses `StaticMeshEditorSubsystem.import_lod`,
`remove_lods` and `set_lod_screen_sizes`; if your Unreal version names one of
them differently, the script logs which call failed and the notes above give
the manual fallback.

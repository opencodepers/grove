# Unity LOD import quick start

Grove writes `lod.json` with the file name, triangle count and screen height
of each level. `grove import-lods` turns it into a Unity C# editor script that
builds the LOD Group for you.

```sh
grove import-lods /path/to/lod/lod.json --engine unity --out Assets/Editor/GroveLodGroup.cs
```

1. Install Unity glTFast.
2. Import the exported GLBs (`<stem>_LOD0.glb`, ..., `<stem>_billboard.glb`)
   into `Assets/`.
3. Drop the generated `.cs` file anywhere under `Assets/`.
4. Run **Tools > Grove > Build LOD Group (<stem>)**.

The script creates a root with an `LODGroup`, one child per level, and the
Unity thresholds taken from the manifest: each threshold is the next level's
`screen_size`, and the last level uses `0.0` so it stays visible. Values are
embedded from the real `lod.json`; nothing needs to be typed into the
Inspector.

Full steps, the field table and missing-field fixes:
[`ENGINE-IMPORT.md`](ENGINE-IMPORT.md).

# Unreal LOD import quick start

Grove writes `lod.json` with the file name, triangle count and screen height
of each level. `grove import-lods` turns it into an Unreal Python editor
script that builds the StaticMesh LOD chain for you.

```sh
grove import-lods /path/to/lod/lod.json --engine unreal --out grove_import_lods.py
```

1. Enable the Python Editor Script Plugin.
2. Import the exported GLBs (`<stem>_LOD0.glb`, ..., `<stem>_billboard.glb`)
   into the Content Browser under `/Game`. Keep the source GLBs on disk; the
   script's `GROVE_SOURCE_DIR` points at the export folder.
3. Run **Tools > Execute Python Script...** and pick the generated file, or
   run `exec(open(r"/path/to/grove_import_lods.py").read())` in the Python
   console.

The script finds the `<stem>_LOD0` StaticMesh under `/Game`, imports the other
GLBs as LOD1..N with `StaticMeshEditorSubsystem.import_lod`, sets every
screen size to the manifest values with `set_lod_screen_sizes`, and saves the
asset. Nothing needs to be typed into the editor.

Full steps, the field table and missing-field fixes:
[`ENGINE-IMPORT.md`](ENGINE-IMPORT.md).

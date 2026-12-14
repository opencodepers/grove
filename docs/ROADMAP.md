# Roadmap

Where Grove is, what comes next, and what it will not do.

## Done

- Procedural trees from zones and curves, with pruning, forces and knots.
- Wind posed on the CPU in the app, with matching values for Unity and Unreal.
- Resolution and levels of detail, billboards, and preset scenes.
- Forest mode: one tree instanced across a ground area, with a scatter seed,
  per-tree variation, wind on every tree, LODs and billboards by distance, and
  a `forest.glb` with one named node per tree.
- Export to OBJ, glTF, LOD sets and wind samples.
- A SpeedTree Modeler style interface with Generation, Properties, Materials,
  Output and a Timeline.

## Next

- A Unity and Unreal importer that reads `lod.json` and builds the LOD group.
- Bake a wind cycle into glTF animations, so an engine can play it with no code.
- More billboard views, so the last level looks right from every direction.
- More plant forms: palm, fern, grass clumps.

## Later

- Wind on the GPU in the app, so the tree is not re-uploaded each frame.
- Sculpting on the generated trunk and branches.
- A texture atlas baker for bark and leaves.
- A command line mode: build a tree from a scene file and export, with no window.

## Not planned

- A renderer. Grove builds foliage; the engine renders it.
- A paid tier, an account, or a cloud. MIT licence, local files only.
- Importing SpeedTree `.spm` files. The format is proprietary and this is a
  separate tool, not a converter.

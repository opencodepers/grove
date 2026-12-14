# Forest files in a game engine

The Output panel has two choices for a forest export. **Forest LOD** picks the
level every tree is written at: 0, 1 or 2. **Share one mesh** picks how many
meshes the glTF file holds. Both choices apply to `forest.glb` and to
`forest.obj`.

Every size below is the default forest: the oak tree, 50 instances on a 60 m by
60 m area, scatter seed 2026. They come from
`cargo run --release --bin render_forest`.

## `forest.glb`: one mesh per tree

- One mesh and one node per tree. The nodes are named `tree_0001` to `tree_0050`.
- Every tree keeps its own shape, its own turn and its own scale.
- LOD0: 535,284 triangles, 50 nodes, 39,242,308 bytes (37.42 MB).
- LOD1: 458,952 triangles, 50 nodes, 31,272,240 bytes (29.82 MB).
- The file uses glTF 2.0 alone: no extension, no instancing, no LOD group.

This is the file to use in a game engine. It is the plain form of the format,
and every glTF importer reads it. Unreal imports glTF 2.0 itself. Unity needs a
glTF importer package, such as glTFast or UnityGLTF.

I did not open either file in Unity or Unreal. The claim above comes from the
file content: standard glTF 2.0 with `POSITION`, `NORMAL`, `TEXCOORD_0` and the
three wind channels on `TEXCOORD_1` to `TEXCOORD_3`.

## `forest_shared.glb`: one mesh, one node per tree

- One mesh, named `tree`, written once in the file.
- 50 nodes, one per tree. Each node points at that one mesh and carries its own
  place, turn and scale.
- LOD0: 535,284 triangles for the mesh in the file, 50 nodes,
  803,964 bytes (0.77 MB). The file is 47 times smaller than the per-tree file
  at the same level.
- Every tree shows the same shape, the first tree, because they share one mesh.
  The scatter still turns and scales each one.

This file is valid glTF 2.0, and the format allows many nodes to point at one
mesh. It is not a LOD group, and it does not make an engine draw the forest in
one call: an importer reads 50 nodes, so Unity and Unreal would each make 50
objects that use the same mesh. That is the small file, and the engine then has
to instance it, or the scene holds 50 objects.

I did not test this file in Unity or Unreal, so I cannot say that it survives
the import in either engine. The per-tree file is the safe one, and it needs no
test.

## What to use

Use `forest.glb` with **Forest LOD** at the level the game needs, and leave
**Share one mesh** off. Turn the switch on only to look at a small file, or to
test instancing in your own engine.

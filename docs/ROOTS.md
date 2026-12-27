# Procedural roots

Grove grows a root system under a tree from the same curve and zone approach
as the trunk. Roots are off by default, so a tree without roots is exactly the
classic tree. Turn them on in the **Roots** section of the Generation panel,
with CLI flags or with MCP fields.

![Grove window with the Roots section on and the root system drawn in bark under the oak](shots/roots/roots-1440x900.png)

## Controls

The **Roots** row sits below **Growth** in the Generation panel, in Single Tree
mode on tree forms. It has **On** and **Off**. When roots are on, three tabs pick
the generator:

- **Tap root** grows steep, narrow roots down under the centre of the trunk.
- **Lateral roots** grow around the trunk base, spreading near the ground.
- **Fine roots** are short children that branch off the tap and lateral roots.

Each generator has the same five controls:

| Control | Range | What it does |
| --- | --- | --- |
| Count | Tap 0 to 2, lateral 0 to 16, fine 0 to 6 | Number of roots. For fine roots it is the number of children on each parent root. |
| Angle | 0 to 90 degrees | Angle away from the root's start direction. A steep tap root goes deeper; a low angle keeps it shallow. |
| Taper | 0.05 to 0.95 | Tip radius as a fraction of the base radius. |
| Spread | 0.05 to 12 metres | How far the root reaches away from the trunk. |
| Depth | 0.05 to 8 metres | How deep the root reaches below the trunk base. |

The default on-values are one tap root (angle 82, depth 2.4 m, spread 0.18 m),
six lateral roots (angle 68, spread 2.6 m, depth 1.0 m) and three fine roots
per parent (angle 38, spread 0.9 m, depth 0.45 m).

## Shape

Every root is a tube built from three curve profiles that are also public
functions in `src/tree/roots.rs`, so the tests and the docs read the same
numbers:

- **Depth** (`depth_profile`): deep near the centre (full depth at 28% of the
  root) and shallow again at the rim (12% at the tip). This makes roots follow
  the ground surface: lateral roots run deeper under the trunk and rise toward
  the rim.
- **Spread** (`spread_profile`): the root reaches most of its horizontal
  distance early, then follows the ground outward.
- **Taper** (`taper_profile`): the radius falls from the base following the
  trunk's taper curve, mixes in the generator taper and fades quickly at the
  last part, so every root ends in a thin tip (`roots fade out with distance`).

Roots start at the trunk base. Tap roots start near the centre, lateral roots
start on the trunk base radius, and fine roots start 22% to 80% along a parent
spine. A root's start and tip stay near the trunk: the root weight controls
`sway_start = 0` and `sway_end` of 0.07 (tap), 0.16 (lateral) and 0.22 (fine),
with a phase per root. The same seed and settings always give the same roots.
Different counts, angles, taper, spread, depth and seed change the geometry.

Roots are generated for tree forms only. They are not part of the branch prune,
knots, growth limb thinning or zone LOD drops. Young growth scales roots by
`0.35 + 0.65 * growth` so a sapling has a smaller root system.

## Materials, wind and seasons

Roots carry the **bark** material and the bark shader graph. They have their own
mesh (`TreeMesh.roots`) and draw with the bark pipeline in the viewport, the
forest groups and the software preview. Because they are bark:

- Wind moves them with the bark wind channels (`sway`, `phase`, `pivots` and a
  zero trunk weight, so gusts move the tips but never lift a root out of the
  ground). The CPU wind, GPU viewport wind and engine shader channels read the
  same data.
- Seasons tint them with the bark colour and catch snow on upward-facing root
  surfaces, exactly like branches. Winter and autumn bark colours apply.

With roots off, the root mesh is empty, the bounds are only the bark and leaf
bounds, and the generated bark, leaves and skeleton are identical to the old
tree.

## Exports

- **OBJ**: a `Roots` object with `usemtl Bark`, in its own block between the
  trunk and the leaves. A forest OBJ writes the tree's roots inside its tree
  object with the `Bark` material.
- **glTF / GLB**: a `roots` node, mesh and primitive with the `bark` material.
  The wind channels are in `TEXCOORD_1` to `TEXCOORD_3` as on bark and leaves.
  The baked wind export keeps the `roots` node static (no skin) while bark and
  leaves are skinned to the one wind clip. A tree with roots off keeps the old
  two-node export.
- **Forest GLB**: each tree primitive list includes the roots primitive with
  the species bark material; composed and grouped forest meshes keep roots.
- **Billboards and LODs**: generated from the same tree mesh, so roots follow
  the selected LOD.

## Files

Root settings are part of `TreeParams.roots` and save in scenes, species files,
presets (`plant`, `forest` with embedded species, `project`) and forest files.
Old files without a `roots` block load with roots off and the same tree.

```json
"roots": {
  "on": true,
  "tap": { "count": 1, "angle": 82.0, "taper": 0.35, "spread": 0.18, "depth": 2.4 },
  "lateral": { "count": 6, "angle": 68.0, "taper": 0.3, "spread": 2.6, "depth": 1.0 },
  "fine": { "count": 3, "angle": 38.0, "taper": 0.55, "spread": 0.9, "depth": 0.45 }
}
```

## CLI and MCP

Flags on `new`, `export`, `render` and `atlas`:

- `--roots on|off`
- `--root-tap-count N`, `--root-tap-angle DEG`, `--root-tap-taper 0..1`,
  `--root-tap-spread M`, `--root-tap-depth M`
- the same five controls with `--root-lateral-*` and `--root-fine-*`

`grove species save` and `grove preset save` accept the same root overrides.
Out-of-range values clamp the same way the app does.

MCP `new_tree`, `export`, `render_preview` and `preset_save` take `roots`
(boolean) and the snake_case fields `root_tap_count`, `root_tap_angle`,
`root_tap_taper`, `root_tap_spread`, `root_tap_depth`, and the same with
`root_lateral_` and `root_fine_`.

## Browser

The browser build uses the same Rust generator, `Roots` UI section, root
buffer uploads, bark pipeline draw calls and exporters. The wasm32 check
compiles it. No separate browser code is needed.

## Proof

- `tests/roots.rs`: off equality, old-file default, tap / lateral / fine
  generator counts, ground-following depth and spread profiles, radius fade,
  every control's effect, clamping, non-tree exclusion, determinism, wind
  channels and motion, seasonal root colour, OBJ and glTF own node with bark
  material and wind channels, baked wind export, skinning rules, round-trips in
  scenes, species, presets and forest files, forest generation, CLI flags, MCP
  fields and schemas.
- Screenshots at 1440x900 and 1280x800 and `scene.json` in
  [`docs/shots/roots/`](shots/roots/); both were opened and checked.
- `docs/CONTROLS.md` lists the ten new Roots controls.

## Limits

- Roots do not change branch pruning, knots, displacement bakes, forces or
  zone LODs; they are an independent system under the trunk.
- The Roots UI shows one generator's five sliders at a time through the Tap,
  Lateral and Fine tabs.
- Fine roots need a tap or lateral root to start from; fine root count alone
  makes no roots.
- A root tube is a cross-section around its spine, so a thick root near the
  trunk base can show its top above the ground line like a surface root. The
  ground grid does not hide roots.

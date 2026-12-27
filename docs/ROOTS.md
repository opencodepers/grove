# Procedural roots

Grove grows a root system under a plant from the same curve and zone approach
as the trunk. Roots are off by default, so a plant without roots is exactly the
classic plant. Turn them on in the **Roots** section of the Generation panel,
with CLI flags or with MCP fields.

![Grove window with the Roots section on and the root system drawn in bark under the oak](shots/roots/roots-1440x900.png)

## Controls

The **Roots** row sits below **Growth** in the Generation panel, in Single Tree
mode on every plant form. It has **On** and **Off**. When roots are on, the
system controls come first, then the obstacle list, then three generator tabs:

| Control | Range | What it does |
| --- | --- | --- |
| Levels | 0 to 3 | Branching levels beyond the tap and lateral roots. 0 grows no children, 1 adds fine roots, and each further level adds a finer generation with the next child's length ratio. |
| Spread | 0.05 to 12 metres | Reach of the root system around the trunk. Every generator's spread is scaled around the default 2.6 m. |
| Depth | 0.05 to 8 metres | Depth of the root system. Every generator's depth is scaled around the default 2.4 m. |
| Spread angle | 0 to 90 degrees | How far the root tips and the lateral root ring fan out around their own line. |
| Length ratio | 0.15 to 0.95 | Length of a child root as a fraction of its parent. |
| Ground depth | 0.1 to 12 metres | Ground plane depth: no root goes deeper than this below the trunk base. |
| Obstacles | add, edit, remove | A ground obstacle list. Each row edits centre X and Z, radius (r) and height (h); **Add** adds one and **Remove** deletes it. |

The three generator tabs keep their own fine controls:

- **Tap root** grows steep, narrow roots down under the centre of the trunk.
- **Lateral roots** grow around the trunk base, spreading near the ground.
- **Fine roots** are short children that branch off the tap and lateral roots,
  and off each other's generation for each extra level.

| Control | Range | What it does |
| --- | --- | --- |
| Count | Tap 0 to 2, lateral 0 to 16, fine 0 to 6 | Number of roots. For fine roots it is the number of children on each parent root. |
| Angle | 0 to 90 degrees | Branch angle away from the root's start direction. A steep tap root goes deeper; a low angle keeps it shallow. |
| Taper | 0.05 to 0.95 | Tip radius as a fraction of the base radius. |
| Spread | 0.05 to 12 metres | Reach of this generator's roots before the system Spread scale. |
| Depth | 0.05 to 8 metres | Depth of this generator's roots before the system Depth scale. |

The default on-values are one tap root (angle 82, depth 2.4 m, spread 0.18 m),
six lateral roots (angle 68, spread 2.6 m, depth 1.0 m) and three fine roots
per parent (angle 38, spread 0.9 m, depth 0.45 m), with one branching level,
spread 2.6 m, depth 2.4 m, spread angle 12°, length ratio 0.55, ground depth
4 m and no obstacles.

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
start on the trunk base radius, and children start 22% to 80% along a parent
spine. A root's start and tip stay near the trunk: the root weight controls
`sway_start = 0` and `sway_end` of 0.07 (tap), 0.16 (lateral) and 0.22 (fine),
with a phase per root. The same seed and settings always give the same roots.
Different counts, angles, taper, spread, depth, levels, spread angle, length
ratio and seed change the geometry.

### Obstacles and the ground plane

Each ground obstacle is a cylinder at `center` on the ground with a `radius`
and a `height` below the ground. A root point that comes within the obstacle
radius plus the root radius, while it is above the obstacle's bottom depth,
is pushed away from the obstacle centre, slides around the side that agrees
with its growth direction, and takes a shorter step (the root's reach budget
falls by 10% on each strike). A taller obstacle reaches deeper, so it keeps
the deeper roots clear too; a shallow one lets the deepest roots pass under it.
No root goes deeper than `-ground_depth`, the configured ground plane depth.

### Plant forms

Roots follow the form rules:

- **Trees and bushes** grow the full tap, lateral and branching system.
- **Grass tufts and ferns** grow a small fibrous mat: twelve thin, short,
  shallow roots fanning out from the base.
- **The palm** grows a shallow spread: wide lateral roots near the surface and
  no deep tap root.

Roots are not part of the branch prune, knots, growth limb thinning or zone LOD
drops. Young growth scales roots by `0.35 + 0.65 * growth` so a sapling has a
smaller root system. The root mesh is `TreeMesh.roots`; build it with
`roots::build(&params)` for the tubes.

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
plant.

## Exports

- **OBJ**: a `Roots` object with `usemtl Bark`, in its own block between the
  trunk and the leaves. A forest OBJ writes the plant's roots inside its tree
  object with the `Bark` material.
- **glTF / GLB**: a `roots` node, mesh and primitive with the `bark` material.
  The wind channels are in `TEXCOORD_1` to `TEXCOORD_3` as on bark and leaves.
  The baked wind export keeps the `roots` node static (no skin) while bark and
  leaves are skinned to the one wind clip. A plant with roots off keeps the old
  two-node export.
- **Forest GLB**: each tree primitive list includes the roots primitive with
  the species bark material; composed and grouped forest meshes keep roots.
- **Billboards and LODs**: generated from the same plant mesh, so roots follow
  the selected LOD.

## Files

Root settings are part of `TreeParams.roots` and save in scenes, species files,
presets (`plant`, `forest` with embedded species, `project`) and forest files
(where `forest.json` carries the species parameters). Old files without a
`roots` block load with roots off and the same plant.

```json
"roots": {
  "on": true,
  "levels": 2,
  "spread": 2.6,
  "depth": 2.4,
  "spread_angle": 12.0,
  "length_ratio": 0.55,
  "ground_depth": 4.0,
  "obstacles": [
    { "center": [1.4, -0.6], "radius": 0.7, "height": 1.3 }
  ],
  "tap": { "count": 1, "angle": 82.0, "taper": 0.35, "spread": 0.18, "depth": 2.4 },
  "lateral": { "count": 6, "angle": 68.0, "taper": 0.3, "spread": 2.6, "depth": 1.0 },
  "fine": { "count": 3, "angle": 38.0, "taper": 0.55, "spread": 0.9, "depth": 0.45 }
}
```

## CLI and MCP

Flags on `new`, `export`, `render` and `atlas`:

- `--roots on|off`
- `--root-levels N`, `--root-spread M`, `--root-depth M`,
  `--root-spread-angle DEG`, `--root-length-ratio 0..1`,
  `--root-ground-depth M`
- `--root-obstacle x,z,radius,height` (repeatable)
- `--root-tap-count N`, `--root-tap-angle DEG`, `--root-tap-taper 0..1`,
  `--root-tap-spread M`, `--root-tap-depth M`
- the same five controls with `--root-lateral-*` and `--root-fine-*`

`grove species save` and `grove preset save` accept the same root overrides.
Out-of-range values clamp the same way the app does.

MCP `new_tree`, `export`, `render_preview` and `preset_save` take `roots`
(boolean), `root_levels`, `root_spread`, `root_depth`, `root_spread_angle`,
`root_length_ratio`, `root_ground_depth`, `root_obstacles` (a list of objects
with `center: [x, z]`, `radius` and `height`), and the snake_case fields
`root_tap_count`, `root_tap_angle`, `root_tap_taper`, `root_tap_spread`,
`root_tap_depth`, and the same with `root_lateral_` and `root_fine_`.

## Browser

The browser build uses the same Rust generator, `Roots` UI section, root
buffer uploads, bark pipeline draw calls and exporters. The wasm32 check
compiles it. No separate browser code is needed.

## Proof

- `tests/roots.rs`: off equality, old-file default, root vertex count above
  zero, the same seed giving identical roots, tap / lateral / fine generator
  counts, ground-following depth and spread profiles, radius fade, every
  control's effect (including the levels, spread, depth, spread angle, length
  ratio and ground depth), clamping, obstacle avoidance and the taller
  obstacle keeping roots clear, the ground plane stop, the form rules for
  trees, bushes, grass, ferns and the palm, wind channels and motion, seasonal
  root colour, OBJ and glTF own node with bark material and wind channels,
  baked wind export, skinning rules, round-trips in scenes, species, presets
  and forest files, forest generation, CLI flags, MCP fields and schemas.
- Screenshots at 1440x900 and 1280x800 and `scene.json` in
  [`docs/shots/roots/`](shots/roots/); both were opened and checked.
- `docs/CONTROLS.md` lists the new Roots controls.

## Limits

- Roots do not change branch pruning, knots, displacement bakes, forces or
  zone LODs; they are an independent system under the trunk.
- Obstacles are vertical cylinders that reach from the ground down to their
  height; slopes, rocks with other shapes and root-to-root collisions are not
  modelled.
- The Roots UI shows one generator's five sliders at a time through the Tap,
  Lateral and Fine tabs; the system controls and obstacles are always shown
  above the tabs.
- Fine roots need a tap or lateral root to start from; fine root count alone
  makes no roots.
- A root tube is a cross-section around its spine, so a thick root near the
  trunk base can show its top above the ground line like a surface root. The
  ground grid does not hide roots.

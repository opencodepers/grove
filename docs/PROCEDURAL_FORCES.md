# Procedural forces and habit controls

The **Habit** section in **Properties** shapes a plant with three groups of
controls: gravity droop, wind-swept lean, and clipped forms (pollard,
hedgerow cut and topiary shapes). The generator applies them to the built
structure before the mesher runs, so the viewport, software render, billboard
bake, glTF/GLB, OBJ/MTL, skeleton and forest trees all read the same shaped
mesh.

The default habit is inert. A plant with no habit set builds exactly as it did
before, and `habit` is skipped in saved files while it is at its default.

## Use it

Open **Properties** and scroll to the **Habit** section, below **Forces**.

| Control | Range | What it does |
| --- | --- | --- |
| Gravity droop | 0 to 1 | Outer branches and leaves hang down, strongest at the crown edge. The centre and trunk stay. |
| Wind sweep | 0 to 1 | The trunk leans downwind and the crown flags and lifts on the leeward side. |
| Wind dir | 0 to 360° | The ground-plane direction of the wind sweep. |
| Clip form | None, Pollard, Hedge, Ball, Cone, Cube | The clipped shape the generator cuts the plant into. |
| Cut height / Hedge height / Stem height | 0.6 to 12 m | Pollard cut height, hedge height, or bare stem height under a topiary crown. |
| Half width / Clip radius | 0.3 to 6 m | Hedge half width, or the radius of a ball or cone or half size of a cube. |

- **Pollard** cuts the trunk at the cut height, swells the top into a knuckle
  and regrows a dense head of shoots from it.
- **Hedge** clips the whole plant into a leafy box: hedge height tall and
  twice the half width wide, with leaves filling to the faces.
- **Ball**, **Cone** and **Cube** clip the crown into that shape on a bare
  stem. Ball and cone use the radius as the ball radius and cone base radius;
  cube uses it as the half size.

The panel shows the hint for the selected form, and the height and radius rows
change their labels to match. A clip form changes the base trunk height,
branch start and leaf density before the structure is built, so the crown
fills the shape; the cut then projects branches inside the volume, thins
clipped branch wood to twigs, pulls leaf cards inside the surface and shortens
a card only where the volume is too thin for it. The bare stem below a
topiary crown stays as wood.

Each slider drag, chip click or number change is one undo step, shared with
the window's undo and redo stack.

## Files and commands

The habit lives in `TreeParams.habit`:

```json
"habit": {
  "gravity_droop": 0.0,
  "wind_sweep": 0.5,
  "wind_direction": 30.0,
  "clip": "pollard",
  "clip_height": 2.4,
  "clip_radius": 1.2
}
```

- `gravity_droop` and `wind_sweep` are clamped to 0 to 1, `wind_direction` to
  0 to 360 degrees (wrapped), `clip_height` to 0.6 to 12 m and `clip_radius`
  to 0.3 to 6 m. Non-finite values fall back to the defaults.
- `clip` is `none`, `pollard`, `hedge`, `ball`, `cone` or `cube`. The parser
  also accepts `hedgerow` and `hedge_cut` for the hedge, and `sphere`,
  `lollipop`, `pyramid` and `box` for the topiary shapes.
- Scene, species and preset files keep the habit; a reload clamps it and
  rebuilds the same mesh.

CLI and MCP `set_param` keys: `habit_gravity_droop`, `habit_wind_sweep`,
`habit_wind_direction`, `habit_clip`, `habit_clip_height`, `habit_clip_radius`
(short forms `gravity_droop`, `wind_sweep`, `wind_direction`,
`clip_height`, `clip_radius`). Dotted aliases: `habit.droop`,
`force.droop`, `force.wind`, `habit.wind`, `wind.sweep`,
`habit.wind_direction`, `wind.direction`, `habit.clip`, `habit.form`, `clip`,
`habit.height`, `clip.height`, `habit.radius`, `clip.radius`.

## Where it applies

- **Viewport**: the generator shapes the structure for every LOD. Gravity
  droop and wind sweep move spine points, leaf centres and leaf pivots without
  changing the triangle count; clipped forms drop cut wood and keep or shorten
  leaves, so the polygon count changes.
- **Software render and billboard bake**: both read the shaped `TreeMesh`.
- **glTF/GLB and OBJ/MTL**: the shaped mesh is written, so the export has the
  clipped shape and droop or lean.
- **Scene, species and preset files**: `habit` saves, loads, clamps and
  rebuilds the same mesh. Forest trees and individuals carry their plant's
  `TreeParams`, so the habit travels with them.
- **Browser build**: the same Rust generator and controls run in wasm. The
  browser smoke export `grove_habit_smoke_test()` runs the same report as the
  desktop proof.

## Measured results

On the built-in oak at 1440x900 with the desktop release build and llvmpipe
software Vulkan (the review images in `docs/shots/procedural-forces/`):

| State | Bark triangles | Leaf triangles | Total |
| --- | ---: | ---: | ---: |
| Oak, default habit | 58,564 | 204,770 | 263,334 |
| Gravity droop 0.85 | 58,564 | 204,770 | 263,334 |
| Pollard, cut 2.4 m | 58,564 | 50,440 | 109,004 |
| Hedge, 2.6 m x 3.6 m | 44,164 | 68,790 | 112,954 |
| Ball, stem 1.2 m, radius 1.4 m | 7,572 | 82,250 | 89,822 |
| Cone, stem 1.2 m, radius 1.4 m | 1,704 | 83,710 | 85,414 |
| Cube, stem 1.2 m, half 1.2 m | 8,372 | 72,180 | 80,552 |

The shared smoke report (`habit::smoke_report()`) built the oak at LOD0 with
those defaults: base mesh 242,504 triangles without the preset's separate
sculpt and ground additions, outer leaf mean drop 1.146 m under droop 0.85,
mean crown shift 2.131 m under wind sweep 0.8 at 30°, all five clipped forms
inside their volumes, JSON round trip true, 992 software render pixels
changed, and a different GLB of 21,863,784 bytes on the desktop. The browser
smoke reported 983 software render pixels changed and a different GLB of
21,863,780 bytes. Run `cargo test --locked --test procedural_forces --
--nocapture` or the browser smoke to read the current report.

## Limits

- **Habit forces are a baked pose, not animation.** Gravity droop and wind
  sweep shape the generated mesh once at build time. The Wind window and wind
  bake still animate the shaped mesh separately; the habit wind control does
  not replace them or add gusts.
- **Clip forms cut the current plant.** They shape the crown that the species
  already grows into the box, ball, cone or cube; they do not grow a true
  hedge or topiary from a dedicated species. Plants with no branching trunk
  structure, such as grasses and ferns, have little to clip.
- **Leaf cards shrink at thin tips.** Where the clip volume is too thin for a
  full leaf, the leaf is shortened; only the tip of a cone or a tight corner
  is affected on the oak.
- **Clipped branch wood is thinned to twigs.** Cut branches carry leaves but
  their bark is drawn thinner under the leaf shell, so thick limbs do not cut
  across a clipped face.
- **Droop and wind move the mesh, not physics.** Leaves can pass through
  branches or touch the ground plane; there is no collision.
- **Only the oak was measured.** The proof tests and smoke report use the oak;
  other species use the same controls, but their counts and shapes differ.

## Review options

- URL: `?species-library=oak&habit-clip=ball&habit-height=1.2&habit-radius=1.4&theme=light`
  opens a review state. Other parameters: `habit-droop=0.85`,
  `habit-wind=0.8`, `habit-wind-dir=30`, `habit-clip=pollard|hedge|ball|cone|cube`,
  `habit-height=2.4`, `habit-radius=1.8`.
- Desktop tool: `render_ui --preset oak --habit-droop 0.85`,
  `--habit-wind 0.8 --habit-wind-dir 30`, `--habit-clip ball --habit-height 1.2 --habit-radius 1.4`,
  and `--properties 1600` scrolls Properties to the Habit section.
- Shot tool: `cargo run --release --bin render_procedural_forces` writes the
  desktop set into `docs/shots/procedural-forces/`.

## Proof

- `tests/procedural_forces.rs` (8 tests):
  - the desktop smoke report passes and the default habit is inert and
    skipped in JSON;
  - all six clip forms parse and round-trip, bad values clamp or reject, and
    every form has a label, hint and slider ranges;
  - gravity droop lowers outer leaves by more than 0.5 m on average, leaves
    the inner crown alone and keeps every leaf above the ground;
  - wind sweep at 0, 90, 180 and 270 degrees moves the crown downwind on the
    matching axis and leaves the trunk foot in place;
  - pollard, hedge, ball, cone and cube each keep real bark and leaves, stay
    inside their volumes and differ from the full oak and from each other;
  - a shaped oak reaches the software render, billboard bake, glTF/GLB, OBJ
    and survives scene and species save and load with an exact rebuild;
  - `set_param` accepts every direct key and dotted alias and rejects a bad
    clip form or number;
  - in the real app, a topiary ball edit rebuilds the viewport mesh, and undo
    and redo restore the base and shaped meshes.
- `tests/browser_forces_smoke.mjs` calls `grove_habit_smoke_test()` in the
  wasm build and opens a habit review URL with no page errors.
- Desktop shots in `docs/shots/procedural-forces/` and browser shots in
  `docs/shots/procedural-forces/web/`, at 1440x900 and 1280x800 in light and
  dark.

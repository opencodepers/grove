# Authoring workspaces

Open **Window > Authoring workspace** in the desktop app, or use
`?window=authoring&authoring-tab=studio|designer|graph|organs|ecosystem` in the
browser build. One window holds five connected workspaces that all edit the
same project, the same live plant and the same species file.

| Workspace | What it edits | Where it looks |
| --- | --- | --- |
| **Species Studio** | Species name, library start, saved custom species, descriptor summary and save. | First tab; descriptor grid and saved species list. |
| **Plant Designer** | High-level parameters: height, leaf size, leaf density, spread, variation, seed, season, bark and leaf colour. | Second tab; sliders and colour swatches. |
| **Procedural Graph** | The low-level versioned plant graph: axes, segments, branch links, organs, surfaces, traits, stable ids, graph validation and graph JSON export. | Third tab; stats, traits and axis table. |
| **Custom Organ Builder** | Low-level organ modules on the same plant: attach from the organ library, set colour, size, count, variation, enabled state or remove. | Fourth tab; attached modules table and organ library. |
| **Ecosystem Designer** | Placement in the ecosystem, the species-to-instance link, editing the species through an instance, the forest species list, workflow progress and export. | Fifth tab; instance table, edit card, forest list and history. |

## One project, one plant

`src/tree/authoring.rs` defines the shared data:

- `AuthoringProject` holds a name, one `SpeciesFile`, the ecosystem
  `AuthoringInstance` list and the workflow history.
- `AuthoringInstance` holds a stable id, the **species id it was generated
  from**, a label, ground position `x`/`z`, planted age and per-instance
  scale.
- The live plant in `AppState` (`params`, `materials`, `season`) is the plant
  the preview, the viewport and the export read. High-level and low-level
  edits in Species Studio, Plant Designer, Procedural Graph and Custom Organ
  Builder change the live plant, which rebuilds the plant graph and copies the
  result into the project species while keeping the species id.

No workspace keeps a private copy in another format. The Species browser,
Plant architecture window and Authoring workspace share the same
`SpeciesFile` descriptor (`species.version`, validation and JSON round trip);
custom species are saved to the desktop `grove_species/` folder or to browser
local storage under one key.

## Shared project strip

Every tab shows the same strip above its controls:

- the real software preview (`preview::render_tree_materials`) of the live
  plant, drawn again whenever the parameters or materials change;
- the project name, species name and id, morphology engine and builder;
- live counts: axes, segments, branch links, organs, sample triangles and
  linked instances;
- **Undo** and **Redo**, enabled from the shared `AppState` history. Plant,
  organ and graph edits use the scene snapshot stack; ecosystem edits use the
  forest action stack. Both stacks cover the workspace, so undo goes back
  through the last edit made in any tab.

## High-level and low-level editing on one plant

`AuthoringParam` maps four high-level controls to generator fields read by
both the branching tree and the form engines:

| Control | Generator field | Range |
| --- | --- | --- |
| Plant height | `trunk_height` | 1–12 m in the Authoring slider |
| Leaf size | `leaf_size` | 0.05–2 |
| Leaf density | `leaf_density` | 0–1 |
| Spread | `spread` | 0–1 |

The Plant Designer also sets the variation amount, seed, season and bark/leaf
colours. Each edit takes one undo snapshot, rebuilds the plant, the graph and
the project species.

The Custom Organ Builder attaches modules from the shared 23-organ library
(`OrganModule`), and edits colour, size, count, variation and enabled state.
Attached modules appear in the plant graph as `organ:<owner>:<kind>:<n>`
attachments and in the Procedural Graph tab as organ counts by kind. Organ
edits also re-generate the mesh and the preview.

## Workflow proof

The documented workflow is one continuous run:

1. **Author** — load Lavender (or any library species) in Species Studio, then
   set high-level controls in Plant Designer and attach a flower module in
   Custom Organ Builder. The Plant graph tab shows the changed graph.
2. **Save species** — Species Studio **Save species** validates the descriptor,
   writes it to the custom species library and reads it back from JSON
   (`SpeciesFile::to_json` / `from_json`). The saved species keeps its id,
   engine, organs and plant graph.
3. **Place in an ecosystem** — Ecosystem Designer **Save species + place 3
   instances** adds the species beside Oak in the forest species list, places
   three instances and switches to Forest mode. Each instance records the
   species id.
4. **Edit it there** — pick an instance and use **Apply edit to species +
   ecosystem**. A new species height changes every linked instance and the
   live plant; the instance scale changes only that instance. The forest
   species definition is updated and the forest rebuilds.
5. **Export** — **Export plant + ecosystem** writes:
   - `<id>.glb` — binary glTF of the authored plant;
   - `<id>.obj` — Wavefront OBJ text;
   - `<id>_ecosystem.json` — species link, instances, heights, counts and
     history;
   - `<id>_authoring.json` — the whole `AuthoringProject`.

   On the desktop these files go into the export folder. In the browser build
   they are downloaded and the ecosystem JSON is also stored in browser
   storage.

## Species-to-instance link

- `AuthoringProject::place` stamps every instance with the current species id.
- `AuthoringProject::linked_instances` counts instances generated from the
  species.
- `AuthoringProject::edit_instance` edits the species through an instance;
  the species change reaches every linked instance, while position, age and
  scale stay per instance.
- `AuthoringProject::validate` rejects an instance whose `species_id` differs
  from the project species and names both ids in the message.
- Loading another library species or reopening a saved custom species relinks
  the existing instances to the new species id.

## Review URLs and render flags

Desktop (`render_ui`):

```
cargo run --locked --bin render_ui -- light out.png --authoring-tab designer
cargo run --locked --bin render_ui -- dark out.png --authoring-tab ecosystem --authoring-demo
```

`--authoring-tab` accepts `studio`, `designer`, `graph`, `organs` or
`ecosystem` (also `0`–`4`). `--authoring-demo` loads Lavender, names it
"Studio lavender", saves the species, places three instances and edits the
species through instance 2.

Browser:

```
index.html?window=authoring&authoring-tab=ecosystem&authoring-demo=1&theme=dark
```

The wasm export `grove_authoring_smoke_test()` returns the same JSON report as
`authoring_smoke_report()`: `ok`, `workspaces` (5), `steps` (Author, Save
species, Place in ecosystem, Edit in ecosystem, Export), `engine`,
`linked_instances`, `graph_changed`, `saved_round_trip`, `glb_bytes`,
`obj_lines`, `ecosystem_bytes` and `project_round_trip`.

## Tests

`tests/authoring.rs` covers:

- the full five-step workflow report from `authoring_smoke_report()`;
- high-level and low-level edits on one species, including mesh and graph
  changes and organ add/remove;
- instance linking, species edits through an instance, per-instance scale,
  ecosystem JSON and unknown-instance rejection;
- project and species JSON round trips and rejection of broken species links;
- the same workflow for one sample species from each of the ten morphology
  engines.

`tests/browser_plant_arch_smoke.mjs` calls `grove_authoring_smoke_test()` in
Chromium and opens the Authoring workspace review URLs.

Quality shots: `docs/shots/quality/authoring-*.png` (desktop) and
`docs/shots/quality/browser-authoring-*.png` (browser), indexed in
`docs/shots/quality/README.md`.

## Reusable traits in Species Studio

The Species Studio tab shows a **Traits** row under the species name: a preset
dropdown filtered to the current engine, an **Advanced override** checkbox,
the one-line trait summary and the compatibility state. Applying a preset
refreshes the live plant, graph, preview, species and status line; an
incompatible preset is rejected with the same actionable message that
`SpeciesFile::set_traits` returns, and is accepted only while the advanced
override is on. Turning the override off is rejected while a conflict remains.
The full trait model, presets, compatibility tables and ecosystem placement
rules are in [`TRAITS.md`](TRAITS.md).

## Limits

- The ecosystem instance list is the authoring placement list; Forest mode
  scatters the forest species list with its own density settings. Both share
  the same species definition, so a species edit reaches the scatter too.
- The Authoring workspace preview is a software render of the LOD 0 mesh. The
  main viewport keeps the full GPU preview and Forest scene.
- Organ module parameters exposed in the Custom Organ Builder are colour, size,
  count, variation and enabled state; the full organ library editor in the
  Plant architecture window keeps the remaining descriptor fields.

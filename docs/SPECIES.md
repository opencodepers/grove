# Species library

Grove ships 44 built-in species across seven groups: trees, palms, shrubs,
climbers, grasses, ground plants and flowers. Every entry is a complete
`SpeciesFile` with its own branching habit, trunk taper, root flare, real leaf
mesh, bark and leaf colours, season response, default variation ranges and its
own parameter panel in the Properties column.

## Groups and species

| Group | Count | Species |
| --- | --- | --- |
| Trees | 16 | English Oak, Ash, Beech, Birch, Scots Pine, Maple, Willow, English Elm, Sweet Chestnut, Norway Spruce, Silver Fir, European Larch, Atlas Cedar, Lawson Cypress, Olive, Magnolia |
| Palms | 2 | Coconut Palm, Windmill Palm |
| Shrubs | 5 | Hawthorn, Hazel, Gorse, Common Juniper, Boxwood |
| Climbers | 3 | Ivy, Bramble, Honeysuckle |
| Grasses | 4 | Meadow grass, Reeds, Bamboo, Marram grass |
| Ground | 4 | Fern, Wild garlic, Bluebell, Wood sorrel |
| Flowers | 2 | Foxglove, Thistle |

The contact sheets `docs/shots/species-library/species-contact-sheet-light.png`
and `docs/shots/species-library/species-contact-sheet-dark.png` show all 44 in
library order, six per row, drawn by the real software renderer.

## What a new species carries

- **A branching habit.** Each builder sets its own trunk height and girth,
  taper, branch count and start, split angle, spread, branch level count and
  overrides, droop and gnarl. Conifers use one level of steeply downturned or
  flat tiered boughs with a high crown taper; the cypress is a narrow column;
  the olive is a short gnarled multi-stem; the climbers wind up a support
  column and trail out at the top; the palms carry ringed trunks and frond
  crowns; the bamboo and reeds are clumps of thin canes.
- **A real leaf mesh.** Trees, palms, shrubs, climbers, reeds, bamboo, thistle
  and bluebell use `leaf_placement: mesh`, so every leaf is built by
  `tree::leaf::leaf_mesh` from the species' `leaf_shape_kind`, fold, thickness,
  stem and aspect. Palms, shrubs, ground plants and flowers now route their
  leaf cards through the same leaf-mesh path as the branching tree when mesh
  placement is set. Grass tufts and ferns keep their ribbon and frond geometry.
- **Colours and season response.** Every species has its own bark colour, leaf
  colour, translucency, subsurface, bark bump, material variation and spring,
  summer, autumn and winter palette. The larch turns gold and drops its
  needles; the spruce, fir, cedar, cypress, juniper, boxwood, olive, ivy and
  palms stay green; the bramble turns deep red.
- **Variation ranges.** Every species has a unique variation seed and non-zero
  trunk height, trunk radius, crown spread, branch, foliage size, leaf colour,
  lean, twist and mutation ranges.
- **A parameter panel.** Eight-plus distinct panel lists cover trees, weeping
  trees, pines, conifers, palms, shrubs, climbers, reeds and bamboo, grasses,
  ferns, ground plants and flowers.

## Forms and leaf shapes

`PlantForm::Climber` is a new built-in form beside `tree`, `grass`, `fern`,
`bush`, `palm`, `shrub`, `ground` and `flower`. `forms::forms_extra::build_climber`
builds two to six twining stems in a helix around a support column of radius
set by `spread`; the turn count comes from `curve`; near the top each stem lets
go of the support and trails outward; `branch_count` side shoots reach out for
light; and leaves cluster along the stems and at every shoot tip. Roots follow
the woody full-system rule. The form works in the viewport, the software
render, headless renders, glTF/GLB, OBJ, billboards, the forest and the browser.

`LeafShapeKind::Lance` (long pointed blade) and `LeafShapeKind::Sawtooth`
(broad toothed blade) join the six earlier leaf outlines. They appear in the
leaf atlas, the Meshes page, the Leaf page, the CLI and MCP
(`--leaf-shape lance|sawtooth`), and `tools/render_leaf_shots.rs` draws all
eight.

## Species browser

**Species…** in the Properties column, or **Window → Species browser**, opens
the browser window.

- **Search** matches species name, botanical family, summary and group name.
- **Family** is a dropdown listing every family in the library, from
  `All families` to `Wood sorrel family`.
- **Group** filter buttons cover `All` and the seven groups.
- **Thumbnails** are rendered once per session from the real generator and the
  software renderer at 176×124, so each card shows the true shape and colour.
- **Preview** shows the highlighted species at 330×250 with its family,
  summary, its own panel list and **Use this species**. Clicking a card or the
  button applies the species to the viewport and the species panel.

In the browser build, review query options open the same state:
`?window=species-browser&species-group=palm&theme=light`.

## Command line and MCP

```text
grove species list --library
grove new --species-library windmill_palm --out palm.json
grove species save bramble.species.json --species-library bramble
grove export --species-library coconut_palm --format glb --out palm.glb
grove render --species-library norway_spruce --out spruce.png
```

`--species-library` takes any of the 44 ids. MCP tools that accept
`species_library` (`new_tree`, `export`, `render_preview`, `save_preset`,
`save_individual`, `build_ecosystem`, `swap_trees` and others) accept the same
ids. The CLI and MCP help describe the library from `library::all()`.

## Browser build and proof

`grove_species_library_smoke_test()` is a wasm export. It runs
`library::smoke_report()` in the browser: every species builds a mesh with
bark and leaf geometry, builds a non-blank 64×48 software thumbnail, and
builds a GLB (via the same in-memory glTF writer the browser download uses)
and an OBJ text. `tests/browser_species_smoke.mjs` calls it on the built wasm
module and checks all 44 pass in all steps.

Proof tests:

- `tests/library.rs`:
  `every_library_species_builds_its_own_shape_and_materials`,
  `every_new_species_has_its_own_leaf_mesh_colours_and_season_response`,
  `the_library_smoke_report_proves_viewport_render_exports_and_browser_parity`,
  `every_library_species_builds_in_a_mixed_forest_and_exports`,
  `every_species_renders_headless_and_exports_to_gltf_and_obj`,
  `seasons_change_library_species_by_their_own_palette`,
  `a_library_species_builds_in_every_season` and the CLI list and save test.
- `src/tree/library.rs` unit tests check the 44 entries, the seven groups,
  every panel and every autumn response.
- `src/tree/forms.rs` and `tests/forms.rs` cover the nine plant forms.

Shots:

- `docs/shots/species-library/species-browser-{light,dark}-{1440x900,1280x800}.png`
  — desktop app, Species browser open with the Windmill Palm applied.
- `docs/shots/species-library/species-browser-palms-{light,dark}-{1440x900,1280x800}.png`
  — desktop app, group filter set to Palms.
- `docs/shots/species-library/web/` — the same browser window in the built
  browser app with the Windmill Palm applied:
  `species-browser-web-{light,dark}-{1440x900,1280x800}.png`.
- `docs/shots/species-library/species-contact-sheet-{light,dark}.png` — all
  36 species drawn by the software renderer.

## Limits

- The species browser renders its thumbnails when it first opens; they are not
  cached on disk between sessions.
- Custom outline leaf meshes are a separate feature; this library uses the
  eight built-in leaf shapes.
- In the browser build, species exports download files from the same code as
  the desktop writers; the smoke export checks the in-memory writers, not a
  browser download dialog.

## New in 0.17.0

Eight new species join the library (44 total, seven groups):

- **Trees**: tree fern. **Palms**: areca palm, banana, monstera (split-leaf
  climber grown as a shrub). **Shrubs**: calathea, red ti, hibiscus.
  **Ground**: clover.
- New leaf shapes: `broad` (banana, elephant ear, calathea), `split` (monstera
  side notches), `frond` (compound fern frond mesh with paired pinnae) and
  `palm` (long split-tip palm blades), plus per-leaf bend and cup. CLI
  `set_param leaf_shape_kind` accepts `broad`, `split`, `frond` and `palm`.
- New built-in ecosystem preset **Tropical jungle**: 11 species layered from
  banana and areca canopy down to tree ferns, monstera, calathea, red ti,
  hibiscus, ferns, clover and grass. Load it in the Forest panel, or with
  `?ecosystem-preset=Tropical+jungle&ecosystem-density=9&ecosystem-width=24&ecosystem-depth=24`.
- Close-up beauty shots: `docs/shots/quality/plant-{monstera,banana,areca_palm,tree_fern,calathea,red_ti,hibiscus,clover}-1440x900.png`;
  jungle scene: `docs/shots/quality/jungle-scene-*.png`.

## New in 0.18.0

- **Own builders for the tropical species.** `TreeParams.species_builder`
  (scene JSON `species_builder`, omitted when empty) selects a dedicated
  builder in `src/tree/forms/species_builder.rs` for `monstera`, `calathea`,
  `banana`, `areca_palm`, `tree_fern`, `red_ti`, `hibiscus` and `clover`
  instead of the generic form. See `tests/forms.rs`, `tests/species.rs` and
  `tests/library.rs`.
- **Leaf pictures.** Each of the eight species names a built-in procedural
  leaf image in `materials.leaf_texture`: `builtin:leaf_monstera`,
  `builtin:leaf_banana`, `builtin:leaf_areca`, `builtin:leaf_fern`,
  `builtin:leaf_calathea`, `builtin:leaf_red_ti`, `builtin:leaf_broadleaf`
  (hibiscus) and `builtin:leaf_clover`, drawn in `src/tree/leaf_shape.rs` as
  256 x 256 pictures with an alpha silhouette, midrib, veins and colour
  variation, so the viewport, previews and exports cut the leaf shape from the
  texture. The areca and tree fern pictures are single pinnae; their builders
  place the pinnae in pairs along each frond.


## New in 0.24.0: descriptor v2

Species files are now version 2, shared by the 44 built-in library species and custom species.
A species descriptor composes morphology, organ modules, generator settings,
parameter ranges, environmental tolerances, growth behaviour, phenology,
variation, materials and the plant graph. Version 1, unversioned and partial
species migrate on load without losing their shape or materials. Open **Window >
Plant architecture > Species descriptor** to create, save, reopen, edit, share
and apply a custom species, or place it in a mixed forest with oak. Desktop
custom species save to `grove_species/<id>.species.json`; the browser uses
`localStorage` (`grove_custom_species_v2`). Full format, validation rules, CLI
and limits: [`PLANT_ARCHITECTURE.md`](PLANT_ARCHITECTURE.md).

## New in 0.25.0: morphology engine species

The library grows from 44 to 58 built-in species across eleven groups. The
fourteen new species cover every one of the ten morphology engines: thirteen
sit on the specialised engines and Rhododendron sits on the legacy `forms`
engine. Each one has its own structure, organ combination, panel, materials, palette,
variation seed, software thumbnail and export path. None reuses another
species' mesh with a new name or colour.

| Group | Count | Species |
| --- | --- | --- |
| Trees | 17 | the previous 16 plus Blackthorn |
| Palms | 3 | Coconut Palm, Windmill Palm, Areca Palm |
| Shrubs | 7 | Hawthorn, Hazel, Gorse, Common Juniper, Boxwood, Red Ti plant, Rhododendron |
| Climbers | 4 | Ivy, Bramble, Honeysuckle, Grape vine |
| Grasses | 5 | Meadow grass, Reeds, Bamboo, Marram grass, Blue fescue |
| Herbs | 3 | Lavender, Dandelion, Lily of the valley |
| Ground | 10 | Fern, Wild garlic, Bluebell, Wood sorrel, Monstera, Calathea, Clover, Tree fern, Banana, Bracken |
| Flowers | 3 | Foxglove, Thistle, Hibiscus |
| Succulents | 2 | Aloe, Saguaro |
| Aquatic | 2 | Water lily, Cattail |
| Colonies | 2 | Moss cushion, Lichen patch |

| Species | Form | Engine | Builder path | Structure |
| --- | --- | --- | --- | --- |
| Blackthorn | Tree | `tree` | `branching_tree` | Three-stem woody shrub-tree with dark bark, white blossom and sloe fruit. |
| Lavender | Herb | `tuft` | `lavender` | Loose tuft of slender grey-green herb stems with opposite leaf cards and violet flower spikes. |
| Blue fescue | Grass | `tuft` | `blue_fescue` | Dense low dome of very fine blue-green needle blades with short sheaths and no seed stalks. |
| Dandelion | Rosette | `rosette` | `dandelion` | Two whorls of long toothed leaf ribbons and hollow stalks with yellow composite blooms. |
| Bracken | Fern | `frond` | `bracken` | Creeping root-crown tubes and broad triangular fronds of wide airy bronze pinnae. |
| Aloe | Succulent | `succulent` | `aloe` | Spiral rosette of thick toothed leaves on a short crown with tall orange flower spikes. |
| Saguaro | Succulent | `succulent` | `saguaro` | Ribbed segmented column with upturned arms, areole spines and cream crown blooms. |
| Grape vine | Vine | `vine` | `grape_vine` | Gnarled trunk, horizontal cordons, upright shoots, helix tendrils, broad leaves and purple grape bunches. |
| Lily of the valley | Rhizome | `rhizome` | `lily_of_the_valley` | Creeping runners with paired basal leaves and arching stalks of nodding white bells. |
| Water lily | Aquatic | `aquatic` | `water_lily` | Bottom crown, flexible petioles, round floating pads with a notch, and floating star blooms. |
| Cattail | Aquatic | `aquatic` | `cattail` | Stand of tall strap leaves around stalks with brown velvet seed heads and spikes. |
| Moss cushion | Colony | `colony` | `moss_cushion` | Low mat, solid core dome, a dense pack of tiny leafy spires and star shoot cards. |
| Lichen patch | Colony | `colony` | `lichen_patch` | Low mat with flat wavy crust lobes, scale cards, upright cup stalks and pale discs. |
| Rhododendron | Shrub | `forms` | `rhododendron` | Rounded evergreen dome of bowing stems with whorled leathery leaf cards and pink-magenta bloom trusses. |

Engine species keep the species file format: `form` and `morphology.engine`
match the owning engine, `plant_graph.engine` equals the engine id, and the
form's generator keys (including `species_builder`) round-trip through
`species save` and reload. `tests/library.rs` checks every species for its
own fingerprint, bark and leaf geometry, palette and autumn colour, software
thumbnail, glTF/OBJ export, mixed-forest build and smoke report (58 species,
11 groups, 58 distinct shapes). `new_species_cover_every_morphology_engine_with_own_structure`
checks that the new pass-9 species cover all ten engines, each with a unique
mesh and software thumbnail, editable parameters that change the mesh,
deterministic variation and a winter/summer difference. `tests/morphology_engines.rs` checks every
engine's sample species for deterministic seeds, variation and round trips.

Library species whose form belongs to a specialised engine load that engine
on the plant graph: the Fern library species uses `frond`, meadow grass and
reeds use `tuft`, wild garlic and bluebell use `rosette`, ivy and bramble use
`vine`, and the palm, shrub, tropical and flower species keep the legacy
`forms` engine. Their generator settings, materials, panels and shapes are
unchanged.

## Reusable species traits (0.25.0)

Every built-in species carries a `traits` block: branching habit, growth form,
leaf strategy, root strategy, reproductive structures, environmental
tolerances and seasonal behaviour. Ten named presets cover all ten morphology
engines and can be applied to species in compatible engines. Incompatible
trait, organ and engine combinations are rejected with an actionable message;
the species `advanced_override` flag accepts them as an explicit expert
choice. Trait tolerances drive ecosystem placement through the `ForestSpecies`
ranges. Species files without a trait block still load, validate and keep
their stored generator settings. Details and proof are in
[`TRAITS.md`](TRAITS.md).

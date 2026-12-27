# Advanced bark and leaf materials

The Materials panel's **Settings** sub-tab has a **Surface** group with six controls. They are saved in the scene materials, so the viewport, the software preview, the billboards, the glTF/OBJ exports and the forest GLB all read the same numbers.

| Control | Field | Range | What it does |
| --- | --- | --- | --- |
| Leaf translucency | `leaf_translucency` | 0 to 1 | Light passes through the leaves. The viewport adds a warm transmitted light on the shaded side; the preview and billboards lighten the leaf cards. |
| Subsurface | `subsurface` | 0 to 1 | The subsurface look of the leaves. The same field is written by the Subsurface map slot, so both controls stay in step. |
| Bark bump | `bark_bump` | 0 to 1 | Ridge relief on the bark. The viewport, preview, billboards and forest preview draw the ridges. |
| Bark wetness | `bark_wetness` | 0 to 1 | Wet bark is darker with a cool sheen on the ridges. The glTF writers also lower the bark roughness factor. |
| Plant variation | `material_variation` | 0 to 1 | A small per-plant colour shift, up to about 36 percent on one channel. Zero keeps the plain colours. |
| Variation seed | `material_seed` | whole number | The seed of that shift. The same seed and amount always give the same colours; another seed gives another shift. |

## Where the values go

- **Viewport.** The renderer uploads the values with each material: `leaf_translucency` in the leaf maps slot, `bark_bump` and `bark_wetness` in the bark maps slots, and `subsurface` as before. The bark and leaf colours use the seeded variation.
- **Software preview.** `grove render` and the preview tools use `preview::render_tree_materials`. The forest preview uses the same response for every tree.
- **Billboards.** `billboard::bake_with` and the billboard export shade the cards with the same response and colours.
- **glTF and forest GLB.** When any Surface value differs from its default, the bark and leaf materials carry an `extras.grove` block with `leafTranslucency`, `subsurface`, `barkBump`, `barkWetness`, `materialVariation` and `materialSeed`. The base colours include the variation, and bark wetness lowers `roughnessFactor`.
- **OBJ.** The `.mtl` file writes the tinted `Kd` colours and, when a Surface value is set, adds `# grove_leaf_translucency`, `# grove_subsurface`, `# grove_bark_bump`, `# grove_bark_wetness`, `# grove_material_variation` and `# grove_material_seed` lines.

## CLI and MCP

The `new`, `export`, `render` and `atlas` commands and the MCP `new_tree`, `export`, `render_preview` and `save_preset` tools take these fields:

```sh
grove new --species examples/species/meadow_oak.species.json \
  --leaf-translucency 0.6 --subsurface 0.4 \
  --bark-bump 0.5 --bark-wetness 0.3 \
  --material-variation 0.4 --material-seed 2718 \
  --out oak.json
```

MCP field names are `leaf_translucency`, `subsurface`, `bark_bump`, `bark_wetness`, `material_variation` and `material_seed` (camelCase spellings are accepted for the multi-word names).

## Limits

- The evidence images are in `docs/shots/materials/`.
- Per-plant variation is one shift per plant material: all trees that share one species material get the same shift. Individual trees in a mixed forest keep their own species materials.
- OBJ has no standard fields for translucency or wetness, so those values travel as comments and tinted colours.

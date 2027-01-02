# Grove quality shots

Beauty proof shots for Grove 0.24.0, rendered from the real app and the wasm
browser build. Every desktop set is 1440 x 900 and 1280 x 800 in the Light and
Dark themes. The browser set uses the same subjects, sizes and themes; pass 7 adds the fog stand and relief close-up in both desktop and browser sets.

## Single tree close-up (magnolia)

| Theme | 1440 x 900 | 1280 x 800 |
| --- | --- | --- |
| Light | [tree-closeup-light-1440x900.png](tree-closeup-light-1440x900.png) | [tree-closeup-light-1280x800.png](tree-closeup-light-1280x800.png) |
| Dark | [tree-closeup-dark-1440x900.png](tree-closeup-dark-1440x900.png) | [tree-closeup-dark-1280x800.png](tree-closeup-dark-1280x800.png) |

Shows the trunk filling about a quarter of the viewport with blocky bark plates,
deep vertical and horizontal cracks and a dark-centred knot, veined and cupped
leaves at close range, and the ground darkening into the horizon haze.

## Single plant close-up (hibiscus)

| Theme | 1440 x 900 | 1280 x 800 |
| --- | --- | --- |
| Light | [plant-hibiscus-light-1440x900.png](plant-hibiscus-light-1440x900.png) | [plant-hibiscus-light-1280x800.png](plant-hibiscus-light-1280x800.png) |
| Dark | [plant-hibiscus-dark-1440x900.png](plant-hibiscus-dark-1440x900.png) | [plant-hibiscus-dark-1280x800.png](plant-hibiscus-dark-1280x800.png) |

The long-standing `plant-hibiscus-1440x900.png` and
`plant-hibiscus-1280x800.png` names are kept beside them.

## Jungle scene

| Theme | 1440 x 900 | 1280 x 800 |
| --- | --- | --- |
| Light | [jungle-scene-light-1440x900.png](jungle-scene-light-1440x900.png) | [jungle-scene-light-1280x800.png](jungle-scene-light-1280x800.png) |
| Dark | [jungle-scene-dark-1440x900.png](jungle-scene-dark-1440x900.png) | [jungle-scene-dark-1280x800.png](jungle-scene-dark-1280x800.png) |

The Tropical jungle ecosystem with lime-green banana and areca leaves, darker
jungle greens, a soft horizon haze with no hard band and aerial perspective on
the distant trees.

## Forest scene

| Theme | 1440 x 900 | 1280 x 800 |
| --- | --- | --- |
| Light | [forest-scene-light-1440x900.png](forest-scene-light-1440x900.png) | [forest-scene-light-1280x800.png](forest-scene-light-1280x800.png) |
| Dark | [forest-scene-dark-1440x900.png](forest-scene-dark-1440x900.png) | [forest-scene-dark-1280x800.png](forest-scene-dark-1280x800.png) |

An oak forest stand: near trunks and crowns read clear, far trees fade into the
horizon sky with aerial haze and the ground melts into the same horizon tone.

## Browser (wasm in headless Chromium)

| Subject | Theme | 1440 x 900 | 1280 x 800 |
| --- | --- | --- | --- |
| Tree close-up | Light | [browser-tree-closeup-light-1440x900.png](browser-tree-closeup-light-1440x900.png) | [browser-tree-closeup-light-1280x800.png](browser-tree-closeup-light-1280x800.png) |
| Tree close-up | Dark | [browser-tree-closeup-dark-1440x900.png](browser-tree-closeup-dark-1440x900.png) | [browser-tree-closeup-dark-1280x800.png](browser-tree-closeup-dark-1280x800.png) |
| Hibiscus | Light | [browser-plant-hibiscus-light-1440x900.png](browser-plant-hibiscus-light-1440x900.png) | [browser-plant-hibiscus-light-1280x800.png](browser-plant-hibiscus-light-1280x800.png) |
| Hibiscus | Dark | [browser-plant-hibiscus-dark-1440x900.png](browser-plant-hibiscus-dark-1440x900.png) | [browser-plant-hibiscus-dark-1280x800.png](browser-plant-hibiscus-dark-1280x800.png) |
| Jungle scene | Light | [browser-jungle-scene-light-1440x900.png](browser-jungle-scene-light-1440x900.png) | [browser-jungle-scene-light-1280x800.png](browser-jungle-scene-light-1280x800.png) |
| Jungle scene | Dark | [browser-jungle-scene-dark-1440x900.png](browser-jungle-scene-dark-1440x900.png) | [browser-jungle-scene-dark-1280x800.png](browser-jungle-scene-dark-1280x800.png) |
| Forest scene | Light | [browser-forest-scene-light-1440x900.png](browser-forest-scene-light-1440x900.png) | [browser-forest-scene-light-1280x800.png](browser-forest-scene-light-1280x800.png) |
| Forest scene | Dark | [browser-forest-scene-dark-1440x900.png](browser-forest-scene-dark-1440x900.png) | [browser-forest-scene-dark-1280x800.png](browser-forest-scene-dark-1280x800.png) |

## Earlier sets

Other shots in this folder (`lighting-*`, `vegetation-bush-*`, `snow-*`,
`plant-*` for the other library plants, `crisp-text-*` and their `browser-*`
counterparts) come from earlier passes and stay as they were rendered.

## Height fog stand (0.23.0)

| Theme | 1440 x 900 | 1280 x 800 |
| --- | --- | --- |
| Light | [fog-height-light-1440x900.png](fog-height-light-1440x900.png) | [fog-height-light-1280x800.png](fog-height-light-1280x800.png) |
| Dark | [fog-height-dark-1440x900.png](fog-height-dark-1440x900.png) | [fog-height-dark-1280x800.png](fog-height-dark-1280x800.png) |
| Browser light | [browser-fog-height-light-1440x900.png](browser-fog-height-light-1440x900.png) | [browser-fog-height-light-1280x800.png](browser-fog-height-light-1280x800.png) |
| Browser dark | [browser-fog-height-dark-1440x900.png](browser-fog-height-dark-1440x900.png) | [browser-fog-height-dark-1280x800.png](browser-fog-height-dark-1280x800.png) |

Real height fog (`fog_density` 0.05, `fog_height` 0.4 m, `fog_falloff` 3.2 m,
`fog_distance` 55 m) over an oak stand: far trunks sink into the fog layer at
their bases while their crowns stay clear, and the fog warms toward the sun.
Desktop renders from `tools/render_quality.rs` (`fog` set); browser shots from
the wasm build with the same review URL values.

## Relief close-up (0.23.0)

| Theme | 1440 x 900 | 1280 x 800 |
| --- | --- | --- |
| Light | [relief-closeup-light-1440x900.png](relief-closeup-light-1440x900.png) | [relief-closeup-light-1280x800.png](relief-closeup-light-1280x800.png) |
| Dark | [relief-closeup-dark-1440x900.png](relief-closeup-dark-1440x900.png) | [relief-closeup-dark-1280x800.png](relief-closeup-dark-1280x800.png) |
| Browser light | [browser-relief-closeup-light-1440x900.png](browser-relief-closeup-light-1440x900.png) | [browser-relief-closeup-light-1280x800.png](browser-relief-closeup-light-1280x800.png) |
| Browser dark | [browser-relief-closeup-dark-1440x900.png](browser-relief-closeup-dark-1440x900.png) | [browser-relief-closeup-dark-1280x800.png](browser-relief-closeup-dark-1280x800.png) |

Magnolia trunk and leaves with leaf **Vein relief** 0.008 m, bark **Relief height**
0.02 m and **Subdivision** 3: raised leaf veins and displaced bark plates break
the silhouettes at close range.


## Universal vegetation architecture (0.24.0)

Desktop and browser sets at 1440 x 900 and 1280 x 800 in Light and Dark. The
desktop shots come from `render_ui` with the real interface; the browser shots
come from the built wasm app in headless Chromium with the review URLs below.

### Plant graph (item 1)

| Theme | 1440 x 900 | 1280 x 800 |
| --- | --- | --- |
| Light | [plant-graph-light-1440x900.png](plant-graph-light-1440x900.png) | [plant-graph-light-1280x800.png](plant-graph-light-1280x800.png) |
| Dark | [plant-graph-dark-1440x900.png](plant-graph-dark-1440x900.png) | [plant-graph-dark-1280x800.png](plant-graph-dark-1280x800.png) |

| Browser theme | 1440 x 900 | 1280 x 800 |
| --- | --- | --- |
| Light | [browser-plant-graph-light-1440x900.png](browser-plant-graph-light-1440x900.png) | [browser-plant-graph-light-1280x800.png](browser-plant-graph-light-1280x800.png) |
| Dark | [browser-plant-graph-dark-1440x900.png](browser-plant-graph-dark-1440x900.png) | [browser-plant-graph-dark-1280x800.png](browser-plant-graph-dark-1280x800.png) |

Shows the Plant graph tab for a birch with three attached organ modules:
272 axes, 1662 segments, 252 branch links, 5067 organs, 2 surfaces, growth
stage, sample stable IDs, traits and organ counts by kind. Review URL:
`?window=plant-arch&plant-arch-tab=graph&organ-demo=1`. Desktop:
`render_ui <theme> <out> --preset birch --size <WxH> --plant-arch-tab graph --organ-demo`.

### Organ library (item 2)

| Theme | 1440 x 900 | 1280 x 800 |
| --- | --- | --- |
| Light | [organ-library-light-1440x900.png](organ-library-light-1440x900.png) | [organ-library-light-1280x800.png](organ-library-light-1280x800.png) |
| Dark | [organ-library-dark-1440x900.png](organ-library-dark-1440x900.png) | [organ-library-dark-1280x800.png](organ-library-dark-1280x800.png) |

| Browser theme | 1440 x 900 | 1280 x 800 |
| --- | --- | --- |
| Light | [browser-organ-library-light-1440x900.png](browser-organ-library-light-1440x900.png) | [browser-organ-library-light-1280x800.png](browser-organ-library-light-1280x800.png) |
| Dark | [browser-organ-library-dark-1440x900.png](browser-organ-library-dark-1440x900.png) | [browser-organ-library-dark-1280x800.png](browser-organ-library-dark-1280x800.png) |

Shows the Organ library tab with the radial flower, berry fruit and surface
detail modules attached (counts, variation, toggle, Remove) and the organ
definitions with host/material compatibility and Attach buttons. Review URL:
`?window=plant-arch&plant-arch-tab=organs&organ-demo=1`. Desktop:
`render_ui <theme> <out> --preset birch --size <WxH> --plant-arch-tab organs --organ-demo`.

### Species descriptor (item 3)

| Theme | 1440 x 900 | 1280 x 800 |
| --- | --- | --- |
| Light | [species-descriptor-light-1440x900.png](species-descriptor-light-1440x900.png) | [species-descriptor-light-1280x800.png](species-descriptor-light-1280x800.png) |
| Dark | [species-descriptor-dark-1440x900.png](species-descriptor-dark-1440x900.png) | [species-descriptor-dark-1280x800.png](species-descriptor-dark-1280x800.png) |

| Browser theme | 1440 x 900 | 1280 x 800 |
| --- | --- | --- |
| Light | [browser-species-descriptor-light-1440x900.png](browser-species-descriptor-light-1440x900.png) | [browser-species-descriptor-light-1280x800.png](browser-species-descriptor-light-1280x800.png) |
| Dark | [browser-species-descriptor-dark-1440x900.png](browser-species-descriptor-dark-1440x900.png) | [browser-species-descriptor-dark-1280x800.png](browser-species-descriptor-dark-1280x800.png) |

Shows the Species descriptor tab with the saved custom "Garden bluebell"
descriptor (v2, plant forms engine, 3 organ modules, 60 organs, 47 KB graph
JSON), saved custom species with Reopen, phenology and tolerance blocks and
save/apply/share buttons. Review URL:
`?window=plant-arch&plant-arch-tab=species&organ-demo=1&custom-species-demo=1&custom-species-name=Garden+bluebell`.
Desktop: `render_ui <theme> <out> --species-library bluebell --size <WxH> --plant-arch-tab species --organ-demo --custom-species-demo`.

### Morphology engines (pass 9, item 1)

| Theme | 1440 x 900 | 1280 x 800 |
| --- | --- | --- |
| Light | [morphology-engines-light-1440x900.png](morphology-engines-light-1440x900.png) | [morphology-engines-light-1280x800.png](morphology-engines-light-1280x800.png) |
| Dark | [morphology-engines-dark-1440x900.png](morphology-engines-dark-1440x900.png) | [morphology-engines-dark-1280x800.png](morphology-engines-dark-1280x800.png) |

| Browser theme | 1440 x 900 | 1280 x 800 |
| --- | --- | --- |
| Light | [browser-morphology-engines-light-1440x900.png](browser-morphology-engines-light-1440x900.png) | [browser-morphology-engines-light-1280x800.png](browser-morphology-engines-light-1280x800.png) |
| Dark | [browser-morphology-engines-dark-1440x900.png](browser-morphology-engines-dark-1440x900.png) | [browser-morphology-engines-dark-1280x800.png](browser-morphology-engines-dark-1280x800.png) |

Shows the Morphology engines tab in the Plant architecture window: the
current plant's engine, id, graph version, axis count and sample triangle
count, then the registry of ten engines with their forms, structure sentence,
axes, segments, organ kinds, triangles, height, validity and a Load sample
button. Review URL: `?window=plant-arch&plant-arch-tab=engines`.
Desktop: `render_ui <theme> <out> --size <WxH> --plant-arch-tab engines`.

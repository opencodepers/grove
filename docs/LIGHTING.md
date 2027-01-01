# Lighting and look

Grove's lighting, sky and image grade are a first-class, customisable part of every
plant and scene. The **Lighting** section at the top of the Generation panel in
both the desktop app and the browser build holds every control, each with a live
preview; the look is saved with the plant or scene and is exposed in the CLI, MCP
and review URL query parameters.

The default look (clear daytime sky, a warm sun at 46° elevation and 42° azimuth,
sun intensity 1.0, softness 0.45, ambient 0.66, a gentle contrast and saturation
grade, a soft ground shadow, faint blue fog and a sky gradient backdrop) is
already a finished, readable daylight scene without touching a control.

## Controls

| Control | Range | Default | Effect |
| --- | --- | --- | --- |
| Time of day | 0 to 24 h | 15.0 | Drives sun elevation, sun colour, sun intensity, sky colours and ambient together |
| Sky preset | Clear, Golden hour, Overcast, Jungle, Studio, Night | Clear | Sets sky colours, sun, ambient, bounce, fog and grade together |
| Backdrop | Sky gradient, Studio neutral, Dark viewport | Sky gradient | What fills the viewport behind the plant |
| Sun colour | RGB (0 to 2 each) | 1.04, 0.97, 0.82 | Sun light colour |
| Sun elevation | -10° to 90° | 46° | Sun height above the horizon |
| Sun azimuth | 0° to 360° | 42° | Sun direction around the plant (0 is +X, 90 is +Z) |
| Sun intensity | 0 to 4 | 1.0 | Sun strength multiplier |
| Sun softness | 0 to 1 | 0.45 | Softens the terminator and the shadow edge |
| Sky colour | RGB | clear blue zenith | Sky zenith colour |
| Horizon colour | RGB | pale horizon | Sky horizon colour |
| Sky brightness | 0.2 to 2 | 1.0 | Sky and backdrop brightness |
| Light shafts | 0 to 1 | 0 (1 in the Jungle preset) | Volumetric sun shafts through the canopy: beams in the air with soft edges that fade with distance, and a warm glow near the sun in the sky |
| Shaft length | 2 to 80 m | 24 | How far from the lens the air beams reach into the scene |
| Shaft width | 0.2 to 6 m | 1.4 | How wide one beam band is |
| Shaft colour | RGB | 1.0, 0.84, 0.58 (warm sunlit air) | Colour of the beams in the air |
| Ambient intensity | 0 to 2.5 | 0.66 | Sky fill light strength |
| Ambient colour | RGB | cool sky tint | Sky fill light colour |
| Ground bounce | RGB | warm earth | Light bounced up from the ground |
| Exposure | -3 to 3 EV | 0 | Viewport image exposure |
| Contrast | 0.5 to 1.8 | 1.05 | Grade contrast around mid grey |
| Gamma | 0.6 to 1.6 | 1.0 | Gamma curve of the image |
| Saturation | 0 to 2 | 1.08 | Colour saturation |
| Shadow strength | 0 to 1 | 0.55 | How dark the ground contact and cast shadow is |
| Shadow softness | 0 to 1 | 0.55 | Shadow edge softness |
| Fog density | 0 to 0.15 per metre | 0.002 | Density at the base height (0 is no fog) |
| Fog height | -20 to 30 m | 0 | Base height h0 of the exponential height density |
| Fog falloff | 0.2 to 40 m | 3 | Height falloff: density(h) = density0 * exp(-(h - h0) / falloff) |
| Fog distance | 5 to 500 m | 70 | Distance scale of the fog optical depth |
| Fog colour | RGB | pale blue | Fog colour; it warms toward the sun |

Every value is clamped into its range and never becomes NaN or infinity.

## Shader

The look reaches the viewport through the camera uniform (`Camera` in
`src/renderer.rs`, filled from `Look::gpu()` in `src/tree/look.rs`):

- `light_dir`: xyz sun direction, w light on/off.
- `sun`: rgb sun colour times intensity, w softness.
- `ambient`: rgb ambient colour times intensity, w sky brightness.
- `bounce`: rgb ground bounce, w shadow strength.
- `fog`: rgb fog colour, w fog density.
- `tone`: x exposure multiplier, y contrast, z gamma, w saturation.
- `sky_top`: rgb zenith colour, w backdrop code (0 sky gradient, 1 studio neutral, 2 dark viewport).
- `sky_horizon`: rgb horizon colour, w shadow softness.
- `camera_pos`: xyz camera position for rim light, fog distance and the beam march start; w is the light shafts strength (0 to 1).
- `shaft`: x light shaft strength, y beam length in metres, z beam width in metres.
- `shaft_colour`: rgb light shaft beam colour.
- `sky_ray`: the view ray of screen ndc (0, 0), then the ray steps along ndc.x and ndc.y. `sky_fs` uses them to find the real horizon above the ground line, so the horizon colour sits at the horizon and the zenith colour fills the top of the sky. A warm glow gathers low in the sky, strongest on the sun side, from the horizon colour blended toward the sun hue.

Leaves are wrapped-lit, keep their green on the shaded side from subsurface
scatter and translucency, glow warm when back-lit, catch a rim light where the
view runs along the blade, and get a waxy sheen on sun-facing leaves. Leaves
low on a form-built plant carry a baked canopy shade (0.50 at the foot to 1.0 at
the top): lower leaves sit in deeper shade and crown-tip leaves get a lighter,
slightly yellower young-leaf tint, and a sky fill floor keeps every leaf a
readable green in shadow. The sky and backdrop follow the sky colours,
brightness and backdrop option.

**Sun shadows.** A shadow pass before the scene draws the visible casters (the
instanced forest and single-tree bark and leaf groups, plus roots, cards, rocks
and grass) into a 2048 x 2048 `Rgba8Unorm` target where the red and green
channels store 16-bit light-space depth (`pack_shadow_depth`,
`unpack_shadow_depth`). The colour target works on the desktop `wgpu` build and
on the browser WebGL2 build, which cannot sample depth textures, so one path
serves both. `sun_shadow_matrix` fits an orthographic light box around the
visible frustum (ray samples at 0.6 to 26 m with a margin), and `sun_shadow`
reads the map with nine PCF taps: **Shadow softness** spaces the taps and
**Shadow strength** sets how far the shadow darkens. Leaf, bark and ground
fragments call it, so leaf shadows fall across the trunk and the crown shadows
and soft contact shadows sit on the soil under every plant. The pass is skipped
in Wireframe, Transparent and Studio and when Shadow strength is 0.

**Light shafts.** The shafts are a true volumetric pass. `shaft_fs` in
`src/renderer.rs` is a full-screen additive pass drawn after the scene and
before the ambient occlusion pass, with no depth attachment. Each pixel
reconstructs its world view ray from `sky_ray`, then marches 16 samples along
the ray up to the beam length (`shaft.y`) or the ground plane, whichever comes
first, with more samples near the lens. Every sample is tested against the
shadow map with `sun_ray_open`: air glows only where nothing stands between
that point and the sun, so the beams come out of canopy gaps and thin under a
closed crown. The beam pattern is a fan of narrow wedges around the sun
direction (`theta` from the view ray in the plane across the sun, with a slow
world-space bend and a slow drift along the sun), so the shafts are separate
columns of warm air with clear dark gaps instead of one even haze. Each sample
is weighted by a near-lens fade and an exponential distance fade, the sum is
normalised by the step size, and the result is scaled by the shaft strength, a
forward-scattering term toward the sun and the sun's strength, then tinted by
`shaft_colour`; the densest columns lift toward a warm pale core. The step start
is offset per pixel with interleaved gradient noise from the pixel position, so
the march never bands. Because the pass reads no depth texture and uses the
same camera uniform as the desktop viewport, the desktop `wgpu` viewport and
the browser WebGL2 build draw the same beams. `sky_fs` adds a soft sun glow
that grows with the shaft strength. The ground haze mixes fully into
`sky_gradient`, and the fog colour is converted from the look's sRGB value to
linear light before the grade, so the horizon keeps its colour.
Height fog in 0.23.0 replaces the colour blend with an analytic integral of
`density(h) = density0 * exp(-(h - h0) / falloff)` along the view ray: the
optical depth is `density0 * exp(-(h0 - cam_y) / falloff) * falloff *
(1 - exp(-ray_y * distance / falloff)) / ray_y` (with the limit for level
rays), divided by **Fog distance**, and the veil is `1 - exp(-depth)`. The fog
colour blends from the look colour toward a warm sun tint with the sun
direction. The same WGSL functions `fog_shape`, `fog_optical_depth` and
`fog_colour_at` run in the viewport, the headless render and the browser
viewport; the Rust mirror in `Look::fog_optical_depth` runs in the software
preview and the billboard bake. Raising **Fog height** raises density at
ground level.
The controls are `Look.light_shafts` (0 to 1, off by default, set to 1 by the
**Jungle** sky preset and to 0 by the other presets), `light_shaft_length`,
`light_shaft_width` and `light_shaft_colour`. The small software preview and
exports keep the plain look.

## Software preview

`Look::preview()` produces a `PreviewLight`: sun direction and light, ambient,
bounce, exposure/contrast/gamma/saturation, shadow strength, fog density and
colour and the backdrop. `preview::render_scene_materials_look` grades the
preview with the same values, and the preview background follows the backdrop
(sky gradient, studio neutral or dark viewport). CLI `grove render` and the
`render_preview` MCP tool render the scene's own look.

## Scene file, CLI, MCP, URL

- Scene JSON: `"look": { ... }`, omitted when the look is the default; an old
  scene without `look` loads the default look.
- CLI: `grove new --preset oak --out tree.json --time-of-day 17.5 --sky-preset golden_hour --backdrop dark_viewport --sun-elevation 20 --sun-azimuth 130 --sun-intensity 1.4 --sun-colour 1.1,0.72,0.42 --sun-softness 0.7 --sky-colour 0.3,0.42,0.68 --horizon-colour 0.98,0.62,0.36 --sky-brightness 1.2 --ambient-intensity 0.5 --ambient-colour 0.7,0.78,0.95 --ground-bounce 0.4,0.32,0.22 --exposure 0.4 --contrast 1.1 --gamma 1.05 --saturation 1.2 --shadow-strength 0.8 --shadow-softness 0.6 --light-shafts 0.8 --light-shaft-length 24 --light-shaft-width 1.4 --light-shaft-colour 1.0,0.84,0.58 --fog-density 0.02 --fog-colour 0.85,0.7,0.55`. The same flags work on `set`, `render`, `export` and the other scene commands that take scene options.
- MCP: the same names in snake_case or camelCase (`time_of_day` / `timeOfDay`,
  `sky_preset` / `skyPreset`, `backdrop`, `sun_elevation`, `sun_azimuth`,
  `sun_intensity`, `sun_colour`, `sun_softness`, `sky_colour`, `horizon_colour`,
  `sky_brightness`, `ambient_intensity`, `ambient_colour`, `ground_bounce`,
  `exposure`, `contrast`, `gamma`, `saturation`, `shadow_strength`,
  `shadow_softness`, `fog_density`, `fog_colour`, `light_shafts`,
  `light_shaft_length`, `light_shaft_width`, `light_shaft_colour`).
- Browser review URL: every look value, so `?time-of-day=18&sky-preset=golden_hour&backdrop=studio_neutral&sun-elevation=17&sun-azimuth=58&sun-intensity=1.32&sun-softness=0.6&sun-colour=1.22,0.84,0.52&sky-colour=0.3,0.42,0.68&horizon-colour=0.98,0.62,0.36&sky-brightness=1.1&light-shafts=0.8&light-shaft-length=24&light-shaft-width=1.4&light-shaft-colour=1.0,0.84,0.58&ambient-intensity=0.68&ambient-colour=0.86,0.84,0.96&ground-bounce=0.42,0.32,0.2&exposure=0.15&contrast=1.05&gamma=1.0&saturation=1.1&shadow-strength=0.55&shadow-softness=0.5&fog-density=0.004&fog-colour=0.93,0.76,0.58&lighting-open=1`. Colours are `r,g,b` triples; a value is clamped into its range like the panel sliders.

## Proof and shots

- `tests/look.rs`: the default look, clamping, time of day, sky presets, the
  preview grade and fog, and GPU readback frames that prove translucency and
  canopy shade reach the pixels.
- `tests/quality_batch13.rs`: look round trip through `scene.json`, clamping,
  time-of-day coupling, preview lighting per control, GPU frames that darken at
  night, change backdrop and tint the snow crust with the sun colour, and CLI
  and MCP look options.
- `tests/browser_quality_smoke.mjs`: `grove_look_smoke_test()` in the browser
  wasm module plus review URLs that boot with no page errors.
- Shots in `docs/shots/quality/`: `lighting-golden-*`, `lighting-jungle-*`,
  `lighting-studio-*` (1440x900 and 1280x800, light and dark),
  `browser-lighting-*`, plus the 0.22.0 horizon and aerial haze shots
  `tree-closeup-*`, `jungle-scene-*` and `forest-scene-*`.

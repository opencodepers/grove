# Control audit

Every control in the Grove window, one row each. The table is the source of
truth for the audit test in `tests/shell.rs`: it counts the `works` rows and
checks the totals line below.

Totals: 273 controls work, 0 is disabled.

| Area | Control | State | What it does |
| --- | --- | --- | --- |
| Window | Left splitter | works | Widens or narrows the Generation column. |
| Window | Right splitter | works | Widens or narrows the Materials column. |
| Window | Timeline splitter | works | Makes the Timeline taller or shorter. |
| Window | Show Generation | works | Hides or shows the Generation panel. |
| Window | Show Properties | works | Hides or shows the Properties panel. |
| Window | Show Materials | works | Hides or shows the Materials panel. |
| Window | Show Output | works | Hides or shows the Output panel. |
| Window | Show Timeline | works | Hides or shows the Timeline panel. |
| Top bar | Light theme | works | Switches the whole window to the light theme. |
| Top bar | Dark theme | works | Switches the whole window to the dark theme. |
| Window | Close scene | works | Closes the scene tab, after a confirm. |
| Window | Panels drawer | works | Opens the right-hand drawer with panel visibility switches, density and the Settings entry. |
| Window | Dense density | works | Sets the Dense density scale for every control. |
| Window | Comfortable density | works | Sets the Comfortable density scale for every control. |
| Window | Settings | works | Opens the Settings screen in the Workbench. |
| Window | Workbench | works | Opens the specimen gallery of the Workbench. |
| Window | Back to Grove | works | Leaves the workbench and returns to the editor. |
| Toolbar | Generator | works | Select tool: click, drag and link on the node canvas. |
| Toolbar | Node | works | Adds a node where you click the canvas. |
| Toolbar | Freehand | works | Draws a freehand branch stroke in the viewport. |
| Toolbar | Add | works | Adds a branch level to the tree. |
| Toolbar | Visibility | works | Hides or shows the whole tree. |
| Toolbar | Season | works | Opens the season choices and the Season window. |
| Toolbar | LOD | works | Shows the last LOD in the viewport. |
| Toolbar | Scene Objects | works | Picks the tree or the camera. |
| Toolbar | Wind | works | Turns the wind off and on. |
| Toolbar | Light | works | Turns the key light off and on. |
| Toolbar | Render | works | Switches between the shaded view and the wireframe. |
| Toolbar | Show | works | Opens the viewport aid switches. |
| Toolbar | Gizmo | works | Shows and hides the axis gizmo. |
| Toolbar | Zoom | works | Fits the tree or resets the view to 1:1. |
| Toolbar | AO | works | Turns the depth-based ambient occlusion pass off and on. |
| Toolbar | Collision | works | Shows or hides the collision proxy. |
| Toolbar | Shade | works | Switches between Lit and Unlit. |
| Show | Grid | works | Shows and hides the ground grid. |
| Show | Axes | works | Shows and hides the axis gizmo. |
| Show | Bounds | works | Draws the bounding box of the tree. |
| Show | Stats line | works | Shows and hides the polygon box. |
| Show | Ambient occlusion | works | The AO switch, in the Show menu as well as on the toolbar. |
| Mode | Light / Unlit / Wireframe / Normals / Alpha Cutout | works | The five viewport display modes. |
| Generation | Season | works | Segmented control: Spring, Summer, Autumn or Winter. Applies the season's leaf colour, leaf density, bark tint and snow. |
| Generation | Season amount | works | Blends from the previous season (0) to the selected season (1). |
| Generation | Season blend | works | 0 to 1: GPU blend from the previous season (0) to the selected season (1), mixed per frame in the viewport without rebuilding the mesh. Changing season animates it over the blend seconds; 1 is the settled season. |
| Generation | Season window | works | Opens the Season window with the same tree in all four seasons, drawn by the real renderer. |
| Generation | Growth | works | Segmented control: Seedling, Sapling, Young, Mature or Old. Changes the real generator inputs for trunk, branches, leaves and root flare through `stage_params`. |
| Generation | Growth blend | works | Blends from the selected stage (0) to the next older stage (1). |
| Generation | Growth window | works | Opens the Growth window with the same species at all five stages and the age strip, drawn by the real renderer; in the browser build the previews and age strip are drawn with the software preview again. |
| Generation | Age | works | Age of the plant in years, 0 to the lifespan (Max age). Moves the tree along the age curve: fast when young, slow when old, and shows the stage and its age range under the row. |
| Generation | Max age | works | Lifespan in years, 1 to 5000: the age at which the plant reaches Old. |
| Generation | Rate | works | Growth rate of the species, 0.05 to 10: 1 is the standard curve, higher reaches every stage earlier in life. |
| Growth window | Age preview | works | The six previews from birth to the lifespan (birth, the middle of the Seedling, Sapling, Young and Mature bands, and Old at the lifespan). Clicking a preview sets that age. |
| Generation | Stage spread | works | Forest mode only: gives each tree a different stage from the forest seed (0 keeps one age, 1 spreads Seedling to Old). |
| Generation | Age spread | works | Forest mode only: gives each forest tree its own age in years from the forest seed between Youngest age and Oldest age, saved in `forest.json` and GLB node names. Sits on its own line; ticking it shows the **Ages** row. |
| Generation | Youngest age | works | Forest mode only, with Age spread on: the youngest age in years a forest tree can get (the Ages row). |
| Generation | Oldest age | works | Forest mode only, with Age spread on: the oldest age in years a forest tree can get (the Ages row). |
| Generation | Props | works | Checkbox on the Roots row: opens the **Ground props** controls in the Generation scroll area; the props stay on. |
| Generation | Ground props On / Off | works | Turns the grass tufts and rocks around a single tree on or off. |
| Generation | Ground props Settings | works | Hides or shows the Ground props controls without turning the props off. |
| Generation | Grass species | works | Meadow grass, Tall fescue, Bent grass or Wood sedge: the grass that grows around the base. |
| Generation | Rock species | works | Limestone, Sandstone, Granite or Slate: the stone of the rocks and stones on the ground. |
| Generation | Seed (Ground props) | works | Scatter seed, 0 to 999,999. The same seed and settings give the same ground every time. |
| Generation | Grass tufts / Grass radius / Grass height | works | Number of tufts (0 to 400), radius of the grassy patch (0.5 to 16 m) and height of one tuft (0.05 to 1.2 m). |
| Generation | Rocks / Rock radius / Rock size | works | Number of rocks (0 to 60), radius of the rock scatter (0.5 to 16 m) and base size of a rock (0.08 to 1.5 m). |
| Generation | Ground On | works | Forest mode only: grows the ground layer of grasses, flowers, moss, ferns and bushes under the trees. |
| Generation | Ground Off | works | Turns the ground layer off; the forest stays as it was. |
| Generation | Ground seed | works | Ground layer seed field. The same seed and settings give the same ground every time. |
| Generation | Ground density | works | Ground cover density from 0 to 1. |
| Generation | Ground height | works | Height multiplier of every ground plant, 0.2 to 2.5. |
| Generation | Ground colour | works | Per-plant colour variation around each kind's base colour, 0 to 1. |
| Generation | Ground patches | works | Gathers the ground into patches of one kind, 0 to 1. |
| Generation | Ground clearings | works | Leaves patches of bare ground as clearings, 0 to 1. |
| Generation | LOD fade | works | Forest mode only: LOD crossfade band as a fraction of the switch distance, 0 to 0.12. 0 switches hard; the band sits inside the 12 percent hysteresis edges. |
| Generation | Paint | works | Forest mode only: turns the viewport ground into the paint brush. A primary drag paints; right or middle drag pans; the wheel zooms. |
| Generation | Paint mode | works | Add places trees of the picked species; Erase removes trees under the brush. |
| Generation | Paint radius | works | Brush radius on the ground, 1 to 30 m. The viewport ring shows it, with an inner soft-edge ring. |
| Generation | Paint density | works | How densely Add fills the brush, 0.05 to 1. |
| Generation | Paint scale | works | Scale of every tree the brush places, 0.4 to 2. |
| Generation | Paint rotation | works | Heading of every tree the brush places, 0 to 360 degrees. |
| Generation | Paint species | works | Picks the species entry the Add brush places, or the current tree when the species list is empty. |
| Window menu | Plant architecture | works | Opens the Plant architecture window with the plant graph, organ library, species descriptor and morphology engines tabs. |
| Plant architecture | Plant graph tab | works | Shows axes, segments, branch links, organs, surfaces, growth state, stable IDs, traits and organ counts. |
| Plant architecture | Organ library tab | works | Shows attached organ modules and the 23-organ library with Attach buttons. |
| Plant architecture | Species descriptor tab | works | Creates, saves, reopens, edits, shares and applies custom species descriptors. |
| Plant architecture | Morphology engines tab | works | Shows the current plant's engine and the registry of ten engines with forms, structure, live sample stats and Load sample buttons. |
| Window menu | Authoring workspace | works | Opens the five connected authoring workspaces on one project. |
| Authoring workspace | Species Studio | works | Names the plant, starts from any library species, reopens saved custom species and saves the validated species descriptor. |
| Authoring workspace | Traits preset | works | Applies a reusable trait preset compatible with the current engine; incompatible presets are rejected with an actionable message. |
| Authoring workspace | Advanced override | works | Accepts incompatible trait, organ and engine combinations as an explicit expert choice; turning it off is rejected while a conflict remains. |
| Authoring workspace | Plant Designer | works | High-level height, leaf size, leaf density, spread, variation, seed, season and bark/leaf colour controls with a shared preview. |
| Authoring workspace | Procedural Graph | works | Low-level graph stats, traits, stable IDs, axis sample, organ counts, Rebuild, Validate and Export graph JSON. |
| Authoring workspace | Custom Organ Builder | works | Attaches organ modules, edits colour, size, count, variation and enabled state, removes modules and adds demo organs. |
| Authoring workspace | Ecosystem Designer | works | Saves and places three linked instances, edits the species through an instance, lists forest species and exports GLB, OBJ, ecosystem JSON and project JSON. |
| Authoring workspace | Shared strip | works | Software preview of the live plant, project and species identity, graph counts, linked instance count and Undo/Redo. |
| Plant architecture | Load sample | works | Applies the engine's sample species to the live plant and switches to that engine. |
| Plant architecture | Rebuild graph | works | Rebuilds the plant graph from the current plant parameters and organ modules. |
| Plant architecture | Validate graph | works | Validates graph version, axes, segments, branch links and organs, and reports the result. |
| Plant architecture | Export graph JSON | works | Writes the graph JSON to the export folder and reports the path. |
| Plant architecture | Organ attached toggle | works | Includes or skips an attached organ module in the graph and generated organ geometry. |
| Plant architecture | Organ Remove | works | Removes an attached organ module from the plant and refreshes the graph. |
| Plant architecture | Organ Attach | works | Attaches the chosen library organ to a compatible host with its default parameters and material slot. |
| Plant architecture | Custom species name | works | Names the custom species that Create + save writes. |
| Plant architecture | Create + save | works | Creates a custom species from the current plant and saves it as a v2 descriptor with its organ modules and graph. |
| Plant architecture | Use in mixed forest | works | Places the custom species in a mixed forest with oak. |
| Plant architecture | Reopen saved custom species | works | Reloads a saved custom species descriptor from the desktop folder or browser storage and applies it. |
| Plant architecture | Leaf out month | works | Sets the custom species leaf-out month in the phenology block. |
| Plant architecture | Leaf drop month | works | Sets the custom species leaf-drop month in the phenology block. |
| Plant architecture | Flowering month | works | Sets the custom species flowering month in the phenology block. |
| Plant architecture | Fruiting month | works | Sets the custom species fruiting month in the phenology block. |
| Plant architecture | Save descriptor changes | works | Validates and saves edited descriptor blocks back to the saved custom species. |
| Plant architecture | Apply to plant | works | Applies the custom species descriptor and organs to the current plant. |
| Plant architecture | Copy share JSON | works | Copies the shared v2 species descriptor JSON for sharing. |
| Generation | Paint Undo | works | Undoes the last paint stroke and restores only the tiles it replaced; one drag is one step. |
| Generation | Paint Redo | works | Runs the last undone paint stroke again on the same tiles. |
| Generation | + Add | works | Menu: branch level, fronds and leaf mesh. |
| Generation | Actions | works | Menu: delete, cut, tidy graph, undo and redo. |
| Generation | Randomize | works | Reseeds the tree. |
| Generation | Gear | works | Opens the settings of the selected tile. |
| Generation | Zones list | works | One row per zone: the trunk, each branch level and the leaves. A click selects it. |
| Generation | Zones New | works | Adds a branch, trunk or leaves zone; the trunk and the leaves exist once. |
| Generation | Zones Duplicate | works | Copies the selected branches zone as the next level. |
| Generation | Zones Delete | works | Removes the selected zone and closes the level gap. |
| Generation | Canvas select | works | Click selects a tile or a link. |
| Generation | Canvas drag | works | Moves a tile; the tree follows. |
| Generation | Port drag | works | Links two tiles; a cycle is refused. |
| Generation | Delete key | works | Cuts the selected link or removes the selected tile. |
| Properties | Global properties… | works | Opens the scene window: presets, sizes, curve, materials and files. |
| Properties | Export… | works | Runs the LOD set export. |
| Properties | New… | works | Starts a new scene from the current preset. |
| Properties | Open… | works | Opens a scene file. |
| Properties | Randomize | works | Reseeds the tree. |
| Properties | Zone name | works | Renames the selected zone; the list and the scene take the name. |
| Properties | Zone trunk numbers | works | Height, radius, taper, curve and lean of the trunk zone. |
| Properties | Zone branches numbers | works | Branches, angle, length, taper and spacing of a branches zone. |
| Properties | Zone leaves numbers | works | Density, size and aspect of the leaves zone. |
| Properties | Zone sides | works | Sides of the tubes a zone writes. |
| Properties | Zone segments | works | Segments along a zone, 4 to 30 on the trunk and 2 to 8 elsewhere. |
| Properties | Zone LODs | works | How many LOD levels keep this zone; 0 drops it from every level. |
| Properties | Radius curve | works | Multiplies the zone radius along its parent; 0.5 keeps the number. |
| Properties | Length curve | works | Multiplies the zone branch length along its parent. |
| Properties | Angle curve | works | Multiplies the zone branch angle along its parent. |
| Properties | Count curve | works | Multiplies the number of children along the parent. |
| Properties | Spacing curve | works | Multiplies the spacing of the children along the parent. |
| Properties | Taper curve | works | Multiplies the taper along the zone. |
| Properties | Zone sway | works | Multiplies the branch sway (and, on the trunk zone, the whole-tree lean) of the selected zone, 0 to 1; 0 keeps the zone still. |
| Properties | Zone flutter | works | Multiplies the leaf flutter of the selected zone, 0 to 1. |
| Properties | Zone phase | works | Shifts the wind phase of the selected zone, -180 to 180 degrees. |
| Properties | Bend force | works | Leans the whole tree along the bend direction. |
| Properties | Twist force | works | Turns the tree around its own axis, more towards the top. |
| Properties | Gravity force | works | Droops every branch; the triangle count stays the same. |
| Properties | Force strength | works | Sets how far a force moves the tree, in metres or degrees. |
| Properties | Force direction | works | Points the bend and the twist where the tree should lean. |
| Properties | Force curve by height | works | Weights a force from the root to the crown. |
| Properties | Prune growth | works | Removes branch growth below the height and the radius. |
| Properties | Below height | works | Sets the pruning height in metres. |
| Properties | Under radius | works | Removes branches growing from wood thinner than this. |
| Properties | Knots | works | Leaves a stub where a pruned branch was. |
| Properties | Knot size | works | Sets the length of that stub. |
| Properties | LOD count | works | How many levels of detail each zone is built into. |
| Properties | LOD 1, 2, 3 at | works | Sets the screen height where each LOD takes over. |
| Properties | Seed | works | Sets the seed the generator uses. |
| Properties | Dice | works | Picks a new seed. |
| Properties | Curve points | works | Drags a bend, taper or straight curve point. |
| Properties | Reset curve | works | Puts the bend curve back to straight. |
| Properties | Reset taper | works | Puts the taper curve back to a cone. |
| Properties | Reset straight | works | Removes the bend. |
| Properties | Segments | works | Sets the segments per branch level. |
| Timeline | Start | works | Moves the playhead to the first frame. |
| Timeline | Previous frame | works | Steps one frame back. |
| Timeline | Play / Pause | works | Runs or holds the wind clock. |
| Timeline | Next frame | works | Steps one frame on. |
| Timeline | End | works | Moves the playhead to the last frame. |
| Timeline | Loop | works | Wraps the playhead at the end. |
| Timeline | Track | works | Drag to scrub the wind clip. |
| Timeline | Playback FPS | works | Sets the clock speed. |
| Timeline | Wind strength | works | Changes the wind at once. |
| Timeline | Growth speed | works | Runs the growth preview while playing. |
| Timeline | Age scrub | works | The growth scrub bar over the viewport: drag to set the age in years from birth to the lifespan; the tree follows the age curve. |
| Timeline | Wind panel… | works | Opens the Wind panel with every wind control. |
| Wind | Pause wind / Play wind | works | Holds the wind clock or runs it. The pose stays where it is. |
| Wind | Wind on | works | Turns the wind off and puts the tree back straight. |
| Wind | Strength | works | Sets how far the whole tree moves, 0 to 1. |
| Wind | Direction | works | Points the wind on the ground plane, 0 to 360 degrees. |
| Wind | Speed | works | Sets how fast the sway runs, 0.05 to 3. |
| Wind | Gust frequency | works | Sets how quickly the pulse gusts come and go, 0.1 to 3. |
| Wind | Gust amount | works | Sets how far the pulse gusts rise above the steady wind, 0 to 1. |
| Wind | Gust strength | works | Sets how far the travelling gust bends the tree, 0 to 1; 0 turns it off. |
| Wind | Gust length | works | Sets the wavelength of the travelling gust along the wind, 2 to 120 metres. |
| Wind | Gust speed | works | Sets how fast the travelling gust moves over the ground, 0 to 60 metres per second. |
| Wind | Trunk sway | works | Scales the trunk lean only, 0 to 2; 0 keeps the trunk straight. |
| Wind | Leaf flutter | works | Scales the leaf card flutter only, 0 to 2; 0 holds the cards stiff. |
| Wind | Wind wizard… | works | Opens the wizard: a compass dial and the three main values. |
| Wind | Close | works | Closes the Wind panel. |
| Materials | Atlas cell | works | Cuts one cell of the 4x4 leaf atlas. |
| Materials | Back material | works | Puts its own colour on the back face of a leaf card. |
| Materials | Back spacing | works | Moves the back face along its normal, in metres. |
| Materials | Apply the area to the cards | works | Samples the highlighted rectangle of the leaf atlas, not one fixed cell. |
| Meshes | Cards per leaf | works | Sets how many cards one leaf mesh holds. |
| Meshes | Fold | works | Bends each leaf card along its middle. |
| Meshes | Width, Height | works | Sets the card size as a fraction of the leaf size. |
| Leaf | Shape | works | Picks oval, heart, maple, needle or fan. |
| Leaf | Form | works | Switches between a flat blade and a folded one. |
| Leaf | Length | works | Sets the tip-to-base length of a real leaf mesh. |
| Leaf | Width | works | Sets the width as a fraction of the length. |
| Leaf | Fold | works | Lifts the two halves along the midrib and switches to Folded. |
| Leaf | Thickness | works | 0 is a flat surface; a small value makes a closed solid leaf. |
| Leaf | Stem | works | Sets the stem length as a fraction of the leaf length. |
| Leaf | Roll | works | Sets the seeded roll half-range. |
| Leaf | Pitch | works | Sets the seeded pitch half-range. |
| Leaf | Scale | works | Sets the seeded scale half-range. |
| Leaf | Tint | works | Sets the seeded colour tint half-range. |
| Leaf | Placement | works | Uses cards, real meshes or a mix in the crown. |
| Leaf | Per metre | works | Sets the leaf count per metre of the last branch segments. |
| Leaf | Offset | works | Moves leaves away from the branch axis, in metres. |
| Displacements | Bake into mesh | works | Moves the mesh by the slots in a second pass; Undo puts the mesh back. |
| Rules | Apply rules | works | Runs the rules in order over the tree. |
| Materials | Whole | works | Uses the whole leaf image. |
| Materials | Colour | works | Sets the bark, frond or leaf colour. |
| Materials | Leaf translucency | works | Lets light pass through the leaves, 0 to 1. |
| Materials | Subsurface | works | Sets the leaf subsurface look, 0 to 1. |
| Materials | Bark bump | works | Sets the bark ridge relief, 0 to 1. |
| Materials | Bark wetness | works | Sets the wet bark darkening and sheen, 0 to 1. |
| Materials | Plant variation | works | Sets the small seeded per-plant colour shift, 0 to 1. |
| Materials | Variation seed | works | Sets the seed of the per-plant colour shift. |
| Materials | Tiling | works | Sets the texture tiling for that row. |
| Materials | Map slot | works | Lists the images in `assets/`. |
| Materials | Material row | works | Picks, adds, deletes and saves a material. |
| Materials | Shader sub-tab | works | Opens the bark, leaf and snow shader graphs and their export report. |
| Materials | Shader target | works | Picks the Bark, Leaf or Snow graph the shader controls act on. |
| Materials | New graph | works | Makes a colour and roughness graph for the picked target. |
| Materials | Open editor | works | Opens the Shader window with the node canvas. |
| Materials | Use preset | works | Loads the built-in graph for the picked target. |
| Materials | Remove graph | works | Removes the target graph and returns to the plain material settings. |
| Shader | Node palette | works | Adds a node of that kind to the canvas. |
| Shader | Node tile | works | Selects a node; dragging moves it. |
| Shader | Socket | works | Drags a wire from an output socket to a matching input socket. |
| Shader | Node values | works | Edits the values of the selected node; the viewport preview updates live. |
| Output | Folder | works | Types the export folder. |
| Output | OBJ, glTF, LOD set, Billboard, Wind samples, Collision | works | Runs that row on a worker thread. |
| Output | Export all | works | Runs every row in order. |
| Output | Clear | works | Empties the log. |
| Output | Copy | works | Copies the log to the clipboard. |
| Output | Wind bake | works | Bakes the wind rotation clip into glTF with its length in seconds and frames per second; the browser build runs the same bake and drops it with the reason in the log when the row cannot carry it. |
| Output | Growth bake | works | Bakes the growth clip into glTF along the age curve and sets the clip length in seconds; the browser build runs the same bake and drops it with the reason in the log when the row cannot carry it. |
| Output | Growth years per second | works | Years of life each second of clip time covers, with the clip's year readout; 0 spreads the whole life over the clip. |
| Roots | On | works | Turns the procedural root system on. |
| Roots | Off | works | Turns the root system off; the tree is exactly the classic tree. |
| Roots | Tap root | works | Shows the tap root generator in the Roots section. |
| Roots | Lateral roots | works | Shows the lateral root generator in the Roots section. |
| Roots | Fine roots | works | Shows the fine root generator in the Roots section. |
| Roots | Levels | works | Branching levels beyond the tap and lateral roots, 0 to 3. |
| Roots | Spread angle | works | Spread angle of the root tips and the lateral root ring, in degrees. |
| Roots | Length ratio | works | Length of a child root as a fraction of its parent. |
| Roots | Ground depth | works | Ground plane depth the roots stop at, in metres. |
| Roots | Add | works | Adds a ground obstacle to the list. |
| Roots | Remove | works | Removes a ground obstacle from the list. |
| Roots | Obstacle x / z / r / h | works | Edits one obstacle's centre, radius and height. |
| Roots | Count | works | Number of roots of the selected generator. |
| Roots | Angle | works | Angle of the root away from its start direction, in degrees. |
| Roots | Taper | works | Tip radius as a fraction of the base radius. |
| Roots | Spread | works | Reach of the root away from the trunk, in metres. |
| Roots | Depth | works | Depth of the root below the trunk base, in metres. |
| Generation | Trunk node Bark pattern | works | Plates, Vertical fissures or Horizontal rings: each bark type has its own plate pattern on every trunk and branch. |
| Generation | Trunk node Bark depth | works | Depth of the bark relief, 0 to 1: crack darkness, plate edges and knot swirl. |
| Generation | Fronds node Curl / Cup / Twist | works | Bends every leaf blade along its length, cups the two halves and twists it, 0 to 1 (Twist 0 to 90 degrees). |
| Generation | Fronds node Vein depth | works | Relief and tone contrast of the procedural midrib and secondary leaf veins, 0 to 1. |
| Generation | Fronds node Fill | works | Leaf fill, 0 to 1: more leaves per twig, smaller leaves and fewer random gaps. |
| Generation | Fronds node Crown variance | works | Seeded branch spread, crown width and height, twig length and leaf clumping, 0 to 1. |
| Properties | Leaf detail | works | Leaf size, Density, Curl, Cup, Twist, Size var, Angle var, Fill, Crown var and Vein depth for the plant surface. |
| Properties | Leaf palette | works | Base colour, Hue variance and Translucency of the species leaf palette, saved with the project. |
| Properties | Bark | works | Pattern buttons (Plates, Vertical fissures, Horizontal rings) and Bark depth for the plant surface. |
| Properties | Fog density / Fog height / Fog falloff / Fog distance / Fog colour | works | Integrated exponential height fog along the view ray: base density, base height h0, falloff in metres, distance scale and a colour that warms toward the sun. |
| Properties | Vein relief | works | Raised midrib and secondary leaf vein geometry thickness, 0 to 0.01 m, off at LOD 2 and above. |
| Properties | Relief height / Subdivision | works | Bark geometry displacement height, 0 to 0.1 m, and bark mesh subdivision, 0 to 3, with shader detail on top. |

## Why a control can be disabled

A control is drawn disabled only when the feature is not in the build, and it
says why on hover. After the ambient occlusion pass was added, no control is
disabled.

## Lighting section (0.17.0)

At the top of the Generation panel in both builds: **Time of day** slider, **Sky**
preset, **Backdrop**, **Sun colour**, **Sun elevation**, **Sun azimuth**,
**Sun intensity**, **Sun softness**, **Sky colour**, **Horizon colour**,
**Sky brightness**, **Ambient intensity**, **Ambient colour**, **Ground bounce**,
**Exposure**, **Contrast**, **Gamma**, **Saturation**, **Shadow strength**,
**Shadow softness**, **Fog density**, **Fog height**, **Fog falloff**, **Fog distance**
and **Fog colour**. Every control previews live and saves with the plant or
scene. See `docs/LIGHTING.md`.

## Ground material controls (0.17.0)

The Generation panel's ground props group (single-tree mode) has **Grass
density**, **Rock scatter** and **Ground colour** beside the existing grass,
rock and placement controls. See `docs/GROUND.md`.


## Plant architecture (0.24.0)

The **Plant architecture** window opens from the top bar's Window menu. It has
three tabs: **Plant graph** (axes, segments, branch links, organs, surfaces,
growth state, stable IDs, traits, Rebuild graph, Validate graph, Export graph
JSON), **Organ library** (attached organ modules with toggle and Remove, and 23
organ definitions with Attach) and **Species descriptor** (custom species name,
Create + save, Use in mixed forest, saved custom species with Reopen, phenology
fields, Save descriptor changes, Apply to plant, Copy share JSON). See
`docs/PLANT_ARCHITECTURE.md`.

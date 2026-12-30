# Ecosystem timeline

The ecosystem timeline runs a whole stand through years with **growth**,
**spread**, **seed fall** and **die-off**, and scrubs it like the single-tree
growth timeline. It is deterministic from the forest seed and settings: the
same seed and settings give the same stand at the same year.

The simulation lives in `src/tree/timeline.rs` and is off by default, so old
forests look the same.

## Settings

`EcosystemTimeline` is stored on `ForestParams::timeline`:

| Field | Range | Default | Job |
| --- | --- | --- | --- |
| `on` | on / off | off | Run the stand through years |
| `years` | 1 to 120 | 50 | Years the scrub covers |
| `year` | 0 to `years` | 0 | Scrub position; whole years drive the stand |
| `seed_fall` | 0 to 1 | 0.5 | How many offspring a mature tree seeds each year |
| `spread` | 2 to 40 m | 12 | How far seed falls from the parent |
| `die_off` | 0 to 1 | 0.35 | How strongly old and crowded trees die out |

Values are clamped on load and on edit. Default settings are skipped in saved
files.

## How a year runs

Each year is plain data, with no geometry:

1. **Crowding shade.** Neighbours inside their crown reach shade each other;
   the taller tree shades the shorter one more.
2. **Growth.** Every living tree ages by one year, slowed by its shade. A
   tree that reaches old age slows and dies out with `die_off`.
3. **Seed fall and spread.** Mature trees (12 years and older) drop seed
   around them inside the `spread` radius, limited by `seed_fall`, spacing,
   the ground bounds, the slope and the living-tree cap of 1,200 trees.
   Children get their own deterministic index (`TIMELINE_INDEX_BASE` and up)
   and seed (`TIMELINE_SEED_BASE` and up), so a child is its own tree in the
   forest, the viewport and exports.
4. **Die-off.** Old and crowded trees die out; the dead leave the stand.
5. Each year is kept as a `TimelineYear` frame: its living trees with their
   `age`, plus `born`, `died` and `living` counts.

`timeline::at_year(forest, base, year)` returns the frame for a year and
`timeline::simulate(forest, base)` returns every year from 0 to `years`. The
last run is cached per forest inputs. `base_instances(forest)` is the
year-0 scattered stand; `instances(forest)` applies the timeline frame at
`forest.timeline.whole_year()` when the timeline is on, then competition and
soil as usual.

Every timeline tree carries `TreeInstance::age`. When the timeline is on,
`resolved_stage` reads that age through `timeline::age_at_year`, so the tree
geometry follows the same age curve as the single-tree growth timeline: a
tree grows as its year advances and stages change with age.

## UI

- **ECOSYSTEM TIMELINE** in the Forest panel: **On** / **Off**, **Play** /
  **Pause**, **Step**, **Year 0**, sliders for **Years**, **Year**, **Seed
  fall**, **Spread** and **Die-off**, and the readout
  `Year Y of N · L trees standing (base scatter B)`.
- The viewport **ecosystem scrub bar** sits above the growth scrub bar while
  the timeline is on in Forest mode. It has **Play** / **Pause**, **Step**,
  **Reset**, a year track and a year/living count readout. Drag the track to
  scrub; the stand follows the scrub year.
- **Play** walks the year from 0 to `years` over twelve seconds, stepping the
  stand, and stops at the last year. **Step** moves one year forward and wraps
  to year 0 after the last year.

## Files and browser

- `forest.json` writes a top-level `timeline` block when the timeline is on
  or changed, and the same object inside `forest`. Scenes, presets and forest
  files round-trip the settings.
- Review URL options:
  `?mode=forest&timeline=1&timeline-year=25&timeline-years=50&timeline-seed-fall=0.5&timeline-spread=12&timeline-die-off=0.35`
  with `timeline-year`, `timeline-years`, `timeline-seed-fall`,
  `timeline-spread` and `timeline-die-off`.
- `grove_timeline_smoke_test()` in the wasm module runs a 50-year scrub of the
  **Oak woodland** preset and checks determinism, seed fall, die-off and
  ages.

## What is verified

- `tests/ecosystem_timeline.rs`: a 50-year scrub of a mixed preset is
  deterministic from the seed; trees grow older every year and stages
  advance; seed fall spreads children around their parents; die-off removes
  old and crowded trees; scrubbing any year matches the full run and the age
  cache; settings clamp and round-trip in scenes.
- `tests/timeline_app.rs`: `forest.json` lists the timeline and reloads to the
  same year; the app scene holds exactly the trees alive at the scrub year,
  ages match the year frame, a tree alive in two neighbouring years grows,
  scrubbing away and back gives the same stand, Step and Playback move the
  years, saving and reopening keeps the timeline, and turning it off returns
  the scattered stand.
- Screenshots and `scene.json` are in
  [`docs/shots/ecosystem-timeline/`](shots/ecosystem-timeline/).

## Limits

- The simulation runs once per forest edit (cached per inputs) and is capped
  at 1,200 living trees. The scrub snaps to whole years.
- It is a yearly stand model, not a per-branch growth simulation: ages drive
  the existing tree age curve and stage blend.
- Seed fall does not model a seed bank; a tree that dies does not return.
- Streaming tiles cut the year's stand into tiles for the viewport and the
  export, but the timeline runs on the whole stand first.

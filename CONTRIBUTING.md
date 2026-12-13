# Contributing to Grove

Grove is a Rust desktop app. It uses `eframe` and `wgpu` for the window and the
3D viewport, and `egui` for the panels.

## Build and run

```sh
cargo build --release
cargo run --release
```

The first build takes a few minutes. Later builds are fast.

## Tests

```sh
cargo test --all-targets
cargo fmt --check
```

The tests open a headless wgpu device, so they need a graphics driver but no
window. On Windows, install the MSVC build tools and a driver with Vulkan or
DirectX 12. On a Linux machine with no GPU, install the software driver:

```sh
sudo apt-get install -y libvulkan1 mesa-vulkan-drivers
```

The UI tests use `egui_kittest`. They build the whole app at 1600x900 and at
1280x720 and click real widgets, so a test that passes means the control works.

## The scene format

A scene is one JSON file. `src/tree/scene.rs` holds the format:

- `version`: the format version. A file with another version is refused.
- `params`: the tree parameters (`src/tree/model.rs`).
- `materials`: colours, tiling, the atlas cell and the texture paths.
- `wind`: the wind settings.
- `lod_count` and `growth`.
- `graph`: the node graph, with each tile's kind, settings and place.
- `season`: Spring, Summer, Autumn or Winter.
- `params.bend_curve` and `params.taper_curve`: three control points each, or
  `null` to follow the Bend, Shape and Taper numbers.
- `params.leaf_kind`: Cards, Crossed or Mesh.

Every field except `version` has a default, so an older file still loads.

## Add a parameter

1. Add the field to `TreeParams` in `src/tree/model.rs`, with a doc comment and
   a `#[serde(default = "...")]` when the default is not zero.
2. Clamp it in `TreeParams::clamped`.
3. Use it in `src/tree/generator.rs`.
4. Add a row to the Properties panel in `src/ui/panels.rs`, with a range that
   matches the clamp.
5. Add a test in `tests/tree.rs` that the value changes the mesh, and one in
   `tests/shell.rs` that the row moves the number.
6. Run `cargo test --all-targets` and `cargo fmt --check`.

## Style

- Comments say why, not what.
- No `#[allow(dead_code)]`. A test fails if one appears.
- Keep the panels honest: a control either works or is disabled with a reason.
  `docs/CONTROLS.md` lists every control and its state.

//! Grove: a free procedural tree and plant generator.
//!
//! The tree lives in [`tree`], the wind in [`wind`], the writers in [`export`],
//! the window in [`app`] and the interface in [`ui`]. The render tools are in
//! `tools/`.

pub mod agent;
pub mod app;
pub mod camera;
pub mod ember_tokens;
pub mod export;
pub mod game_export;
pub mod gpu;
pub mod impostor;
pub mod mcp;
pub mod preview;
pub mod renderer;
pub mod text;
pub mod theme;
pub mod tree;
pub mod ui;
pub mod ui_render;
pub mod wind;
pub mod wind_samples;
pub mod wind_shader;

// The tree modules keep their old paths, so `grove::generator` and the rest
// still resolve for the tools and the tests.
pub use tree::{
    billboard, forest, forest_report, generator, graph, leaf, leaf_atlas, lod, mesh, model,
    presets, scene, terrain,
};

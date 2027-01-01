//! Grove: a free procedural tree and plant generator.
//!
//! The tree lives in [`tree`], the wind in [`wind`], the writers in [`export`],
//! the window in [`app`] and the interface in [`ui`]. The render tools are in
//! `tools/`.

#![recursion_limit = "1024"]

#[cfg(not(target_arch = "wasm32"))]
pub mod agent;
pub mod app;
pub mod assets;
#[cfg(not(target_arch = "wasm32"))]
pub mod batch;
pub mod camera;
pub mod export;
pub mod game_export;
#[cfg(not(target_arch = "wasm32"))]
pub mod gpu;
#[cfg(not(target_arch = "wasm32"))]
pub mod importer;
pub mod impostor;
#[cfg(not(target_arch = "wasm32"))]
pub mod mcp;
pub mod preview;
pub mod renderer;
pub mod review_url;
pub mod settings;
pub mod text;
pub mod theme;
pub mod time;
pub mod tree;
pub mod ui;
#[cfg(not(target_arch = "wasm32"))]
pub mod ui_render;
#[cfg(target_arch = "wasm32")]
pub mod web;
#[cfg(target_arch = "wasm32")]
pub mod web_export;
pub mod wind;
pub mod wind_samples;
pub mod wind_shader;

// The tree modules keep their old paths, so `grove::generator` and the rest
// still resolve for the tools and the tests.
pub use tree::{
    billboard, forest, forest_report, generator, graph, leaf, leaf_atlas, lod, mesh, model,
    presets, reuse, scene, season, shader, species, terrain,
};

// The season types are also available at the crate root and under `app`,
// where the first Season enum lived.
pub use tree::growth::{GrowthLook, GrowthStage};
pub use tree::season::{Season, SeasonColour, SeasonLook, SeasonPalette};

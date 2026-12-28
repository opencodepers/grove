//! Measure the numbers that go into docs/PERFORMANCE.md.
//!
//! Run with `cargo run --release --bin measure`. It builds the oak tree, times
//! the build, counts the triangles, renders the viewport at 1600x900 in each
//! display mode and times the draw call, then writes every export to a
//! temporary folder and prints its size.

use grove::billboard;
use grove::camera::OrbitCamera;
use grove::export;
use grove::generator;
use grove::gpu;
use grove::model::Materials;
use grove::presets;
use grove::renderer::{DisplayMode, Viewport};
use std::path::Path;
use std::time::Instant;

fn size(path: &Path) -> u64 {
    std::fs::metadata(path).map(|meta| meta.len()).unwrap_or(0)
}

fn main() {
    let preset = presets::find_builtin("oak").expect("the oak preset");
    let params = preset.params.clamped();
    let materials = Materials::default();

    let started = Instant::now();
    let tree = generator::generate(&params);
    let build_ms = started.elapsed().as_secs_f64() * 1000.0;
    println!("build_ms {build_ms:.1}");
    println!("triangles {}", tree.triangle_count());
    println!("vertices {}", tree.vertex_count());
    let stats = generator::mesh_stats(&params, 1.0, 0);
    let grown = generator::growth_stats(&params, 1.0);
    println!("branches {} leaves {}", grown.branches, grown.leaves);
    println!(
        "triangles_bark {} triangles_caps {} triangles_leaves {} bones {}",
        stats.branch_tris, stats.cap_tris, stats.leaf_tris, stats.bones
    );
    println!("height {:.1} crown {:.1}", grown.height, grown.crown);

    let directory = std::env::temp_dir().join("grove_measure");
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).expect("temp folder");
    let mut sizes = Vec::new();
    if export::export_obj(&directory.join("oak.obj"), &tree, &materials).is_ok() {
        sizes.push(("obj", size(&directory.join("oak.obj"))));
    }
    if export::export_gltf(&directory.join("oak.glb"), &tree, &materials).is_ok() {
        sizes.push(("glb", size(&directory.join("oak.glb"))));
    }
    let lods = generator::generate_lods(&params, 3);
    if let Ok(manifest) = export::export_lod_set(&directory, "oak", &lods, &materials, None) {
        let mut total = 0u64;
        for entry in &manifest.lods {
            total += std::fs::metadata(directory.join(&entry.file))
                .map(|meta| meta.len())
                .unwrap_or(0);
        }
        sizes.push(("lod set", total));
    }
    if let Ok(billboard) = billboard::bake_with(&tree, &materials, params.billboard_planes) {
        if export::billboard::export_billboard(&directory.join("oak_billboard.glb"), &billboard)
            .is_ok()
        {
            sizes.push(("billboard", size(&directory.join("oak_billboard.glb"))));
        }
    }
    let set = grove::wind_samples::build_with(&grove::model::Wind::default());
    if grove::wind_samples::save(&directory.join("wind_samples.json"), &set).is_ok() {
        sizes.push(("wind samples", size(&directory.join("wind_samples.json"))));
    }
    for (name, bytes) in sizes {
        println!("size {name} {:.2} MB", bytes as f64 / (1024.0 * 1024.0));
    }

    let Ok(render_state) = gpu::headless_render_state() else {
        println!("frame_ms skipped: no GPU adapter");
        return;
    };
    // The size comes from the command line, so one binary fills the whole
    // table: `measure 1600 900`, `measure 1280 720`, `measure 1920 1080`.
    let args: Vec<String> = std::env::args().skip(1).collect();
    let width = args
        .first()
        .and_then(|value| value.parse::<u32>().ok())
        .unwrap_or(1600);
    let height = args
        .get(1)
        .and_then(|value| value.parse::<u32>().ok())
        .unwrap_or(900);
    let info = render_state.adapter.get_info();
    println!(
        "adapter {} ({:?}, {:?})",
        info.name, info.backend, info.device_type
    );
    println!("size {width}x{height}");
    let mut viewport = Viewport::new(&render_state);
    viewport.upload_tree(&render_state, &tree);
    let mut camera = OrbitCamera::default();
    camera.frame(params.trunk_height);
    // Each frame is timed to the end, not to the end of the submit call, so
    // the number is GPU time and not CPU time.
    let timed = |viewport: &mut Viewport, mode: DisplayMode, ao: bool| -> f64 {
        let _ = viewport.render(
            &render_state,
            [width, height],
            &camera,
            &materials,
            mode,
            true,
            None,
            true,
            true,
            ao,
        );
        let _ = render_state
            .device
            .poll(grove::gpu::wgpu::PollType::wait_indefinitely());
        let started = Instant::now();
        for _ in 0..20 {
            let _ = viewport.render(
                &render_state,
                [width, height],
                &camera,
                &materials,
                mode,
                true,
                None,
                true,
                true,
                ao,
            );
            let _ = render_state
                .device
                .poll(grove::gpu::wgpu::PollType::wait_indefinitely());
        }
        started.elapsed().as_secs_f64() * 1000.0 / 20.0
    };

    for mode in DisplayMode::ALL {
        let off = timed(&mut viewport, mode, false);
        let on = timed(&mut viewport, mode, true);
        println!(
            "frame_ms {} ao-off {off:.2} fps {:.1}",
            mode.label(),
            1000.0 / off
        );
        println!(
            "frame_ms {} ao-on {on:.2} fps {:.1}",
            mode.label(),
            1000.0 / on
        );
    }
    // The cost of the AO pass alone: the same Lit frame with and without it.
    let lit = timed(&mut viewport, DisplayMode::Lit, false);
    let lit_ao = timed(&mut viewport, DisplayMode::Lit, true);
    println!("frame_ms ao-extra {:.2}", lit_ao - lit);
    let _ = Path::new(".");
}

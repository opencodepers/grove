//! Measure the CPU cost of a wind pose for LOD0 of the oak, in release builds.
//!
//! Run with: `cargo run --release --bin bench_wind`
//!
//! The measurement covers building the posed mesh (a copy of the tree with
//! moved vertices). It does not include the GPU upload or drawing.

use grove::generator::generate_lods;
use grove::model::Wind;
use grove::presets::find_builtin;
use std::hint::black_box;
use std::time::Instant;

fn main() -> Result<(), String> {
    let preset = find_builtin("oak").ok_or("No oak preset")?;
    let lods = generate_lods(&preset.params, 4);
    let lod0 = &lods[0];
    let wind = Wind {
        strength: 0.7,
        speed: 1.0,
        direction_degrees: 35.0,
        gust_amount: 0.45,
        gust_scale: 0.9,
    };

    // Warm up the allocator and the caches.
    for frame in 0..5 {
        black_box(lod0.wind_at(&wind, frame as f32 * 0.1));
    }

    let mut single = Vec::with_capacity(30);
    for frame in 0..30 {
        let started = Instant::now();
        let posed = lod0.wind_at(&wind, 0.25 + frame as f32 * 0.05);
        black_box(&posed);
        single.push(started.elapsed().as_secs_f64() * 1000.0);
    }

    let mut batch = Vec::with_capacity(10);
    for run in 0..10 {
        let started = Instant::now();
        for frame in 0..10 {
            black_box(lod0.wind_at(&wind, (run * 10 + frame) as f32 * 0.05));
        }
        batch.push(started.elapsed().as_secs_f64() * 1000.0);
    }

    single.sort_by(|a, b| a.total_cmp(b));
    batch.sort_by(|a, b| a.total_cmp(b));
    let single_median = median(&single);
    let batch_median = median(&batch);

    println!(
        "Oak LOD0: {} triangles, {} vertices",
        lod0.triangle_count(),
        lod0.vertex_count()
    );
    println!(
        "One wind frame (30 runs): median {:.3} ms, min {:.3} ms, max {:.3} ms",
        single_median,
        single.first().copied().unwrap_or(0.0),
        single.last().copied().unwrap_or(0.0)
    );
    println!(
        "Ten frames in a row (10 runs): median {:.3} ms total, {:.3} ms per frame, min {:.3} ms",
        batch_median,
        batch_median / 10.0,
        batch.first().copied().unwrap_or(0.0)
    );
    Ok(())
}

fn median(values: &[f64]) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    values[values.len() / 2]
}

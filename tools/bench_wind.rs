//! Measure the CPU cost of a wind pose, per tree and per wind term.
//!
//! Run with: `cargo run --release --bin bench_wind`
//!
//! The measurement covers turning the still tree into the posed tree. It does
//! not include the GPU upload or drawing. The "before" row is the older path,
//! which cloned the whole mesh on every frame; the "after" row reuses one mesh
//! and writes only the positions.

use grove::generator::{generate, generate_lods};
use grove::model::Wind;
use grove::presets::find_builtin;
use std::hint::black_box;
use std::time::Instant;

fn main() -> Result<(), String> {
    for id in ["oak", "pine"] {
        let preset = find_builtin(id).ok_or_else(|| format!("no {id} preset"))?;
        let lods = generate_lods(&preset.params, 4);
        let lod0 = &lods[0];
        let base = Wind {
            strength: 0.7,
            speed: 1.0,
            direction_degrees: 35.0,
            gust_amount: 0.45,
            gust_scale: 0.9,
            trunk: 1.0,
            flutter: 1.0,
            ..Wind::default()
        };

        let started = Instant::now();
        let built = generate(&preset.params);
        let build_ms = started.elapsed().as_secs_f64() * 1000.0;
        println!(
            "{id}: {} triangles, {} vertices, build {:.2} ms",
            built.triangle_count(),
            built.vertex_count(),
            build_ms
        );

        // Before: a clone of the whole mesh on every frame.
        let before = median_frame_ms(400, |frame| {
            black_box(lod0.wind_at(&base, frame as f32 * 0.05));
        });
        // After: one mesh and one baked cache, reused, positions only.
        let mut scratch = lod0.clone();
        let mut cache = grove::wind::PoseCache::default();
        cache.bake(lod0);
        let after = median_frame_ms(400, |frame| {
            lod0.wind_into(&mut scratch, &mut cache, &base, frame as f32 * 0.05);
            black_box(&scratch);
        });
        println!(
            "  pose per frame: before (clone) {before:.3} ms, after (reused mesh) {after:.3} ms"
        );

        // One term at a time. Each row removes one term and measures again, so
        // the difference is that term's cost on this tree.
        let terms = [
            (
                "wind off",
                Wind {
                    strength: 0.0,
                    ..base
                },
            ),
            ("trunk away", Wind { trunk: 0.0, ..base }),
            (
                "flutter away",
                Wind {
                    flutter: 0.0,
                    ..base
                },
            ),
            (
                "gusts away",
                Wind {
                    gust_amount: 0.0,
                    ..base
                },
            ),
            (
                "trunk and flutter away",
                Wind {
                    trunk: 0.0,
                    flutter: 0.0,
                    ..base
                },
            ),
        ];
        for (label, wind) in terms {
            let cost = median_frame_ms(400, |frame| {
                lod0.wind_into(&mut scratch, &mut cache, &wind, frame as f32 * 0.05);
                black_box(&scratch);
            });
            println!("  {label}: {cost:.3} ms");
        }
        println!(
            "  vertex reads per frame: {} bark + {} leaves",
            lod0.bark.positions.len(),
            lod0.leaves.positions.len()
        );
        println!();
    }
    Ok(())
}

/// Median milliseconds for one frame over `runs` frames.
fn median_frame_ms(runs: usize, mut frame: impl FnMut(usize)) -> f64 {
    for warm in 0..20 {
        frame(warm);
    }
    let mut times = Vec::with_capacity(runs);
    for run in 0..runs {
        let started = Instant::now();
        frame(run);
        times.push(started.elapsed().as_secs_f64() * 1000.0);
    }
    times.sort_by(|a, b| a.total_cmp(b));
    // The median of many frames is stable; one slow frame cannot inflate it.
    times[times.len() / 2]
}

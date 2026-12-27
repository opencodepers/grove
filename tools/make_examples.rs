//! Writes the two example scenes in `examples/`, ready to open with File > Open.
//!
//! Each scene carries its zones, a curve on the zones, and wind values, so an
//! opened example shows the whole Generation and Wind side working.
//!
//! ```sh
//! cargo run --release --bin make_examples
//! ```

use grove::model::{Materials, TreeParams, Wind};
use grove::presets::find_builtin;
use grove::scene::{SceneFile, save_scene};
use grove::tree::zones::ZoneKind;
use std::path::Path;

fn main() -> Result<(), String> {
    for (id, file) in [
        ("oak", "examples/oak_scene.json"),
        ("pine", "examples/pine_scene.json"),
    ] {
        let preset = find_builtin(id).ok_or_else(|| format!("no built-in preset {id}"))?;
        let mut params = TreeParams::default();
        let mut materials = Materials::default();
        preset.apply(&mut params, &mut materials);
        params.seed_zones();
        for zone in &mut params.zones {
            match zone.kind {
                // The trunk keeps its radius and thins to the crown.
                ZoneKind::Trunk => {
                    zone.curves.radius = vec![[0.0, 0.62], [0.55, 0.5], [1.0, 0.38]];
                }
                // Branch zones shorten their children toward the crown, so the
                // silhouette rounds off. The pine keeps its branches long.
                ZoneKind::Branches => {
                    zone.curves.radius = vec![[0.0, 0.5], [1.0, 0.34]];
                    zone.curves.length = if id == "pine" {
                        vec![[0.0, 0.5], [1.0, 0.5]]
                    } else {
                        vec![[0.0, 0.62], [0.6, 0.5], [1.0, 0.36]]
                    };
                }
                ZoneKind::Leaves => {}
            }
        }
        let wind = if id == "pine" {
            Wind {
                strength: 0.55,
                speed: 1.25,
                direction_degrees: 20.0,
                gust_amount: 0.45,
                gust_scale: 1.2,
                trunk: 0.8,
                flutter: 1.4,
                ..Wind::default()
            }
        } else {
            Wind {
                strength: 0.4,
                speed: 0.9,
                direction_degrees: 65.0,
                gust_amount: 0.35,
                gust_scale: 0.9,
                trunk: 1.2,
                flutter: 0.9,
                ..Wind::default()
            }
        };
        let scene = SceneFile::new(params, materials, wind, 3, 1.0);
        save_scene(Path::new(file), &scene)?;
        println!("wrote {file}");
    }
    Ok(())
}

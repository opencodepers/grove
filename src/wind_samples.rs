//! The wind sample set that proves the app and the engine shaders agree.
//!
//! Each sample is one vertex, one wind setting and one time, with the offset
//! the app's [`crate::wind::offset`] gives it. The set is written to
//! `engine/wind_samples.json` by `cargo run --release --bin wind_samples`, so a
//! person can run the same numbers through their own shader.
//!
//! `tests/wind.rs` recomputes every offset from the app and checks the file has
//! not gone stale, then runs the same inputs through the CPU copy of the shader
//! maths and checks the two agree within 1 mm.

use crate::mesh::{MeshData, TreeMesh};
use crate::model::Wind;
use crate::wind::{self, WindPlace, WindVertex};
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Version written into the sample file. Version 3 adds the travelling gust
/// (strength, length, speed, tree origin and seed) and the per-zone response
/// channels (UV4).
pub const SAMPLE_VERSION: u32 = 3;

/// One vertex, one wind setting, one time and the app's offset.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WindSample {
    pub name: String,
    /// Object-space position in meters.
    pub position: [f32; 3],
    /// The branch pivot in meters (UV2.xy and UV3.x).
    pub pivot: [f32; 3],
    /// UV1.x, 0 to 1.
    pub sway: f32,
    /// UV1.y, radians.
    pub phase: f32,
    /// UV3.y, 0 to 1.
    pub trunk: f32,
    /// True for a vertex in the leaf mesh.
    pub leaf: bool,
    pub strength: f32,
    pub speed: f32,
    pub direction_degrees: f32,
    pub gust_amount: f32,
    pub gust_scale: f32,
    /// `GroveTrunkStrength`, 0 to 2.
    pub trunk_strength: f32,
    /// `GroveFlutterStrength`, 0 to 2.
    pub flutter_strength: f32,
    /// UV4.x, 0 to 1. 0 keeps the zone still.
    pub sway_response: f32,
    /// UV4.y, 0 to 1. 0 stops the flutter of the zone.
    pub flutter_response: f32,
    /// `GroveGustStrength`, 0 to 1.
    pub gust_strength: f32,
    /// `GroveGustLength`, in metres.
    pub gust_length: f32,
    /// `GroveGustSpeed`, in metres per second.
    pub gust_speed: f32,
    /// `GroveOrigin`: the tree base on the ground plane, x and z.
    pub origin: [f32; 2],
    /// `GroveSeed`: the tree phase in turns, 0 to 1.
    pub seed: f32,
    pub time: f32,
    /// The offset the app gives this vertex, in meters.
    pub offset: [f32; 3],
}

impl WindSample {
    pub fn vertex(&self) -> WindVertex {
        WindVertex {
            position: glam::Vec3::from_array(self.position),
            pivot: glam::Vec3::from_array(self.pivot),
            sway: self.sway,
            phase: self.phase,
            trunk: self.trunk,
            sway_response: self.sway_response,
            flutter_response: self.flutter_response,
            leaf: self.leaf,
        }
    }

    pub fn wind(&self) -> Wind {
        Wind {
            strength: self.strength,
            speed: self.speed,
            direction_degrees: self.direction_degrees,
            gust_amount: self.gust_amount,
            gust_scale: self.gust_scale,
            trunk: self.trunk_strength,
            flutter: self.flutter_strength,
            gust_strength: self.gust_strength,
            gust_length: self.gust_length,
            gust_speed: self.gust_speed,
        }
    }

    /// Where the tree stands, for the travelling gust.
    pub fn place(&self) -> WindPlace {
        WindPlace {
            origin: self.origin,
            seed: self.seed,
        }
    }
}

/// The whole sample file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WindSampleSet {
    pub version: u32,
    pub samples: Vec<WindSample>,
}

pub fn to_json(set: &WindSampleSet) -> Result<String, String> {
    serde_json::to_string_pretty(set).map_err(|e| format!("Cannot write the sample JSON: {e}"))
}

pub fn from_json(text: &str) -> Result<WindSampleSet, String> {
    let set: WindSampleSet =
        serde_json::from_str(text).map_err(|e| format!("Cannot read the sample JSON: {e}"))?;
    if set.version != SAMPLE_VERSION {
        return Err(format!(
            "Sample version {} is not supported (this build writes version {SAMPLE_VERSION}).",
            set.version
        ));
    }
    Ok(set)
}

pub fn save(path: &Path, set: &WindSampleSet) -> Result<(), String> {
    let text = to_json(set)?;
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Cannot create {}: {e}", parent.display()))?;
    }
    std::fs::write(path, text).map_err(|e| format!("Cannot write {}: {e}", path.display()))
}

pub fn load(path: &Path) -> Result<WindSampleSet, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("Cannot read {}: {e}", path.display()))?;
    from_json(&text)
}

/// One wind setting and the place its tree stands, for the sample set.
fn winds() -> Vec<(&'static str, Wind, WindPlace)> {
    vec![
        (
            "default",
            Wind {
                strength: 0.6,
                speed: 1.0,
                direction_degrees: 45.0,
                gust_amount: 0.35,
                gust_scale: 1.0,
                trunk: 1.0,
                flutter: 1.0,
                gust_strength: 0.4,
                gust_length: 12.0,
                gust_speed: 6.0,
            },
            WindPlace {
                origin: [0.0, 0.0],
                seed: 0.0,
            },
        ),
        (
            "gusty",
            Wind {
                strength: 0.9,
                speed: 1.8,
                direction_degrees: 200.0,
                gust_amount: 0.8,
                gust_scale: 1.6,
                trunk: 1.6,
                flutter: 0.4,
                gust_strength: 1.0,
                gust_length: 9.0,
                gust_speed: 9.0,
            },
            WindPlace {
                origin: [4.5, -2.0],
                seed: 0.37,
            },
        ),
        (
            "stiff leaves, loose trunk",
            Wind {
                strength: 0.5,
                speed: 0.6,
                direction_degrees: 300.0,
                gust_amount: 0.1,
                gust_scale: 0.4,
                trunk: 2.0,
                flutter: 0.0,
                gust_strength: 0.2,
                gust_length: 20.0,
                gust_speed: 3.0,
            },
            WindPlace {
                origin: [-3.0, 6.0],
                seed: 0.61,
            },
        ),
    ]
}

fn times() -> [f32; 3] {
    [0.0, 0.7, 2.4]
}

/// Pick a handful of vertices that cover the trunk, a branch tip and the leaves.
fn picks(tree: &TreeMesh) -> Vec<(String, WindVertex)> {
    let mut out = Vec::new();
    let spot = |name: &str, data: &MeshData, index: usize, leaf: bool| {
        (
            name.to_owned(),
            WindVertex {
                position: glam::Vec3::from_array(data.positions[index]),
                pivot: glam::Vec3::from_array(
                    data.pivots
                        .get(index)
                        .copied()
                        .unwrap_or(data.positions[index]),
                ),
                sway: data.sway.get(index).copied().unwrap_or(0.0),
                phase: data.phase.get(index).copied().unwrap_or(0.0),
                trunk: data.trunk.get(index).copied().unwrap_or(0.0),
                sway_response: data.sway_response.get(index).copied().unwrap_or(1.0),
                flutter_response: data.flutter_response.get(index).copied().unwrap_or(1.0),
                leaf,
            },
        )
    };

    let bark = &tree.bark;
    if !bark.positions.is_empty() {
        let lowest = (0..bark.positions.len())
            .min_by(|a, b| {
                bark.positions[*a][1]
                    .partial_cmp(&bark.positions[*b][1])
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .unwrap_or(0);
        let highest = (0..bark.positions.len())
            .max_by(|a, b| {
                bark.positions[*a][1]
                    .partial_cmp(&bark.positions[*b][1])
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .unwrap_or(0);
        let loosest = (0..bark.positions.len())
            .max_by(|a, b| {
                bark.sway[*a]
                    .partial_cmp(&bark.sway[*b])
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .unwrap_or(0);
        out.push(spot("trunk base", bark, lowest, false));
        out.push(spot("trunk top", bark, highest, false));
        out.push(spot("branch tip", bark, loosest, false));
    }

    let leaves = &tree.leaves;
    if !leaves.positions.is_empty() {
        let highest = (0..leaves.positions.len())
            .max_by(|a, b| {
                leaves.positions[*a][1]
                    .partial_cmp(&leaves.positions[*b][1])
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .unwrap_or(0);
        let loosest = (0..leaves.positions.len())
            .max_by(|a, b| {
                leaves.sway[*a]
                    .partial_cmp(&leaves.sway[*b])
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .unwrap_or(0);
        out.push(spot("leaf at the crown", leaves, highest, true));
        out.push(spot("leaf on the loosest card", leaves, loosest, true));
    }

    // The billboard hangs from the ground under the trunk and leans with the
    // height, so one card corner covers that maths too.
    let bounds = tree.bounds;
    let pivot = glam::Vec3::new(bounds.center().x, bounds.min.y, bounds.center().z);
    out.push((
        "billboard top corner".to_owned(),
        WindVertex {
            position: glam::Vec3::new(bounds.max.x, bounds.max.y, pivot.z),
            pivot,
            sway: 1.0,
            phase: 0.0,
            trunk: 1.0,
            sway_response: 1.0,
            flutter_response: 1.0,
            leaf: true,
        },
    ));
    // A branch zone with a softer response and shifted phase, so the sample
    // set covers UV4 as well.
    if let Some(loosest) =
        (0..bark.positions.len()).max_by(|a, b| bark.sway[*a].total_cmp(&bark.sway[*b]))
    {
        let mut vertex = spot("branch zone half response", bark, loosest, false);
        vertex.1.sway_response = 0.5;
        vertex.1.flutter_response = 0.25;
        vertex.1.phase += 0.8;
        out.push(vertex);
    }
    out
}

/// Build the sample set from the oak preset.
/// The same picks and times, but every sample uses `wind`. The wind wizard
/// writes this to `engine/wind_samples.json`, so the file matches the viewport.
pub fn build_with(wind: &Wind) -> WindSampleSet {
    let preset = crate::presets::find_builtin("oak").expect("the oak preset");
    let tree = crate::generator::generate(&preset.params);
    let mut samples = Vec::new();
    let place = WindPlace::default();
    for (name, vertex) in picks(&tree) {
        for time in times() {
            let offset = wind::offset_place(&vertex, wind, time, place);
            samples.push(WindSample {
                name: format!("{name}, wizard, t = {time}"),
                position: vertex.position.to_array(),
                pivot: vertex.pivot.to_array(),
                sway: vertex.sway,
                phase: vertex.phase,
                trunk: vertex.trunk,
                leaf: vertex.leaf,
                strength: wind.strength,
                speed: wind.speed,
                direction_degrees: wind.direction_degrees,
                gust_amount: wind.gust_amount,
                gust_scale: wind.gust_scale,
                trunk_strength: wind.trunk,
                flutter_strength: wind.flutter,
                sway_response: vertex.sway_response,
                flutter_response: vertex.flutter_response,
                gust_strength: wind.gust_strength,
                gust_length: wind.gust_length,
                gust_speed: wind.gust_speed,
                origin: place.origin,
                seed: place.seed,
                time,
                offset: offset.to_array(),
            });
        }
    }
    WindSampleSet {
        version: SAMPLE_VERSION,
        samples,
    }
}

pub fn build() -> WindSampleSet {
    let preset = crate::presets::find_builtin("oak").expect("the oak preset");
    let tree = crate::generator::generate(&preset.params);
    let mut samples = Vec::new();
    for (name, vertex) in picks(&tree) {
        for (label, wind, place) in winds() {
            for time in times() {
                let offset = wind::offset_place(&vertex, &wind, time, place);
                samples.push(WindSample {
                    name: format!("{name}, {label}, t = {time}"),
                    position: vertex.position.to_array(),
                    pivot: vertex.pivot.to_array(),
                    sway: vertex.sway,
                    phase: vertex.phase,
                    trunk: vertex.trunk,
                    leaf: vertex.leaf,
                    strength: wind.strength,
                    speed: wind.speed,
                    direction_degrees: wind.direction_degrees,
                    gust_amount: wind.gust_amount,
                    gust_scale: wind.gust_scale,
                    trunk_strength: wind.trunk,
                    flutter_strength: wind.flutter,
                    sway_response: vertex.sway_response,
                    flutter_response: vertex.flutter_response,
                    gust_strength: wind.gust_strength,
                    gust_length: wind.gust_length,
                    gust_speed: wind.gust_speed,
                    origin: place.origin,
                    seed: place.seed,
                    time,
                    offset: offset.to_array(),
                });
            }
        }
    }
    WindSampleSet {
        version: SAMPLE_VERSION,
        samples,
    }
}

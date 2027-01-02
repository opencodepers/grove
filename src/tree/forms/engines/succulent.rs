//! Succulent engine: segmented succulents and cacti. The saguaro builder
//! grows a ribbed, shoulder-bulged column with upturned arms, areole spines
//! and crown blooms in fleshy leaf-material geometry; the aloe builder grows
//! a spiral rosette of thick toothed leaves on a short crown with tall
//! flower spikes.

use super::*;

#[allow(clippy::too_many_arguments)]
pub(crate) fn build(
    params: &TreeParams,
    rng: &mut Rng,
    tubes: &mut Vec<FormTube>,
    ribbons: &mut Vec<FormRibbon>,
    cards: &mut Vec<FormCard>,
    flesh: &mut Vec<FormFlesh>,
    blooms: &mut Vec<Bloom>,
    main_tubes: &mut usize,
) {
    let _ = (ribbons, cards);
    if params.species_builder == "aloe" {
        build_aloe(params, rng, tubes, flesh, blooms, main_tubes);
    } else {
        build_saguaro(params, rng, tubes, flesh, blooms, main_tubes);
    }
}

/// A cactus column spine and radii with a soft bulge at every segment joint,
/// so the body reads as segmented rather than a smooth cone.
fn column(
    base: Vec3,
    lean: Vec3,
    height: f32,
    base_radius: f32,
    segments: usize,
) -> (Vec<Vec3>, Vec<f32>) {
    let mut spine = Vec::with_capacity(segments + 1);
    let mut radii = Vec::with_capacity(segments + 1);
    for step in 0..=segments {
        let t = step as f32 / segments as f32;
        let swell = 0.86 + 0.14 * (t * segments as f32 * PI).cos().abs();
        let point = base + lean * (height * t) + Vec3::Y * (height * t);
        spine.push(point);
        radii.push((base_radius * (1.0 - 0.18 * t) * swell).max(0.02));
    }
    (spine, radii)
}

/// Saguaro: one tall fluted column with upturned arms, radial areole spines
/// and cream flowers at the crown.
fn build_saguaro(
    params: &TreeParams,
    rng: &mut Rng,
    tubes: &mut Vec<FormTube>,
    flesh: &mut Vec<FormFlesh>,
    blooms: &mut Vec<Bloom>,
    main_tubes: &mut usize,
) {
    let height = params.trunk_height.clamp(0.6, 6.0);
    let base_radius = params.base_radius.clamp(0.04, 0.4);
    let body_tint = [0.52, 0.86, 0.5];
    let spine_tint = [1.75, 1.65, 1.15];
    let trunk_phase = phase_of(params.seed, 1, Vec3::ZERO);

    // A low woody collar hides the foot of the fleshy column and gives the
    // root crown a bark tube to hang from.
    let collar_r = base_radius * 0.82;
    let collar = push_tube(
        tubes,
        FormTube {
            spine: vec![Vec3::Y * 0.0, Vec3::Y * 0.05],
            radii: vec![collar_r * 1.08, collar_r],
            sides: params.radial_segments.clamp(5, 10),
            cap_start: false,
            cap_end: true,
            uv_scale: 2.0,
            sway: Sway {
                start: 0.0,
                end: 0.01,
                phase_start: trunk_phase,
                phase_end: trunk_phase,
            },
            parent: None,
        },
    );
    *main_tubes = 1;

    let segments = 12usize;
    let lean = Vec3::new(
        params.curve * 0.08,
        0.0,
        params.lean_degrees.to_radians() * 0.4,
    );
    let (spine, radii) = column(Vec3::Y * 0.03, lean, height, base_radius, segments);
    let trunk_sway = Sway {
        start: 0.0,
        end: 0.16,
        phase_start: trunk_phase,
        phase_end: trunk_phase,
    };
    push_flesh(
        flesh,
        spine.clone(),
        radii.clone(),
        10,
        trunk_sway,
        Some(collar),
        tinted(rng, body_tint, 0.04),
    );

    // Arms: a short outward elbow then an upright ribbed column, each a few
    // segments shorter than the trunk. Arms only on mature plants.
    let arms = if height > 1.4 {
        (1.0 + params.spread.clamp(0.0, 1.0) * 2.4)
            .round()
            .clamp(0.0, 3.0) as usize
    } else {
        0
    };
    let mut arm_axes = Vec::new();
    for a in 0..arms {
        let t = 0.34 + 0.2 * a as f32 + rng.range(-0.03, 0.03);
        let (origin, _) = sample_spine(&spine, t);
        let az = TAU * a as f32 / arms.max(1) as f32 + rng.range(-0.6, 0.6) + 0.8;
        let out = Vec3::new(az.cos(), 0.0, az.sin());
        let reach = base_radius * rng.range(0.9, 1.5) + 0.18;
        let elbow = origin + out * reach + Vec3::Y * (reach * 0.42);
        let arm_h = height * rng.range(0.32, 0.5);
        let arm_r = base_radius * rng.range(0.52, 0.64);
        let mut arm_spine = vec![
            origin,
            origin + out * (reach * 0.55) + Vec3::Y * (reach * 0.12),
            elbow,
        ];
        let mut arm_radii = vec![arm_r * 0.86, arm_r * 0.94, arm_r];
        let arm_segments = 7usize;
        let (column_spine, column_radii) =
            column(Vec3::ZERO, Vec3::ZERO, arm_h, arm_r, arm_segments);
        for (p, r) in column_spine.iter().zip(column_radii.iter()).skip(1) {
            arm_spine.push(elbow + *p);
            arm_radii.push(*r);
        }
        let phase = phase_of(params.seed, 30 + a, origin);
        let sway = Sway {
            start: 0.02,
            end: 0.2,
            phase_start: phase,
            phase_end: phase,
        };
        let arm = push_flesh(
            flesh,
            arm_spine.clone(),
            arm_radii,
            8,
            sway,
            Some(collar),
            tinted(rng, body_tint, 0.05),
        );
        arm_axes.push((arm_spine, t, az));
        let _ = arm;
    }

    // Areole spines: short pale bristles in rings along the trunk and arms.
    let mut bristle = 0usize;
    for ring in 1..=8usize {
        let t = ring as f32 / 9.0;
        let (center, _) = sample_spine(&spine, t);
        let out_r = sample_radius(&radii, t);
        let count = 6usize;
        for k in 0..count {
            let az = TAU * k as f32 / count as f32 + ring as f32 * 0.6 + rng.range(-0.2, 0.2);
            let out = Vec3::new(az.cos(), rng.range(0.05, 0.35), az.sin());
            let start = center + out * (out_r * 0.94);
            let length = 0.028 + rng.range(0.0, 0.03);
            let end = start + safe_normalize(out + Vec3::Y * 0.25, out) * length;
            let phase = phase_of(params.seed, 500 + bristle, start);
            push_flesh(
                flesh,
                vec![start, end],
                vec![0.0038, 0.0007],
                4,
                Sway {
                    start: 0.16,
                    end: 0.2,
                    phase_start: phase,
                    phase_end: phase,
                },
                None,
                spine_tint,
            );
            bristle += 1;
        }
    }
    for (arm_spine, _, _) in &arm_axes {
        for ring in 1..=4usize {
            let t = ring as f32 / 5.0;
            let (center, _) = sample_spine(arm_spine, t);
            for k in 0..4usize {
                let az = TAU * k as f32 / 4.0 + ring as f32 * 0.8;
                let out = Vec3::new(az.cos(), 0.2, az.sin());
                let start = center + out * 0.07;
                let phase = phase_of(params.seed, 900 + bristle, start);
                push_flesh(
                    flesh,
                    vec![start, start + out * (0.022 + rng.range(0.0, 0.02))],
                    vec![0.0032, 0.0007],
                    4,
                    Sway {
                        start: 0.18,
                        end: 0.22,
                        phase_start: phase,
                        phase_end: phase,
                    },
                    None,
                    spine_tint,
                );
                bristle += 1;
            }
        }
    }

    // Crown blooms: cream funnel flowers on short stalks at the column top.
    let top = *spine.last().unwrap_or(&Vec3::Y);
    let top_r = *radii.last().unwrap_or(&base_radius);
    let flowers = (2.0 + params.leaf_density.clamp(0.0, 1.0) * 4.0)
        .round()
        .clamp(2.0, 6.0) as usize;
    for f in 0..flowers {
        let az = TAU * f as f32 / flowers as f32 + rng.range(-0.4, 0.4);
        let out = Vec3::new(az.cos(), 0.0, az.sin());
        let base = top + out * (top_r * 0.55);
        let dir = safe_normalize(out * 0.55 + Vec3::Y * 0.85, Vec3::Y);
        let stalk_h = 0.09 + rng.range(0.0, 0.06);
        let head = base + dir * stalk_h;
        let phase = phase_of(params.seed, 700 + f, base);
        push_tube(
            tubes,
            FormTube {
                spine: vec![base, (base + head) * 0.5 + Vec3::Y * 0.012, head],
                radii: vec![0.016, 0.013, 0.016],
                sides: 5,
                cap_start: false,
                cap_end: true,
                uv_scale: 2.0,
                sway: Sway {
                    start: 0.14,
                    end: 0.24,
                    phase_start: phase,
                    phase_end: phase,
                },
                parent: Some(collar),
            },
        );
        let petal = tinted(rng, [1.85, 1.72, 1.28], 0.06);
        let bloom_size = params.leaf_size.clamp(0.03, 0.2) * rng.range(0.65, 0.9);
        push_bloom(
            blooms,
            rng,
            head,
            dir,
            bloom_size,
            12,
            petal,
            [petal[0] * 0.7, petal[1] * 0.72, petal[2] * 0.5],
            7,
            0.25,
            [1.5, 1.3, 0.7],
            0.4,
            0.08,
            0.2,
            0.24,
            base,
        );
    }
}

/// Aloe: a spiral rosette of thick tapering leaves, outer leaves laid back
/// and inner leaves upright, with tall spikes of orange-red tubular blooms.
fn build_aloe(
    params: &TreeParams,
    rng: &mut Rng,
    tubes: &mut Vec<FormTube>,
    flesh: &mut Vec<FormFlesh>,
    blooms: &mut Vec<Bloom>,
    main_tubes: &mut usize,
) {
    let height = params.trunk_height.clamp(0.25, 2.2);
    let base_radius = params.base_radius.clamp(0.02, 0.3);
    let leaf_size = params.leaf_size.clamp(0.05, 0.8);
    let leaf_density = params.leaf_density.clamp(0.0, 1.0);
    let crown_phase = phase_of(params.seed, 1, Vec3::ZERO);
    let crown_h = (base_radius * 0.8).max(0.03);
    let crown = push_tube(
        tubes,
        FormTube {
            spine: vec![Vec3::Y * 0.001, Vec3::Y * crown_h],
            radii: vec![base_radius * 0.62, base_radius * 0.5],
            sides: params.radial_segments.clamp(5, 9),
            cap_start: false,
            cap_end: true,
            uv_scale: 2.0,
            sway: Sway {
                start: 0.0,
                end: 0.03,
                phase_start: crown_phase,
                phase_end: crown_phase,
            },
            parent: None,
        },
    );
    *main_tubes = 1;

    // Leaves: concentric whorls. Outer whorls lie further back and lower,
    // inner whorls stand nearly upright and shorter.
    let leaves = (16.0 + leaf_density * 14.0).round().clamp(12.0, 34.0) as usize;
    let body_tint = [0.7, 1.0, 0.72];
    for i in 0..leaves {
        let whorl = (i as f32 / leaves as f32).powf(0.8);
        let az = i as f32 * 2.399_963 + rng.range(-0.18, 0.18);
        let outward = Vec3::new(az.cos(), 0.0, az.sin());
        let side = Vec3::new(-az.sin(), 0.0, az.cos());
        let start_angle =
            (18.0 + whorl * 62.0 + params.spread.clamp(0.0, 1.0) * 22.0 + rng.range(-5.0, 6.0))
                .to_radians();
        let arch = (0.35 + params.branch_droop.clamp(0.0, 1.0) * 0.35).clamp(0.15, 0.8);
        let length = leaf_size * rng.range(1.4, 2.0) * (1.15 - 0.42 * whorl);
        let thickness = (length * 0.11).clamp(0.012, 0.055) * (1.1 - 0.35 * whorl);
        let base =
            Vec3::Y * (0.004 + crown_h * (1.0 - whorl * 0.55)) + outward * (base_radius * 0.35);
        let segments = 6usize;
        let mut spine = Vec::with_capacity(segments + 1);
        let mut radii = Vec::with_capacity(segments + 1);
        let mut point = base;
        spine.push(point);
        for step in 1..=segments {
            let t = step as f32 / segments as f32;
            let angle = start_angle + arch * t * t * 0.9;
            let dir = safe_normalize(
                outward * angle.sin() + Vec3::Y * angle.cos() + side * (t * 0.12),
                Vec3::Y,
            );
            point += dir * (length / segments as f32);
            point.y = point.y.max(0.006);
            spine.push(point);
            let profile = if t < 0.45 {
                1.0 - 0.25 * (t / 0.45)
            } else {
                0.75 * (1.0 - ((t - 0.45) / 0.55).powf(1.2) * 0.94)
            };
            radii.push((thickness * profile).max(0.0035));
        }
        let phase = phase_of(params.seed, i * 11 + 3, base);
        let sway = Sway {
            start: 0.03,
            end: 0.24 + 0.2 * (1.0 - whorl),
            phase_start: phase,
            phase_end: phase,
        };
        // Slightly lighter teeth edge on the outer whorls: the tint carries
        // the glaucous blue-green film of an aloe leaf.
        let tint = tinted(
            rng,
            [
                body_tint[0] * (0.9 + 0.2 * whorl),
                body_tint[1],
                body_tint[2],
            ],
            0.06,
        );
        push_flesh(flesh, spine, radii, 6, sway, Some(crown), tint);
    }

    // Flower spikes: tall slender stalks above the rosette with a raceme of
    // tubular orange blooms on the upper third.
    let spikes = (1.0 + leaf_density * 2.0).round().clamp(1.0, 3.0) as usize;
    for s in 0..spikes {
        let az = TAU * s as f32 / spikes as f32 + rng.range(-0.5, 0.5) + 0.4;
        let outward = Vec3::new(az.cos(), 0.0, az.sin());
        let stalk_h = height * rng.range(0.85, 1.08) + 0.15;
        let lean = outward * (stalk_h * params.spread.clamp(0.0, 1.0) * 0.16);
        let stalk_segments = 6usize;
        let mut spine = Vec::with_capacity(stalk_segments + 1);
        for step in 0..=stalk_segments {
            let t = step as f32 / stalk_segments as f32;
            let bow = lean * t + outward * (stalk_h * 0.05 * t * t);
            spine.push(Vec3::new(bow.x, 0.004 + stalk_h * t, bow.z));
        }
        let r = (base_radius * 0.16).max(0.005);
        let radii: Vec<f32> = (0..=stalk_segments)
            .map(|step| (r * (1.0 - 0.5 * step as f32 / stalk_segments as f32)).max(0.003))
            .collect();
        let phase = phase_of(params.seed, 40 + s, spine[0]);
        let stalk = push_tube(
            tubes,
            FormTube {
                spine: spine.clone(),
                radii,
                sides: 5,
                cap_start: false,
                cap_end: true,
                uv_scale: 2.0,
                sway: Sway {
                    start: 0.0,
                    end: 0.46,
                    phase_start: phase,
                    phase_end: phase,
                },
                parent: None,
            },
        );
        let count = (8.0 + leaf_density * 8.0).round().clamp(5.0, 16.0) as usize;
        for f in 0..count {
            let u = (f as f32 + 0.5) / count as f32;
            let t = 0.58 + 0.4 * u;
            let (origin, tangent) = sample_spine(&spine, t);
            let az_f = az + f as f32 * 2.399_963 + rng.range(-0.3, 0.3);
            let out = Vec3::new(az_f.cos(), rng.range(-0.05, 0.2), az_f.sin());
            let center = origin + out * (r + 0.012);
            let size = leaf_size * rng.range(0.3, 0.42) * (1.12 - 0.3 * u);
            let petal = flower_tint(params, rng);
            push_bloom(
                blooms,
                rng,
                center,
                safe_normalize(out * 0.75 + tangent * 0.55 + Vec3::Y * 0.25, out),
                size,
                6,
                petal,
                [petal[0] * 0.55, petal[1] * 0.5, petal[2] * 0.4],
                5,
                0.15,
                [1.4, 1.0, 0.4],
                0.55,
                -0.1,
                0.1,
                0.42,
                spine[0],
            );
        }
        let _ = stalk;
    }
}

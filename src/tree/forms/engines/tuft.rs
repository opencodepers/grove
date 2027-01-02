//! Tuft engine: grasses and herbaceous tufts. A sheaf of curved blades from
//! one base (existing grass builder and the fine blue fescue), or several
//! slender herb stems with narrow leaves and flower spikes (lavender).

use super::*;

#[allow(clippy::too_many_arguments)]
pub(crate) fn build_grass(
    params: &TreeParams,
    rng: &mut Rng,
    tubes: &mut Vec<FormTube>,
    ribbons: &mut Vec<FormRibbon>,
    cards: &mut Vec<FormCard>,
    flesh: &mut Vec<FormFlesh>,
    blooms: &mut Vec<Bloom>,
    main_tubes: &mut usize,
) {
    let _ = (cards, flesh, blooms);
    if params.species_builder == "blue_fescue" {
        build_fescue(params, rng, tubes, ribbons, main_tubes);
        return;
    }
    super::super::build_grass(params, rng, tubes, ribbons, main_tubes);
}

/// Blue fescue: a dense, low dome of very fine needle-like blades, strong
/// blue-green tint, no seed stalks. The blades arch further out than a
/// meadow grass and stay short, so the tuft reads as a rounded clump.
fn build_fescue(
    params: &TreeParams,
    rng: &mut Rng,
    tubes: &mut Vec<FormTube>,
    ribbons: &mut Vec<FormRibbon>,
    main_tubes: &mut usize,
) {
    let height = params.trunk_height.clamp(0.15, 1.4);
    let base_radius = params.base_radius.clamp(0.01, 0.3);
    let sheath_sides = params.radial_segments.clamp(3, 6);
    for k in 0..4usize {
        let az = TAU * k as f32 / 4.0 + rng.range(-0.4, 0.4);
        let outward = Vec3::new(az.cos(), 0.0, az.sin());
        let length = height * rng.range(0.08, 0.14);
        let spine = vec![
            outward * rng.range(0.0, 0.01) + Vec3::Y * 0.003,
            outward * rng.range(0.008, 0.02) + Vec3::Y * length,
        ];
        let radius = (base_radius * rng.range(0.2, 0.3)).max(0.004);
        let phase = phase_of(params.seed, k, spine[0]);
        push_tube(
            tubes,
            FormTube {
                spine,
                radii: vec![radius, radius * 0.4],
                sides: sheath_sides,
                cap_start: false,
                cap_end: true,
                uv_scale: 2.0,
                sway: Sway {
                    start: 0.0,
                    end: 0.08,
                    phase_start: phase,
                    phase_end: phase,
                },
                parent: None,
            },
        );
    }
    *main_tubes = tubes.len().max(1);

    let blades = (34.0 + params.leaf_density.clamp(0.0, 1.0) * 52.0)
        .round()
        .clamp(24.0, 96.0) as usize;
    let segments = params.segments_per_branch.clamp(4, 8) as usize;
    let width_base =
        (params.leaf_size.clamp(0.03, 0.4) * params.leaf_aspect.clamp(0.03, 0.4) * 0.22)
            .clamp(0.0025, 0.012);
    for i in 0..blades {
        let az = TAU * (i as f32 * 0.618_034) + rng.range(-0.4, 0.4);
        let outward = Vec3::new(az.cos(), 0.0, az.sin());
        let side = Vec3::new(-az.sin(), 0.0, az.cos());
        let start = outward * rng.range(0.0, 0.02) + Vec3::Y * 0.003;
        let tilt = (8.0 + params.spread.clamp(0.0, 1.0) * 58.0 + rng.range(-8.0, 10.0))
            .max(2.0)
            .to_radians();
        let arch = (0.45 + params.branch_droop.clamp(0.0, 1.0) * 0.75 + rng.range(-0.15, 0.2))
            .clamp(0.15, 1.4);
        let length = height * rng.range(0.5, 1.05) * (0.75 + 0.25 * params.leaf_density);
        let width = width_base * rng.range(0.8, 1.25);
        let mut spine = Vec::with_capacity(segments + 1);
        let mut widths = Vec::with_capacity(segments + 1);
        for step in 0..=segments {
            let t = step as f32 / segments as f32;
            let reach = length * (tilt.sin() * t + arch * 0.42 * t * t);
            let rise = length * (t * 0.86 - arch * 0.5 * t * t * t).max(0.0);
            let wobble = side * (length * 0.04 * (t * PI * 1.3 + i as f32).sin() * t);
            spine.push(start + outward * reach + Vec3::Y * rise.max(0.002) + wobble);
            let profile = if t < 0.2 {
                0.6 + t * 2.0
            } else {
                (1.0 - ((t - 0.2) / 0.8).powf(1.5) * 0.96).max(0.04)
            };
            widths.push((width * profile).max(0.0012));
        }
        // Blue fescue blades carry a clear blue-green multiplier so the clump
        // reads differently from the warm meadow grasses on the same material.
        let tint = tinted(rng, [0.72, 0.94, 0.92], 0.1);
        push_leaf_ribbon(
            ribbons,
            params.seed,
            i,
            0,
            spine,
            widths,
            side,
            0.0,
            0.62,
            start,
            tint,
        );
    }
}

/// Lavender: several slender woody-based herb stems in a loose tuft, each with
/// narrow grey-green leaf cards and a spike of small violet blooms at the top.
#[allow(clippy::too_many_arguments)]
pub(crate) fn build_herb(
    params: &TreeParams,
    rng: &mut Rng,
    tubes: &mut Vec<FormTube>,
    ribbons: &mut Vec<FormRibbon>,
    cards: &mut Vec<FormCard>,
    flesh: &mut Vec<FormFlesh>,
    blooms: &mut Vec<Bloom>,
    main_tubes: &mut usize,
) {
    let _ = (ribbons, flesh);
    let height = params.trunk_height.clamp(0.2, 2.4);
    let base_radius = params.base_radius.clamp(0.004, 0.2);
    let stems = (5.0 + params.leaf_density.clamp(0.0, 1.0) * 9.0)
        .round()
        .clamp(4.0, 16.0) as usize;
    let segments = params.segments_per_branch.clamp(3, 7) as usize + 2;
    let stem_sides = params.radial_segments.clamp(4, 8);
    let leaf_size = params.leaf_size.clamp(0.02, 0.4);
    let flowers = (4.0 + params.leaf_density.clamp(0.0, 1.0) * 6.0)
        .round()
        .clamp(3.0, 10.0) as usize;
    let mut card_index = 0usize;
    *main_tubes = stems;

    for s in 0..stems {
        let az = TAU * s as f32 / stems as f32 + rng.range(-0.45, 0.45);
        let outward = Vec3::new(az.cos(), 0.0, az.sin());
        let side = Vec3::new(-az.sin(), 0.0, az.cos());
        let base = outward * rng.range(0.0, base_radius * 3.0) + Vec3::Y * 0.003;
        let tilt = (params.spread.clamp(0.0, 1.0) * 26.0 + rng.range(3.0, 14.0)).to_radians();
        let bend = (0.18 + params.branch_droop.clamp(0.0, 1.0) * 0.4).clamp(0.05, 0.8);
        let length = height * rng.range(0.72, 1.06);
        let stem_r = (base_radius * rng.range(0.45, 0.75)).max(0.0035);
        let phase = phase_of(params.seed, s * 17 + 1, base);
        let mut spine = Vec::with_capacity(segments + 1);
        let mut point = base;
        spine.push(point);
        for step in 1..=segments {
            let t = (step as f32 - 0.35) / segments as f32;
            let angle = tilt * (1.0 - 0.35 * t) + bend * t * t * 0.5;
            let wave = params.gnarl * 0.1 * (t * 4.0 + s as f32 * 1.3).sin();
            let dir = safe_normalize(
                outward * angle.sin() + Vec3::Y * angle.cos() + side * wave,
                Vec3::Y,
            );
            point += dir * (length / segments as f32);
            point.y = point.y.max(0.004);
            spine.push(point);
        }
        let radii: Vec<f32> = (0..=segments)
            .map(|step| {
                let t = step as f32 / segments as f32;
                (stem_r * (0.32 + 0.68 * (1.0 - t).powf(0.8))).max(0.002)
            })
            .collect();
        let sway = Sway {
            start: 0.0,
            end: 0.52,
            phase_start: phase,
            phase_end: phase,
        };
        let stem = push_tube(
            tubes,
            FormTube {
                spine: spine.clone(),
                radii,
                sides: stem_sides,
                cap_start: false,
                cap_end: true,
                uv_scale: 2.0,
                sway,
                parent: None,
            },
        );

        // Opposite pairs of narrow grey-green leaves up the stem.
        let nodes = (7.0 + params.leaf_density.clamp(0.0, 1.0) * 7.0)
            .round()
            .clamp(5.0, 14.0) as usize;
        for n in 1..nodes {
            let t = 0.08 + 0.72 * ((n as f32) / nodes as f32);
            let (origin, tangent) = sample_spine(&spine, t);
            for sign in [-1.0f32, 1.0f32] {
                let angle = az + sign * 1.45 + rng.range(-0.25, 0.25);
                let out = Vec3::new(angle.cos(), 0.0, angle.sin());
                let len = leaf_size * rng.range(0.7, 1.15) * (1.0 - 0.3 * t);
                let dir = safe_normalize(out * 0.75 + tangent * 0.55 + Vec3::Y * 0.25, out);
                let center = origin + dir * (len * 0.5 + stem_r);
                let normal = safe_normalize(Vec3::Y * 0.85 + out * 0.3, Vec3::Y);
                let tint = tinted(rng, [0.86, 0.94, 0.84], 0.08);
                push_leaf_card(
                    cards,
                    params.seed,
                    card_index,
                    stem,
                    center,
                    normal,
                    dir,
                    len,
                    params.leaf_aspect.clamp(0.06, 0.4),
                    sway.start + (sway.end - sway.start) * t + 0.1,
                    base,
                    tint,
                );
                card_index += 1;
            }
        }

        // Flower spike: small violet blooms clustered on the top of the stem.
        let top_t = 0.78;
        for f in 0..flowers {
            let u = (f as f32 + 0.5) / flowers as f32;
            let t = top_t + 0.22 * u;
            let (origin, tangent) = sample_spine(&spine, t);
            let az_f = az + f as f32 * 2.399_963 + rng.range(-0.3, 0.3);
            let out = Vec3::new(az_f.cos(), 0.0, az_f.sin());
            let center = origin + out * (stem_r + 0.012) + tangent * 0.01;
            let size = leaf_size * rng.range(0.36, 0.5) * (1.1 - 0.35 * u);
            let petal = flower_tint(params, rng);
            push_bloom(
                blooms,
                rng,
                center,
                safe_normalize(out + Vec3::Y * 0.35, out),
                size,
                6,
                petal,
                [petal[0] * 0.55, petal[1] * 0.5, petal[2] * 0.8],
                6,
                0.0,
                [1.0, 0.9, 0.6],
                0.35,
                0.1,
                0.2,
                sway.end - 0.05,
                base,
            );
        }
    }
}

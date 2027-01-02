//! Frond engine: ferns and other frond plants. The generic fern builder
//! grows arching rachis tubes with paired leaflets; the bracken builder
//! grows broad triangular fronds with wide, airy pinnae that spread low over
//! the ground and carry a bronze tint.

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
    let _ = (ribbons, flesh, blooms);
    if params.species_builder == "bracken" {
        build_bracken(params, rng, tubes, cards, main_tubes);
        return;
    }
    super::super::build_fern(params, rng, tubes, cards, main_tubes);
}

/// Bracken: fewer, larger fronds than a shade fern. Each frond leaves a
/// creeping root crown, uncurls upward and arches over, with pinnae that
/// shorten toward the tip so the outline is a broad triangle.
fn build_bracken(
    params: &TreeParams,
    rng: &mut Rng,
    tubes: &mut Vec<FormTube>,
    cards: &mut Vec<FormCard>,
    main_tubes: &mut usize,
) {
    let height = params.trunk_height.clamp(0.25, 2.6);
    let base_radius = params.base_radius.clamp(0.004, 0.2);
    let fronds = (3.0 + params.leaf_density.clamp(0.0, 1.0) * 5.0)
        .round()
        .clamp(3.0, 8.0) as usize;
    let segments = params.segments_per_branch.clamp(5, 10) as usize;
    let rachis_sides = params.radial_segments.clamp(4, 8);
    let pairs = (8.0 + params.leaf_density.clamp(0.0, 1.0) * 8.0)
        .round()
        .clamp(6.0, 16.0) as usize;
    let mut card_index = 0usize;

    // Two short creeping rhizome tubes at the base make the clump read as a
    // spreading bracken patch and give the roots somewhere to leave.
    for k in 0..2usize {
        let az = TAU * k as f32 / 2.0 + rng.range(-0.5, 0.5);
        let out = Vec3::new(az.cos(), 0.0, az.sin());
        let len = height * rng.range(0.22, 0.36);
        let r = (base_radius * 0.9).max(0.005);
        let spine = vec![
            out * (base_radius * 0.4) + Vec3::Y * (r + 0.002),
            out * (len * 0.5) + Vec3::Y * (r + 0.004),
            out * len + Vec3::Y * (r * 0.6 + 0.002),
        ];
        let phase = phase_of(params.seed, 70 + k, spine[0]);
        push_tube(
            tubes,
            FormTube {
                spine,
                radii: vec![r, r * 0.8, r * 0.4],
                sides: 4,
                cap_start: true,
                cap_end: true,
                uv_scale: 2.0,
                sway: Sway {
                    start: 0.0,
                    end: 0.02,
                    phase_start: phase,
                    phase_end: phase,
                },
                parent: None,
            },
        );
    }

    for f in 0..fronds {
        let az = TAU * f as f32 / fronds as f32 + rng.range(-0.34, 0.34);
        let outward = Vec3::new(az.cos(), 0.0, az.sin());
        let side = Vec3::new(-az.sin(), 0.0, az.cos());
        let root = outward * (base_radius * rng.range(0.5, 1.8)) + Vec3::Y * 0.004;
        let start_angle = (18.0 + params.spread.clamp(0.0, 1.0) * 26.0 + rng.range(-6.0, 8.0))
            .max(8.0)
            .to_radians();
        let arch = (58.0 + params.branch_droop.clamp(0.0, 1.0) * 70.0 + rng.range(-10.0, 14.0))
            .max(24.0)
            .to_radians();
        let length = height * rng.range(0.85, 1.18);
        let mut spine = Vec::with_capacity(segments + 1);
        let mut point = root;
        spine.push(point);
        for step in 1..=segments {
            let t = (step as f32 - 0.5) / segments as f32;
            let angle = start_angle + arch * t.powf(2.0);
            let dir = outward * angle.sin() + Vec3::Y * angle.cos();
            point += dir * (length / segments as f32);
            point.y = point.y.max(0.012);
            spine.push(point);
        }
        let radii: Vec<f32> = (0..=segments)
            .map(|step| {
                let t = step as f32 / segments as f32;
                (base_radius * 0.62 * (1.0 - 0.9 * t)).max(0.003)
            })
            .collect();
        let phase = phase_of(params.seed, f * 37 + 5, root);
        let sway = Sway {
            start: 0.0,
            end: 0.68,
            phase_start: phase,
            phase_end: phase,
        };
        let tube = push_tube(
            tubes,
            FormTube {
                spine: spine.clone(),
                radii,
                sides: rachis_sides,
                cap_start: false,
                cap_end: true,
                uv_scale: 2.0,
                sway,
                parent: None,
            },
        );
        for k in 0..pairs {
            let t = 0.08 + 0.9 * ((k as f32) / pairs as f32);
            let (position, tangent) = sample_spine(&spine, t);
            // A broad triangular outline: wide low pinnae, short near the tip.
            let profile = (1.0 - t).powf(0.72).max(0.12);
            let pinna_length =
                params.leaf_size.clamp(0.04, 0.9) * (0.35 + 1.0 * profile) * rng.range(0.85, 1.15);
            let width_ratio = params.leaf_aspect.clamp(0.08, 1.0);
            for sign in [-1.0f32, 1.0f32] {
                let long_hint = safe_normalize(
                    side * sign + tangent * 0.18 + Vec3::NEG_Y * (0.12 + 0.2 * params.branch_droop),
                    side * sign,
                );
                let normal =
                    safe_normalize(Vec3::Y * 0.78 + tangent * 0.2 + side * sign * 0.14, Vec3::Y);
                let center = position + long_hint * (pinna_length * 0.46) + Vec3::Y * 0.008;
                // Bracken carries a warm bronze multiplier over the green
                // material so its fronds differ in hue from shade ferns.
                let tint = tinted(rng, [1.0, 0.9, 0.72], 0.1);
                push_leaf_card(
                    cards,
                    params.seed,
                    card_index,
                    tube,
                    center,
                    normal,
                    long_hint,
                    pinna_length,
                    width_ratio,
                    0.08 + 0.55 * t,
                    root,
                    tint,
                );
                card_index += 1;
            }
        }
    }
    *main_tubes = tubes.len();
}

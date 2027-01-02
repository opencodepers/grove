//! Rosette engine: one low crown with rings of radiating leaves and central
//! flower stalks. The dandelion builder grows a flat ring of long toothed
//! leaf ribbons and a few hollow stalks topped with yellow composite blooms.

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
    let _ = (cards, flesh);
    let height = params.trunk_height.clamp(0.08, 1.6);
    let base_radius = params.base_radius.clamp(0.008, 0.2);
    let leaf_size = params.leaf_size.clamp(0.03, 0.6);
    let leaf_density = params.leaf_density.clamp(0.0, 1.0);
    let core_phase = phase_of(params.seed, 1, Vec3::ZERO);

    // The crown: one short collar tube that holds every leaf and stalk.
    let core = push_tube(
        tubes,
        FormTube {
            spine: vec![Vec3::Y * 0.002, Vec3::Y * (base_radius * 1.8).max(0.012)],
            radii: vec![base_radius * 0.7, base_radius * 0.45],
            sides: params.radial_segments.clamp(4, 8),
            cap_start: false,
            cap_end: true,
            uv_scale: 2.0,
            sway: Sway {
                start: 0.0,
                end: 0.04,
                phase_start: core_phase,
                phase_end: core_phase,
            },
            parent: None,
        },
    );
    *main_tubes = 1;

    // Leaves: two staggered rings radiating flat from the crown. The width
    // alternates in and out along the blade to give the toothed dandelion
    // outline in the silhouette as well as in the leaf picture.
    let leaves = (8.0 + leaf_density * 10.0).round().clamp(6.0, 18.0) as usize;
    let segments = 8usize;
    for i in 0..leaves {
        let ring = if i % 2 == 0 { 0 } else { 1 };
        let az = TAU * (i as f32 * 0.618_034) + ring as f32 * 0.7 + rng.range(-0.2, 0.2);
        let outward = Vec3::new(az.cos(), 0.0, az.sin());
        let side = Vec3::new(-az.sin(), 0.0, az.cos());
        let length = leaf_size * rng.range(2.1, 3.0) * (0.9 + 0.1 * leaf_density);
        let tilt = (params.spread.clamp(0.0, 1.0) * 26.0 + rng.range(4.0, 16.0)).to_radians();
        let arch = (0.22 + params.branch_droop.clamp(0.0, 1.0) * 0.42).clamp(0.08, 0.8);
        let width = leaf_size * params.leaf_aspect.clamp(0.12, 0.7) * rng.range(0.85, 1.12);
        let mut spine = Vec::with_capacity(segments + 1);
        let mut widths = Vec::with_capacity(segments + 1);
        let root = outward * (base_radius * 0.5) + Vec3::Y * (0.004 + ring as f32 * 0.006);
        for step in 0..=segments {
            let t = step as f32 / segments as f32;
            let reach = length * (tilt.sin() * t + 0.1 * t * t);
            let rise = length * (t * 0.34 - arch * 0.3 * t * t).max(0.0);
            let point = root
                + outward * reach
                + Vec3::Y * (rise.max(0.002))
                + side * (length * 0.03 * (t * PI).sin());
            spine.push(point);
            let profile = (PI * t.clamp(0.04, 1.0)).max(0.16).sin();
            // Teeth: every other ring of the blade pinches in, then out again.
            let tooth = if step % 2 == 1 && (1..segments).contains(&step) {
                0.62
            } else {
                1.0 + 0.16 * (step as f32 * 1.7).sin().abs()
            };
            widths.push((width * (0.2 + 0.8 * profile) * tooth).max(0.003));
        }
        let tint = tinted(rng, [0.96, 1.02, 0.86], 0.1);
        push_leaf_ribbon(
            ribbons,
            params.seed,
            i,
            core,
            spine,
            widths,
            side,
            0.02,
            0.34,
            root,
            tint,
        );
    }

    // Flower stalks: hollow pale stems that rise above the rosette. Each one
    // ends in a yellow composite bloom (many narrow ray petals).
    let stalks = (2.0 + leaf_density * 3.0).round().clamp(1.0, 5.0) as usize;
    let stalk_segments = 5usize;
    for s in 0..stalks {
        let az = TAU * s as f32 / stalks as f32 + rng.range(-0.5, 0.5) + 0.9;
        let outward = Vec3::new(az.cos(), 0.0, az.sin());
        let leak = rng.range(-0.25, 0.25);
        let stalk_h = height * rng.range(0.72, 1.05);
        let top = outward * (stalk_h * params.spread.clamp(0.0, 1.0) * 0.22 + 0.012)
            + Vec3::Y * (stalk_h + 0.02);
        let mut spine = Vec::with_capacity(stalk_segments + 1);
        for step in 0..=stalk_segments {
            let t = step as f32 / stalk_segments as f32;
            let bow = outward * (stalk_h * 0.08 * t + leak * stalk_h * 0.04 * t * t);
            spine.push(Vec3::new(bow.x, 0.004 + stalk_h * t, bow.z));
        }
        let r = (base_radius * 0.3).max(0.004);
        let radii: Vec<f32> = (0..=stalk_segments)
            .map(|step| (r * (1.0 - 0.45 * step as f32 / stalk_segments as f32)).max(0.0025))
            .collect();
        let phase = phase_of(params.seed, s * 13 + 7, top);
        let stalk = push_tube(
            tubes,
            FormTube {
                spine,
                radii,
                sides: 4,
                cap_start: false,
                cap_end: true,
                uv_scale: 2.0,
                sway: Sway {
                    start: 0.02,
                    end: 0.42,
                    phase_start: phase,
                    phase_end: phase,
                },
                parent: Some(core),
            },
        );
        let petal = flower_tint(params, rng);
        let flower_size = leaf_size * rng.range(0.55, 0.75);
        let count = if s == 0 { 1 } else { 0 };
        let _ = count;
        push_bloom(
            blooms,
            rng,
            top,
            safe_normalize(Vec3::Y + outward * 0.12, Vec3::Y),
            flower_size,
            26,
            petal,
            [petal[0] * 0.7, petal[1] * 0.55, petal[2] * 0.5],
            7,
            0.18,
            [1.4, 1.15, 0.4],
            0.18,
            0.06,
            0.15,
            0.42,
            top,
        );
        let _ = stalk;
    }
}

//! Rhizome engine: rhizomes and stolon spreaders. Creeping runner tubes grow
//! at or just under the surface and send up shoots at spaced nodes. The lily
//! of the valley builder pairs broad basal leaf ribbons with arching stalks
//! of nodding white bell blooms.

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
    let height = params.trunk_height.clamp(0.08, 1.0);
    let base_radius = params.base_radius.clamp(0.004, 0.1);
    let leaf_size = params.leaf_size.clamp(0.04, 0.5);
    let leaf_density = params.leaf_density.clamp(0.0, 1.0);
    let runners = (2.0 + params.spread.clamp(0.0, 1.0) * 2.4)
        .round()
        .clamp(2.0, 5.0) as usize;
    let runner_r = (base_radius * 0.65).max(0.005);
    let mut shoot_index = 0usize;
    let mut ribbon_index = 0usize;

    for r in 0..runners {
        let az = TAU * r as f32 / runners as f32 + rng.range(-0.45, 0.45);
        let out = Vec3::new(az.cos(), 0.0, az.sin());
        let side = Vec3::new(-az.sin(), 0.0, az.cos());
        let length = (height * rng.range(0.9, 1.6) + 0.12).clamp(0.14, 1.2);
        let runner_segments = 7usize;
        let lift = runner_r + 0.003;
        let mut spine = Vec::with_capacity(runner_segments + 1);
        let mut radii = Vec::with_capacity(runner_segments + 1);
        for step in 0..=runner_segments {
            let t = step as f32 / runner_segments as f32;
            let wob = side * (length * 0.07 * (t * PI * 1.6 + r as f32).sin());
            spine.push(out * (length * t) + wob + Vec3::Y * (lift + 0.004 * (t * 9.0).sin().abs()));
            // Knobbly runner: a slight swell at every node.
            radii.push(
                (runner_r * (1.0 - 0.55 * t) * (1.0 + 0.16 * (t * 7.0 * PI).cos().abs()))
                    .max(0.003),
            );
        }
        let phase = phase_of(params.seed, 10 + r, spine[0]);
        let runner = push_tube(
            tubes,
            FormTube {
                spine: spine.clone(),
                radii,
                sides: 5,
                cap_start: true,
                cap_end: true,
                uv_scale: 2.0,
                sway: Sway {
                    start: 0.0,
                    end: 0.03,
                    phase_start: phase,
                    phase_end: phase,
                },
                parent: None,
            },
        );

        // Nodes along the runner: alternate leaf pair and nodding flower stalk.
        let nodes = (3.0 + leaf_density * 3.0).round().clamp(2.0, 6.0) as usize;
        for n in 0..nodes {
            let t = 0.24 + 0.68 * ((n as f32 + 0.5) / nodes as f32);
            let (origin, _tangent) = sample_spine(&spine, t);
            let node_az = az + if n % 2 == 0 { 1.1 } else { -1.1 } + rng.range(-0.25, 0.25);
            let node_out = Vec3::new(node_az.cos(), 0.0, node_az.sin());
            let node_side = Vec3::new(-node_az.sin(), 0.0, node_az.cos());

            if (n + r) % 2 == 0 {
                // Basal leaf: a broad elliptical blade on a short petiole
                // ribbon that arches up and out, then droops at the tip.
                for pair in 0..2usize {
                    let p_az = node_az + (pair as f32 - 0.5) * 1.25;
                    let p_out = Vec3::new(p_az.cos(), 0.0, p_az.sin());
                    let p_side = Vec3::new(-p_az.sin(), 0.0, p_az.cos());
                    let leaf_h = height * rng.range(0.48, 0.74);
                    let len = leaf_size * rng.range(1.5, 2.1);
                    let width = len * params.leaf_aspect.clamp(0.3, 0.75) * rng.range(0.85, 1.1);
                    let segments = 7usize;
                    let mut lspine = Vec::with_capacity(segments + 1);
                    let mut widths = Vec::with_capacity(segments + 1);
                    for step in 0..=segments {
                        let u = step as f32 / segments as f32;
                        // Upright elliptic leaf on a short petiole.
                        let rise = leaf_h * (0.1 + 0.9 * (u * PI * 0.5).sin() * 0.92);
                        let reach = len * 0.36 * u + len * 0.1 * u * u;
                        let droop = Vec3::NEG_Y * (len * 0.18 * u.powi(3));
                        lspine.push(
                            origin + Vec3::Y * 0.004 + p_out * reach + Vec3::Y * rise + droop,
                        );
                        // Narrow petiole then an elliptic blade.
                        let blade = if u < 0.16 {
                            0.12 + u * 1.5
                        } else {
                            let v = (u - 0.16) / 0.84;
                            (PI * v.clamp(0.05, 0.99)).powf(0.7).sin()
                        };
                        widths.push((width * blade).max(0.0025));
                    }
                    let tint = tinted(rng, [0.88, 1.0, 0.82], 0.1);
                    push_leaf_ribbon(
                        ribbons,
                        params.seed,
                        ribbon_index,
                        runner,
                        lspine,
                        widths,
                        p_side,
                        0.02,
                        0.34,
                        origin,
                        tint,
                    );
                    ribbon_index += 1;
                }
            }

            // Flower stalk: an arching scape that rises and nods over, with a
            // row of small white bells hanging on one side.
            let scape_h = height * rng.range(0.82, 1.06);
            let lean = node_out * (scape_h * rng.range(0.12, 0.3));
            let scape_segments = 7usize;
            let mut sspine = Vec::with_capacity(scape_segments + 1);
            for step in 0..=scape_segments {
                let u = step as f32 / scape_segments as f32;
                let arch = lean * u + node_out * (scape_h * 0.32 * u * u);
                let rise = scape_h * (u - 0.16 * u * u * u);
                sspine.push(origin + Vec3::Y * 0.004 + arch + Vec3::Y * rise);
            }
            let stalk_r = (base_radius * 0.35).max(0.0035);
            let sradii: Vec<f32> = (0..=scape_segments)
                .map(|step| {
                    (stalk_r * (1.05 - 0.55 * step as f32 / scape_segments as f32)).max(0.0025)
                })
                .collect();
            let sphase = phase_of(params.seed, 200 + shoot_index, origin);
            let sway = Sway {
                start: 0.02,
                end: 0.5,
                phase_start: sphase,
                phase_end: sphase,
            };
            let stalk = push_tube(
                tubes,
                FormTube {
                    spine: sspine.clone(),
                    radii: sradii,
                    sides: 4,
                    cap_start: false,
                    cap_end: true,
                    uv_scale: 2.0,
                    sway,
                    parent: Some(runner),
                },
            );
            let bells = (5.0 + leaf_density * 5.0).round().clamp(4.0, 10.0) as usize;
            for b in 0..bells {
                let u = 0.62 + 0.36 * ((b as f32 + 0.5) / bells as f32);
                let (bp, btan) = sample_spine(&sspine, u);
                let hang_side = if b % 2 == 0 { 1.0 } else { -1.0 };
                let out_b = safe_normalize(node_out * 0.4 + node_side * hang_side * 0.9, node_side);
                let center =
                    bp + out_b * (0.012 + 0.004 * (b as f32 * 1.3).sin().abs()) + Vec3::Y * 0.004;
                let size = leaf_size * rng.range(0.32, 0.42) * (1.08 - 0.3 * (u - 0.62) / 0.36);
                let petal = tinted(rng, [2.05, 2.05, 1.95], 0.04);
                push_bloom(
                    blooms,
                    rng,
                    center,
                    safe_normalize(out_b * 0.8 + btan * 0.3 + Vec3::NEG_Y * 0.45, out_b),
                    size,
                    6,
                    petal,
                    [petal[0] * 0.78, petal[1] * 0.82, petal[2] * 0.7],
                    5,
                    0.0,
                    [1.2, 1.2, 0.8],
                    0.78,
                    -0.32,
                    0.12,
                    sway.end - 0.06,
                    origin,
                );
            }
            let _ = stalk;
            shoot_index += 1;
        }
    }
    *main_tubes = runners;
}

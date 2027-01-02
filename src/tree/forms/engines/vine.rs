//! Vine engine: vines and climbers. The climber path keeps the existing
//! twining climber builder; the grape vine grows a gnarled woody trunk, one
//! or two horizontal cordons, upright shoots with curling tendrils, broad
//! lobed leaves and hanging fruit bunches.

use super::*;

#[allow(clippy::too_many_arguments)]
pub(crate) fn build_climber(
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
    forms_extra::build_climber(params, rng, tubes, cards, main_tubes);
}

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
    let _ = (ribbons, blooms);
    build_grape_vine(params, rng, tubes, cards, flesh, main_tubes);
}

/// Grape vine: a leaning gnarled trunk, horizontal cordon arms, upright
/// shoots, thin curling tendrils, broad leaves and small hanging bunches of
/// purple grapes built as flesh spheres.
fn build_grape_vine(
    params: &TreeParams,
    rng: &mut Rng,
    tubes: &mut Vec<FormTube>,
    cards: &mut Vec<FormCard>,
    flesh: &mut Vec<FormFlesh>,
    main_tubes: &mut usize,
) {
    let height = params.trunk_height.clamp(0.4, 3.0);
    let base_radius = params.base_radius.clamp(0.015, 0.2);
    let trunk_h = (height * 0.34).clamp(0.18, height * 0.6);
    let trunk_sides = params.radial_segments.clamp(5, 9);
    let trunk_phase = phase_of(params.seed, 1, Vec3::ZERO);
    let tr = base_radius * rng.range(0.85, 1.1);

    // Gnarled trunk: a short twisted stem that ends in a knot (the head).
    let mut trunk_spine = Vec::with_capacity(6);
    let mut point = Vec3::new(0.0, 0.004, 0.0);
    trunk_spine.push(point);
    let lean_az = rng.range(0.0, TAU);
    let lean = Vec3::new(lean_az.cos(), 0.0, lean_az.sin()) * (trunk_h * 0.16);
    for step in 1..=5usize {
        let t = step as f32 / 5.0;
        let twist = 0.035 * trunk_h * (t * 5.0 + params.gnarl * 2.0).sin();
        let side = Vec3::new(-lean_az.sin(), 0.0, lean_az.cos());
        point = lean * t + Vec3::Y * (trunk_h * t) + side * twist;
        point.y = point.y.max(0.004);
        trunk_spine.push(point);
    }
    let trunk_radii: Vec<f32> = (0..=5)
        .map(|step| {
            let t = step as f32 / 5.0;
            (tr * (1.0 - 0.28 * t) * (1.0 + 0.08 * (t * 5.0).sin())).max(0.008)
        })
        .collect();
    let trunk = push_tube(
        tubes,
        FormTube {
            spine: trunk_spine.clone(),
            radii: trunk_radii,
            sides: trunk_sides,
            cap_start: false,
            cap_end: true,
            uv_scale: 2.0,
            sway: Sway {
                start: 0.0,
                end: 0.05,
                phase_start: trunk_phase,
                phase_end: trunk_phase,
            },
            parent: None,
        },
    );
    *main_tubes = 1;
    let head = *trunk_spine.last().unwrap_or(&Vec3::Y);
    let head_r = tr * 0.72;

    // Cordons: woody arms that run out from the head, mostly horizontal and
    // slightly raised. Their count follows the spread control.
    let cordon_count = (1.0 + params.spread.clamp(0.0, 1.0) * 2.4)
        .round()
        .clamp(1.0, 3.0) as usize;
    let leaf_size = params.leaf_size.clamp(0.03, 0.5);
    let leaf_density = params.leaf_density.clamp(0.0, 1.0);
    let fruit_tint = [1.05, 0.5, 1.55];
    let mut card_index = 0usize;
    let mut shoot_count = 0usize;

    for c in 0..cordon_count {
        let az = TAU * c as f32 / cordon_count as f32 + rng.range(-0.5, 0.5) + 0.5;
        let out = Vec3::new(az.cos(), 0.0, az.sin());
        let cordon_len = (height - trunk_h) * rng.range(0.55, 0.82);
        let rise = rng.range(0.06, 0.2);
        let mut spine = Vec::with_capacity(5);
        let mut radii = Vec::with_capacity(5);
        for step in 0..=4usize {
            let t = step as f32 / 4.0;
            let bow = out * (cordon_len * t)
                + Vec3::Y * (rise * t - rise * 0.32 * t * t)
                + Vec3::new(-az.sin(), 0.0, az.cos()) * (cordon_len * 0.05 * (t * PI).sin());
            let p = head + bow;
            let p = Vec3::new(p.x, p.y.max(0.01), p.z);
            spine.push(p);
            radii.push((head_r * (0.9 + 0.12 * (t * 4.0).sin()) * (1.0 - 0.3 * t)).max(0.006));
        }
        let phase = phase_of(params.seed, 20 + c, head);
        let sway = Sway {
            start: 0.05,
            end: 0.14,
            phase_start: phase,
            phase_end: phase,
        };
        let cordon = push_tube(
            tubes,
            FormTube {
                spine: spine.clone(),
                radii,
                sides: 5,
                cap_start: false,
                cap_end: true,
                uv_scale: 2.0,
                sway,
                parent: Some(trunk),
            },
        );

        // Shoots rise from the cordon; each carries leaves and maybe a bunch.
        let shoots = (2.0 + leaf_density * 2.0).round().clamp(1.0, 4.0) as usize;
        for s in 0..shoots {
            let t = 0.3 + 0.62 * ((s as f32 + 0.5) / shoots as f32);
            let (origin, _tangent) = sample_spine(&spine, t);
            let side = safe_normalize(Vec3::new(-az.sin(), 0.0, az.cos()), Vec3::X);
            let turn = rng.range(-0.5, 0.5);
            let dir_out = safe_normalize(out * turn.cos() + side * turn.sin(), out);
            let shoot_len =
                (height - trunk_h) * rng.range(0.5, 0.95) * (0.75 + 0.25 * leaf_density);
            let shoot_r = (head_r * rng.range(0.28, 0.4)).max(0.006);
            let shoot_segments = 6usize;
            let mut shoot_spine = Vec::with_capacity(shoot_segments + 1);
            let mut sp = origin;
            shoot_spine.push(sp);
            let mut curl = Vec3::new(0.0, 0.0, 0.0);
            for step in 1..=shoot_segments {
                let u = step as f32 / shoot_segments as f32;
                curl += safe_normalize(
                    dir_out * (0.24 + 0.1 * (u * 3.0 + s as f32).sin())
                        + Vec3::Y * 0.85
                        + side * (0.1 * (u * 4.0 + c as f32).sin()),
                    Vec3::Y,
                ) * (shoot_len / shoot_segments as f32);
                sp = origin + curl;
                sp.y = sp.y.max(0.02);
                shoot_spine.push(sp);
            }
            let shoot_radii: Vec<f32> = (0..=shoot_segments)
                .map(|step| {
                    (shoot_r * (1.0 - 0.5 * step as f32 / shoot_segments as f32)).max(0.0035)
                })
                .collect();
            let phase = phase_of(params.seed, 100 + shoot_count, origin);
            let shoot_sway = Sway {
                start: sway.end,
                end: 0.46,
                phase_start: phase,
                phase_end: phase,
            };
            let shoot = push_tube(
                tubes,
                FormTube {
                    spine: shoot_spine.clone(),
                    radii: shoot_radii,
                    sides: 4,
                    cap_start: false,
                    cap_end: true,
                    uv_scale: 2.0,
                    sway: shoot_sway,
                    parent: Some(cordon),
                },
            );

            // Leaves: broad, lobed-looking grape leaves, alternating sides.
            let nodes = (5.0 + leaf_density * 5.0).round().clamp(4.0, 10.0) as usize;
            for n in 0..nodes {
                let u = 0.16 + 0.8 * ((n as f32 + 0.5) / nodes as f32);
                let (node_pos, node_tan) = sample_spine(&shoot_spine, u);
                let sign = if n % 2 == 0 { 1.0 } else { -1.0 };
                let leaf_az = az + sign * 1.15 + rng.range(-0.3, 0.3);
                let lout = Vec3::new(leaf_az.cos(), 0.0, leaf_az.sin());
                let long_hint =
                    safe_normalize(lout * 0.85 + node_tan * 0.25 + Vec3::NEG_Y * 0.12, lout);
                let len = leaf_size * rng.range(1.05, 1.5) * (1.05 - 0.25 * u);
                let center = node_pos + long_hint * (len * 0.5) + Vec3::Y * 0.01;
                let normal = safe_normalize(Vec3::Y + lout * 0.22, Vec3::Y);
                let tint = tinted(rng, [0.92, 1.0, 0.8], 0.1);
                push_leaf_card(
                    cards,
                    params.seed,
                    card_index,
                    shoot,
                    center,
                    normal,
                    long_hint,
                    len,
                    params.leaf_aspect.clamp(0.35, 1.0),
                    shoot_sway.start + (shoot_sway.end - shoot_sway.start) * u,
                    origin,
                    tint,
                );
                card_index += 1;
            }

            // Tendril: a thin curling tube that leaves the shoot opposite a
            // leaf and winds outward in a loose helix.
            let (tendril_root, _) = sample_spine(&shoot_spine, rng.range(0.35, 0.65));
            let tout = safe_normalize(
                Vec3::new(
                    (az + 2.0 + rng.range(-0.4, 0.4)).cos(),
                    0.0,
                    (az + 2.0).sin(),
                ),
                out,
            );
            let tendril_len = leaf_size * rng.range(1.2, 2.0);
            let mut tendril = Vec::with_capacity(10);
            tendril.push(tendril_root);
            for step in 1..=9usize {
                let f = step as f32 / 9.0;
                let loop_angle = f * TAU * 1.4;
                let radius = tendril_len * 0.075 * f;
                let along = tendril_len * f * 0.85;
                let p = tendril_root
                    + tout * along
                    + Vec3::Y * (along * 0.35 + loop_angle.sin() * radius)
                    + side * (loop_angle.cos() * radius);
                tendril.push(p);
            }
            let phase_t = phase_of(params.seed, 300 + shoot_count, tendril_root);
            push_tube(
                tubes,
                FormTube {
                    spine: tendril,
                    radii: vec![0.0035; 10],
                    sides: 4,
                    cap_start: false,
                    cap_end: true,
                    uv_scale: 2.0,
                    sway: Sway {
                        start: shoot_sway.start,
                        end: 0.56,
                        phase_start: phase_t,
                        phase_end: phase_t,
                    },
                    parent: Some(shoot),
                },
            );

            // Fruit bunch: small round grapes hanging below a shoot node. Each
            // grape is a short fat flesh tube so it takes the leaf material
            // and the autumn/season tint.
            if leaf_density > 0.05 && (shoot_count + c) % 2 == 0 {
                let (bunch_root, _) = sample_spine(&shoot_spine, rng.range(0.38, 0.62));
                let count = (8.0 + leaf_density * 8.0).round().clamp(6.0, 16.0) as usize;
                let bunch_len = leaf_size * rng.range(0.55, 0.8);
                for g in 0..count {
                    let row = g as f32 / count as f32;
                    let ring = row * TAU * 2.4 + rng.range(-0.3, 0.3);
                    let drop = bunch_len * (0.12 + 0.88 * row);
                    let spread = bunch_len * 0.2 * (1.0 - 0.72 * row).max(0.2);
                    let center = bunch_root
                        + Vec3::NEG_Y * drop
                        + safe_normalize(out * ring.cos() + side * ring.sin(), out) * spread
                        + side * rng.range(-0.01, 0.01);
                    let center = Vec3::new(center.x, center.y.max(0.03), center.z);
                    let grape_r = (leaf_size * rng.range(0.1, 0.14)).clamp(0.008, 0.03);
                    let phase_g = phase_of(params.seed, 700 + shoot_count * 23 + g, center);
                    push_flesh(
                        flesh,
                        vec![center - Vec3::Y * grape_r, center + Vec3::Y * grape_r],
                        vec![grape_r * 0.82, grape_r],
                        6,
                        Sway {
                            start: shoot_sway.end,
                            end: shoot_sway.end + 0.06,
                            phase_start: phase_g,
                            phase_end: phase_g,
                        },
                        None,
                        tinted(rng, fruit_tint, 0.08),
                    );
                }
            }
            shoot_count += 1;
        }
        let _ = cordon;
    }
}

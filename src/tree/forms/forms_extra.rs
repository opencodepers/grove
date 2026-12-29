//! Builders for the newer plant forms: woody shrubs, low ground plants and
//! flowering plants. They share the tubes, ribbons, cards and RNG of
//! `forms.rs`, so LODs, wind, materials and exports work the same way.

use super::*;

pub(super) fn build_shrub(
    params: &TreeParams,
    rng: &mut Rng,
    tubes: &mut Vec<FormTube>,
    cards: &mut Vec<FormCard>,
    main_tubes: &mut usize,
) {
    let height = params.trunk_height.clamp(0.4, 12.0) * 0.92;
    let base_radius = params.base_radius.clamp(0.01, 1.0);
    let taper = params.taper.clamp(0.05, 1.0);
    let stems = (params.stems.clamp(1, 5) + 1) as usize;
    let segments = params.segments_per_branch.clamp(3, 8) as usize + 1;
    let stem_sides = params.radial_segments.clamp(4, 10);
    let leaf_density = params.leaf_density.clamp(0.0, 1.0);
    let flare = params.root_flare.clamp(0.0, 4.0);
    let twigs_per_stem = ((params.branch_count as f32 * 0.35).round() as usize).clamp(1, 7);
    let clusters = (6.0 + leaf_density * 10.0).round().clamp(3.0, 16.0) as usize;
    let mut card_index = 0usize;
    *main_tubes = stems;

    for s in 0..stems {
        let az = TAU * s as f32 / stems as f32 + rng.range(-0.42, 0.42);
        let outward = Vec3::new(az.cos(), 0.0, az.sin());
        let side = Vec3::new(-az.sin(), 0.0, az.cos());
        let base = outward * rng.range(0.01, base_radius * 1.3) + Vec3::Y * 0.003;
        let tilt = (params.spread.clamp(0.0, 1.0) * 36.0 + rng.range(-8.0, 10.0))
            .clamp(6.0, 52.0)
            .to_radians();
        let arch = (params.branch_droop.clamp(0.0, 1.0) * 0.72
            + params.gnarl.clamp(0.0, 1.0) * 0.22)
            .clamp(0.02, 1.1);
        let length = height * rng.range(0.78, 1.06);
        let phase = phase_of(params.seed, s * 23 + 5, base);
        let mut spine = Vec::with_capacity(segments + 1);
        let mut point = base;
        spine.push(point);
        for step in 1..=segments {
            let t = (step as f32 - 0.4) / segments as f32;
            let angle = tilt + arch * t * t;
            let wave = params.gnarl * 0.12 * (t * 4.0 + s as f32 * 1.7).sin();
            let dir = safe_normalize(
                outward * angle.sin() + Vec3::Y * angle.cos() + side * wave,
                Vec3::Y,
            );
            point += dir * (length / segments as f32);
            point.y = point.y.max(0.006);
            spine.push(point);
        }
        let stem_r = (base_radius * rng.range(0.62, 0.9)).max(0.008);
        let radii: Vec<f32> = (0..=segments)
            .map(|step| {
                let t = step as f32 / segments as f32;
                let flare_here = 1.0 + (flare - 1.0).max(0.0) * 0.35 * (1.0 - t).powi(3);
                (stem_r * (taper + (1.0 - taper) * (1.0 - t).powf(1.05)) * flare_here).max(0.004)
            })
            .collect();
        let sway = Sway {
            start: 0.0,
            end: 0.58,
            phase_start: phase,
            phase_end: phase,
        };
        let stem_tube = push_tube(
            tubes,
            FormTube {
                spine: spine.clone(),
                radii: radii.clone(),
                sides: stem_sides,
                cap_start: false,
                cap_end: true,
                uv_scale: 2.0,
                sway,
                parent: None,
            },
        );

        // Side twigs branch off the stem and carry extra leaf clusters.
        let mut twig_tubes = Vec::with_capacity(twigs_per_stem);
        for w in 0..twigs_per_stem {
            let t = 0.24 + 0.68 * ((w as f32 + 0.5) / twigs_per_stem as f32);
            let (origin, tangent) = sample_spine(&spine, t);
            let twig_az = az + (if w % 2 == 0 { 1.0 } else { -1.0 }) * rng.range(0.5, 1.15);
            let twig_out = Vec3::new(twig_az.cos(), rng.range(0.15, 0.55), twig_az.sin());
            let twig_dir = safe_normalize(twig_out + tangent * 0.3, outward);
            let twig_len = length * (0.42 - 0.26 * t) * rng.range(0.8, 1.2);
            let twig_r = sample_radius(&radii, t) * rng.range(0.45, 0.65);
            let twig_segments = 3usize;
            let mut twig_spine = Vec::with_capacity(twig_segments + 1);
            let mut twig_point = origin;
            twig_spine.push(twig_point);
            for step in 1..=twig_segments {
                let u = step as f32 / twig_segments as f32;
                let dir = safe_normalize(
                    twig_dir + Vec3::Y * (params.branch_droop * 0.35 * u),
                    twig_dir,
                );
                twig_point += dir * (twig_len / twig_segments as f32);
                twig_point.y = twig_point.y.max(0.006);
                twig_spine.push(twig_point);
            }
            let twig_radii: Vec<f32> = (0..=twig_segments)
                .map(|step| {
                    let u = step as f32 / twig_segments as f32;
                    (twig_r * (0.3 + 0.7 * (1.0 - u))).max(0.003)
                })
                .collect();
            let twig_sway = Sway {
                start: sway.start + (sway.end - sway.start) * t * 0.7,
                end: 0.82,
                phase_start: phase,
                phase_end: phase_of(params.seed, s * 31 + w * 7 + 11, origin),
            };
            let twig_tube = push_tube(
                tubes,
                FormTube {
                    spine: twig_spine.clone(),
                    radii: twig_radii,
                    sides: (stem_sides.saturating_sub(2)).max(3),
                    cap_start: false,
                    cap_end: true,
                    uv_scale: 2.0,
                    sway: twig_sway,
                    parent: Some(stem_tube),
                },
            );
            twig_tubes.push((twig_tube, twig_spine, twig_sway));
        }

        // Leaf clusters along the stem and every twig.
        for c in 0..clusters {
            let on_twig = c % 2 == 1 && !twig_tubes.is_empty();
            let (position, tangent, base_pivot, tube, sway_t) = if on_twig {
                let (tube, tiw, twig_s) = &twig_tubes[(c / 2) % twig_tubes.len()];
                let t = 0.25 + 0.72 * (((c * 3) as f32 % 5.0) / 5.0);
                let (p, tang) = sample_spine(tiw, t);
                (
                    p,
                    tang,
                    tiw.first().copied().unwrap_or(Vec3::ZERO),
                    *tube,
                    twig_s.start + (twig_s.end - twig_s.start) * t,
                )
            } else {
                let t = 0.12 + 0.84 * ((c as f32 + 0.5) / clusters as f32);
                let (p, tang) = sample_spine(&spine, t);
                (
                    p,
                    tang,
                    base,
                    stem_tube,
                    sway.start + (sway.end - sway.start) * t,
                )
            };
            let leaf_size = params.leaf_size.clamp(0.02, 1.5) * rng.range(0.82, 1.2);
            let leaves = if params.leaf_aspect < 0.2 { 6 } else { 4 };
            for j in 0..leaves {
                card_index += 1;
                let leaf_az = TAU * j as f32 / leaves as f32 + card_index as f32 * 2.399 + az * 0.4;
                let leaf_out = Vec3::new(leaf_az.cos(), rng.range(-0.15, 0.55), leaf_az.sin());
                let leaf_dir = safe_normalize(leaf_out + tangent * 0.25, leaf_out);
                let center = position + leaf_dir * (leaf_size * rng.range(0.35, 0.95));
                let normal = safe_normalize(
                    leaf_dir * 0.55
                        + Vec3::Y * 0.8
                        + Vec3::new(
                            rng.range(-0.3, 0.3),
                            rng.range(-0.1, 0.3),
                            rng.range(-0.3, 0.3),
                        ) * params.spread,
                    Vec3::Y,
                );
                let long_hint = safe_normalize(
                    leaf_dir * rng.range(0.5, 1.0) + Vec3::Y * rng.range(-0.2, 0.35),
                    leaf_dir,
                );
                cards.push(FormCard {
                    center,
                    normal,
                    length: leaf_size,
                    width_ratio: params.leaf_aspect.clamp(0.04, 1.0),
                    long_hint,
                    angle: rng.range(-0.8, 0.8),
                    roll: rng.range(-0.5, 0.5),
                    pitch: rng.range(-0.35, 0.35),
                    sway: sway_t + 0.22,
                    phase: phase_of(params.seed, card_index, center),
                    pivot: base_pivot,
                    parent: tube,
                    keep_key: keep_key(params.seed, card_index),
                    tint: tint_of(params.seed, card_index, 0.18),
                    cell: card_index as u32 % 4,
                });
            }
        }
    }
}

/// A low ground plant: a rosette of broad leaf ribbons with thin flower
/// stalks and pale star flower cards. Wild garlic uses this builder.
pub(super) fn build_ground(
    params: &TreeParams,
    rng: &mut Rng,
    tubes: &mut Vec<FormTube>,
    ribbons: &mut Vec<FormRibbon>,
    cards: &mut Vec<FormCard>,
    main_tubes: &mut usize,
) {
    let height = params.trunk_height.clamp(0.12, 2.5);
    let base_radius = params.base_radius.clamp(0.01, 0.5);
    let leaf_density = params.leaf_density.clamp(0.0, 1.0);
    let leaf_size = params.leaf_size.clamp(0.03, 1.0);
    let leaves = (5.0 + leaf_density * 7.0).round().clamp(4.0, 14.0) as usize;
    let segments = 5usize;
    let side_sides = params.radial_segments.clamp(3, 6);
    // One short core tube gives the rosette a collar and a wind bone.
    let core_phase = phase_of(params.seed, 1, Vec3::ZERO);
    let core = push_tube(
        tubes,
        FormTube {
            spine: vec![Vec3::Y * 0.003, Vec3::Y * (base_radius * 1.4)],
            radii: vec![base_radius * 0.45, base_radius * 0.3],
            sides: side_sides,
            cap_start: false,
            cap_end: true,
            uv_scale: 2.0,
            sway: Sway {
                start: 0.0,
                end: 0.08,
                phase_start: core_phase,
                phase_end: core_phase,
            },
            parent: None,
        },
    );
    *main_tubes = 1;

    for i in 0..leaves {
        let az = TAU * i as f32 / leaves as f32 + rng.range(-0.28, 0.28);
        let outward = Vec3::new(az.cos(), 0.0, az.sin());
        let side = Vec3::new(-az.sin(), 0.0, az.cos());
        let length = leaf_size * rng.range(2.1, 2.9);
        let tilt = (params.spread.clamp(0.0, 1.0) * 38.0 + rng.range(14.0, 34.0)).to_radians();
        let arch = (0.35 + params.branch_droop.clamp(0.0, 1.0) * 0.45).clamp(0.1, 0.9);
        let width = leaf_size * params.leaf_aspect.clamp(0.15, 1.0) * rng.range(0.82, 1.12);
        let mut spine = Vec::with_capacity(segments + 1);
        let mut widths = Vec::with_capacity(segments + 1);
        for step in 0..=segments {
            let t = step as f32 / segments as f32;
            let reach = length * (tilt.sin() * t + 0.18 * t * t);
            let rise = length * (t * 0.62 - arch * 0.3 * t * t);
            let point = outward * reach
                + Vec3::Y * rise.max(0.004)
                + side * (length * 0.03 * (t * PI).sin());
            spine.push(point);
            let profile = (PI * t.clamp(0.04, 1.0)).max(0.12).sin();
            widths.push((width * (0.25 + 0.75 * profile)).max(0.003));
        }
        let phase = phase_of(params.seed, i * 7 + 2, spine[0]);
        let tint = tint_of(params.seed, i, 0.14);
        ribbons.push(FormRibbon {
            spine,
            widths,
            width_axis: side,
            cell: i as u32 % 4,
            sway: Sway {
                start: 0.02,
                end: 0.35,
                phase_start: phase,
                phase_end: phase,
            },
            pivot: Vec3::ZERO,
            parent: core,
            keep_key: keep_key(params.seed, i),
            tint,
        });
    }

    // Flower stalks rise above the leaves and end in a small umbel of
    // star-shaped white flowers.
    let stalks = (2.0 + leaf_density * 4.0).round().clamp(1.0, 6.0) as usize;
    let stalk_height = height * rng.range(0.85, 1.15);
    for s in 0..stalks {
        let az = TAU * s as f32 / stalks as f32 + rng.range(-0.4, 0.4) + 0.6;
        let outward = Vec3::new(az.cos(), 0.0, az.sin());
        let side = Vec3::new(-az.sin(), 0.0, az.cos());
        let top = outward * (stalk_height * params.spread.clamp(0.0, 1.0) * 0.3 + 0.02)
            + Vec3::Y * stalk_height;
        let mid = (top + Vec3::Y * 0.02) * 0.5 + side * (stalk_height * 0.03);
        let phase = phase_of(params.seed, s * 13 + 5, top);
        let stalk = push_tube(
            tubes,
            FormTube {
                spine: vec![Vec3::Y * 0.004, mid, top],
                radii: vec![base_radius * 0.16, base_radius * 0.11, base_radius * 0.07],
                sides: 4,
                cap_start: false,
                cap_end: true,
                uv_scale: 2.0,
                sway: Sway {
                    start: 0.02,
                    end: 0.48,
                    phase_start: phase,
                    phase_end: phase,
                },
                parent: Some(core),
            },
        );
        let petals = 5usize;
        let flower_size = leaf_size * 0.62;
        for j in 0..petals {
            let petal_az = TAU * j as f32 / petals as f32 + rng.range(-0.2, 0.2);
            let petal_out = Vec3::new(petal_az.cos(), 0.0, petal_az.sin());
            // The leaf material times the species flower tint gives the
            // blossom colour (white, violet, pink) in every renderer.
            let tint = params.flower_tint;
            let flower_tint = [
                tint[0] * rng.range(0.94, 1.04),
                tint[1] * rng.range(0.94, 1.04),
                tint[2] * rng.range(0.94, 1.04),
            ];
            cards.push(FormCard {
                center: top + petal_out * (flower_size * 0.42) + Vec3::Y * 0.006,
                normal: safe_normalize(Vec3::Y * 0.9 + petal_out * 0.35, Vec3::Y),
                length: flower_size,
                width_ratio: 0.55,
                long_hint: safe_normalize(petal_out + Vec3::Y * 0.2, petal_out),
                angle: rng.range(-0.4, 0.4),
                roll: rng.range(-0.25, 0.25),
                pitch: rng.range(-0.15, 0.25),
                sway: 0.42,
                phase: phase_of(params.seed, 200 + s * 9 + j, top),
                pivot: top,
                parent: stalk,
                keep_key: keep_key(params.seed, 100 + s * 9 + j),
                tint: flower_tint,
                cell: (6 + j as u32) % 16,
            });
        }
    }
}

/// A twining climber: leafy stems that wind up a narrow support column and
/// trail out at the top, with short side shoots along the way. Ivy, bramble
/// and honeysuckle use this builder.
pub(super) fn build_climber(
    params: &TreeParams,
    rng: &mut Rng,
    tubes: &mut Vec<FormTube>,
    cards: &mut Vec<FormCard>,
    main_tubes: &mut usize,
) {
    let height = params.trunk_height.clamp(0.5, 30.0);
    let base_radius = params.base_radius.clamp(0.01, 0.6);
    let taper = params.taper.clamp(0.05, 1.0);
    let stems = params.stems.clamp(1, 5) as usize + 1;
    let leaf_density = params.leaf_density.clamp(0.0, 1.0);
    let spread = params.spread.clamp(0.0, 1.0);
    let droop = params.branch_droop.clamp(0.0, 1.0);
    let lean = params.lean_degrees.to_radians();
    let stem_sides = params.radial_segments.clamp(4, 10);
    let segments = params.segments_per_branch.clamp(4, 8) as usize + 4;
    // How tightly the stems wind around the support: curve sets the turn
    // count, spread sets the radius of the column they climb.
    let turns = 1.6 + params.curve.abs().clamp(0.0, 1.0) * 1.8;
    let support = (0.09 + spread * 0.34 + base_radius * 1.6).max(0.07);
    let shoots = params.branch_count.clamp(1, 24) as usize;
    let per_node = (params.leaf_count_per_meter / 12.0).round().clamp(1.0, 6.0) as usize;
    let mut card_index = 0usize;
    *main_tubes = stems;

    for s in 0..stems {
        let start_phase = TAU * s as f32 / stems as f32 + rng.range(-0.35, 0.35);
        let direction = if s % 2 == 0 { 1.0 } else { -1.0 };
        let stem_length = height * rng.range(0.82, 1.04);
        let stem_radius = (base_radius * rng.range(0.42, 0.6)).max(0.006);
        let phase = phase_of(
            params.seed,
            s * 23 + 3,
            Vec3::new(start_phase.cos(), 0.0, start_phase.sin()),
        );
        let mut spine = Vec::with_capacity(segments + 1);
        let mut radii = Vec::with_capacity(segments + 1);
        for step in 0..=segments {
            let t = step as f32 / segments as f32;
            let angle = start_phase + direction * turns * TAU * t;
            let radial = support * (0.52 + 0.3 * (1.0 - t));
            let out = Vec3::new(angle.cos(), 0.0, angle.sin());
            // Near the top the stem lets go of the support and trails out.
            let trail = ((t - 0.7) / 0.3).clamp(0.0, 1.0);
            let away = Vec3::new(start_phase.cos(), 0.0, start_phase.sin());
            let sway = Vec3::new(
                (t * 5.0 + s as f32).sin(),
                0.0,
                (t * 4.0 + s as f32 * 1.7).cos(),
            ) * params.gnarl.clamp(0.0, 1.0)
                * 0.08
                * t;
            let x = out.x * radial + away.x * trail * trail * support * 2.4 + sway.x;
            let z = out.z * radial + away.z * trail * trail * support * 2.4 + sway.z;
            let drop = trail * trail * droop * height * 0.07;
            let y = (t * stem_length + 0.004 - drop).max(0.006)
                + lean.tan() * stem_length * t * 0.28
                + params.curve * stem_length * 0.06 * t * t;
            spine.push(Vec3::new(x, y, z));
            radii.push((stem_radius * (taper + (1.0 - taper) * (1.0 - t).powf(0.9))).max(0.004));
        }
        let sway = Sway {
            start: 0.0,
            end: 0.58,
            phase_start: phase,
            phase_end: phase,
        };
        let stem_tube = push_tube(
            tubes,
            FormTube {
                spine: spine.clone(),
                radii: radii.clone(),
                sides: stem_sides,
                cap_start: false,
                cap_end: true,
                uv_scale: 2.0,
                sway,
                parent: None,
            },
        );

        // Side shoots leave the twining stem and reach out for light.
        let mut shoot_tubes = Vec::with_capacity(shoots);
        for w in 0..shoots {
            let t = 0.16 + 0.74 * ((w as f32 + 0.5) / shoots as f32);
            let (origin, tangent) = sample_spine(&spine, t);
            let az = start_phase
                + direction * turns * TAU * t
                + (if w % 2 == 0 { 0.9 } else { -0.9 })
                + rng.range(-0.4, 0.4);
            let out = Vec3::new(az.cos(), 0.0, az.sin());
            let length = height * (0.12 + spread * 0.14) * rng.range(0.7, 1.15);
            let shoot_segments = 3usize;
            let mut point = origin;
            let mut shoot_spine = Vec::with_capacity(shoot_segments + 1);
            shoot_spine.push(point);
            for step in 1..=shoot_segments {
                let u = step as f32 / shoot_segments as f32;
                let dir = safe_normalize(
                    out + tangent * 0.25 + Vec3::Y * (0.22 - droop * 0.85 * u),
                    out,
                );
                point += dir * (length / shoot_segments as f32);
                point.y = point.y.max(0.006);
                shoot_spine.push(point);
            }
            let r = sample_radius(&radii, t) * 0.55;
            let shoot_radii: Vec<f32> = (0..=shoot_segments)
                .map(|step| {
                    let u = step as f32 / shoot_segments as f32;
                    (r * (0.35 + 0.65 * (1.0 - u))).max(0.003)
                })
                .collect();
            let shoot_phase = phase_of(params.seed, s * 41 + w * 7 + 11, origin);
            let shoot_sway = Sway {
                start: sway.start + (sway.end - sway.start) * t * 0.8,
                end: 0.82,
                phase_start: phase,
                phase_end: shoot_phase,
            };
            let tube = push_tube(
                tubes,
                FormTube {
                    spine: shoot_spine.clone(),
                    radii: shoot_radii,
                    sides: (stem_sides.saturating_sub(2)).max(3),
                    cap_start: false,
                    cap_end: true,
                    uv_scale: 2.0,
                    sway: shoot_sway,
                    parent: Some(stem_tube),
                },
            );
            // One leaf cluster at the tip of every side shoot.
            let tip = *shoot_spine.last().unwrap_or(&origin);
            for _ in 0..per_node {
                card_index += 1;
                let leaf_az = az + rng.range(-0.9, 0.9);
                let leaf_out = Vec3::new(leaf_az.cos(), 0.0, leaf_az.sin());
                let leaf_size = params.leaf_size.clamp(0.03, 1.2) * rng.range(0.82, 1.18);
                let leaf_dir =
                    safe_normalize(leaf_out + Vec3::Y * rng.range(-0.15, 0.45), leaf_out);
                let center = tip + leaf_dir * (leaf_size * rng.range(0.35, 0.8));
                let normal = safe_normalize(
                    Vec3::Y * rng.range(0.5, 1.0) + leaf_out * rng.range(-0.4, 0.5),
                    Vec3::Y,
                );
                cards.push(FormCard {
                    center,
                    normal,
                    length: leaf_size,
                    width_ratio: params.leaf_aspect.clamp(0.04, 1.0),
                    long_hint: leaf_dir,
                    angle: rng.range(-0.7, 0.7),
                    roll: rng.range(-0.45, 0.45),
                    pitch: rng.range(-0.35, 0.35),
                    sway: shoot_sway.end + 0.14,
                    phase: phase_of(params.seed, card_index, center),
                    pivot: origin,
                    parent: tube,
                    keep_key: keep_key(params.seed, card_index),
                    tint: tint_of(params.seed, card_index, 0.18),
                    cell: card_index as u32 % 4,
                });
            }
            shoot_tubes.push((tube, shoot_spine, shoot_sway));
        }

        // Leaves along the twining stem, plus spare clusters on the shoots.
        let nodes = (6.0 + leaf_density * 10.0).round().clamp(4.0, 20.0) as usize;
        for n in 0..nodes {
            let t = 0.08 + 0.88 * ((n as f32 + 0.5) / nodes as f32);
            let (position, tangent) = sample_spine(&spine, t);
            let on_shoot = n % 3 == 1 && !shoot_tubes.is_empty();
            let (base, tang, tube, sway_end, pivot) = if on_shoot {
                let (tube, shoot_spine, shoot_sway) = &shoot_tubes[(n / 3) % shoot_tubes.len()];
                let (p, tang) = sample_spine(shoot_spine, 0.5);
                (p, tang, *tube, shoot_sway.end, shoot_spine[0])
            } else {
                (
                    position,
                    tangent,
                    stem_tube,
                    sway.start + (sway.end - sway.start) * t,
                    spine[0],
                )
            };
            let az =
                start_phase + direction * turns * TAU * t + (if n % 2 == 0 { 1.2 } else { -1.2 });
            let out = Vec3::new(az.cos(), 0.0, az.sin());
            for j in 0..per_node {
                card_index += 1;
                let leaf_az = az + TAU * j as f32 / per_node as f32 + rng.range(-0.35, 0.35);
                let leaf_out = Vec3::new(leaf_az.cos(), 0.0, leaf_az.sin());
                let bend = safe_normalize(out * 0.45 + tang * 0.25 + leaf_out, leaf_out);
                let leaf_size = params.leaf_size.clamp(0.03, 1.2) * rng.range(0.8, 1.2);
                let center = base + bend * (leaf_size * rng.range(0.3, 0.7)) + Vec3::Y * 0.008;
                let normal = safe_normalize(
                    Vec3::Y * rng.range(0.45, 0.95)
                        + leaf_out * rng.range(-0.45, 0.5)
                        + Vec3::new(rng.range(-0.25, 0.25), 0.0, rng.range(-0.25, 0.25)),
                    Vec3::Y,
                );
                let long_hint = safe_normalize(
                    bend * rng.range(0.6, 1.0) + Vec3::Y * rng.range(-0.35, 0.3),
                    bend,
                );
                cards.push(FormCard {
                    center,
                    normal,
                    length: leaf_size,
                    width_ratio: params.leaf_aspect.clamp(0.04, 1.0),
                    long_hint,
                    angle: rng.range(-0.8, 0.8),
                    roll: rng.range(-0.5, 0.5),
                    pitch: rng.range(-0.35, 0.35),
                    sway: sway_end + 0.18,
                    phase: phase_of(params.seed, card_index, center),
                    pivot,
                    parent: tube,
                    keep_key: keep_key(params.seed, card_index),
                    tint: tint_of(params.seed, card_index, 0.18),
                    cell: card_index as u32 % 4,
                });
            }
        }
    }
}

/// A flowering plant: basal leaf ribbons and one tall stem carrying a spike of
/// petal cards. Foxglove uses this builder.
pub(super) fn build_flower(
    params: &TreeParams,
    rng: &mut Rng,
    tubes: &mut Vec<FormTube>,
    ribbons: &mut Vec<FormRibbon>,
    cards: &mut Vec<FormCard>,
    main_tubes: &mut usize,
) {
    let height = params.trunk_height.clamp(0.2, 6.0);
    let base_radius = params.base_radius.clamp(0.01, 0.5);
    let leaf_density = params.leaf_density.clamp(0.0, 1.0);
    let leaf_size = params.leaf_size.clamp(0.03, 1.0);
    let taper = params.taper.clamp(0.1, 1.0);
    let lean = params.lean_degrees.to_radians();
    let stem_sides = params.radial_segments.clamp(5, 9);
    let stem_segments = 8usize;
    let mut card_index = 0usize;

    // Flower stem: one slender stalk, slightly curved and leaning.
    let mut spine = Vec::with_capacity(stem_segments + 1);
    let mut radii = Vec::with_capacity(stem_segments + 1);
    for step in 0..=stem_segments {
        let t = step as f32 / stem_segments as f32;
        let x = params.curve * height * 0.12 * t * t
            + lean.tan() * height * t * 0.45
            + (params.seed as f32 % 31.0 / 31.0 - 0.5) * height * 0.02 * (t * PI).sin();
        let z = -params.curve * height * 0.05 * t * t - lean.tan() * height * t * 0.12;
        spine.push(Vec3::new(x, t * height + 0.002, z));
        radii.push((base_radius * (taper + (1.0 - taper) * (1.0 - t).powf(0.8))).max(0.003));
    }
    let stem_phase = phase_of(params.seed, 1, Vec3::ZERO);
    let stem_sway = Sway {
        start: 0.0,
        end: 0.55,
        phase_start: stem_phase,
        phase_end: stem_phase,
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
            sway: stem_sway,
            parent: None,
        },
    );
    *main_tubes = 1;

    // Basal rosette of soft, broad leaves on short petioles.
    let leaves = (4.0 + leaf_density * 5.0).round().clamp(3.0, 10.0) as usize;
    let segments = 4usize;
    for i in 0..leaves {
        let az = TAU * i as f32 / leaves as f32 + rng.range(-0.32, 0.32);
        let outward = Vec3::new(az.cos(), 0.0, az.sin());
        let side = Vec3::new(-az.sin(), 0.0, az.cos());
        let length = leaf_size * rng.range(2.4, 3.4);
        let tilt = (params.spread.clamp(0.0, 1.0) * 32.0 + rng.range(12.0, 30.0)).to_radians();
        let arch = (0.3 + params.branch_droop.clamp(0.0, 1.0) * 0.4).clamp(0.1, 0.8);
        let width = leaf_size * params.leaf_aspect.clamp(0.2, 1.0) * rng.range(0.8, 1.1);
        let mut leaf_spine = Vec::with_capacity(segments + 1);
        let mut widths = Vec::with_capacity(segments + 1);
        let root = outward * rng.range(0.006, 0.02);
        for step in 0..=segments {
            let t = step as f32 / segments as f32;
            let reach = length * (tilt.sin() * t + 0.16 * t * t);
            let rise = length * (t * 0.56 - arch * 0.22 * t * t);
            let point = root
                + outward * reach
                + Vec3::Y * rise.max(0.003)
                + side * (length * 0.03 * (t * PI).sin());
            leaf_spine.push(point);
            let profile = (PI * t.clamp(0.05, 1.0)).max(0.14).sin();
            widths.push((width * (0.22 + 0.78 * profile)).max(0.003));
        }
        let phase = phase_of(params.seed, i * 5 + 3, leaf_spine[0]);
        ribbons.push(FormRibbon {
            spine: leaf_spine,
            widths,
            width_axis: side,
            cell: i as u32 % 4,
            sway: Sway {
                start: 0.02,
                end: 0.3,
                phase_start: phase,
                phase_end: phase,
            },
            pivot: Vec3::ZERO,
            parent: stem,
            keep_key: keep_key(params.seed, i),
            // The pale leaf material times this tint turns the rosette green.
            tint: [
                0.5 * rng.range(0.9, 1.1),
                0.82 * rng.range(0.9, 1.1),
                0.38 * rng.range(0.9, 1.1),
            ],
        });
    }

    // Flower spike: bell cards spiral up the top two thirds of the stem.
    let nodes = (7.0 + leaf_density * 11.0).round().clamp(5.0, 20.0) as usize;
    let flower_size = leaf_size * 1.25 * rng.range(0.93, 1.07);
    for n in 0..nodes {
        let t = 0.34 + 0.64 * ((n as f32 + 0.5) / nodes as f32);
        let (position, _tangent) = sample_spine(&spine, t);
        let drop = 0.25 + params.branch_droop.clamp(0.0, 1.0) * 0.55;
        let bells = if n % 2 == 0 { 3 } else { 2 };
        for b in 0..bells {
            card_index += 1;
            let az = TAU * (n as f32 * 0.618 + b as f32 / bells as f32) + rng.range(-0.25, 0.25);
            let outward = Vec3::new(az.cos(), 0.0, az.sin());
            let side = Vec3::new(-az.sin(), 0.0, az.cos());
            let scale = 1.0 - t * 0.45;
            let length = flower_size * rng.range(0.82, 1.12) * scale;
            let center = position
                + outward * (0.035 + length * 0.42 + base_radius * 0.6)
                + Vec3::Y * (-length * 0.12 * drop);
            let long_hint = safe_normalize(
                outward * 0.85 + Vec3::NEG_Y * (0.35 + drop * 0.5) + side * rng.range(-0.2, 0.2),
                outward,
            );
            let normal = safe_normalize(outward * 0.75 + Vec3::Y * 0.3, outward);
            // The leaf material times the species flower tint gives the
            // flower colour.
            let tint = params.flower_tint;
            let flower_tint = [
                tint[0] * rng.range(0.9, 1.08),
                tint[1] * rng.range(0.9, 1.08),
                tint[2] * rng.range(0.9, 1.08),
            ];
            cards.push(FormCard {
                center,
                normal,
                length,
                width_ratio: params.leaf_aspect.clamp(0.25, 1.0) * 0.9,
                long_hint,
                angle: rng.range(-0.35, 0.35),
                roll: rng.range(-0.4, 0.4),
                pitch: rng.range(-0.3, 0.3),
                sway: stem_sway.start + (stem_sway.end - stem_sway.start) * t + 0.12,
                phase: phase_of(params.seed, 300 + card_index, center),
                pivot: position,
                parent: stem,
                keep_key: keep_key(params.seed, 200 + card_index),
                tint: flower_tint,
                cell: (6 + (card_index % 2) as u32 * 3) % 16,
            });
        }
    }
}

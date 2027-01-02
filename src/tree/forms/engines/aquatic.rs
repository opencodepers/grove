//! Aquatic engine: aquatic and wetland plants. The water lily builder grows
//! round floating pads on flexible petioles from a bottom crown with floating
//! star blooms; the cattail builder grows a stand of tall strap leaves with
//! stalks carrying brown velvet seed heads.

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
    let _ = cards;
    if params.species_builder == "cattail" {
        build_cattail(params, rng, tubes, ribbons, flesh, blooms, main_tubes);
    } else {
        build_water_lily(params, rng, tubes, ribbons, flesh, blooms, main_tubes);
    }
}

/// Water lily: a bottom crown spreads petioles up to round floating pads,
/// each pad a ribbon cut to a near circle, with a few floating star blooms.
#[allow(clippy::too_many_arguments)]
fn build_water_lily(
    params: &TreeParams,
    rng: &mut Rng,
    tubes: &mut Vec<FormTube>,
    ribbons: &mut Vec<FormRibbon>,
    _flesh: &mut Vec<FormFlesh>,
    blooms: &mut Vec<Bloom>,
    main_tubes: &mut usize,
) {
    let spread = params.spread.clamp(0.0, 1.0);
    let base_radius = params.base_radius.clamp(0.02, 0.25);
    let pad_size = params.leaf_size.clamp(0.08, 0.5);
    let density = params.leaf_density.clamp(0.0, 1.0);
    let surface = 0.0f32;
    let crown_y = -0.035 - base_radius * 0.2;
    let crown_phase = phase_of(params.seed, 1, Vec3::ZERO);

    // Bottom crown: a short thick rhizome tube lying just under the surface.
    let crown = push_tube(
        tubes,
        FormTube {
            spine: vec![
                Vec3::new(-base_radius, crown_y, 0.0),
                Vec3::new(0.0, crown_y - 0.008, 0.0),
                Vec3::new(base_radius, crown_y, 0.0),
            ],
            radii: vec![base_radius * 0.5, base_radius * 0.72, base_radius * 0.42],
            sides: params.radial_segments.clamp(5, 9),
            cap_start: true,
            cap_end: true,
            uv_scale: 2.0,
            sway: Sway {
                start: 0.0,
                end: 0.0,
                phase_start: crown_phase,
                phase_end: crown_phase,
            },
            parent: None,
        },
    );
    *main_tubes = 1;

    let pads = (6.0 + density * 8.0).round().clamp(4.0, 16.0) as usize;
    let reach = 0.22 + spread * 0.7;
    for i in 0..pads {
        let az = TAU * (i as f32 * 0.618_034) + rng.range(-0.3, 0.3);
        let radial = reach * ((i as f32 + 0.7) / pads as f32).powf(0.62) * rng.range(0.85, 1.12);
        let out = Vec3::new(az.cos(), 0.0, az.sin());
        let pad_center = out * radial + Vec3::Y * (surface + 0.004);
        let r = (pad_size * rng.range(0.55, 0.95)).clamp(0.04, 0.45);
        let attach = pad_center - out * (r * 0.9);

        // Petiole: a slender stalk that sweeps from the crown out and up to
        // the pad notch. It stays below the pad so the pad floats clear.
        let petiole_segments = 5usize;
        let mut pspine = Vec::with_capacity(petiole_segments + 1);
        for step in 0..=petiole_segments {
            let t = step as f32 / petiole_segments as f32;
            let p = Vec3::new(0.0, crown_y, 0.0).lerp(attach, t)
                + out * (radial * 0.12 * (PI * t).sin())
                + Vec3::NEG_Y * (0.015 * (PI * t).sin());
            pspine.push(Vec3::new(p.x, p.y.min(surface - 0.006), p.z));
        }
        let pr = (base_radius * 0.2).clamp(0.004, 0.02);
        let pradii: Vec<f32> = (0..=petiole_segments)
            .map(|step| (pr * (1.2 - 0.5 * step as f32 / petiole_segments as f32)).max(0.003))
            .collect();
        let pphase = phase_of(params.seed, 20 + i, attach);
        let psway = Sway {
            start: 0.0,
            end: 0.06,
            phase_start: pphase,
            phase_end: pphase,
        };
        let petiole = push_tube(
            tubes,
            FormTube {
                spine: pspine,
                radii: pradii,
                sides: 4,
                cap_start: false,
                cap_end: true,
                uv_scale: 2.0,
                sway: psway,
                parent: Some(crown),
            },
        );

        // Pad: a ribbon whose widths follow a half circle, so it reads as a
        // round lily pad with a narrow notch at the petiole. The pad sits flat
        // on the surface with its rim lifted slightly.
        let pad_dir = out;
        let pad_side = Vec3::new(-az.sin(), 0.0, az.cos());
        let segments = 6usize;
        let mut pspine_pad = Vec::with_capacity(segments + 1);
        let mut widths = Vec::with_capacity(segments + 1);
        for step in 0..=segments {
            let t = step as f32 / segments as f32;
            // t runs from just past the notch to the far rim.
            let x = -r + 2.0 * r * t;
            let half = (r * r - x * x).max(0.0).sqrt();
            // Start the spine at the notch: 0.82 of the radius toward the far
            // edge, so a V-shaped notch opens in the pad.
            let sweep = (0.06 + 0.94 * t) * 2.0 * r;
            let pos = attach + pad_dir * sweep + Vec3::Y * (0.012 * (t * PI).powi(2));
            pspine_pad.push(pos);
            let notch = if step == 0 { 0.25 } else { 1.0 };
            let rim_lift = 1.0 + 0.1 * t;
            widths.push((half * 0.98 * notch / (0.06 + 0.94 * t)).max(0.004) * rim_lift);
        }
        let tint = tinted(rng, [0.84, 1.0, 0.78], 0.1);
        push_leaf_ribbon(
            ribbons,
            params.seed,
            i,
            petiole,
            pspine_pad,
            widths,
            pad_side,
            0.0,
            0.05,
            attach,
            tint,
        );
    }

    // Floating blooms: white to blush stars with a yellow centre.
    let flower_count = (1.0 + density * 3.0).round().clamp(1.0, 4.0) as usize;
    for f in 0..flower_count {
        let az = TAU * f as f32 / flower_count as f32 + rng.range(-0.6, 0.6) + 0.8;
        let out = Vec3::new(az.cos(), 0.0, az.sin());
        let radial = reach * rng.range(0.3, 0.78);
        let head = out * radial + Vec3::Y * (surface + 0.022);
        let stalk_segments = 4usize;
        let stalk_len = head.distance(Vec3::new(0.0, crown_y, 0.0));
        let mut spine = Vec::with_capacity(stalk_segments + 1);
        for step in 0..=stalk_segments {
            let t = step as f32 / stalk_segments as f32;
            let p =
                Vec3::new(0.0, crown_y, 0.0).lerp(head, t) + out * (radial * 0.2 * (PI * t).sin());
            spine.push(Vec3::new(p.x, p.y.min(head.y - 0.004), p.z));
        }
        let sr = (base_radius * 0.16).clamp(0.004, 0.016);
        let phase = phase_of(params.seed, 60 + f, head);
        push_tube(
            tubes,
            FormTube {
                spine,
                radii: vec![sr; stalk_segments + 1],
                sides: 4,
                cap_start: false,
                cap_end: true,
                uv_scale: 2.0,
                sway: Sway {
                    start: 0.0,
                    end: 0.05,
                    phase_start: phase,
                    phase_end: phase,
                },
                parent: Some(crown),
            },
        );
        let size = (pad_size * rng.range(0.62, 0.86)).clamp(0.035, 0.32);
        let _ = stalk_len;
        let petal = flower_tint(params, rng);
        push_bloom(
            blooms,
            rng,
            head + Vec3::Y * 0.004,
            safe_normalize(Vec3::Y + out * 0.1, Vec3::Y),
            size,
            20,
            petal,
            [petal[0] * 0.68, petal[1] * 0.6, petal[2] * 0.72],
            6,
            0.22,
            [1.7, 1.4, 0.45],
            0.62,
            0.1,
            0.32,
            0.07,
            head,
        );
    }
}

/// Cattail: a stand of tall upright strap leaves around slender stalks whose
/// tops carry a cylindrical brown seed head (a flesh tube) and a short spike
/// above it.
#[allow(clippy::too_many_arguments)]
fn build_cattail(
    params: &TreeParams,
    rng: &mut Rng,
    tubes: &mut Vec<FormTube>,
    ribbons: &mut Vec<FormRibbon>,
    flesh: &mut Vec<FormFlesh>,
    blooms: &mut Vec<Bloom>,
    main_tubes: &mut usize,
) {
    let _ = blooms;
    let height = params.trunk_height.clamp(0.5, 3.2);
    let base_radius = params.base_radius.clamp(0.02, 0.25);
    let leaf_size = params.leaf_size.clamp(0.05, 0.8);
    let density = params.leaf_density.clamp(0.0, 1.0);
    let spread = params.spread.clamp(0.0, 1.0);
    let head_tint = [1.62, 0.56, 0.28];
    let head_phase = phase_of(params.seed, 1, Vec3::ZERO);

    // Basal clump: a short crown in the mud that holds leaves and stalks.
    let crown = push_tube(
        tubes,
        FormTube {
            spine: vec![Vec3::Y * 0.002, Vec3::Y * (base_radius * 1.1).max(0.03)],
            radii: vec![base_radius * 0.8, base_radius * 0.6],
            sides: params.radial_segments.clamp(5, 9),
            cap_start: false,
            cap_end: true,
            uv_scale: 2.0,
            sway: Sway {
                start: 0.0,
                end: 0.01,
                phase_start: head_phase,
                phase_end: head_phase,
            },
            parent: None,
        },
    );
    *main_tubes = 1;

    // Strap leaves: long, nearly upright ribbons, a little shorter than the
    // flowering stalks and splayed slightly outward.
    let leaves = (11.0 + density * 14.0).round().clamp(8.0, 28.0) as usize;
    let width_base = (leaf_size * params.leaf_aspect.clamp(0.04, 0.3) * 0.42).clamp(0.012, 0.055);
    let segs = 8usize;
    for i in 0..leaves {
        let az = TAU * (i as f32 * 0.618_034) + rng.range(-0.35, 0.35);
        let out = Vec3::new(az.cos(), 0.0, az.sin());
        let side = Vec3::new(-az.sin(), 0.0, az.cos());
        let root = out * rng.range(0.0, base_radius * 1.6) + Vec3::Y * 0.004;
        let length = height * rng.range(0.72, 1.02);
        let splay = (4.0 + spread * 20.0 + rng.range(-3.0, 5.0))
            .max(1.5)
            .to_radians();
        let arch = 0.12 + params.branch_droop.clamp(0.0, 1.0) * 0.2;
        let width = width_base * rng.range(0.82, 1.2);
        let twist = rng.range(-0.35, 0.35);
        let mut spine = Vec::with_capacity(segs + 1);
        let mut widths = Vec::with_capacity(segs + 1);
        for step in 0..=segs {
            let t = step as f32 / segs as f32;
            let angle = splay * (1.0 - 0.25 * t) + arch * t * t;
            let dir = safe_normalize(out * angle.sin() + Vec3::Y * angle.cos(), Vec3::Y);
            let wob = side * (width * 0.5 * (t * PI * 1.6 + i as f32).sin());
            spine.push(root + dir * (length * t) + wob);
            let profile = if t < 0.12 {
                0.55 + t * 3.4
            } else {
                (1.0 - ((t - 0.12) / 0.88).powf(2.2) * 0.92).max(0.08)
            };
            widths.push((width * profile * (1.0 - 0.3 * t * twist.abs())).max(0.003));
        }
        let axis = safe_normalize(side * twist.cos() + out * twist.sin(), side);
        let tint = tinted(rng, [0.82, 0.96, 0.82], 0.08);
        push_leaf_ribbon(
            ribbons,
            params.seed,
            i,
            crown,
            spine,
            widths,
            axis,
            0.05,
            0.44,
            root,
            tint,
        );
    }

    // Flowering stalks: each stalk is a bark tube below the head, a brown
    // velvet seed head as a fat flesh tube, and a thin bark spike above it.
    let stalks = (3.0 + density * 5.0).round().clamp(2.0, 9.0) as usize;
    for s in 0..stalks {
        let az = TAU * s as f32 / stalks as f32 + rng.range(-0.5, 0.5);
        let out = Vec3::new(az.cos(), 0.0, az.sin());
        let root = out * rng.range(0.0, base_radius * 1.2) + Vec3::Y * 0.004;
        let stalk_h = height * rng.range(0.9, 1.14);
        let lean = out * (stalk_h * (0.03 + spread * 0.13));
        let stalk_r = (base_radius * 0.22).clamp(0.005, 0.03);
        let head_len = (stalk_h * rng.range(0.13, 0.19)).clamp(0.12, 0.42);
        let head_r = (stalk_r * rng.range(2.1, 2.8)).clamp(0.018, 0.045);
        let head_base_y = stalk_h * rng.range(0.66, 0.75);
        let phase = phase_of(params.seed, 40 + s, root);
        let stalk_sway = Sway {
            start: 0.01,
            end: 0.4,
            phase_start: phase,
            phase_end: phase,
        };
        let stalk_segments = 6usize;
        let mut spine = Vec::with_capacity(stalk_segments + 1);
        for step in 0..=stalk_segments {
            let t = step as f32 / stalk_segments as f32;
            let y = root.y + head_base_y * t;
            spine.push(Vec3::new(
                root.x + lean.x * t * t,
                y,
                root.z + lean.z * t * t,
            ));
        }
        let radii: Vec<f32> = (0..=stalk_segments)
            .map(|step| {
                let t = step as f32 / stalk_segments as f32;
                (stalk_r * (1.1 - 0.3 * t)).max(0.004)
            })
            .collect();
        let stalk = push_tube(
            tubes,
            FormTube {
                spine: spine.clone(),
                radii,
                sides: 4,
                cap_start: false,
                cap_end: true,
                uv_scale: 2.0,
                sway: stalk_sway,
                parent: Some(crown),
            },
        );
        let base = *spine.last().unwrap_or(&Vec3::Y);
        let head_top = base + Vec3::Y * head_len;
        // Seed head: fat cylinder with rounded ends, drawn in leaf material
        // with a brown tint so it reads as the velvet cattail head.
        let head_segments = 5usize;
        let mut hspine = Vec::with_capacity(head_segments + 1);
        let mut hradii = Vec::with_capacity(head_segments + 1);
        for step in 0..=head_segments {
            let t = step as f32 / head_segments as f32;
            let end = if step == 0 || step == head_segments {
                0.72
            } else {
                1.0
            };
            let swell = if step == 0 || step == head_segments {
                0.8
            } else {
                1.0 + 0.04 * (t * PI * 2.0).sin()
            };
            hspine.push(base.lerp(head_top, t));
            hradii.push(head_r * end * swell);
        }
        push_flesh(
            flesh,
            hspine,
            hradii,
            10,
            Sway {
                start: stalk_sway.end,
                end: stalk_sway.end + 0.05,
                phase_start: phase,
                phase_end: phase,
            },
            Some(stalk),
            tinted(rng, head_tint, 0.07),
        );
        // Spike: a thin bark tip that carries on above the head.
        let tip_len = (stalk_h * 0.09).clamp(0.04, 0.2);
        let tip_radii = vec![stalk_r * 0.5, stalk_r * 0.32, stalk_r * 0.12];
        let tip_spine = vec![
            head_top - Vec3::Y * 0.004,
            head_top + Vec3::Y * (tip_len * 0.55),
            head_top + Vec3::Y * tip_len,
        ];
        push_tube(
            tubes,
            FormTube {
                spine: tip_spine,
                radii: tip_radii,
                sides: 4,
                cap_start: false,
                cap_end: true,
                uv_scale: 2.0,
                sway: Sway {
                    start: stalk_sway.end,
                    end: stalk_sway.end + 0.12,
                    phase_start: phase,
                    phase_end: phase,
                },
                parent: Some(stalk),
            },
        );
    }
}

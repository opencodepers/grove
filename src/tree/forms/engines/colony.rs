//! Colony engine: colony-like ground cover such as moss cushions and lichen
//! patches. The moss builder packs a dome of tiny shoots and scale cards over
//! a low basal mat; the lichen builder lays flat, wavy crust lobes with raised
//! apothecia discs across a stone or soil mat.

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
    let _ = blooms;
    if params.species_builder == "lichen_patch" {
        build_lichen(params, rng, tubes, ribbons, cards, flesh, main_tubes);
    } else {
        build_moss(params, rng, tubes, cards, flesh, main_tubes);
    }
}

/// A low mat tube at ground level: the colony's basal crust, hidden under the
/// growth but holding the roots and giving the graph its base axis.
fn basal_mat(
    params: &TreeParams,
    rng: &mut Rng,
    tubes: &mut Vec<FormTube>,
    radius: f32,
    height: f32,
) -> usize {
    let sides = params.radial_segments.clamp(5, 8);
    let phase = phase_of(params.seed, 1, Vec3::ZERO);
    let mut spine = Vec::with_capacity(4);
    for step in 0..4usize {
        let t = step as f32 / 3.0;
        spine.push(Vec3::Y * (height * t));
    }
    let radii = vec![radius, radius * 0.96, radius * 0.86, radius * 0.6];
    let _ = rng;
    push_tube(
        tubes,
        FormTube {
            spine,
            radii,
            sides,
            cap_start: false,
            cap_end: true,
            uv_scale: 2.0,
            sway: Sway {
                start: 0.0,
                end: 0.0,
                phase_start: phase,
                phase_end: phase,
            },
            parent: None,
        },
    )
}

/// Moss cushion: a rounded green dome built from a solid core, a dense layer
/// of tiny leafy spires and star-shaped shoot cards on the surface.
fn build_moss(
    params: &TreeParams,
    rng: &mut Rng,
    tubes: &mut Vec<FormTube>,
    cards: &mut Vec<FormCard>,
    flesh: &mut Vec<FormFlesh>,
    main_tubes: &mut usize,
) {
    let radius =
        (0.11 + params.spread.clamp(0.0, 1.0) * 0.16 + params.leaf_size.clamp(0.02, 0.4) * 0.2)
            .clamp(0.08, 0.5);
    let height = (radius * (0.42 + params.curve.clamp(0.0, 1.0) * 0.3)).clamp(0.04, 0.28);
    let density = params.leaf_density.clamp(0.0, 1.0);
    let mat = basal_mat(params, rng, tubes, radius * 0.86, 0.008);
    *main_tubes = 1;

    // Core dome: soft green cushion under the shoots, slightly smaller than
    // the full silhouette so the spires break the outline.
    let dome_segments = 7usize;
    let mut dome_spine = Vec::with_capacity(dome_segments + 1);
    let mut dome_radii = Vec::with_capacity(dome_segments + 1);
    for step in 0..=dome_segments {
        let t = step as f32 / dome_segments as f32;
        // Hemisphere profile: radius = r * cos(asin(t)) so the top closes over.
        let r = radius * (1.0 - t * t).sqrt() * 0.86;
        dome_spine.push(Vec3::Y * (0.004 + height * 0.9 * t));
        dome_radii.push(r.max(0.012));
    }
    let dome_phase = phase_of(params.seed, 2, Vec3::ZERO);
    push_flesh(
        flesh,
        dome_spine,
        dome_radii,
        12,
        Sway {
            start: 0.0,
            end: 0.0,
            phase_start: dome_phase,
            phase_end: dome_phase,
        },
        Some(mat),
        tinted(rng, [0.42, 0.66, 0.3], 0.06),
    );

    // Surface point sampler over the dome (upper hemisphere + skirt).
    let sample = |u: f32, v: f32| -> (Vec3, Vec3) {
        // u: 0..1 up the dome; v: 0..1 azimuth.
        let polar = u * std::f32::consts::FRAC_PI_2;
        let az = v * TAU;
        let r = radius * polar.cos();
        let y = 0.006 + height * polar.sin() * 0.92;
        let dir = Vec3::new(az.cos() * polar.cos(), polar.sin(), az.sin() * polar.cos());
        (Vec3::new(az.cos() * r, y, az.sin() * r), dir)
    };

    // Leafy spires: tiny upright shoots poking out of the cushion. Each is a
    // short flesh tube with a rounded tip.
    let spires = (70.0 + density * 130.0).round().clamp(50.0, 210.0) as usize;
    for i in 0..spires {
        let u = ((i as f32 * 0.618_034) % 1.0).powf(0.72) * 0.94;
        let v = (i as f32 * 0.754_877 + rng.range(-0.02, 0.02)).fract();
        let (base, dir) = sample(u, v);
        let out = safe_normalize(
            dir + Vec3::new(rng.range(-0.25, 0.25), 0.35, rng.range(-0.25, 0.25)),
            Vec3::Y,
        );
        let length = (0.018 + rng.range(0.0, 0.03)) * (1.0 + 0.35 * density);
        let start = base - dir * 0.004;
        let phase = phase_of(params.seed, 300 + i, base);
        push_flesh(
            flesh,
            vec![start, start + out * (length * 0.55), start + out * length],
            vec![0.0036, 0.0052, 0.0018],
            4,
            Sway {
                start: 0.02,
                end: 0.07,
                phase_start: phase,
                phase_end: phase,
            },
            Some(mat),
            tinted(rng, [0.7, 1.0, 0.46], 0.16),
        );
    }

    // Shoot cards: star moss close-ups in the leaf atlas, lying tangent to the
    // dome so the silhouette stays soft.
    let card_count = (40.0 + density * 70.0).round().clamp(30.0, 110.0) as usize;
    for i in 0..card_count {
        let u = ((i as f32 * 0.618_034 + 0.31) % 1.0).powf(0.8) * 0.9;
        let v = (i as f32 * 0.754_877 + 0.17).fract();
        let (base, dir) = sample(u, v);
        let normal = safe_normalize(dir + Vec3::Y * 0.3, Vec3::Y);
        let long_hint = safe_normalize(
            Vec3::new((v * TAU + 1.2).cos(), 0.5, (v * TAU + 1.2).sin()),
            Vec3::X,
        );
        let len = (0.022 + rng.range(0.0, 0.02)) * (1.0 + 0.3 * density);
        let center = base + normal * 0.006;
        push_leaf_card(
            cards,
            params.seed,
            i,
            mat,
            center,
            normal,
            long_hint,
            len,
            1.0,
            0.06,
            Vec3::ZERO,
            tinted(rng, [0.72, 1.0, 0.48], 0.14),
        );
    }
}

/// Lichen patch: flat, wavy crust lobes radiating over the mat, small scale
/// cards, and raised pale apothecia discs (flesh buttons) for the fruiting
/// bodies that make a lichen read as a lichen.
#[allow(clippy::too_many_arguments)]
fn build_lichen(
    params: &TreeParams,
    rng: &mut Rng,
    tubes: &mut Vec<FormTube>,
    ribbons: &mut Vec<FormRibbon>,
    cards: &mut Vec<FormCard>,
    flesh: &mut Vec<FormFlesh>,
    main_tubes: &mut usize,
) {
    let radius =
        (0.14 + params.spread.clamp(0.0, 1.0) * 0.22 + params.leaf_size.clamp(0.02, 0.4) * 0.26)
            .clamp(0.1, 0.62);
    let density = params.leaf_density.clamp(0.0, 1.0);
    let mat = basal_mat(params, rng, tubes, radius * 0.6, 0.006);
    *main_tubes = 1;

    // Crust lobes: flat ribbons that creep outward from the centre, their
    // widths swelling and pinching so the edge is lobed rather than round.
    let lobes = (9.0 + density * 9.0).round().clamp(7.0, 20.0) as usize;
    let segs = 7usize;
    for i in 0..lobes {
        let az = TAU * (i as f32 * 0.618_034) + rng.range(-0.22, 0.22);
        let out = Vec3::new(az.cos(), 0.0, az.sin());
        let side = Vec3::new(-az.sin(), 0.0, az.cos());
        let len = radius * rng.range(0.6, 1.08);
        let half_w = len * rng.range(0.16, 0.28);
        let bend = rng.range(-0.35, 0.35);
        let mut spine = Vec::with_capacity(segs + 1);
        let mut widths = Vec::with_capacity(segs + 1);
        for step in 0..=segs {
            let t = step as f32 / segs as f32;
            let p = out * (len * t) + side * (len * 0.16 * bend * t * t);
            // Lift the rim slightly and ripple the edge so the crust has relief.
            let lift = 0.004 + 0.006 * t * t + 0.003 * (t * 9.0 + i as f32).sin().abs();
            spine.push(Vec3::new(p.x, lift, p.z));
            // Lobed width: wide in the middle, pinched at the joints.
            let lobe_profile = (PI * (t * 0.92 + 0.04)).sin().max(0.12);
            let scallop = 0.72 + 0.28 * (t * 3.0 * PI + i as f32).cos().abs();
            widths.push((half_w * lobe_profile * scallop * 0.8).max(0.006));
        }
        let tint = tinted(rng, [0.96, 1.02, 0.78], 0.12);
        push_leaf_ribbon(
            ribbons,
            params.seed,
            i,
            mat,
            spine,
            widths,
            side,
            0.0,
            0.01,
            Vec3::ZERO,
            tint,
        );
    }

    // Scale cards: granular crust texture across the patch.
    let card_count = (30.0 + density * 50.0).round().clamp(24.0, 90.0) as usize;
    for i in 0..card_count {
        let az = TAU * (i as f32 * 0.618_034);
        let radial = radius * ((i as f32 + 0.5) / card_count as f32).sqrt() * rng.range(0.5, 0.95);
        let center = Vec3::new(
            az.cos() * radial,
            0.007 + rng.range(0.0, 0.004),
            az.sin() * radial,
        );
        let len = (0.026 + rng.range(0.0, 0.025)) * (1.0 + 0.3 * density);
        push_leaf_card(
            cards,
            params.seed,
            i,
            mat,
            center,
            Vec3::Y,
            Vec3::new(az.cos(), 0.1, az.sin()),
            len,
            0.9,
            0.02,
            Vec3::ZERO,
            tinted(rng, [1.0, 1.02, 0.8], 0.12),
        );
    }

    // Podetia: upright cup stalks (Cladonia-like) that lift the fruiting
    // discs clear of the crust, so the patch reads as a lichen and not a flat
    // mat, and the silhouette has real height.
    let podetia = (5.0 + density * 5.0).round().clamp(4.0, 12.0) as usize;
    for i in 0..podetia {
        let az = TAU * (i as f32 * 0.618_034 + 0.41);
        let radial = radius * (0.18 + 0.6 * ((i as f32 * 0.61) % 1.0));
        let base = Vec3::new(az.cos() * radial, 0.009, az.sin() * radial);
        let h = (0.085 + rng.range(0.0, 0.055)) * (0.85 + 0.3 * density);
        let lean = Vec3::new(rng.range(-0.015, 0.015), 0.0, rng.range(-0.015, 0.015));
        let r = (0.007 + rng.range(0.0, 0.003)) * (0.9 + 0.2 * density);
        let phase = phase_of(params.seed, 800 + i, base);
        push_flesh(
            flesh,
            vec![
                base,
                base + lean * 0.5 + Vec3::Y * (h * 0.5),
                base + lean + Vec3::Y * h,
            ],
            vec![r * 0.85, r * 0.7, r * 1.25],
            7,
            Sway {
                start: 0.0,
                end: 0.02,
                phase_start: phase,
                phase_end: phase,
            },
            Some(mat),
            tinted(rng, [1.0, 1.04, 0.82], 0.1),
        );
        // The cup rim carries a pale disc.
        let tip = base + lean + Vec3::Y * h;
        push_flesh(
            flesh,
            vec![tip - Vec3::Y * (r * 0.3), tip + Vec3::Y * (r * 0.6)],
            vec![r * 1.05, r * 0.95],
            8,
            Sway {
                start: 0.0,
                end: 0.02,
                phase_start: phase,
                phase_end: phase,
            },
            Some(mat),
            tinted(rng, [1.4, 1.34, 0.88], 0.08),
        );
    }

    // Apothecia: small raised discs (the lichen's fruiting bodies) in a pale
    // cream tint, sitting on the lobes.
    let apothecia = (14.0 + density * 18.0).round().clamp(10.0, 34.0) as usize;
    for i in 0..apothecia {
        let az = TAU * (i as f32 * 0.618_034 + 0.23);
        let radial = radius * (0.15 + 0.7 * ((i as f32 * 0.37) % 1.0));
        let p = Vec3::new(az.cos() * radial, 0.011, az.sin() * radial);
        let r = (0.007 + rng.range(0.0, 0.008)) * (0.9 + 0.25 * density);
        let phase = phase_of(params.seed, 600 + i, p);
        push_flesh(
            flesh,
            vec![p, p + Vec3::Y * (r * 0.9)],
            vec![r, r * 0.86],
            8,
            Sway {
                start: 0.0,
                end: 0.0,
                phase_start: phase,
                phase_end: phase,
            },
            Some(mat),
            tinted(rng, [1.36, 1.3, 0.86], 0.1),
        );
    }
}

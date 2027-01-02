//! Dedicated builders for the named tropical library species. Each one fills
//! the same tubes and leaf clusters as the generic forms in `forms.rs`, so
//! LODs, wind, materials, previews and exports work unchanged, but the plant
//! grows the way its real counterpart does: a monstera is a few long petioles
//! with one huge split leaf each, a banana is a pseudostem with arching
//! paddles, a palm and a tree fern carry paired pinnae along arching fronds,
//! red ti grows upright canes, hibiscus is a flowering shrub and clover is a
//! low carpet of trifoliate leaves.

use super::*;
use crate::tree::flower::Bloom;

/// The look of one species' blooms: petal and throat tints for the leaf
/// atlas, petal count, stamen, cup, reflex and pinwheel twist.
struct BloomStyle {
    petal_tint: [f32; 3],
    throat_tint: [f32; 3],
    cell: u32,
    petals: u32,
    stamen: f32,
    stamen_tint: [f32; 3],
    cup: f32,
    reflex: f32,
    swirl: f32,
}

/// Put one bloom on a short stalk that starts at `base` (the shoot or cane
/// tip) and runs along `dir`. The stalk is a real bark tube parented to the
/// shoot, so the bloom sits on the plant and bends with it.
#[allow(clippy::too_many_arguments)]
fn push_bloom(
    rng: &mut Rng,
    tubes: &mut Vec<FormTube>,
    blooms: &mut Vec<Bloom>,
    style: &BloomStyle,
    parent: usize,
    base: Vec3,
    dir: Vec3,
    size: f32,
    sway: f32,
    phase: f32,
    pivot: Vec3,
) {
    let dir = safe_normalize(dir, Vec3::Y);
    let stalk = (size * 0.50).clamp(0.012, 0.06);
    let mid = base + dir * (stalk * 0.5) + Vec3::Y * (stalk * 0.08);
    let head = base + dir * stalk;
    let radius = (size * 0.050).clamp(0.0012, 0.0045);
    push_tube(
        tubes,
        FormTube {
            spine: vec![base, mid, head],
            radii: vec![radius, radius * 0.9, radius * 0.8],
            sides: 5,
            cap_start: false,
            cap_end: true,
            uv_scale: 2.0,
            sway: Sway {
                start: sway * 0.80,
                end: sway + 0.05,
                phase_start: phase,
                phase_end: phase,
            },
            parent: Some(parent),
        },
    );
    // The bloom faces out along the stalk, turned a little upward.
    let normal = safe_normalize(dir + Vec3::Y * 0.12, dir);
    let turn = rng.range(0.0, TAU);
    let up = safe_normalize(
        Vec3::Y + Vec3::new(turn.cos(), 0.0, turn.sin()) * 0.25,
        Vec3::Z,
    );
    blooms.push(Bloom {
        center: head,
        normal,
        up,
        size,
        petals: style.petals,
        petal_tint: style.petal_tint,
        throat_tint: style.throat_tint,
        cell: style.cell,
        stamen: style.stamen,
        stamen_tint: style.stamen_tint,
        cup: style.cup,
        reflex: style.reflex,
        swirl: style.swirl,
        phase: rng.range(0.0, TAU),
        sway: sway + 0.05,
        pivot,
    });
}

/// Build a named species when `params.species_builder` asks for one. Returns
/// false when the name is empty or unknown, so the generic form runs instead.
pub(super) fn build_named(
    params: &TreeParams,
    rng: &mut Rng,
    tubes: &mut Vec<FormTube>,
    cards: &mut Vec<FormCard>,
    main_tubes: &mut usize,
    blooms: &mut Vec<Bloom>,
) -> bool {
    match params.species_builder.as_str() {
        "monstera" => build_petiole_rosette(
            params, rng, tubes, cards, main_tubes, 8, 14.0, 54.0, 1.0, 0.30,
        ),
        "calathea" => build_petiole_rosette(
            params, rng, tubes, cards, main_tubes, 17, 6.0, 40.0, 0.55, 0.16,
        ),
        "banana" => build_banana(params, rng, tubes, cards, main_tubes),
        "areca_palm" => build_frond_crown(
            params, rng, tubes, cards, main_tubes, 11.0, 6.0, 15.0, 7.0, 0.42, 30.0, 0.55, true,
        ),
        "tree_fern" => build_frond_crown(
            params, rng, tubes, cards, main_tubes, 9.0, 5.0, 19.0, 8.0, 1.05, 46.0, 0.62, false,
        ),
        "red_ti" => build_cane(params, rng, tubes, cards, blooms, main_tubes),
        "hibiscus" => build_hibiscus(params, rng, tubes, cards, blooms, main_tubes),
        "rhododendron" => build_rhododendron(params, rng, tubes, cards, blooms, main_tubes),
        "clover" => build_clover(params, rng, tubes, cards, main_tubes),
        _ => return false,
    }
    true
}

/// A blade normal that faces as far up as the leaf's long axis allows, with a
/// slight outward lean and jitter. Horizontal blades face the sky; hanging
/// blades turn their upper face outward, so they are seen from the side.
fn blade_normal(long_dir: Vec3, outward: Vec3, side: Vec3, rng: &mut Rng, bias: f32) -> Vec3 {
    let long_dir = safe_normalize(long_dir, outward);
    let mut up = Vec3::Y - long_dir * Vec3::Y.dot(long_dir);
    if up.length_squared() < 0.05 {
        up = outward - long_dir * outward.dot(long_dir);
    }
    let n = safe_normalize(up, Vec3::Y) + outward * bias + side * rng.range(-0.18, 0.18);
    safe_normalize(n, Vec3::Y)
}

/// Append one leaf cluster card with the species seed variation.
#[allow(clippy::too_many_arguments)]
fn push_leaf(
    params: &TreeParams,
    rng: &mut Rng,
    cards: &mut Vec<FormCard>,
    index: usize,
    center: Vec3,
    long_hint: Vec3,
    normal: Vec3,
    length: f32,
    width_ratio: f32,
    roll_range: f32,
    pitch_range: f32,
    sway: f32,
    pivot: Vec3,
    parent: usize,
    tint_amount: f32,
) {
    cards.push(FormCard {
        center,
        normal: safe_normalize(normal, Vec3::Y),
        length,
        width_ratio: width_ratio.clamp(0.05, 1.0),
        long_hint: safe_normalize(long_hint, Vec3::Z),
        angle: rng.range(-roll_range * 0.7, roll_range * 0.7),
        roll: rng.range(-roll_range, roll_range),
        pitch: rng.range(-pitch_range, pitch_range),
        sway,
        phase: phase_of(params.seed, index, center),
        pivot,
        parent,
        keep_key: keep_key(params.seed, index),
        tint: {
            let mut tint = tint_of(params.seed, index, (tint_amount * 1.6).clamp(0.05, 0.45));
            // A few leaves carry an accent: bronze-red new growth and warm
            // yellow leaves, so one plant is not one flat green. A splitmix
            // hash spreads the accents evenly over the leaf indices.
            let mut hash = (params.seed ^ 0x5EED_1234)
                .wrapping_add((index as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15));
            hash ^= hash >> 33;
            hash = hash.wrapping_mul(0xFF51_AFD7_ED55_8CCD);
            hash ^= hash >> 33;
            let accent = (hash >> 40) as f32 / (1u64 << 24) as f32;
            if accent < 0.035 {
                tint = [tint[0] * 6.0, tint[1] * 0.55, tint[2] * 0.55];
            } else if accent < 0.085 {
                tint = [tint[0] * 4.6, tint[1] * 1.10, tint[2] * 0.50];
            }
            tint
        },
        cell: index as u32 % 4,
    });
}

/// A rosette of petioles, each ending in one large leaf. Monstera uses a few
/// long, arching petioles with huge split leaves; calathea uses many shorter
/// petioles with broad upright leaves.
#[allow(clippy::too_many_arguments)]
fn build_petiole_rosette(
    params: &TreeParams,
    rng: &mut Rng,
    tubes: &mut Vec<FormTube>,
    cards: &mut Vec<FormCard>,
    main_tubes: &mut usize,
    petioles: usize,
    tilt_low: f32,
    tilt_high: f32,
    leaf_droop: f32,
    leaf_lift: f32,
) {
    let height = params.trunk_height.clamp(0.3, 8.0) * 0.94;
    let base_radius = params.base_radius.clamp(0.006, 0.5);
    let leaf_size = params.leaf_size.clamp(0.04, 3.0);
    let aspect = params.leaf_aspect.clamp(0.08, 1.0);
    let spread = params.spread.clamp(0.0, 1.0);
    let droop = params.branch_droop.clamp(0.0, 1.0);
    let sides = params.radial_segments.clamp(4, 8);
    // Per-plant variation: each plant leans, spreads and droops a little
    // differently from its own seed, so neighbours never look like copies.
    let spread = (spread + rng.range(-0.09, 0.09)).clamp(0.0, 1.0);
    let droop = (droop + rng.range(-0.10, 0.10)).clamp(0.0, 1.0);
    let segments = 7usize;
    let mut card_index = 0usize;
    *main_tubes = petioles;
    for p in 0..petioles {
        let az = TAU * (p as f32 * 0.618_034) + rng.range(-0.4, 0.4);
        let outward = Vec3::new(az.cos(), 0.0, az.sin());
        let side = Vec3::new(-az.sin(), 0.0, az.cos());
        let order = (p as f32 + 0.5) / petioles as f32;
        // Inner petioles stand more upright; outer ones lean further out.
        let start_tilt = (tilt_low
            + (tilt_high - tilt_low) * order
            + rng.range(-5.0, 5.0)
            + spread * 10.0 * (order - 0.5))
            .clamp(2.0, 82.0)
            .to_radians();
        let length = height * rng.range(0.82, 1.12) * (0.86 + 0.20 * spread);
        let bend = 0.24 + droop * 0.85 + rng.range(-0.08, 0.12);
        let mut spine = Vec::with_capacity(segments + 1);
        let mut radii = Vec::with_capacity(segments + 1);
        let root = outward * rng.range(0.008, 0.05) + Vec3::Y * 0.004;
        let mut point = root;
        spine.push(point);
        radii.push(base_radius);
        for step in 1..=segments {
            let t = (step as f32 - 0.5) / segments as f32;
            let angle = start_tilt + bend * t * t * 1.25;
            let wave = params.gnarl * 0.10 * (t * 3.0 + p as f32).sin();
            let dir = safe_normalize(
                outward * angle.sin() + Vec3::Y * angle.cos() + side * wave,
                Vec3::Y,
            );
            point += dir * (length / segments as f32);
            point.y = point.y.max(0.006);
            spine.push(point);
            radii.push((base_radius * (1.0 - 0.76 * t)).max(0.0025));
        }
        let phase = phase_of(params.seed, p * 13 + 5, root);
        let sway = Sway {
            start: 0.0,
            end: 0.58,
            phase_start: phase,
            phase_end: phase,
        };
        let tube = push_tube(
            tubes,
            FormTube {
                spine: spine.clone(),
                radii,
                sides,
                cap_start: false,
                cap_end: true,
                uv_scale: 2.0,
                sway,
                parent: None,
            },
        );
        let tip = spine[segments];
        let tangent = safe_normalize(tip - spine[segments - 1], Vec3::Y);
        // The blade points on along the petiole, spreading outward, and the
        // tip hangs down a little more on the drooping outer petioles.
        let leaf_length = leaf_size * rng.range(0.86, 1.20) * (1.0 + 0.10 * order);
        let long_dir = safe_normalize(
            tangent * 0.45 + outward * 0.55 + Vec3::NEG_Y * (leaf_droop * (0.25 + 0.45 * droop)),
            outward,
        );
        let normal = blade_normal(long_dir, outward, side, rng, 0.40 + leaf_lift);
        let center = tip + long_dir * (leaf_length * 0.40);
        card_index += 1;
        push_leaf(
            params,
            rng,
            cards,
            card_index,
            center,
            long_dir,
            normal,
            leaf_length,
            aspect,
            0.30 + 0.20 * order,
            0.26,
            0.22 + 0.42 * order,
            root,
            tube,
            0.16,
        );
    }
}

/// A banana: a thick sheath-ringed pseudostem carrying huge arching paddle
/// leaves, young upright leaves in the middle and old hanging ones outside.
fn build_banana(
    params: &TreeParams,
    rng: &mut Rng,
    tubes: &mut Vec<FormTube>,
    cards: &mut Vec<FormCard>,
    main_tubes: &mut usize,
) {
    let height = params.trunk_height.clamp(1.2, 30.0);
    let base_radius = params.base_radius.clamp(0.05, 1.5);
    let leaf_size = params.leaf_size.clamp(0.4, 5.0);
    let aspect = params.leaf_aspect.clamp(0.12, 1.0);
    let spread = params.spread.clamp(0.0, 1.0);
    let droop = params.branch_droop.clamp(0.0, 1.0);
    let sides = params.radial_segments.clamp(8, 14);
    // Per-plant variation from the plant's own seed: spread, droop and lean.
    let spread = (spread + rng.range(-0.09, 0.09)).clamp(0.0, 1.0);
    let droop = (droop + rng.range(-0.10, 0.10)).clamp(0.0, 1.0);
    let segments = 10usize;
    let lean = params.lean_degrees.to_radians();
    let seed_sway = (params.seed as f32 % 97.0) / 97.0 - 0.5;
    let mut spine = Vec::with_capacity(segments + 1);
    let mut radii = Vec::with_capacity(segments + 1);
    for step in 0..=segments {
        let t = step as f32 / segments as f32;
        let x = params.curve * height * 0.10 * t * t
            + lean.tan() * height * t * 0.40
            + seed_sway * height * 0.012 * (t * PI).sin();
        let z = params.curve * height * 0.04 * t * t - lean.tan() * height * t * 0.10;
        spine.push(Vec3::new(x, t * height, z));
        // A pseudostem swells in the middle of each sheath and narrows a
        // little toward the crown.
        let belly = 1.0 + 0.16 * (PI * (t * 1.15).min(1.0)).sin();
        radii.push(base_radius * (0.70 + 0.30 * (1.0 - t)) * belly);
    }
    let trunk_phase = phase_of(params.seed, 1, Vec3::ZERO);
    let trunk_sway = Sway {
        start: 0.0,
        end: 0.16,
        phase_start: trunk_phase,
        phase_end: trunk_phase,
    };
    push_tube(
        tubes,
        FormTube {
            spine: spine.clone(),
            radii: radii.clone(),
            sides,
            cap_start: true,
            cap_end: true,
            uv_scale: 0.5,
            sway: trunk_sway,
            parent: None,
        },
    );
    // Raised sheath collars read as the stacked leaf bases of a banana stem.
    let collars = ((height / 0.34).round() as usize).clamp(4, 22);
    let collar_sides = (sides * 3 / 4).clamp(6, 10);
    for r in 0..collars {
        let t = 0.06 + 0.86 * ((r as f32 + 0.5) / collars as f32);
        let (position, tangent) = sample_spine(&spine, t);
        let radius = sample_radius(&radii, t);
        let collar = vec![
            position - tangent * radius * 0.16,
            position,
            position + tangent * radius * 0.16,
        ];
        let collar_radii = vec![radius * 1.03, radius * 1.13, radius * 1.03];
        let sway_here = trunk_sway.start + (trunk_sway.end - trunk_sway.start) * t;
        push_tube(
            tubes,
            FormTube {
                spine: collar,
                radii: collar_radii,
                sides: collar_sides,
                cap_start: false,
                cap_end: false,
                uv_scale: 1.0,
                sway: Sway {
                    start: sway_here,
                    end: sway_here,
                    phase_start: trunk_phase,
                    phase_end: trunk_phase,
                },
                parent: Some(0),
            },
        );
    }
    *main_tubes = 1;

    let crown = spine[segments];
    // A banana carries many fronds at once: a full crown in two ranks, the
    // inner ones upright and the outer ones arching out.
    let leaves = (14.0 + params.leaf_density.clamp(0.0, 1.0) * 8.0)
        .round()
        .clamp(12.0, 22.0) as usize;
    let mut card_index = 0usize;
    for f in 0..leaves {
        let az = TAU * f as f32 / leaves as f32 + rng.range(-0.22, 0.22);
        let outward = Vec3::new(az.cos(), 0.0, az.sin());
        let side = Vec3::new(-az.sin(), 0.0, az.cos());
        // Young inner leaves stand up; old outer leaves arch out and hang,
        // with a second, fuller rank a little shorter between them.
        let rank = if f % 2 == 0 { 0.0 } else { 0.35 };
        let age = (f as f32 / (leaves - 1) as f32 + rank * 0.25).min(1.0);
        let start_angle = (16.0 + age * 38.0 + spread * 14.0 + rng.range(-5.0, 5.0))
            .clamp(4.0, 74.0)
            .to_radians();
        let arch = (0.42 + age * 0.42 + droop * 0.28 + rng.range(-0.06, 0.08)).clamp(0.2, 1.1);
        let petiole_length = height * (0.11 + 0.05 * age) * rng.range(0.90, 1.10);
        let root = crown + outward * (base_radius * 0.14) + Vec3::Y * 0.02;
        let petiole_segments = 4usize;
        let mut petiole_spine = Vec::with_capacity(petiole_segments + 1);
        let mut point = root;
        petiole_spine.push(point);
        for step in 1..=petiole_segments {
            let t = (step as f32 - 0.5) / petiole_segments as f32;
            let angle = start_angle + arch * 0.50 * t * t;
            let dir = safe_normalize(outward * angle.sin() + Vec3::Y * angle.cos(), Vec3::Y);
            point += dir * (petiole_length / petiole_segments as f32);
            petiole_spine.push(point);
        }
        let petiole_radius = base_radius * (0.26 + 0.06 * (1.0 - age));
        let petiole_radii: Vec<f32> = (0..=petiole_segments)
            .map(|step| {
                let t = step as f32 / petiole_segments as f32;
                (petiole_radius * (1.0 - 0.55 * t)).max(0.004)
            })
            .collect();
        let phase = phase_of(params.seed, f * 23 + 9, root);
        let sway = Sway {
            start: 0.16,
            end: 0.44,
            phase_start: phase,
            phase_end: phase,
        };
        let petiole = push_tube(
            tubes,
            FormTube {
                spine: petiole_spine,
                radii: petiole_radii,
                sides: 6,
                cap_start: false,
                cap_end: true,
                uv_scale: 2.0,
                sway,
                parent: Some(0),
            },
        );
        // The huge blade continues from the petiole tip: its midrib leaves at
        // the petiole angle plus the arch and can hang past vertical.
        let blade_angle = start_angle + arch * 0.46;
        let long_dir = safe_normalize(
            outward * blade_angle.sin() + Vec3::Y * blade_angle.cos() + side * rng.range(-0.1, 0.1),
            outward,
        );
        let length = leaf_size * rng.range(0.86, 1.16) * (0.86 + 0.22 * age);
        let normal = blade_normal(long_dir, outward, side, rng, 0.30 + 0.35 * age);
        let center = point + long_dir * (length * 0.40);
        card_index += 1;
        push_leaf(
            params,
            rng,
            cards,
            card_index,
            center,
            long_dir,
            normal,
            length,
            aspect,
            0.24,
            0.20,
            0.44 + 0.36 * age,
            root,
            petiole,
            0.14,
        );
    }
}

/// A palm or tree fern: a trunk (ringed or fibrous) carrying arching fronds,
/// each rachis lined with paired pinna leaves.
#[allow(clippy::too_many_arguments)]
fn build_frond_crown(
    params: &TreeParams,
    rng: &mut Rng,
    tubes: &mut Vec<FormTube>,
    cards: &mut Vec<FormCard>,
    main_tubes: &mut usize,
    fronds_base: f32,
    fronds_extra: f32,
    pairs_base: f32,
    pairs_extra: f32,
    frond_length_factor: f32,
    start_angle_degrees: f32,
    arch_factor: f32,
    ringed: bool,
) {
    let height = params.trunk_height.clamp(0.4, 30.0);
    let base_radius = params.base_radius.clamp(0.02, 1.0);
    let taper = params.taper.clamp(0.05, 1.0);
    let sides = params.radial_segments.clamp(6, 14);
    let segments = params.segments_per_branch.clamp(8, 16) as usize;
    // Per-plant variation from the plant's own seed: a wider taper range and
    // a small lean and curve shift, so no two neighbouring trunks match.
    let taper = (taper * rng.range(0.82, 1.18)).clamp(0.05, 1.0);
    let curve = params.curve * rng.range(0.80, 1.20);
    let lean = (params.lean_degrees + rng.range(-3.0, 3.0)).to_radians();
    let seed_sway = (params.seed as f32 % 97.0) / 97.0 - 0.5;
    let mut spine = Vec::with_capacity(segments + 1);
    let mut radii = Vec::with_capacity(segments + 1);
    for step in 0..=segments {
        let t = step as f32 / segments as f32;
        let x = curve * height * 0.13 * t * t
            + lean.tan() * height * t * 0.5
            + seed_sway * height * 0.018 * (t * PI).sin();
        let z = curve * height * 0.05 * t * t - lean.tan() * height * t * 0.18
            + seed_sway * height * 0.012 * (t * PI * 1.3).sin();
        spine.push(Vec3::new(x, t * height, z));
        let flare = 1.0 + 0.22 * (1.0 - t).powi(3);
        radii.push(base_radius * (taper + (1.0 - taper) * (1.0 - t).powf(0.9)) * flare);
    }
    let trunk_phase = phase_of(params.seed, 1, Vec3::ZERO);
    let trunk_sway = Sway {
        start: 0.0,
        end: 0.20,
        phase_start: trunk_phase,
        phase_end: trunk_phase,
    };
    push_tube(
        tubes,
        FormTube {
            spine: spine.clone(),
            radii: radii.clone(),
            sides,
            cap_start: true,
            cap_end: true,
            uv_scale: 0.5,
            sway: trunk_sway,
            parent: None,
        },
    );
    // Ringed palms get a raised collar every short step; tree ferns get
    // shorter, more crowded fibrous stubs.
    let spacing = if ringed { 0.42 } else { 0.16 };
    let rings = ((height / spacing).round() as usize).clamp(4, 40);
    let ring_sides = (sides * 3 / 4).clamp(5, 10);
    for r in 0..rings {
        let t = 0.05 + 0.9 * ((r as f32 + 0.5) / rings as f32);
        let (position, tangent) = sample_spine(&spine, t);
        let radius = sample_radius(&radii, t);
        let (half, swell) = if ringed {
            (radius * 0.20, 1.15)
        } else {
            (radius * 0.24, 1.22)
        };
        let collar = vec![
            position - tangent * half,
            position,
            position + tangent * half,
        ];
        let collar_radii = vec![radius * 1.02, radius * swell, radius * 1.02];
        let sway_here = trunk_sway.start + (trunk_sway.end - trunk_sway.start) * t;
        push_tube(
            tubes,
            FormTube {
                spine: collar,
                radii: collar_radii,
                sides: ring_sides,
                cap_start: false,
                cap_end: false,
                uv_scale: 1.0,
                sway: Sway {
                    start: sway_here,
                    end: sway_here,
                    phase_start: trunk_phase,
                    phase_end: trunk_phase,
                },
                parent: Some(0),
            },
        );
    }
    *main_tubes = 1;

    let crown = spine[segments];
    let fronds = (fronds_base + params.leaf_density.clamp(0.0, 1.0) * fronds_extra)
        .round()
        .clamp(6.0, 20.0) as usize;
    let frond_segments = (segments - 2).clamp(6, 12);
    let pairs = (pairs_base + params.leaf_density.clamp(0.0, 1.0) * pairs_extra)
        .round()
        .clamp(8.0, 28.0) as usize;
    let leaf_size = params.leaf_size.clamp(0.08, 2.5);
    let aspect = params.leaf_aspect.clamp(0.06, 1.0);
    let spread = params.spread.clamp(0.0, 1.0);
    let droop = params.branch_droop.clamp(0.0, 1.0);
    // Per-plant variation from the plant's own seed: frond count, spread,
    // droop and leaf size all move a little, so crowns never repeat.
    let fronds = (fronds as f32 + rng.range(-0.49, 0.49))
        .round()
        .clamp(6.0, 20.0) as usize;
    let spread = (spread + rng.range(-0.10, 0.10)).clamp(0.0, 1.0);
    let droop = (droop + rng.range(-0.10, 0.10)).clamp(0.0, 1.0);
    let leaf_size = leaf_size * rng.range(0.86, 1.14);
    let mut card_index = 0usize;
    for f in 0..fronds {
        let az = TAU * f as f32 / fronds as f32 + rng.range(-0.22, 0.22);
        let outward = Vec3::new(az.cos(), 0.0, az.sin());
        let side = Vec3::new(-az.sin(), 0.0, az.cos());
        // Alternate upright young fronds with arching old ones.
        let age = if f % 3 == 0 {
            0.15
        } else {
            (f as f32 / fronds as f32) * 0.85 + 0.15
        };
        let start_angle =
            (start_angle_degrees * (0.55 + 0.6 * age) + spread * 22.0 + rng.range(-6.0, 8.0))
                .clamp(8.0, 82.0)
                .to_radians();
        let arch = (arch_factor * (0.45 + 0.75 * age) * 55.0 * (0.55 + droop * 0.75)
            + rng.range(-8.0, 10.0))
        .max(14.0)
        .to_radians();
        let length = height * frond_length_factor * rng.range(0.86, 1.12) * (0.92 + 0.16 * age);
        let root = crown + outward * (base_radius * 0.12) + Vec3::Y * 0.02;
        let mut frond_spine = Vec::with_capacity(frond_segments + 1);
        let mut point = root;
        frond_spine.push(point);
        for step in 1..=frond_segments {
            let t = (step as f32 - 0.5) / frond_segments as f32;
            let angle = start_angle + arch * t.powf(1.3);
            let dir = safe_normalize(
                outward * angle.sin()
                    + Vec3::Y * angle.cos()
                    + side * (params.gnarl * 0.06 * (t * 3.0 + f as f32).sin()),
                Vec3::Y,
            );
            point += dir * (length / frond_segments as f32);
            point.y = point.y.max(0.02);
            frond_spine.push(point);
        }
        let frond_radii: Vec<f32> = (0..=frond_segments)
            .map(|step| {
                let t = step as f32 / frond_segments as f32;
                ((0.012 + base_radius * 0.10) * (1.0 - 0.88 * t)).max(0.0035)
            })
            .collect();
        let phase = phase_of(params.seed, f * 29 + 11, root);
        let frond_sway = Sway {
            start: 0.18,
            end: 0.94,
            phase_start: phase,
            phase_end: phase,
        };
        let frond_tube = push_tube(
            tubes,
            FormTube {
                spine: frond_spine.clone(),
                radii: frond_radii,
                sides: params.radial_segments.clamp(3, 8),
                cap_start: false,
                cap_end: true,
                uv_scale: 2.0,
                sway: frond_sway,
                parent: Some(0),
            },
        );
        let normal_tilt = 0.14 + 0.10 * droop;
        for k in 0..pairs {
            let t = 0.14 + 0.84 * ((k as f32 + 0.5) / pairs as f32);
            let (position, tangent) = sample_spine(&frond_spine, t);
            let profile = (PI * t).max(0.16).sin().powf(0.62);
            let pinna_length = leaf_size * (0.42 + 0.72 * profile) * rng.range(0.86, 1.14);
            let width_ratio = aspect * (0.86 + 0.22 * profile);
            for sign in [-1.0f32, 1.0f32] {
                let hang = 0.10 + 0.34 * droop + 0.22 * (1.0 - profile);
                let long_hint = safe_normalize(
                    side * sign + tangent * 0.46 + Vec3::NEG_Y * hang + outward * 0.08,
                    side * sign,
                );
                let normal = safe_normalize(
                    Vec3::Y * 0.74 + tangent * 0.20 + side * sign * 0.16,
                    Vec3::Y,
                );
                let center = position + long_hint * (pinna_length * 0.43) - Vec3::Y * 0.006;
                card_index += 1;
                push_leaf(
                    params,
                    rng,
                    cards,
                    card_index,
                    center,
                    long_hint,
                    normal,
                    pinna_length,
                    width_ratio,
                    normal_tilt,
                    0.18,
                    0.16 + 0.78 * t,
                    root,
                    frond_tube,
                    0.14,
                );
            }
        }
    }
}

/// Red ti: a clump of upright canes with burgundy leaves spiralling up their
/// upper two thirds.
fn build_cane(
    params: &TreeParams,
    rng: &mut Rng,
    tubes: &mut Vec<FormTube>,
    cards: &mut Vec<FormCard>,
    blooms: &mut Vec<Bloom>,
    main_tubes: &mut usize,
) {
    let height = params.trunk_height.clamp(0.3, 5.0);
    let base_radius = params.base_radius.clamp(0.008, 0.35);
    // Plant fill: smaller, denser leaves and more side branching so the shrub
    // closes bare twig gaps; crown spread varies with the seed.
    let fill = if params.leaf_fill.is_finite() {
        params.leaf_fill.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let leaf_size = params.leaf_size.clamp(0.05, 1.5) * (1.0 - 0.28 * fill);
    let aspect = params.leaf_aspect.clamp(0.10, 1.0);
    let lean = params.lean_degrees.to_radians();
    let density = params.leaf_density.clamp(0.0, 1.0);
    let seed_spread = 0.84 + 0.34 * (phase_of(params.seed, 3, Vec3::ZERO) / TAU);
    let canes = (3.0 + density * 4.0).round().clamp(2.0, 7.0) as usize;
    let segments = params.segments_per_branch.clamp(5, 10) as usize;
    let sides = params.radial_segments.clamp(5, 8);
    let mut card_index = 0usize;
    *main_tubes = canes;
    // Red ti's own bloom: a small five-petal pale pink flower with a warm
    // yellow throat and a short yellow stamen, about a third of a leaf long.
    // The leaf shader multiplies the bloom colour by the leaf colour, which is
    // linear ([0.162, 0.0116, 0.0241] for the species library leaf), so these
    // tints are the linear petal colour divided by that leaf colour.
    let bloom_style = BloomStyle {
        petal_tint: [5.5, 14.6, 6.1],
        throat_tint: [6.17, 55.0, 2.6],
        cell: 0,
        petals: 5,
        stamen: 0.40,
        stamen_tint: [6.17, 64.7, 1.95],
        cup: 0.45,
        reflex: -0.22,
        swirl: 0.50,
    };
    for c in 0..canes {
        let az = TAU * c as f32 / canes as f32 + rng.range(-0.45, 0.45);
        let outward = Vec3::new(az.cos(), 0.0, az.sin());
        let side = Vec3::new(-az.sin(), 0.0, az.cos());
        let fan = (rng.range(0.10, 0.34) + lean * 0.5) * seed_spread;
        let length = height * rng.range(0.72, 1.12);
        let root = outward * rng.range(0.02, 0.09) + Vec3::Y * 0.004;
        let mut spine = Vec::with_capacity(segments + 1);
        let mut radii = Vec::with_capacity(segments + 1);
        let mut point = root;
        spine.push(point);
        radii.push(base_radius);
        for step in 1..=segments {
            let t = (step as f32 - 0.5) / segments as f32;
            let angle = fan * (0.35 + t);
            let wave = params.gnarl * 0.08 * (t * 2.6 + c as f32).sin();
            let dir = safe_normalize(
                outward * angle.sin() + Vec3::Y * angle.cos() + side * wave,
                Vec3::Y,
            );
            point += dir * (length / segments as f32);
            spine.push(point);
            radii.push((base_radius * (1.0 - 0.76 * t)).max(0.003));
        }
        let phase = phase_of(params.seed, c * 19 + 3, root);
        let sway = Sway {
            start: 0.0,
            end: 0.46,
            phase_start: phase,
            phase_end: phase,
        };
        let cane = push_tube(
            tubes,
            FormTube {
                spine: spine.clone(),
                radii,
                sides,
                cap_start: true,
                cap_end: true,
                uv_scale: 2.0,
                sway,
                parent: None,
            },
        );
        let nodes = (10.0 + density * 8.0 + fill * 8.0).round().clamp(8.0, 28.0) as usize;
        let cane_radius = base_radius * 0.6;
        for n in 0..nodes {
            let t = 0.24 + 0.74 * ((n as f32 + 0.5) / nodes as f32);
            let (position, tangent) = sample_spine(&spine, t);
            let leaf_az = TAU * (n as f32 * 0.381_966) + c as f32 * 1.3 + rng.range(-0.22, 0.22);
            let leaf_out = Vec3::new(leaf_az.cos(), 0.0, leaf_az.sin());
            let leaf_length = leaf_size * rng.range(0.82, 1.20) * (1.04 - 0.30 * t);
            let lift = 0.62 - 0.42 * t;
            let long_dir =
                safe_normalize(leaf_out * 0.82 + Vec3::Y * lift + tangent * 0.25, leaf_out);
            let normal = blade_normal(long_dir, leaf_out, tangent.cross(leaf_out), rng, 0.42);
            let center = position + leaf_out * (cane_radius + leaf_length * 0.40) + Vec3::Y * 0.008;
            card_index += 1;
            push_leaf(
                params,
                rng,
                cards,
                card_index,
                center,
                long_dir,
                normal,
                leaf_length,
                aspect,
                0.30,
                0.24,
                0.12 + 0.42 * t,
                root,
                cane,
                0.22,
            );
        }
        // One new flush of small upright leaves at the cane tip; fill adds
        // more, and a pair of side twiglets covers the lower cane.
        let tip = spine[segments];
        let flush = 3 + (fill * 2.0).round() as usize;
        for k in 0..flush {
            let az = TAU * k as f32 / 3.0 + c as f32 * 0.9 + rng.range(-0.3, 0.3);
            let leaf_out = Vec3::new(az.cos(), 0.0, az.sin());
            let leaf_length = leaf_size * rng.range(0.42, 0.58);
            let long_dir = safe_normalize(leaf_out * 0.35 + Vec3::Y * 0.9, Vec3::Y);
            let normal = safe_normalize(Vec3::Y * 0.7 + leaf_out * 0.6, Vec3::Y);
            card_index += 1;
            push_leaf(
                params,
                rng,
                cards,
                card_index,
                tip + Vec3::Y * (leaf_length * 0.35) + leaf_out * (leaf_length * 0.18),
                long_dir,
                normal,
                leaf_length,
                aspect,
                0.25,
                0.2,
                0.48,
                tip,
                cane,
                0.18,
            );
        }
        if fill > 0.2 {
            for side_k in 0..2 {
                let side_az = az + if side_k == 0 { 1.15 } else { -1.15 } + rng.range(-0.2, 0.2);
                let side_out = Vec3::new(side_az.cos(), 0.0, side_az.sin());
                let (at, _) = sample_spine(&spine, 0.3 + 0.3 * side_k as f32);
                let side_len = length * (0.14 + 0.06 * fill);
                let side_tip = at + side_out * side_len + Vec3::Y * (side_len * 0.3);
                let side_tube = push_tube(
                    tubes,
                    FormTube {
                        spine: vec![at, at.lerp(side_tip, 0.5) + Vec3::Y * 0.02, side_tip],
                        radii: vec![cane_radius * 0.5, base_radius * 0.22, base_radius * 0.10],
                        sides: 4,
                        cap_start: false,
                        cap_end: true,
                        uv_scale: 2.0,
                        sway: Sway {
                            start: 0.3,
                            end: 0.55,
                            phase_start: phase,
                            phase_end: phase,
                        },
                        parent: Some(cane),
                    },
                );
                for leaf_k in 0..3 {
                    let lx_az = side_az + (leaf_k as f32 - 1.0) * 1.5 + rng.range(-0.25, 0.25);
                    let lx_out = Vec3::new(lx_az.cos(), 0.0, lx_az.sin());
                    let lx_len = leaf_size * rng.range(0.62, 0.86);
                    let point = at.lerp(side_tip, 0.25 + 0.3 * leaf_k as f32);
                    card_index += 1;
                    push_leaf(
                        params,
                        rng,
                        cards,
                        card_index,
                        point + lx_out * (lx_len * 0.4),
                        lx_out * 0.88 + Vec3::Y * 0.25,
                        Vec3::Y * 0.85 + lx_out * 0.35,
                        lx_len,
                        aspect,
                        0.28,
                        0.22,
                        0.42,
                        at,
                        side_tube,
                        0.20,
                    );
                }
            }
        }
        // A small spray of blooms at the growing point: each one stands on its
        // own short stalk from the cane tip, so it sits on the plant.
        for k in 0..3 {
            let az = TAU * k as f32 / 3.0 + c as f32 * 1.3 + 0.5 + rng.range(-0.25, 0.25);
            let out = Vec3::new(az.cos(), 0.0, az.sin());
            let dir = safe_normalize(out * 0.40 + Vec3::Y * 0.92, Vec3::Y);
            let size = leaf_size * rng.range(0.13, 0.16);
            push_bloom(
                rng,
                tubes,
                blooms,
                &bloom_style,
                cane,
                tip + out * 0.006,
                dir,
                size,
                0.48,
                phase,
                tip,
            );
        }
    }
}

/// A hibiscus: a leafy flowering shrub with broad heart leaves and bright red
/// five-petal blooms at the stem tips and side shoots.
fn build_hibiscus(
    params: &TreeParams,
    rng: &mut Rng,
    tubes: &mut Vec<FormTube>,
    cards: &mut Vec<FormCard>,
    blooms: &mut Vec<Bloom>,
    main_tubes: &mut usize,
) {
    let height = params.trunk_height.clamp(0.3, 5.0);
    let base_radius = params.base_radius.clamp(0.008, 0.35);
    // Plant fill: smaller, denser leaves and more side branching so the shrub
    // closes its bare twig gaps. Crown shape and spread vary with the seed.
    let fill = if params.leaf_fill.is_finite() {
        params.leaf_fill.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let leaf_size = params.leaf_size.clamp(0.05, 1.2) * (1.0 - 0.30 * fill);
    // A fuller shrub carries thinner canes so the leaf mass, not bare wood,
    // fills the frame.
    let stem_radius = base_radius * (1.0 - 0.26 * fill);
    let aspect = params.leaf_aspect.clamp(0.10, 1.0);
    let density = params.leaf_density.clamp(0.0, 1.0);
    let seed_spread = 0.84 + 0.34 * (phase_of(params.seed, 3, Vec3::ZERO) / TAU);
    let seed_height = 0.92 + 0.16 * (phase_of(params.seed, 7, Vec3::ZERO) / TAU);
    let height = height * seed_height;
    let stems = (3.0 + density * 3.0).round().clamp(2.0, 6.0) as usize;
    let segments = 7usize;
    let sides = params.radial_segments.clamp(5, 8);
    let mut card_index = 0usize;
    *main_tubes = stems;

    // The hibiscus bloom: five broad warm red-orange petals with a yellow
    // centre and a long yellow stamen column. The leaf shader multiplies the
    // bloom colour by the leaf colour, which is linear ([0.0269, 0.162,
    // 0.0241] for the species library leaf), so these tints are the linear
    // petal colour divided by that leaf colour: the petal reads as an actual
    // red-orange and never clips.
    let bloom_style = BloomStyle {
        petal_tint: [
            params.flower_tint[0] * 10.9,
            params.flower_tint[1] * 1.58,
            params.flower_tint[2] * 1.40,
        ],
        throat_tint: [
            params.flower_tint[0] * 10.9,
            2.8 + params.flower_tint[1] * 2.2,
            0.7 + params.flower_tint[2] * 1.34,
        ],
        cell: 2,
        petals: 5,
        stamen: 0.60,
        stamen_tint: [
            params.flower_tint[0] * 10.9,
            3.3 + params.flower_tint[1] * 2.56,
            1.2 + params.flower_tint[2] * 1.74,
        ],
        cup: 0.55,
        reflex: -0.16,
        swirl: 0.34,
    };

    for s in 0..stems {
        let az = TAU * s as f32 / stems as f32 + rng.range(-0.4, 0.4);
        let outward = Vec3::new(az.cos(), 0.0, az.sin());
        let side = Vec3::new(-az.sin(), 0.0, az.cos());
        let fan = (rng.range(0.16, 0.42) + params.spread.clamp(0.0, 1.0) * 0.25) * seed_spread;
        let length = height * rng.range(0.78, 1.12);
        let root = outward * rng.range(0.02, 0.08) + Vec3::Y * 0.004;
        let mut spine = Vec::with_capacity(segments + 1);
        let mut radii = Vec::with_capacity(segments + 1);
        let mut point = root;
        spine.push(point);
        radii.push(stem_radius);
        for step in 1..=segments {
            let t = (step as f32 - 0.5) / segments as f32;
            let angle = fan * (0.4 + 0.9 * t);
            let wave = params.gnarl * 0.10 * (t * 3.0 + s as f32).sin();
            let dir = safe_normalize(
                outward * angle.sin() + Vec3::Y * angle.cos() + side * wave,
                Vec3::Y,
            );
            point += dir * (length / segments as f32);
            spine.push(point);
            radii.push((stem_radius * (1.0 - 0.68 * t)).max(0.003));
        }
        let phase = phase_of(params.seed, s * 21 + 5, root);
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
                sides,
                cap_start: true,
                cap_end: true,
                uv_scale: 2.0,
                sway,
                parent: None,
            },
        );
        let nodes = (7.0 + density * 6.0 + fill * 9.0).round().clamp(6.0, 26.0) as usize;
        // Fill wraps two to three leaves around every node so no length of
        // cane shows as a bare stick.
        let per_node = if fill > 0.15 {
            2 + (fill * 1.3).round() as usize
        } else {
            1
        };
        for n in 0..nodes {
            let t = 0.07 + 0.90 * ((n as f32 + 0.5) / nodes as f32);
            let (position, tangent) = sample_spine(&spine, t);
            for ring in 0..per_node {
                let leaf_az = TAU * (n as f32 * 0.381_966 + ring as f32 / per_node as f32)
                    + s as f32 * 1.1
                    + rng.range(-0.25, 0.25);
                let leaf_out = Vec3::new(leaf_az.cos(), 0.0, leaf_az.sin());
                let leaf_length = leaf_size * rng.range(0.84, 1.20) * (1.04 - 0.22 * t);
                let long_dir = safe_normalize(
                    leaf_out * 0.85 + Vec3::Y * (0.30 - 0.25 * t) + tangent * 0.2,
                    leaf_out,
                );
                let normal = blade_normal(long_dir, leaf_out, tangent.cross(leaf_out), rng, 0.40);
                let center = position + leaf_out * (leaf_length * 0.42) + Vec3::Y * 0.01;
                card_index += 1;
                push_leaf(
                    params,
                    rng,
                    cards,
                    card_index,
                    center,
                    long_dir,
                    normal,
                    leaf_length,
                    aspect,
                    0.30,
                    0.24,
                    0.18 + 0.44 * t,
                    root,
                    stem,
                    0.16,
                );
            }
        }
        // Side shoots with their own leaves and a bloom at the tip. Fill adds
        // more shoots and a small twiglet on each, so no stretch of stem stays
        // bare between the leaf clusters.
        let shoots = (2 + (n_f32(density) * 2.0 + fill * 3.0).round() as usize).clamp(2, 8);
        for k in 0..shoots {
            let t = 0.34 + 0.42 * (k as f32 + 0.5) / shoots as f32;
            let (position, _tangent) = sample_spine(&spine, t);
            let shoot_az = az + if k % 2 == 0 { 1.1 } else { -1.1 } + rng.range(-0.3, 0.3);
            let shoot_out = Vec3::new(shoot_az.cos(), 0.0, shoot_az.sin());
            let shoot_len = height * rng.range(0.12, 0.21);
            let tip = position + shoot_out * shoot_len + Vec3::Y * (shoot_len * 0.35);
            let mid = position + shoot_out * (shoot_len * 0.5) + Vec3::Y * (shoot_len * 0.12);
            let shoot_tube = push_tube(
                tubes,
                FormTube {
                    spine: vec![position, mid, tip],
                    radii: vec![stem_radius * 0.5, stem_radius * 0.38, stem_radius * 0.22],
                    sides: 5,
                    cap_start: false,
                    cap_end: true,
                    uv_scale: 2.0,
                    sway: Sway {
                        start: 0.3,
                        end: 0.62,
                        phase_start: phase,
                        phase_end: phase,
                    },
                    parent: Some(stem),
                },
            );
            let shoot_leaves = 3 + (fill * 4.0).round() as usize;
            for leaf_k in 0..shoot_leaves {
                let lx_az = shoot_az
                    + (leaf_k as f32 - (shoot_leaves as f32 - 1.0) * 0.5) * 1.35
                    + rng.range(-0.3, 0.3);
                let lx_out = Vec3::new(lx_az.cos(), 0.0, lx_az.sin());
                let lx_len = leaf_size * rng.range(0.78, 1.0);
                let frac = 0.20 + 0.62 * (leaf_k as f32 / (shoot_leaves.max(2) - 1) as f32);
                let at = position.lerp(tip, frac);
                card_index += 1;
                push_leaf(
                    params,
                    rng,
                    cards,
                    card_index,
                    at + lx_out * (lx_len * 0.42),
                    lx_out * 0.9 + Vec3::Y * 0.15,
                    Vec3::Y * 0.85 + lx_out * 0.35,
                    lx_len,
                    aspect,
                    0.30,
                    0.24,
                    0.42 + 0.2 * leaf_k as f32,
                    position,
                    shoot_tube,
                    0.16,
                );
            }
            // Fill adds a short twiglet off the shoot with its own leaves, so
            // the twig gap between the shoot and the stem is covered.
            if fill > 0.15 {
                let twig_az =
                    shoot_az + if k % 2 == 0 { 0.85 } else { -0.85 } + rng.range(-0.25, 0.25);
                let twig_out = Vec3::new(twig_az.cos(), 0.0, twig_az.sin());
                let twig_len = shoot_len * (0.45 + 0.25 * fill);
                let twig_tip = mid + twig_out * twig_len + Vec3::Y * (twig_len * 0.28);
                let twig_mid = mid + twig_out * (twig_len * 0.5) + Vec3::Y * (twig_len * 0.08);
                let twig_tube = push_tube(
                    tubes,
                    FormTube {
                        spine: vec![mid, twig_mid, twig_tip],
                        radii: vec![stem_radius * 0.26, stem_radius * 0.2, stem_radius * 0.12],
                        sides: 4,
                        cap_start: false,
                        cap_end: true,
                        uv_scale: 2.0,
                        sway: Sway {
                            start: 0.4,
                            end: 0.66,
                            phase_start: phase,
                            phase_end: phase,
                        },
                        parent: Some(shoot_tube),
                    },
                );
                for twig_k in 0..2 {
                    let tx_az = twig_az + (twig_k as f32 - 0.5) * 2.0 + rng.range(-0.3, 0.3);
                    let tx_out = Vec3::new(tx_az.cos(), 0.0, tx_az.sin());
                    let tx_len = leaf_size * rng.range(0.72, 0.95);
                    card_index += 1;
                    push_leaf(
                        params,
                        rng,
                        cards,
                        card_index,
                        mid.lerp(twig_tip, 0.4 + 0.42 * twig_k as f32) + tx_out * (tx_len * 0.4),
                        tx_out * 0.9 + Vec3::Y * 0.18,
                        Vec3::Y * 0.85 + tx_out * 0.38,
                        tx_len,
                        aspect,
                        0.30,
                        0.24,
                        0.5,
                        mid,
                        twig_tube,
                        0.16,
                    );
                }
            }
            // A bloom at the shoot tip, on its own short stalk that starts
            // right at the tip, so it sits on the branch.
            let bloom_size = leaf_size * rng.range(0.34, 0.40);
            push_bloom(
                rng,
                tubes,
                blooms,
                &bloom_style,
                shoot_tube,
                tip,
                safe_normalize(shoot_out * 0.62 + Vec3::Y * 0.78, Vec3::Y),
                bloom_size,
                0.62,
                phase,
                tip,
            );
        }
        // A crown bloom at the stem tip.
        let tip = spine[segments];
        let bloom_size = leaf_size * rng.range(0.36, 0.42);
        push_bloom(
            rng,
            tubes,
            blooms,
            &bloom_style,
            stem,
            tip,
            safe_normalize(outward * 0.55 + Vec3::Y * 0.80, Vec3::Y),
            bloom_size,
            0.56,
            phase,
            tip,
        );
    }
}

fn n_f32(value: f32) -> f32 {
    value
}

/// Clover: a low carpet of trifoliate heart leaflets on thin petioles with a
/// few pale bloom heads.
fn build_clover(
    params: &TreeParams,
    rng: &mut Rng,
    tubes: &mut Vec<FormTube>,
    cards: &mut Vec<FormCard>,
    main_tubes: &mut usize,
) {
    let spread = params.spread.clamp(0.1, 1.0);
    let leaf_size = params.leaf_size.clamp(0.02, 0.4);
    let aspect = params.leaf_aspect.clamp(0.3, 1.0);
    let density = params.leaf_density.clamp(0.0, 1.0);
    let radius = 0.16 + 0.26 * spread;
    let plants = (22.0 + density * 20.0).round().clamp(12.0, 44.0) as usize;
    let mut card_index = 0usize;
    *main_tubes = 1;
    for i in 0..plants {
        let az = TAU * (i as f32 * 0.618_034) + rng.range(-0.35, 0.35);
        let reach = radius * ((i as f32 + 0.5) / plants as f32).sqrt() * rng.range(0.72, 1.05);
        let outward = Vec3::new(az.cos(), 0.0, az.sin());
        let side = Vec3::new(-az.sin(), 0.0, az.cos());
        let root = outward * reach + Vec3::Y * 0.004;
        let stalk_height = leaf_size * rng.range(1.0, 1.9) * (1.0 + 0.35 * density);
        let lean = outward * (stalk_height * rng.range(0.10, 0.45));
        let mid = root + Vec3::Y * (stalk_height * 0.55) + lean * 0.35;
        let top = root + Vec3::Y * stalk_height + lean;
        let phase = phase_of(params.seed, i * 17 + 1, root);
        let stalk = push_tube(
            tubes,
            FormTube {
                spine: vec![root, mid, top],
                radii: vec![0.0038, 0.0030, 0.0022],
                sides: 4,
                cap_start: false,
                cap_end: false,
                uv_scale: 2.0,
                sway: Sway {
                    start: 0.0,
                    end: 0.34,
                    phase_start: phase,
                    phase_end: phase,
                },
                parent: None,
            },
        );
        // Three heart leaflets around the petiole top.
        let base_az = rng.range(0.0, TAU);
        for k in 0..3 {
            let leaf_az = base_az + TAU * k as f32 / 3.0 + rng.range(-0.16, 0.16);
            let leaf_out = Vec3::new(leaf_az.cos(), 0.0, leaf_az.sin());
            let leaf_length = leaf_size * rng.range(0.85, 1.15);
            let long_dir = safe_normalize(
                leaf_out * 0.92 + Vec3::Y * (0.22 + rng.range(-0.08, 0.10)),
                leaf_out,
            );
            let normal = safe_normalize(Vec3::Y * 0.92 + leaf_out * 0.22 + side * 0.05, Vec3::Y);
            let center = top + leaf_out * (leaf_length * 0.36) + Vec3::Y * 0.004;
            card_index += 1;
            push_leaf(
                params,
                rng,
                cards,
                card_index,
                center,
                long_dir,
                normal,
                leaf_length,
                aspect,
                0.24,
                0.16,
                0.34,
                root,
                stalk,
                0.16,
            );
        }
        // Every third plant carries a pale pink-white bloom head.
        if i % 3 == 0 {
            let head = leaf_size * rng.range(0.75, 1.05);
            let tint = params.flower_tint;
            card_index += 1;
            cards.push(FormCard {
                center: top + Vec3::Y * (head * 0.42),
                normal: Vec3::Y,
                length: head,
                width_ratio: 0.85,
                long_hint: outward,
                angle: rng.range(0.0, TAU),
                roll: rng.range(-0.2, 0.2),
                pitch: rng.range(-0.2, 0.2),
                sway: 0.36,
                phase: phase_of(params.seed, 700 + i, top),
                pivot: top,
                parent: stalk,
                keep_key: keep_key(params.seed, 700 + i),
                tint: [tint[0] * 0.8, tint[1] * 0.8, tint[2] * 0.8],
                cell: (10 + (i % 2) as u32 * 4) % 16,
            });
        }
    }
}

/// A rhododendron: a rounded evergreen dome of bowing woody stems, each
/// carrying whorls of broad leathery leaves along its length and a truss of
/// funnel-shaped pink-magenta blooms at the tip. Unlike the upright hibiscus
/// canes, the stems recurve upward at the tip so the shrub reads as one dome.
fn build_rhododendron(
    params: &TreeParams,
    rng: &mut Rng,
    tubes: &mut Vec<FormTube>,
    cards: &mut Vec<FormCard>,
    blooms: &mut Vec<Bloom>,
    main_tubes: &mut usize,
) {
    let height = params.trunk_height.clamp(0.4, 4.0);
    let base_radius = params.base_radius.clamp(0.008, 0.30);
    let fill = if params.leaf_fill.is_finite() {
        params.leaf_fill.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let leaf_size = params.leaf_size.clamp(0.06, 0.9) * (1.0 - 0.22 * fill);
    let stem_radius = base_radius * (1.0 - 0.22 * fill);
    let aspect = params.leaf_aspect.clamp(0.14, 0.8);
    let density = params.leaf_density.clamp(0.0, 1.0);
    let seed_spread = 0.88 + 0.26 * (phase_of(params.seed, 5, Vec3::ZERO) / TAU);
    let seed_height = 0.92 + 0.16 * (phase_of(params.seed, 11, Vec3::ZERO) / TAU);
    let height = height * seed_height;
    let stems = (4.0 + density * 3.0).round().clamp(3.0, 8.0) as usize;
    let segments = 8usize;
    let sides = params.radial_segments.clamp(5, 8);
    let mut card_index = 0usize;
    *main_tubes = stems;

    let bloom_style = BloomStyle {
        petal_tint: [
            params.flower_tint[0] * 10.9,
            params.flower_tint[1] * 1.58,
            params.flower_tint[2] * 1.40,
        ],
        throat_tint: [
            params.flower_tint[0] * 10.9,
            2.6 + params.flower_tint[1] * 2.2,
            1.4 + params.flower_tint[2] * 1.34,
        ],
        cell: 3,
        petals: 5,
        stamen: 0.52,
        stamen_tint: [
            params.flower_tint[0] * 10.9,
            3.1 + params.flower_tint[1] * 2.56,
            1.8 + params.flower_tint[2] * 1.74,
        ],
        cup: 0.68,
        reflex: -0.22,
        swirl: 0.18,
    };

    for s in 0..stems {
        let az = TAU * s as f32 / stems as f32 + rng.range(-0.35, 0.35);
        let outward = Vec3::new(az.cos(), 0.0, az.sin());
        let side = Vec3::new(-az.sin(), 0.0, az.cos());
        let fan = (rng.range(0.34, 0.56) + params.spread.clamp(0.0, 1.0) * 0.26) * seed_spread;
        let length = height * rng.range(0.84, 1.08);
        let root = outward * rng.range(0.03, 0.10) + Vec3::Y * 0.004;
        let mut spine = Vec::with_capacity(segments + 1);
        let mut radii = Vec::with_capacity(segments + 1);
        let mut point = root;
        spine.push(point);
        radii.push(stem_radius);
        for step in 1..=segments {
            let t = (step as f32 - 0.5) / segments as f32;
            // Bow out through the middle, then turn up at the tip: a dome.
            let angle = fan * (0.25 + 0.95 * (1.0 - t).powf(1.4));
            let wave = params.gnarl * 0.09 * (t * 3.0 + s as f32 * 1.3).sin();
            let dir = safe_normalize(
                outward * angle.sin() + Vec3::Y * angle.cos() + side * wave,
                Vec3::Y,
            );
            point += dir * (length / segments as f32);
            spine.push(point);
            radii.push((stem_radius * (1.0 - 0.62 * t)).max(0.003));
        }
        let phase = phase_of(params.seed, s * 23 + 7, root);
        let stem = push_tube(
            tubes,
            FormTube {
                spine: spine.clone(),
                radii,
                sides,
                cap_start: true,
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
        // Whorls of three to four broad leaves sit at every node and turn
        // around the stem, as a rhododendron's leaves do.
        let nodes = (6.0 + density * 5.0 + fill * 5.0).round().clamp(6.0, 20.0) as usize;
        let per_node = if fill > 0.15 {
            3 + (fill * 1.6).round() as usize
        } else {
            2
        };
        for n in 0..nodes {
            let t = 0.10 + 0.82 * ((n as f32 + 0.5) / nodes as f32);
            let (position, tangent) = sample_spine(&spine, t);
            for ring in 0..per_node {
                let leaf_az = TAU * (n as f32 * 0.618_034 + ring as f32 / per_node as f32)
                    + s as f32 * 0.7
                    + rng.range(-0.22, 0.22);
                let leaf_out = Vec3::new(leaf_az.cos(), 0.0, leaf_az.sin());
                let leaf_length = leaf_size * rng.range(0.85, 1.16) * (1.02 - 0.16 * t);
                let long_dir = safe_normalize(
                    leaf_out * 0.92 + Vec3::Y * (0.16 - 0.28 * t) + tangent * 0.15,
                    leaf_out,
                );
                let normal = blade_normal(long_dir, leaf_out, tangent.cross(leaf_out), rng, 0.46);
                let center = position + leaf_out * (leaf_length * 0.44) + Vec3::Y * 0.01;
                card_index += 1;
                push_leaf(
                    params,
                    rng,
                    cards,
                    card_index,
                    center,
                    long_dir,
                    normal,
                    leaf_length,
                    aspect,
                    0.26,
                    0.20,
                    0.16 + 0.40 * t,
                    root,
                    stem,
                    0.14,
                );
            }
        }
        // A rounded truss of blooms sits on the stem tip.
        let (tip, tip_dir) = sample_spine(&spine, 0.985);
        let truss = (3 + (density * 2.6).round() as usize).clamp(3, 6);
        for b in 0..truss {
            let bloom_az = TAU * b as f32 / truss as f32 + s as f32 * 0.6 + rng.range(-0.25, 0.25);
            let b_out = Vec3::new(bloom_az.cos(), 0.0, bloom_az.sin());
            let bdir = safe_normalize(
                b_out * rng.range(0.32, 0.52) + Vec3::Y * 0.85 + tip_dir * 0.20,
                Vec3::Y,
            );
            let size = leaf_size * rng.range(1.05, 1.32);
            push_bloom(
                rng,
                tubes,
                blooms,
                &bloom_style,
                stem,
                tip + Vec3::Y * (size * 0.04),
                bdir,
                size,
                0.34,
                phase_of(params.seed, 400 + s * 9 + b, tip),
                root,
            );
        }
        // One to three short side shoots carry a few leaves and one bloom.
        let shoots = (1 + (density * 2.0).round() as usize).clamp(1, 4);
        for k in 0..shoots {
            let t = 0.36 + 0.34 * (k as f32 + 0.5) / shoots as f32;
            let (position, _tangent) = sample_spine(&spine, t);
            let shoot_az = az + if k % 2 == 0 { 1.15 } else { -1.15 } + rng.range(-0.3, 0.3);
            let shoot_out = Vec3::new(shoot_az.cos(), 0.0, shoot_az.sin());
            let shoot_len = height * rng.range(0.13, 0.20);
            let tip2 = position + shoot_out * shoot_len + Vec3::Y * (shoot_len * 0.45);
            let mid = position + shoot_out * (shoot_len * 0.5) + Vec3::Y * (shoot_len * 0.14);
            let shoot_tube = push_tube(
                tubes,
                FormTube {
                    spine: vec![position, mid, tip2],
                    radii: vec![stem_radius * 0.46, stem_radius * 0.34, stem_radius * 0.20],
                    sides: 5,
                    cap_start: false,
                    cap_end: true,
                    uv_scale: 2.0,
                    sway: Sway {
                        start: 0.3,
                        end: 0.58,
                        phase_start: phase,
                        phase_end: phase,
                    },
                    parent: Some(stem),
                },
            );
            let shoot_leaves = 2 + (fill * 2.0).round() as usize;
            for leaf_k in 0..shoot_leaves {
                let lx_az = shoot_az
                    + (leaf_k as f32 - (shoot_leaves as f32 - 1.0) * 0.5) * 1.5
                    + rng.range(-0.25, 0.25);
                let lx_out = Vec3::new(lx_az.cos(), 0.0, lx_az.sin());
                let lx_len = leaf_size * rng.range(0.78, 1.0);
                let frac = 0.28 + 0.48 * (leaf_k as f32 / shoot_leaves.max(2) as f32);
                let at = position.lerp(tip2, frac);
                card_index += 1;
                push_leaf(
                    params,
                    rng,
                    cards,
                    card_index,
                    at + lx_out * (lx_len * 0.42),
                    lx_out * 0.92 + Vec3::Y * 0.16,
                    Vec3::Y * 0.85 + lx_out * 0.35,
                    lx_len,
                    aspect,
                    0.26,
                    0.22,
                    0.36 + 0.18 * leaf_k as f32,
                    position,
                    shoot_tube,
                    0.14,
                );
            }
            let size = leaf_size * rng.range(0.92, 1.12);
            let bdir = safe_normalize(shoot_out * 0.42 + Vec3::Y * 0.88, Vec3::Y);
            push_bloom(
                rng,
                tubes,
                blooms,
                &bloom_style,
                shoot_tube,
                tip2,
                bdir,
                size,
                0.42,
                phase_of(params.seed, 600 + s * 7 + k, tip2),
                position,
            );
        }
    }
}

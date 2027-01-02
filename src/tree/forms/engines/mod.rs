//! Dedicated morphology engine builders. Each module owns the structure rules
//! of one engine family and fills the shared form structure (bark tubes,
//! leaf ribbons and cards, fleshy bodies and blooms). No builder here runs the
//! generic branching tree algorithm. See `docs/MORPHOLOGY_ENGINES.md`.

use super::*;
use crate::tree::flower::Bloom;

pub(super) mod aquatic;
pub(super) mod colony;
pub(super) mod frond;
pub(super) mod rhizome;
pub(super) mod rosette;
pub(super) mod succulent;
pub(super) mod tuft;
pub(super) mod vine;

/// Append one fleshy body tube (leaf material, tinted body).
pub(crate) fn push_flesh(
    flesh: &mut Vec<FormFlesh>,
    spine: Vec<Vec3>,
    radii: Vec<f32>,
    sides: u32,
    sway: Sway,
    parent: Option<usize>,
    tint: [f32; 3],
) -> usize {
    let index = flesh.len();
    flesh.push(FormFlesh {
        spine,
        radii,
        sides,
        sway,
        parent,
        tint,
    });
    index
}

/// Append one leaf card with deterministic angle, roll and pitch jitter from
/// the seed and index, so two builds of the same seed match exactly.
#[allow(clippy::too_many_arguments)]
pub(crate) fn push_leaf_card(
    cards: &mut Vec<FormCard>,
    seed: u64,
    index: usize,
    parent: usize,
    center: Vec3,
    normal: Vec3,
    long_hint: Vec3,
    length: f32,
    width_ratio: f32,
    sway: f32,
    pivot: Vec3,
    tint: [f32; 3],
) -> usize {
    let jitter = |salt: u64, span: f32| (keep_key(seed ^ salt, index) * 2.0 - 1.0) * span;
    let position = cards.len();
    cards.push(FormCard {
        center,
        normal: safe_normalize(normal, Vec3::Y),
        length: length.max(0.004),
        width_ratio: width_ratio.clamp(0.03, 1.0),
        long_hint: safe_normalize(long_hint, Vec3::Y),
        angle: jitter(0x11, 0.75),
        roll: jitter(0x22, 0.45),
        pitch: jitter(0x33, 0.32),
        sway,
        phase: phase_of(seed, index, center),
        pivot,
        parent,
        keep_key: keep_key(seed, index),
        tint,
        cell: index as u32 % 4,
    });
    position
}

/// Append one leaf ribbon with a stable phase and keep key.
#[allow(clippy::too_many_arguments)]
pub(crate) fn push_leaf_ribbon(
    ribbons: &mut Vec<FormRibbon>,
    seed: u64,
    index: usize,
    parent: usize,
    spine: Vec<Vec3>,
    widths: Vec<f32>,
    width_axis: Vec3,
    sway_start: f32,
    sway_end: f32,
    pivot: Vec3,
    tint: [f32; 3],
) -> usize {
    let position = ribbons.len();
    let phase = phase_of(seed, index, spine.first().copied().unwrap_or(Vec3::ZERO));
    ribbons.push(FormRibbon {
        spine,
        widths,
        width_axis: safe_normalize(width_axis, Vec3::X),
        cell: index as u32 % 4,
        sway: Sway {
            start: sway_start,
            end: sway_end,
            phase_start: phase,
            phase_end: phase,
        },
        pivot,
        parent,
        keep_key: keep_key(seed, index),
        tint,
    });
    position
}

/// Append one solid bloom with a stable phase.
#[allow(clippy::too_many_arguments)]
pub(crate) fn push_bloom(
    blooms: &mut Vec<Bloom>,
    rng: &mut Rng,
    center: Vec3,
    normal: Vec3,
    size: f32,
    petals: u32,
    petal_tint: [f32; 3],
    throat_tint: [f32; 3],
    cell: u32,
    stamen: f32,
    stamen_tint: [f32; 3],
    cup: f32,
    reflex: f32,
    swirl: f32,
    sway: f32,
    pivot: Vec3,
) {
    let normal = safe_normalize(normal, Vec3::Y);
    let turn = rng.range(0.0, TAU);
    let up = safe_normalize(
        Vec3::Y + Vec3::new(turn.cos(), 0.0, turn.sin()) * 0.25,
        Vec3::Z,
    );
    blooms.push(Bloom {
        center,
        normal,
        up,
        size: size.max(0.004),
        petals,
        petal_tint,
        throat_tint,
        cell,
        stamen,
        stamen_tint,
        cup,
        reflex,
        swirl,
        phase: rng.range(0.0, TAU),
        sway,
        pivot,
    });
}

/// A tint multiplier around `base` with seeded variation.
pub(crate) fn tinted(rng: &mut Rng, base: [f32; 3], amount: f32) -> [f32; 3] {
    [
        base[0] * rng.range(1.0 - amount, 1.0 + amount),
        base[1] * rng.range(1.0 - amount, 1.0 + amount),
        base[2] * rng.range(1.0 - amount, 1.0 + amount),
    ]
}

/// The flower tint of a plant, varied a little per bloom.
pub(crate) fn flower_tint(params: &TreeParams, rng: &mut Rng) -> [f32; 3] {
    tinted(rng, params.flower_tint, 0.06)
}

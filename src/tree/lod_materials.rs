//! Per-LOD material overrides.
//!
//! A plant or species can give each LOD level its own material settings:
//! bark and leaf base colour, roughness, a leaf card count, a billboard tint
//! and whether AO and normal maps come from the LOD's own bake or from LOD 0.
//! Every field is optional, so a level with no override keeps the plain
//! Materials values and older files load unchanged.

use crate::model::Materials;
use serde::{Deserialize, Serialize};

/// Most LOD levels a plant has.
pub const LOD_MATERIAL_COUNT: usize = 4;

/// Where a LOD takes its ambient occlusion and normal maps from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LodBakeSource {
    /// The LOD's own bake (the normal map and AO baked for this level).
    #[default]
    Own,
    /// Reuse the LOD 0 bake on every level.
    Lod0,
}

impl LodBakeSource {
    pub fn label(self) -> &'static str {
        match self {
            LodBakeSource::Own => "Own bake",
            LodBakeSource::Lod0 => "From LOD 0",
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            LodBakeSource::Own => "own",
            LodBakeSource::Lod0 => "lod0",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        match text.trim().to_ascii_lowercase().as_str() {
            "own" | "local" | "self" => Some(LodBakeSource::Own),
            "lod0" | "lod_0" | "lod 0" | "from_lod0" | "from-lod0" | "shared" => {
                Some(LodBakeSource::Lod0)
            }
            _ => None,
        }
    }
}

/// One LOD level's material overrides. `None` keeps the base Materials value.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LodMaterial {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bark_color: Option<[f32; 3]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub leaf_color: Option<[f32; 3]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub roughness: Option<f32>,
    /// Leaf cards per leaf on this LOD, 1 to 4.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub leaf_cards: Option<u32>,
    /// Colour multiplier for the billboard baked from this level.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub billboard_tint: Option<[f32; 3]>,
    #[serde(default, skip_serializing_if = "is_own")]
    pub bake_source: LodBakeSource,
}

fn is_own(source: &LodBakeSource) -> bool {
    *source == LodBakeSource::Own
}

impl LodMaterial {
    pub fn is_empty(&self) -> bool {
        self.bark_color.is_none()
            && self.leaf_color.is_none()
            && self.roughness.is_none()
            && self.leaf_cards.is_none()
            && self.billboard_tint.is_none()
            && self.bake_source == LodBakeSource::Own
    }

    /// Keep colours in 0..1, roughness in 0.02..1 and cards in 1..4.
    pub fn clamped(&self) -> Self {
        let clean = |c: [f32; 3]| -> [f32; 3] {
            [
                if c[0].is_finite() {
                    c[0].clamp(0.0, 1.0)
                } else {
                    1.0
                },
                if c[1].is_finite() {
                    c[1].clamp(0.0, 1.0)
                } else {
                    1.0
                },
                if c[2].is_finite() {
                    c[2].clamp(0.0, 1.0)
                } else {
                    1.0
                },
            ]
        };
        let tint = self.billboard_tint.map(clean);
        Self {
            bark_color: self.bark_color.map(clean),
            leaf_color: self.leaf_color.map(clean),
            roughness: self.roughness.map(|r| {
                if r.is_finite() {
                    r.clamp(0.02, 1.0)
                } else {
                    0.75
                }
            }),
            leaf_cards: self.leaf_cards.map(|cards| cards.clamp(1, 4)),
            billboard_tint: tint,
            bake_source: self.bake_source,
        }
    }

    pub fn to_json(&self) -> serde_json::Value {
        serde_json::to_value(self).unwrap_or(serde_json::Value::Null)
    }
}

/// The per-LOD material record written into `lod.json` and GLB extras.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LodMaterialRecord {
    pub level: usize,
    /// True when this level carries any override over the base materials.
    pub customised: bool,
    pub bark_color: [f32; 3],
    pub leaf_color: [f32; 3],
    pub roughness: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub leaf_cards: Option<u32>,
    pub billboard_tint: [f32; 3],
    pub bake_source: LodBakeSource,
}

/// A level's resolved material values after the base Materials fallback.
#[derive(Clone, Debug, PartialEq)]
pub struct ResolvedLodMaterial {
    pub level: usize,
    pub bark_color: [f32; 3],
    pub leaf_color: [f32; 3],
    pub roughness: f32,
    pub leaf_cards: Option<u32>,
    pub billboard_tint: [f32; 3],
    pub bake_source: LodBakeSource,
    /// True when this level carries any override.
    pub customised: bool,
}

impl Materials {
    /// The overrides of one LOD level, when it has any.
    pub fn lod_material(&self, level: usize) -> Option<&LodMaterial> {
        self.lod_materials
            .get(level)
            .filter(|entry| !entry.is_empty())
    }

    /// The material overrides of a level, made sure the list is long enough
    /// for the Materials panel to edit.
    pub fn lod_material_mut(&mut self, level: usize) -> &mut LodMaterial {
        let level = level.min(LOD_MATERIAL_COUNT.saturating_sub(1));
        while self.lod_materials.len() <= level {
            self.lod_materials.push(LodMaterial::default());
        }
        &mut self.lod_materials[level]
    }

    /// True when any LOD level carries its own material values.
    pub fn has_lod_materials(&self) -> bool {
        self.lod_materials.iter().any(|entry| !entry.is_empty())
    }

    /// Clamp every per-LOD override and trim empty trailing entries.
    pub fn clamp_lod_materials(&mut self) {
        self.lod_materials.truncate(LOD_MATERIAL_COUNT);
        for entry in &mut self.lod_materials {
            *entry = entry.clamped();
        }
        while self
            .lod_materials
            .last()
            .is_some_and(|entry| entry.is_empty())
        {
            self.lod_materials.pop();
        }
    }

    /// The material values of LOD `level`: its overrides on top of the base
    /// Materials values.
    pub fn material_for_lod(&self, level: usize) -> ResolvedLodMaterial {
        let entry = self.lod_material(level);
        let bark_color = entry.and_then(|e| e.bark_color).unwrap_or(self.bark_color);
        let leaf_color = entry.and_then(|e| e.leaf_color).unwrap_or(self.leaf_color);
        let roughness = entry.and_then(|e| e.roughness).unwrap_or(self.gloss);
        let billboard_tint = entry.and_then(|e| e.billboard_tint).unwrap_or([1.0; 3]);
        let leaf_cards = entry.and_then(|e| e.leaf_cards);
        let bake_source = entry.map(|e| e.bake_source).unwrap_or(LodBakeSource::Own);
        ResolvedLodMaterial {
            level,
            bark_color,
            leaf_color,
            roughness,
            leaf_cards,
            billboard_tint,
            bake_source,
            customised: entry.is_some(),
        }
    }

    /// The per-LOD material record of one level for `lod.json` and extras.
    pub fn lod_record(&self, level: usize) -> LodMaterialRecord {
        let resolved = self.material_for_lod(level);
        LodMaterialRecord {
            level,
            customised: resolved.customised,
            bark_color: resolved.bark_color,
            leaf_color: resolved.leaf_color,
            roughness: resolved.roughness,
            leaf_cards: resolved.leaf_cards,
            billboard_tint: resolved.billboard_tint,
            bake_source: resolved.bake_source,
        }
    }

    /// Every level's per-LOD material record (one per LOD level).
    pub fn lod_material_records(&self, levels: usize) -> Vec<LodMaterialRecord> {
        (0..levels.max(1))
            .map(|level| self.lod_record(level))
            .collect()
    }

    /// A copy of Materials with LOD `level` overrides applied to the base
    /// bark/leaf colours and gloss. The copy has no per-LOD overrides left,
    /// so resolving it again is a no-op. Exporters and previews hand this to
    /// the plain material writers so each LOD file carries its own values.
    pub fn for_lod(&self, level: usize) -> Materials {
        let mut out = self.clone();
        let resolved = self.material_for_lod(level);
        out.bark_color = resolved.bark_color;
        out.leaf_color = resolved.leaf_color;
        out.gloss = resolved.roughness;
        out.lod_materials.clear();
        out
    }

    /// The materials for a billboard baked from LOD 0: the LOD 0 overrides
    /// with the billboard tint multiplied into the bark and leaf colours.
    pub fn billboard_materials(&self) -> Materials {
        let mut out = self.for_lod(0);
        if let Some(tint) = self.lod_material(0).and_then(|entry| entry.billboard_tint) {
            for channel in 0..3 {
                out.bark_color[channel] = (out.bark_color[channel] * tint[channel]).clamp(0.0, 1.0);
                out.leaf_color[channel] = (out.leaf_color[channel] * tint[channel]).clamp(0.0, 1.0);
            }
        }
        out
    }

    /// The colour multiplier of one LOD level against the base Materials,
    /// used to carry per-LOD colours in shared vertex-colour exports.
    pub fn lod_colour_ratio(&self, level: usize) -> ([f32; 3], [f32; 3]) {
        let resolved = self.material_for_lod(level);
        let ratio = |base: [f32; 3], level: [f32; 3]| -> [f32; 3] {
            [
                (level[0] / base[0].max(1e-4)).clamp(0.0, 4.0),
                (level[1] / base[1].max(1e-4)).clamp(0.0, 4.0),
                (level[2] / base[2].max(1e-4)).clamp(0.0, 4.0),
            ]
        };
        (
            ratio(self.bark_color, resolved.bark_color),
            ratio(self.leaf_color, resolved.leaf_color),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lod_material_clamps_and_resolves() {
        let mut materials = Materials::default();
        assert!(!materials.has_lod_materials());
        materials.lod_material_mut(1).bark_color = Some([2.0, -1.0, 0.5]);
        materials.lod_material_mut(1).roughness = Some(0.3);
        materials.lod_material_mut(1).leaf_cards = Some(9);
        materials.clamp_lod_materials();
        assert!(materials.has_lod_materials());
        let resolved = materials.material_for_lod(1);
        assert_eq!(resolved.bark_color, [1.0, 0.0, 0.5]);
        assert_eq!(resolved.roughness, 0.3);
        assert_eq!(resolved.leaf_cards, Some(4));
        assert_eq!(resolved.leaf_color, materials.leaf_color);
        assert_eq!(materials.for_lod(1).bark_color, [1.0, 0.0, 0.5]);
        assert_eq!(materials.for_lod(0).bark_color, materials.bark_color);
    }
}

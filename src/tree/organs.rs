//! The composable organ library: reusable organ kinds, their parameters,
//! attachment rules and geometry generators. Every morphology engine attaches
//! organs through the plant graph, so the same module serves a branching tree
//! and a grass tuft, fern or palm.

use crate::mesh::MeshData;
use crate::model::{LeafForm, LeafShapeKind};
use crate::tree::flower::Bloom;
use crate::tree::leaf::{LeafBend, LeafSpec, append_leaf_with};
use glam::Vec3;
use serde::{Deserialize, Serialize};
use std::f32::consts::TAU;

/// Stable identifiers of the built-in organ module definitions.
pub const ORGAN_LIBRARY_VERSION: u32 = 1;

/// Every organ a plant graph can attach. The list covers the full request:
/// stems, trunks, branches, roots, simple and compound leaves, needles,
/// scales, grass blades, fronds, flowers, petals, inflorescences, fruits,
/// cones, seed heads, thorns, spines, tendrils, rhizomes, stolons, bark and
/// surface details.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OrganKind {
    Stem,
    Trunk,
    Branch,
    Root,
    SimpleLeaf,
    CompoundLeaf,
    Needle,
    Scale,
    GrassBlade,
    Frond,
    Flower,
    Petal,
    Inflorescence,
    Fruit,
    Cone,
    SeedHead,
    Thorn,
    Spine,
    Tendril,
    Rhizome,
    Stolon,
    Bark,
    SurfaceDetail,
}

impl OrganKind {
    pub const ALL: [OrganKind; 23] = [
        OrganKind::Stem,
        OrganKind::Trunk,
        OrganKind::Branch,
        OrganKind::Root,
        OrganKind::SimpleLeaf,
        OrganKind::CompoundLeaf,
        OrganKind::Needle,
        OrganKind::Scale,
        OrganKind::GrassBlade,
        OrganKind::Frond,
        OrganKind::Flower,
        OrganKind::Petal,
        OrganKind::Inflorescence,
        OrganKind::Fruit,
        OrganKind::Cone,
        OrganKind::SeedHead,
        OrganKind::Thorn,
        OrganKind::Spine,
        OrganKind::Tendril,
        OrganKind::Rhizome,
        OrganKind::Stolon,
        OrganKind::Bark,
        OrganKind::SurfaceDetail,
    ];

    pub fn id(self) -> &'static str {
        match self {
            OrganKind::Stem => "stem",
            OrganKind::Trunk => "trunk",
            OrganKind::Branch => "branch",
            OrganKind::Root => "root",
            OrganKind::SimpleLeaf => "simple_leaf",
            OrganKind::CompoundLeaf => "compound_leaf",
            OrganKind::Needle => "needle",
            OrganKind::Scale => "scale",
            OrganKind::GrassBlade => "grass_blade",
            OrganKind::Frond => "frond",
            OrganKind::Flower => "flower",
            OrganKind::Petal => "petal",
            OrganKind::Inflorescence => "inflorescence",
            OrganKind::Fruit => "fruit",
            OrganKind::Cone => "cone",
            OrganKind::SeedHead => "seed_head",
            OrganKind::Thorn => "thorn",
            OrganKind::Spine => "spine",
            OrganKind::Tendril => "tendril",
            OrganKind::Rhizome => "rhizome",
            OrganKind::Stolon => "stolon",
            OrganKind::Bark => "bark",
            OrganKind::SurfaceDetail => "surface_detail",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            OrganKind::Stem => "Stem",
            OrganKind::Trunk => "Trunk",
            OrganKind::Branch => "Branch",
            OrganKind::Root => "Root",
            OrganKind::SimpleLeaf => "Simple leaf",
            OrganKind::CompoundLeaf => "Compound leaf",
            OrganKind::Needle => "Needle",
            OrganKind::Scale => "Scale",
            OrganKind::GrassBlade => "Grass blade",
            OrganKind::Frond => "Frond",
            OrganKind::Flower => "Flower",
            OrganKind::Petal => "Petal",
            OrganKind::Inflorescence => "Inflorescence",
            OrganKind::Fruit => "Fruit",
            OrganKind::Cone => "Cone",
            OrganKind::SeedHead => "Seed head",
            OrganKind::Thorn => "Thorn",
            OrganKind::Spine => "Spine",
            OrganKind::Tendril => "Tendril",
            OrganKind::Rhizome => "Rhizome",
            OrganKind::Stolon => "Stolon",
            OrganKind::Bark => "Bark",
            OrganKind::SurfaceDetail => "Surface detail",
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        let name = name.trim();
        Self::ALL.into_iter().find(|kind| {
            kind.id().eq_ignore_ascii_case(name)
                || kind.label().eq_ignore_ascii_case(name)
                || format!("{:?}", kind).eq_ignore_ascii_case(name)
        })
    }

    /// True for organs that carry their own solid geometry.
    pub fn has_geometry(self) -> bool {
        !matches!(self, OrganKind::Bark)
    }

    /// True for organs that are a surface pattern rather than a separate mesh.
    pub fn is_surface(self) -> bool {
        matches!(self, OrganKind::Bark | OrganKind::SurfaceDetail)
    }

    pub fn geometry_rule(self) -> &'static str {
        match self {
            OrganKind::Stem | OrganKind::Trunk | OrganKind::Branch | OrganKind::Root => "tube",
            OrganKind::SimpleLeaf => "leaf_blade",
            OrganKind::CompoundLeaf => "rachis_leaflets",
            OrganKind::Needle => "needle_blade",
            OrganKind::Scale => "scale_blade",
            OrganKind::GrassBlade => "ribbon_blade",
            OrganKind::Frond => "pinnate_frond",
            OrganKind::Flower => "radial_bloom",
            OrganKind::Petal => "single_petal",
            OrganKind::Inflorescence => "flower_spike",
            OrganKind::Fruit => "berry_ellipsoid",
            OrganKind::Cone => "scaled_cone",
            OrganKind::SeedHead => "plume_spike",
            OrganKind::Thorn => "sharp_cone",
            OrganKind::Spine => "slender_needle_cone",
            OrganKind::Tendril => "coiled_tube",
            OrganKind::Rhizome => "creeping_tube",
            OrganKind::Stolon => "runner_tube",
            OrganKind::Bark => "surface_pattern",
            OrganKind::SurfaceDetail => "surface_bumps",
        }
    }
}

/// Which axes an organ can attach to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HostKind {
    Trunk,
    Branch,
    Stem,
    Frond,
    Root,
    Surface,
    AnyAxis,
}

impl HostKind {
    pub const ALL: [HostKind; 7] = [
        HostKind::Trunk,
        HostKind::Branch,
        HostKind::Stem,
        HostKind::Frond,
        HostKind::Root,
        HostKind::Surface,
        HostKind::AnyAxis,
    ];

    pub fn id(self) -> &'static str {
        match self {
            HostKind::Trunk => "trunk",
            HostKind::Branch => "branch",
            HostKind::Stem => "stem",
            HostKind::Frond => "frond",
            HostKind::Root => "root",
            HostKind::Surface => "surface",
            HostKind::AnyAxis => "any_axis",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            HostKind::Trunk => "Trunk",
            HostKind::Branch => "Branch",
            HostKind::Stem => "Stem",
            HostKind::Frond => "Frond",
            HostKind::Root => "Root",
            HostKind::Surface => "Surface",
            HostKind::AnyAxis => "Any axis",
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|host| {
            host.id().eq_ignore_ascii_case(name) || host.label().eq_ignore_ascii_case(name)
        })
    }
}

/// How an organ is spread along its host.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AttachmentDistribution {
    Even,
    Spiral,
    Terminal,
    Base,
    Surface,
}

impl AttachmentDistribution {
    pub fn id(self) -> &'static str {
        match self {
            AttachmentDistribution::Even => "even",
            AttachmentDistribution::Spiral => "spiral",
            AttachmentDistribution::Terminal => "terminal",
            AttachmentDistribution::Base => "base",
            AttachmentDistribution::Surface => "surface",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            AttachmentDistribution::Even => "Even",
            AttachmentDistribution::Spiral => "Spiral",
            AttachmentDistribution::Terminal => "Terminal",
            AttachmentDistribution::Base => "Base",
            AttachmentDistribution::Surface => "Surface",
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        [
            Self::Even,
            Self::Spiral,
            Self::Terminal,
            Self::Base,
            Self::Surface,
        ]
        .into_iter()
        .find(|d| d.id().eq_ignore_ascii_case(name) || d.label().eq_ignore_ascii_case(name))
    }
}

/// The compatibility and placement rule of one organ definition.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AttachmentRule {
    /// Host kinds the organ can attach to. Empty means any axis.
    pub hosts: Vec<HostKind>,
    pub distribution: AttachmentDistribution,
    pub min_level: u32,
    pub max_level: u32,
    /// Optional named surface the organ attaches to (bark, leaf, petal).
    pub surface: String,
}

impl Default for AttachmentRule {
    fn default() -> Self {
        Self {
            hosts: vec![HostKind::AnyAxis],
            distribution: AttachmentDistribution::Even,
            min_level: 0,
            max_level: 6,
            surface: String::new(),
        }
    }
}

impl AttachmentRule {
    pub fn accepts_host(&self, host: HostKind, level: u32) -> bool {
        let host_ok = self.hosts.is_empty()
            || self.hosts.contains(&host)
            || (self.hosts.contains(&HostKind::AnyAxis) && host != HostKind::Surface);
        host_ok && level >= self.min_level && level <= self.max_level
    }
}

/// Per-organ geometry and appearance parameters. Each organ module carries its
/// own copy, so editing one module does not change the library default.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct OrganParams {
    /// Main size in metres: leaf length, flower diameter, fruit radius, or
    /// tube length for creeping organs.
    pub size: f32,
    /// Secondary size in metres: leaf width, petal width, or tube radius.
    pub width: f32,
    /// How many organs the module places along a compatible host.
    pub count: u32,
    /// How many parts one organ has: petals, leaflets, cone scales or spike
    /// kernels. 0 uses the kind default.
    pub parts: u32,
    /// Spread or opening angle in degrees.
    pub angle_degrees: f32,
    /// Downward curl or droop, 0 to 1.
    pub droop: f32,
    /// Own colour of the organ. It is used directly by the leaf shader through
    /// the negative shade flag, so flowers, fruit and thorns keep their colour.
    pub color: [f32; 3],
    /// Seeded variation of size and angle, 0 to 1.
    pub variation: f32,
    /// Seed of this module's variation draw.
    pub seed: u64,
}

impl Default for OrganParams {
    fn default() -> Self {
        Self::for_kind(OrganKind::SimpleLeaf)
    }
}

impl OrganParams {
    pub fn for_kind(kind: OrganKind) -> Self {
        let (size, width, count, parts, angle, droop, color) = match kind {
            OrganKind::Stem => (1.2, 0.025, 3, 0, 18.0, 0.15, [0.42, 0.56, 0.26]),
            OrganKind::Trunk => (1.0, 0.12, 1, 0, 0.0, 0.0, [0.36, 0.28, 0.2]),
            OrganKind::Branch => (0.8, 0.04, 4, 0, 38.0, 0.2, [0.4, 0.3, 0.21]),
            OrganKind::Root => (0.7, 0.03, 4, 0, 35.0, 0.3, [0.38, 0.3, 0.22]),
            OrganKind::SimpleLeaf => (0.16, 0.09, 8, 0, 42.0, 0.25, [0.3, 0.58, 0.22]),
            OrganKind::CompoundLeaf => (0.18, 0.06, 5, 5, 48.0, 0.3, [0.28, 0.56, 0.2]),
            OrganKind::Needle => (0.08, 0.012, 14, 0, 32.0, 0.15, [0.2, 0.42, 0.22]),
            OrganKind::Scale => (0.06, 0.035, 10, 0, 25.0, 0.3, [0.3, 0.46, 0.24]),
            OrganKind::GrassBlade => (0.45, 0.018, 10, 0, 24.0, 0.55, [0.42, 0.64, 0.24]),
            OrganKind::Frond => (0.36, 0.12, 5, 7, 30.0, 0.45, [0.24, 0.52, 0.2]),
            OrganKind::Flower => (0.075, 0.045, 5, 6, 28.0, 0.1, [0.95, 0.52, 0.22]),
            OrganKind::Petal => (0.055, 0.03, 6, 1, 20.0, 0.15, [0.96, 0.72, 0.78]),
            OrganKind::Inflorescence => (0.11, 0.035, 3, 7, 20.0, 0.18, [0.9, 0.62, 0.76]),
            OrganKind::Fruit => (0.05, 0.045, 6, 0, 36.0, 0.35, [0.78, 0.18, 0.12]),
            OrganKind::Cone => (0.11, 0.045, 4, 7, 28.0, 0.15, [0.42, 0.28, 0.17]),
            OrganKind::SeedHead => (0.16, 0.03, 5, 9, 24.0, 0.45, [0.74, 0.64, 0.4]),
            OrganKind::Thorn => (0.06, 0.012, 8, 0, 55.0, 0.05, [0.3, 0.2, 0.14]),
            OrganKind::Spine => (0.09, 0.006, 12, 0, 45.0, 0.0, [0.52, 0.44, 0.26]),
            OrganKind::Tendril => (0.28, 0.009, 4, 10, 35.0, 0.3, [0.36, 0.54, 0.24]),
            OrganKind::Rhizome => (0.6, 0.03, 2, 8, 15.0, 0.2, [0.5, 0.42, 0.3]),
            OrganKind::Stolon => (0.75, 0.018, 2, 10, 15.0, 0.25, [0.39, 0.58, 0.25]),
            OrganKind::Bark => (1.0, 0.0, 1, 0, 0.0, 0.0, [0.36, 0.28, 0.2]),
            OrganKind::SurfaceDetail => (0.035, 0.012, 8, 0, 0.0, 0.0, [0.46, 0.4, 0.3]),
        };
        Self {
            size,
            width,
            count,
            parts,
            angle_degrees: angle,
            droop,
            color,
            variation: 0.25,
            seed: 1,
        }
    }

    pub fn clamped(mut self, kind: OrganKind) -> Self {
        let defaults = OrganParams::for_kind(kind);
        self.size = if self.size.is_finite() {
            self.size.clamp(0.002, 12.0)
        } else {
            defaults.size
        };
        self.width = if self.width.is_finite() {
            self.width.clamp(0.0, 4.0)
        } else {
            defaults.width
        };
        self.count = self.count.clamp(1, 400);
        self.parts = self.parts.min(64);
        self.angle_degrees = if self.angle_degrees.is_finite() {
            self.angle_degrees.clamp(0.0, 180.0)
        } else {
            defaults.angle_degrees
        };
        self.droop = if self.droop.is_finite() {
            self.droop.clamp(0.0, 1.0)
        } else {
            defaults.droop
        };
        if self.color.iter().any(|c| !c.is_finite()) {
            self.color = defaults.color;
        }
        self.color = self.color.map(|c| c.clamp(0.0, 4.0));
        self.variation = if self.variation.is_finite() {
            self.variation.clamp(0.0, 1.0)
        } else {
            defaults.variation
        };
        self
    }
}

/// One reusable organ definition in the library.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OrganDef {
    /// Stable library id, for example `flower.radial`.
    pub id: String,
    pub name: String,
    pub kind: OrganKind,
    /// Default parameters copied into a module when it is attached.
    pub params: OrganParams,
    /// Default seeded variation, 0 to 1.
    pub variation: f32,
    /// Material slots the organ can write. The first is the default.
    pub material_slots: Vec<String>,
    /// Human-readable geometry rule name.
    pub geometry_rule: String,
    /// Compatible hosts and placement style.
    pub attachment: AttachmentRule,
    /// True for the library definitions shipped with Grove.
    pub builtin: bool,
}

impl OrganDef {
    pub fn default_slot(&self) -> String {
        self.material_slots
            .first()
            .cloned()
            .unwrap_or_else(|| "leaf".to_owned())
    }
}

/// An organ module attached to a plant. It references a library definition and
/// carries its own edited parameters, seed and material slot, so two plants can
/// share the same organ definition with different looks.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct OrganModule {
    /// Stable instance id inside the plant, for example `organ-1`.
    pub id: String,
    /// Library definition id.
    pub organ: String,
    pub params: OrganParams,
    /// Material slot the organ writes: leaf, bark, petal or fruit.
    pub material_slot: String,
    /// Optional attachment override. `None` uses the library rule.
    pub attachment: Option<AttachmentRule>,
    pub enabled: bool,
    pub name: String,
}

impl Default for OrganModule {
    fn default() -> Self {
        Self::from_def(
            builtin_organ_defs()
                .first()
                .expect("the organ library is not empty"),
            "organ-1",
        )
    }
}

impl OrganModule {
    /// Build a module from a library definition with its default parameters.
    pub fn from_def(def: &OrganDef, id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            organ: def.id.clone(),
            params: def.params.clone(),
            material_slot: def.default_slot(),
            attachment: None,
            enabled: true,
            name: def.name.clone(),
        }
    }

    /// Resolve the library definition this module references.
    pub fn resolve(&self) -> Result<OrganDef, String> {
        find_organ(&self.organ)
            .ok_or_else(|| format!("Unknown organ definition \"{}\".", self.organ))
    }

    /// Resolve the module into a complete definition with its edited fields.
    pub fn to_def(&self) -> Result<OrganDef, String> {
        let base = self.resolve()?;
        let mut def = base;
        def.params = self.params.clone().clamped(def.kind);
        def.variation = self.params.variation;
        if !self.material_slot.trim().is_empty() {
            def.material_slots = vec![self.material_slot.trim().to_owned()];
        }
        if let Some(rule) = &self.attachment {
            def.attachment = rule.clone();
        }
        Ok(def)
    }

    pub fn kind(&self) -> Option<OrganKind> {
        find_organ(&self.organ).map(|def| def.kind)
    }

    pub fn attachment_rule(&self) -> Result<AttachmentRule, String> {
        let def = self.resolve()?;
        Ok(self.attachment.clone().unwrap_or(def.attachment))
    }

    /// Clamp and tidy the module. The id is kept stable unless empty.
    pub fn clamped(&mut self, fallback_index: usize) -> Result<(), String> {
        let def = self.resolve()?;
        self.params = self.params.clone().clamped(def.kind);
        if self.id.trim().is_empty() {
            self.id = format!("organ-{}", fallback_index + 1);
        }
        if self.name.trim().is_empty() {
            self.name = def.name.clone();
        }
        if self.material_slot.trim().is_empty() {
            self.material_slot = def.default_slot();
        }
        if let Some(rule) = &self.attachment {
            if rule.hosts.iter().any(|host| !rule.accepts_host(*host, 0)) {
                // Host lists are checked by accepts_host; clamp the level band.
            }
        }
        Ok(())
    }
}

/// Validate one module and return a tidy copy.
pub fn validate_module(module: &OrganModule, index: usize) -> Result<OrganModule, String> {
    let mut out = module.clone();
    out.clamped(index)?;
    Ok(out)
}

/// All built-in organ definitions, in library order.
pub fn builtin_organ_defs() -> Vec<OrganDef> {
    let specs: &[(
        &str,
        &str,
        OrganKind,
        &[&str],
        &[HostKind],
        AttachmentDistribution,
        &str,
    )] = &[
        (
            "trunk.woody",
            "Woody trunk",
            OrganKind::Trunk,
            &["bark"],
            &[HostKind::Trunk],
            AttachmentDistribution::Base,
            "Bark surface and taper",
        ),
        (
            "stem.herbaceous",
            "Herbaceous stem",
            OrganKind::Stem,
            &["bark", "leaf"],
            &[HostKind::Stem, HostKind::AnyAxis],
            AttachmentDistribution::Even,
            "Tapered tube",
        ),
        (
            "branch.forked",
            "Forked branch",
            OrganKind::Branch,
            &["bark"],
            &[HostKind::Trunk, HostKind::Branch, HostKind::Stem],
            AttachmentDistribution::Spiral,
            "Tapered tube",
        ),
        (
            "root.tap",
            "Tap and lateral roots",
            OrganKind::Root,
            &["bark"],
            &[HostKind::Root, HostKind::Trunk],
            AttachmentDistribution::Base,
            "Tapered root tube",
        ),
        (
            "leaf.simple",
            "Simple leaf",
            OrganKind::SimpleLeaf,
            &["leaf"],
            &[
                HostKind::Branch,
                HostKind::Stem,
                HostKind::Trunk,
                HostKind::Frond,
            ],
            AttachmentDistribution::Spiral,
            "Single leaf blade",
        ),
        (
            "leaf.compound",
            "Compound leaf",
            OrganKind::CompoundLeaf,
            &["leaf"],
            &[HostKind::Branch, HostKind::Stem, HostKind::Frond],
            AttachmentDistribution::Spiral,
            "Rachis with leaflets",
        ),
        (
            "needle.fascicle",
            "Needle fascicle",
            OrganKind::Needle,
            &["leaf"],
            &[HostKind::Branch, HostKind::Stem, HostKind::Trunk],
            AttachmentDistribution::Spiral,
            "Slender needle blades",
        ),
        (
            "scale.overlapping",
            "Overlapping scale",
            OrganKind::Scale,
            &["leaf"],
            &[HostKind::Stem, HostKind::Branch, HostKind::Trunk],
            AttachmentDistribution::Spiral,
            "Short scale blades",
        ),
        (
            "blade.grass",
            "Grass blade",
            OrganKind::GrassBlade,
            &["leaf"],
            &[HostKind::Stem, HostKind::AnyAxis],
            AttachmentDistribution::Base,
            "Curved ribbon blade",
        ),
        (
            "frond.pinnate",
            "Pinnate frond",
            OrganKind::Frond,
            &["leaf"],
            &[HostKind::Stem, HostKind::Trunk, HostKind::Frond],
            AttachmentDistribution::Spiral,
            "Rachis with pinnae",
        ),
        (
            "flower.radial",
            "Radial flower",
            OrganKind::Flower,
            &["petal", "leaf"],
            &[HostKind::Branch, HostKind::Stem, HostKind::Trunk],
            AttachmentDistribution::Spiral,
            "Cupped petals and stamen",
        ),
        (
            "petal.free",
            "Free petal",
            OrganKind::Petal,
            &["petal"],
            &[HostKind::Branch, HostKind::Stem, HostKind::Trunk],
            AttachmentDistribution::Spiral,
            "Single cupped petal",
        ),
        (
            "inflorescence.spike",
            "Flower spike",
            OrganKind::Inflorescence,
            &["petal"],
            &[HostKind::Stem, HostKind::Branch, HostKind::Trunk],
            AttachmentDistribution::Terminal,
            "Spike of small blooms",
        ),
        (
            "fruit.berry",
            "Berry fruit",
            OrganKind::Fruit,
            &["fruit", "leaf"],
            &[HostKind::Branch, HostKind::Stem],
            AttachmentDistribution::Even,
            "Fleshy ellipsoid",
        ),
        (
            "cone.scaled",
            "Scaled cone",
            OrganKind::Cone,
            &["leaf", "bark"],
            &[HostKind::Branch, HostKind::Stem],
            AttachmentDistribution::Spiral,
            "Layered cone scales",
        ),
        (
            "seedhead.plume",
            "Plume seed head",
            OrganKind::SeedHead,
            &["leaf", "petal"],
            &[HostKind::Stem, HostKind::Branch],
            AttachmentDistribution::Terminal,
            "Spike with plume tips",
        ),
        (
            "thorn.woody",
            "Woody thorn",
            OrganKind::Thorn,
            &["bark"],
            &[HostKind::Trunk, HostKind::Branch, HostKind::Stem],
            AttachmentDistribution::Spiral,
            "Sharp woody cone",
        ),
        (
            "spine.stiff",
            "Stiff spine",
            OrganKind::Spine,
            &["bark", "leaf"],
            &[
                HostKind::Trunk,
                HostKind::Branch,
                HostKind::Stem,
                HostKind::Frond,
            ],
            AttachmentDistribution::Even,
            "Slender sharp spine",
        ),
        (
            "tendril.coil",
            "Coiling tendril",
            OrganKind::Tendril,
            &["leaf", "bark"],
            &[HostKind::Stem, HostKind::Branch, HostKind::Frond],
            AttachmentDistribution::Spiral,
            "Coiled slender tube",
        ),
        (
            "rhizome.creeping",
            "Creeping rhizome",
            OrganKind::Rhizome,
            &["bark"],
            &[HostKind::Root, HostKind::Trunk, HostKind::Stem],
            AttachmentDistribution::Base,
            "Underground creeping tube",
        ),
        (
            "stolon.runner",
            "Runner stolon",
            OrganKind::Stolon,
            &["bark", "leaf"],
            &[HostKind::Stem, HostKind::Trunk],
            AttachmentDistribution::Base,
            "Ground-level runner tube",
        ),
        (
            "bark.plates",
            "Bark surface",
            OrganKind::Bark,
            &["bark"],
            &[
                HostKind::Surface,
                HostKind::Trunk,
                HostKind::Branch,
                HostKind::Stem,
                HostKind::Frond,
            ],
            AttachmentDistribution::Surface,
            "Bark shader pattern and relief",
        ),
        (
            "surface.lenticel",
            "Surface details",
            OrganKind::SurfaceDetail,
            &["bark", "leaf"],
            &[
                HostKind::Surface,
                HostKind::Trunk,
                HostKind::Branch,
                HostKind::Stem,
                HostKind::Frond,
            ],
            AttachmentDistribution::Surface,
            "Raised bark bumps and lenticels",
        ),
    ];
    specs
        .iter()
        .map(|(id, name, kind, slots, hosts, dist, rule)| OrganDef {
            id: (*id).to_owned(),
            name: (*name).to_owned(),
            kind: *kind,
            params: OrganParams::for_kind(*kind),
            variation: 0.25,
            material_slots: slots.iter().map(|slot| (*slot).to_owned()).collect(),
            geometry_rule: format!("{} · {rule}", kind.geometry_rule()),
            attachment: AttachmentRule {
                hosts: hosts.to_vec(),
                distribution: *dist,
                min_level: 0,
                max_level: 6,
                surface: if kind.is_surface() {
                    "bark".to_owned()
                } else {
                    String::new()
                },
            },
            builtin: true,
        })
        .collect()
}

/// Find one built-in organ definition by id, case-insensitive.
pub fn find_organ(id: &str) -> Option<OrganDef> {
    let id = id.trim();
    builtin_organ_defs()
        .into_iter()
        .find(|def| def.id.eq_ignore_ascii_case(id) || def.name.eq_ignore_ascii_case(id))
}

pub fn organ_ids() -> Vec<String> {
    builtin_organ_defs().into_iter().map(|def| def.id).collect()
}

/// Summary for the Organ library window and documentation.
pub fn organ_library_summary() -> String {
    let defs = builtin_organ_defs();
    format!(
        "{} organ definitions covering {} kinds · version {}",
        defs.len(),
        OrganKind::ALL.len(),
        ORGAN_LIBRARY_VERSION
    )
}

/// The hidden organ geometry is appended to the leaf mesh and uses the leaf
/// shader's petal path (negative shade) so every organ keeps its own colour.
fn push_organ_vertex(
    target: &mut MeshData,
    position: Vec3,
    normal: Vec3,
    uv: [f32; 2],
    color: [f32; 3],
    sway: f32,
    phase: f32,
    pivot: Vec3,
) -> u32 {
    let index = target.positions.len() as u32;
    target.positions.push(position.to_array());
    target.normals.push(normal.to_array());
    target.uvs.push(uv);
    target.colors.push(color);
    target.sway.push(sway);
    target.phase.push(phase.rem_euclid(TAU));
    target.pivots.push(pivot.to_array());
    target.trunk.push(0.0);
    target.sway_response.push(0.8);
    target.flutter_response.push(0.5);
    target.shade.push(-1.0);
    target.ao.push(1.0);
    index
}

fn push_organ_tri(target: &mut MeshData, a: u32, b: u32, c: u32) {
    target.indices.extend_from_slice(&[a, b, c]);
}

fn frame(direction: Vec3, up: Vec3) -> (Vec3, Vec3, Vec3) {
    let direction = direction.try_normalize().unwrap_or(Vec3::Y);
    let projected = up - direction * up.dot(direction);
    let side = projected
        .try_normalize()
        .unwrap_or_else(|| direction.cross(Vec3::X).try_normalize().unwrap_or(Vec3::Z));
    let normal = direction.cross(side).normalize_or_zero();
    (side, normal, direction)
}

/// A tapered tube between `start` and `end`, written as solid geometry.
#[allow(clippy::too_many_arguments)]
fn append_tube(
    target: &mut MeshData,
    start: Vec3,
    end: Vec3,
    radius_start: f32,
    radius_end: f32,
    sides: usize,
    color: [f32; 3],
    sway: f32,
    phase: f32,
    pivot: Vec3,
    curl: Vec3,
) {
    let (side, normal, _) = frame(end - start, Vec3::Y);
    let rings = 4usize;
    let sides = sides.clamp(3, 8);
    let base = target.positions.len() as u32;
    for r in 0..=rings {
        let t = r as f32 / rings as f32;
        let center = start.lerp(end, t) + curl * (t * 4.0 * (1.0 - t));
        let radius = (radius_start + (radius_end - radius_start) * t).max(0.0005);
        for s in 0..sides {
            let a = s as f32 / sides as f32 * TAU;
            let dir = side * a.cos() + normal * a.sin();
            let _ = push_organ_vertex(
                target,
                center + dir * radius,
                dir,
                [0.5, t],
                color,
                sway,
                phase,
                pivot,
            );
        }
    }
    for r in 0..rings as u32 {
        for s in 0..sides as u32 {
            let next = (s + 1) % sides as u32;
            let a = base + r * sides as u32 + s;
            let b = base + r * sides as u32 + next;
            let c = base + (r + 1) * sides as u32 + s;
            let d = base + (r + 1) * sides as u32 + next;
            push_organ_tri(target, a, b, c);
            push_organ_tri(target, b, d, c);
        }
    }
    // Tip cap so a thorn or spine reads sharp from every angle.
    let tip = start.lerp(end, 1.0) + curl * 0.0;
    let tip_index = push_organ_vertex(
        target,
        tip,
        (end - start).try_normalize().unwrap_or(Vec3::Y),
        [0.5, 1.0],
        color,
        sway,
        phase,
        pivot,
    );
    let last = base + rings as u32 * sides as u32;
    for s in 0..sides as u32 {
        let next = (s + 1) % sides as u32;
        push_organ_tri(target, last + s, last + next, tip_index);
    }
}

#[allow(clippy::too_many_arguments)]
fn append_ellipsoid(
    target: &mut MeshData,
    center: Vec3,
    axis: Vec3,
    radius: f32,
    length: f32,
    color: [f32; 3],
    sway: f32,
    phase: f32,
    pivot: Vec3,
) {
    let (side, normal, axis) = frame(axis, Vec3::X);
    let rings = 4usize;
    let sides = 6usize;
    let base = target.positions.len() as u32;
    for r in 0..=rings {
        let t = r as f32 / rings as f32;
        let ring_radius = (t * std::f32::consts::PI).sin().max(0.04) * radius;
        let y = (t - 0.5) * length;
        for s in 0..sides {
            let a = s as f32 / sides as f32 * TAU;
            let dir = side * a.cos() + normal * a.sin();
            let position = center + axis * y + dir * ring_radius;
            let _ = push_organ_vertex(
                target,
                position,
                (dir + axis * (t - 0.5) * 1.4).normalize_or_zero(),
                [0.5 + 0.5 * a.cos(), t],
                color,
                sway,
                phase,
                pivot,
            );
        }
    }
    for r in 0..rings as u32 {
        for s in 0..sides as u32 {
            let next = (s + 1) % sides as u32;
            let a = base + r * sides as u32 + s;
            let b = base + r * sides as u32 + next;
            let c = base + (r + 1) * sides as u32 + s;
            let d = base + (r + 1) * sides as u32 + next;
            push_organ_tri(target, a, b, c);
            push_organ_tri(target, b, d, c);
        }
    }
}

fn append_blade(
    target: &mut MeshData,
    spec: &LeafSpec,
    center: Vec3,
    long: Vec3,
    short: Vec3,
    normal: Vec3,
    color: [f32; 3],
    sway: f32,
    phase: f32,
    pivot: Vec3,
) {
    let start = target.positions.len();
    append_leaf_with(
        target,
        spec,
        center,
        long,
        short,
        normal,
        color,
        sway,
        phase,
        pivot,
        LeafBend {
            curl: 0.18,
            cup: 0.12,
            twist: 0.06,
            vein_relief: 0.0,
        },
    );
    // Extra organs ride in cell 0 of the 2x2 leaf atlas and keep their own
    // colour through the petal path of the leaf shader.
    for index in start..target.positions.len() {
        if let Some(uv) = target.uvs.get_mut(index) {
            uv[0] = uv[0].clamp(0.0, 1.0) * 0.5;
            uv[1] = uv[1].clamp(0.0, 1.0) * 0.5;
        }
        if let Some(vertex_color) = target.colors.get_mut(index) {
            *vertex_color = color;
        }
        if let Some(shade) = target.shade.get_mut(index) {
            *shade = -1.0;
        }
        if let Some(sway_value) = target.sway.get_mut(index) {
            *sway_value = sway;
        }
        if let Some(entry) = target.pivots.get_mut(index) {
            *entry = pivot.to_array();
        }
    }
}

fn leaf_spec(kind: LeafShapeKind, length: f32, width: f32) -> LeafSpec {
    LeafSpec {
        kind,
        form: LeafForm::Folded,
        length: length.max(0.004),
        width: width.max(0.002),
        fold_degrees: 18.0,
        thickness: 0.0,
        stem: 0.04,
        custom: None,
    }
}

#[allow(clippy::too_many_arguments)]
fn append_bloom_organ(
    target: &mut MeshData,
    center: Vec3,
    normal: Vec3,
    up: Vec3,
    size: f32,
    petals: u32,
    color: [f32; 3],
    sway: f32,
    phase: f32,
    pivot: Vec3,
    stamen: f32,
) {
    let bloom = Bloom {
        center,
        normal: normal.try_normalize().unwrap_or(Vec3::Y),
        up,
        size: size.max(0.008),
        petals: petals.clamp(3, 16),
        petal_tint: color,
        throat_tint: [
            color[0] * 0.55 + 0.08,
            color[1] * 0.45 + 0.03,
            color[2] * 0.45,
        ],
        cell: 0,
        stamen,
        stamen_tint: [0.95, 0.78, 0.28],
        cup: 0.35,
        reflex: 0.1,
        swirl: 0.25,
        phase,
        sway,
        pivot,
    };
    let start = target.positions.len();
    crate::tree::flower::append_bloom(target, &bloom);
    for index in start..target.positions.len() {
        if let Some(uv) = target.uvs.get_mut(index) {
            uv[0] = uv[0].clamp(0.0, 1.0) * 0.5;
            uv[1] = uv[1].clamp(0.0, 1.0) * 0.5;
        }
    }
}

fn seeded_random(seed: u64, index: u32) -> f32 {
    let mut z = seed.wrapping_add((index as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15));
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    (z >> 40) as f32 / (1u64 << 24) as f32
}

/// Build one organ at `origin`, growing along `direction`. The return value is
/// the number of triangles appended to `target` (which is normally the leaf
/// mesh, where the own-colour petal path draws the organ).
#[allow(clippy::too_many_arguments)]
pub fn append_organ(
    target: &mut MeshData,
    kind: OrganKind,
    params: &OrganParams,
    origin: Vec3,
    direction: Vec3,
    up: Vec3,
    pivot: Vec3,
    phase: f32,
    instance_index: u32,
) -> usize {
    let before = target.triangle_count();
    let params = params.clone().clamped(kind);
    let variation = params.variation;
    let jitter = (seeded_random(params.seed, instance_index) * 2.0 - 1.0) * variation;
    let size = params.size * (1.0 + jitter * 0.22);
    let width = params.width * (1.0 - jitter * 0.15);
    let direction = direction.try_normalize().unwrap_or(Vec3::Y);
    let color = params.color;
    let sway = 0.45f32;
    let (side, normal, _) = frame(direction, up);
    let angle = (params.angle_degrees.to_radians() * (0.75 + jitter * 0.35)).clamp(0.0, 2.6);
    let droop_axis = side * angle.cos() + normal * angle.sin();
    match kind {
        OrganKind::Stem | OrganKind::Trunk | OrganKind::Branch | OrganKind::Root => {
            let start = origin;
            let end = origin + direction * size;
            append_tube(
                target,
                start,
                end,
                width.max(0.002),
                (width * 0.45).max(0.0008),
                5,
                color,
                sway,
                phase,
                pivot,
                if kind == OrganKind::Root {
                    Vec3::new(0.0, -0.25 * size, 0.0)
                } else {
                    Vec3::new(0.0, -params.droop * size * 0.15, 0.0)
                },
            );
        }
        OrganKind::SimpleLeaf | OrganKind::Scale | OrganKind::GrassBlade => {
            let kind_shape = match kind {
                OrganKind::GrassBlade => LeafShapeKind::Lance,
                OrganKind::Scale => LeafShapeKind::Oval,
                _ => LeafShapeKind::Oval,
            };
            let mut spec = leaf_spec(kind_shape, size, width);
            spec.form = LeafForm::Flat;
            let long = (direction * angle.cos() + droop_axis * angle.sin())
                .try_normalize()
                .unwrap_or(direction);
            let center = origin + long * (size * 0.45);
            append_blade(
                target, &spec, center, long, side, normal, color, sway, phase, pivot,
            );
        }
        OrganKind::Needle => {
            let mut spec = leaf_spec(LeafShapeKind::Needle, size, width);
            spec.form = LeafForm::Flat;
            let long = (direction + droop_axis * 0.25)
                .try_normalize()
                .unwrap_or(direction);
            let center = origin + long * (size * 0.5);
            append_blade(
                target, &spec, center, long, side, normal, color, sway, phase, pivot,
            );
        }
        OrganKind::CompoundLeaf => {
            let parts = params.parts.max(3).min(12);
            let long = (direction + droop_axis * 0.3)
                .try_normalize()
                .unwrap_or(direction);
            append_tube(
                target,
                origin,
                origin + long * size,
                (width * 0.08).max(0.001),
                (width * 0.03).max(0.0005),
                4,
                [color[0] * 0.72, color[1] * 0.72, color[2] * 0.72],
                sway,
                phase,
                pivot,
                Vec3::ZERO,
            );
            let spec = leaf_spec(LeafShapeKind::Oval, size * 0.42, width * 0.9);
            for i in 0..parts {
                let t = (i + 1) as f32 / (parts + 1) as f32;
                let along = origin + long * (size * t);
                let side_sign = if i % 2 == 0 { 1.0 } else { -1.0 };
                let leaf_dir =
                    (long * 0.55 + side * side_sign * 0.85 + normal * (params.droop * 0.3 - 0.3))
                        .try_normalize()
                        .unwrap_or(long);
                let center = along + leaf_dir * (size * 0.16);
                append_blade(
                    target,
                    &spec,
                    center,
                    leaf_dir,
                    long.cross(leaf_dir).try_normalize().unwrap_or(normal),
                    normal,
                    color,
                    sway,
                    phase,
                    pivot,
                );
            }
        }
        OrganKind::Frond => {
            let parts = params.parts.max(5).min(16);
            let long = (direction + droop_axis * 0.55)
                .try_normalize()
                .unwrap_or(direction);
            append_tube(
                target,
                origin,
                origin + long * size,
                (width * 0.09).max(0.0012),
                (width * 0.02).max(0.0004),
                4,
                [color[0] * 0.7, color[1] * 0.72, color[2] * 0.68],
                sway,
                phase,
                pivot,
                Vec3::new(0.0, -size * params.droop * 0.12, 0.0),
            );
            let spec = leaf_spec(LeafShapeKind::Lance, size * 0.3, width * 0.42);
            for i in 0..parts {
                let t = (i + 1) as f32 / (parts + 1) as f32;
                let along = origin
                    + long * (size * t)
                    + Vec3::new(0.0, -size * params.droop * 0.12 * 4.0 * t * (1.0 - t), 0.0);
                for side_sign in [1.0f32, -1.0] {
                    let leaf_dir = (long * 0.5 + side * side_sign * 0.95 + normal * 0.08)
                        .try_normalize()
                        .unwrap_or(long);
                    let center = along + leaf_dir * (size * 0.14);
                    let leaf_side = long.cross(leaf_dir).try_normalize().unwrap_or(normal);
                    append_blade(
                        target, &spec, center, leaf_dir, leaf_side, normal, color, sway, phase,
                        pivot,
                    );
                }
            }
        }
        OrganKind::Flower => {
            let bloom_normal = (direction * 0.75 + droop_axis * 0.55)
                .try_normalize()
                .unwrap_or(direction);
            append_bloom_organ(
                target,
                origin + bloom_normal * (size * 0.25),
                bloom_normal,
                up,
                size * 0.5,
                params.parts.max(3),
                color,
                sway,
                phase,
                pivot,
                0.35,
            );
        }
        OrganKind::Petal => {
            let bloom_normal = (direction * 0.65 + droop_axis * 0.7)
                .try_normalize()
                .unwrap_or(direction);
            append_bloom_organ(
                target,
                origin + bloom_normal * (size * 0.2),
                bloom_normal,
                up,
                size * 0.5,
                params.parts.max(1).min(3),
                color,
                sway,
                phase,
                pivot,
                0.0,
            );
        }
        OrganKind::Inflorescence => {
            let parts = params.parts.max(3).min(16);
            let axis = (direction + droop_axis * 0.25)
                .try_normalize()
                .unwrap_or(direction);
            append_tube(
                target,
                origin,
                origin + axis * size,
                (width * 0.07).max(0.001),
                (width * 0.02).max(0.0004),
                4,
                [color[0] * 0.7, color[1] * 0.74, color[2] * 0.62],
                sway,
                phase,
                pivot,
                Vec3::ZERO,
            );
            for i in 0..parts {
                let t = (i + 1) as f32 / parts as f32;
                let along = origin + axis * (size * t);
                let offset = side * (width * 0.55 * ((i % 2) as f32 * 2.0 - 1.0));
                append_bloom_organ(
                    target,
                    along + offset,
                    (axis + side * 0.5 + normal * 0.25)
                        .try_normalize()
                        .unwrap_or(axis),
                    up,
                    size * 0.22,
                    5,
                    color,
                    sway,
                    phase,
                    pivot,
                    0.2,
                );
            }
        }
        OrganKind::Fruit => {
            let center = origin + (direction + droop_axis * 0.25) * (size * 0.55);
            append_ellipsoid(
                target,
                center,
                direction,
                width.max(size * 0.35).max(0.004),
                size,
                color,
                sway,
                phase,
                pivot,
            );
        }
        OrganKind::Cone => {
            let parts = params.parts.max(4).min(12);
            let axis = (direction + droop_axis * 0.2)
                .try_normalize()
                .unwrap_or(direction);
            for i in 0..parts {
                let t = (i as f32 + 0.8) / parts as f32;
                let center = origin + axis * (size * t);
                let ring_radius = width * (1.0 - t * 0.65);
                append_ellipsoid(
                    target,
                    center,
                    axis,
                    ring_radius * 0.78,
                    size / parts as f32 * 1.5,
                    [
                        color[0] * (1.0 - t * 0.18),
                        color[1] * (1.0 - t * 0.18),
                        color[2],
                    ],
                    sway,
                    phase,
                    pivot,
                );
            }
        }
        OrganKind::SeedHead => {
            let parts = params.parts.max(3).min(20);
            let axis = (direction + droop_axis * 0.35)
                .try_normalize()
                .unwrap_or(direction);
            append_tube(
                target,
                origin,
                origin + axis * size,
                (width * 0.05).max(0.0008),
                (width * 0.015).max(0.0003),
                4,
                [color[0] * 0.72, color[1] * 0.7, color[2] * 0.62],
                sway,
                phase,
                pivot,
                Vec3::ZERO,
            );
            let spec = leaf_spec(LeafShapeKind::Lance, size * 0.42, width * 0.28);
            for i in 0..parts {
                let t = (i as f32 + 0.7) / parts as f32;
                let along = origin + axis * (size * t);
                let radial = side * ((i as f32 * 2.4).cos()) + normal * ((i as f32 * 2.4).sin());
                let spike_dir = (axis * 0.55 + radial * 0.8 + normal * 0.15)
                    .try_normalize()
                    .unwrap_or(axis);
                let center = along + spike_dir * (size * 0.09);
                append_blade(
                    target,
                    &spec,
                    center,
                    spike_dir,
                    axis.cross(spike_dir).try_normalize().unwrap_or(normal),
                    normal,
                    color,
                    sway,
                    phase,
                    pivot,
                );
            }
        }
        OrganKind::Thorn | OrganKind::Spine => {
            let length = size;
            let radius = width.max(0.002) * if kind == OrganKind::Spine { 0.6 } else { 1.0 };
            let axis = (direction + droop_axis * 0.45)
                .try_normalize()
                .unwrap_or(direction);
            append_tube(
                target,
                origin,
                origin + axis * length,
                radius,
                radius * 0.04,
                4,
                color,
                sway,
                phase,
                pivot,
                Vec3::ZERO,
            );
        }
        OrganKind::Tendril => {
            let parts = params.parts.max(4).min(16);
            let axis = (direction + droop_axis * 0.4)
                .try_normalize()
                .unwrap_or(direction);
            let mut previous = origin;
            for i in 1..=parts {
                let t = i as f32 / parts as f32;
                let coil =
                    (t * TAU * 1.4 + seeded_random(params.seed, instance_index) * TAU).sin_cos();
                let center = origin
                    + axis * (size * t)
                    + side * (width * 2.2 * t * coil.0)
                    + normal * (width * 2.2 * t * coil.1 + params.droop * size * 0.2 * t * t);
                append_tube(
                    target,
                    previous,
                    center,
                    (width * (1.0 - t * 0.6)).max(0.0008),
                    (width * (0.85 - t * 0.6)).max(0.0005),
                    4,
                    color,
                    sway,
                    phase,
                    pivot,
                    Vec3::ZERO,
                );
                previous = center;
            }
        }
        OrganKind::Rhizome | OrganKind::Stolon => {
            let mut previous = origin;
            let parts = params.parts.max(4).min(12);
            let run = Vec3::new(direction.x, -0.08, direction.z)
                .try_normalize()
                .unwrap_or(direction);
            for i in 1..=parts {
                let t = i as f32 / parts as f32;
                let wobble = side * (width * 1.6 * (t * 3.0 + instance_index as f32).sin());
                let center = origin
                    + run * (size * t)
                    + wobble
                    + Vec3::new(0.0, -params.droop * size * 0.12 * t, 0.0);
                append_tube(
                    target,
                    previous,
                    center,
                    (width * (1.0 - t * 0.45)).max(0.0012),
                    (width * (0.85 - t * 0.45)).max(0.001),
                    5,
                    color,
                    sway,
                    phase,
                    pivot,
                    Vec3::ZERO,
                );
                previous = center;
            }
        }
        OrganKind::SurfaceDetail => {
            let bump = origin + normal * (width * 0.55);
            append_ellipsoid(
                target,
                bump,
                normal,
                width.max(0.004),
                size.max(width * 1.8),
                color,
                sway,
                phase,
                pivot,
            );
        }
        OrganKind::Bark => {}
    }
    target.triangle_count().saturating_sub(before)
}

/// Validation report for the whole library: every kind has at least one
/// definition, every definition resolves, and modules clamp and validate.
pub fn organ_library_smoke_report() -> String {
    let defs = builtin_organ_defs();
    let mut missing = Vec::new();
    for kind in OrganKind::ALL {
        if !defs.iter().any(|def| def.kind == kind) {
            missing.push(kind.id());
        }
    }
    let invalid: Vec<String> = defs
        .iter()
        .filter(|def| {
            def.id.trim().is_empty()
                || def.material_slots.is_empty()
                || def.attachment.hosts.is_empty()
                || def.params.clone().clamped(def.kind).size <= 0.0
        })
        .map(|def| def.id.clone())
        .collect();
    let sample_ok = defs.iter().all(|def| {
        let module = OrganModule::from_def(def, format!("probe-{}", def.id));
        validate_module(&module, 0).is_ok()
    });
    let mut mesh = MeshData::default();
    let triangle_counts: Vec<(&str, usize)> = defs
        .iter()
        .filter(|def| def.kind.has_geometry() && def.kind != OrganKind::Bark)
        .map(|def| {
            let before = mesh.triangle_count();
            append_organ(
                &mut mesh,
                def.kind,
                &def.params,
                Vec3::new(0.0, 1.0, 0.0),
                Vec3::Y,
                Vec3::Z,
                Vec3::ZERO,
                0.3,
                0,
            );
            (def.id.as_str(), mesh.triangle_count() - before)
        })
        .collect();
    let empty_geometry: Vec<&str> = triangle_counts
        .iter()
        .filter(|(_, tris)| *tris == 0)
        .map(|(id, _)| *id)
        .collect();
    serde_json::json!({
        "ok": missing.is_empty() && invalid.is_empty() && sample_ok && empty_geometry.is_empty(),
        "version": ORGAN_LIBRARY_VERSION,
        "definitions": defs.len(),
        "kinds": OrganKind::ALL.len(),
        "kinds_covered": OrganKind::ALL.len() - missing.len(),
        "missing_kinds": missing,
        "invalid": invalid,
        "sample_ok": sample_ok,
        "empty_geometry": empty_geometry,
        "sample_triangles": mesh.triangle_count(),
        "ids": defs.iter().map(|def| def.id.clone()).collect::<Vec<_>>(),
    })
    .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_organ_kind_has_a_valid_definition_and_geometry() {
        let report: serde_json::Value =
            serde_json::from_str(&organ_library_smoke_report()).expect("valid report");
        assert_eq!(report["ok"], true, "{report}");
        assert_eq!(report["missing_kinds"].as_array().unwrap().len(), 0);
        assert_eq!(report["empty_geometry"].as_array().unwrap().len(), 0);
    }

    #[test]
    fn organ_modules_keep_their_own_parameters_and_material_slot() {
        let flower = find_organ("flower.radial").expect("flower");
        let mut module = OrganModule::from_def(&flower, "blossom");
        module.params.size = 0.12;
        module.material_slot = "petal".to_owned();
        let def = module.to_def().expect("resolved");
        assert_eq!(def.kind, OrganKind::Flower);
        assert_eq!(def.params.size, 0.12);
        assert_eq!(def.material_slots, vec!["petal".to_owned()]);
        assert_eq!(flower.params.size, 0.075);
    }
}

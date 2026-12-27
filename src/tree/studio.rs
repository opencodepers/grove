//! The studio pages of the right column, built like SpeedTree's material tabs.
//!
//! Material sets, leaf meshes, the Leaf page, masks, displacements and rules live here, and
//! every value is saved in the scene file. A page that cannot act on the tree
//! yet says so on the control, and the control is drawn greyed out.

use crate::model::Materials;
use serde::{Deserialize, Serialize};

/// The tabs across the top of the right column.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum StudioPage {
    #[default]
    Materials,
    MaterialSets,
    Meshes,
    Leaf,
    Masks,
    Displacements,
    Rules,
}

impl StudioPage {
    pub const ALL: [StudioPage; 7] = [
        StudioPage::Materials,
        StudioPage::MaterialSets,
        StudioPage::Meshes,
        StudioPage::Leaf,
        StudioPage::Masks,
        StudioPage::Displacements,
        StudioPage::Rules,
    ];

    pub fn label(self) -> &'static str {
        match self {
            StudioPage::Materials => "Materials",
            StudioPage::MaterialSets => "Material Sets",
            StudioPage::Meshes => "Meshes",
            StudioPage::Leaf => "Leaf",
            StudioPage::Masks => "Masks",
            StudioPage::Displacements => "Displacements",
            StudioPage::Rules => "Rules",
        }
    }

    /// The page named by `label`, in any case. The render tool uses this.
    pub fn from_label(label: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|page| page.label().eq_ignore_ascii_case(label.trim()))
    }
}

/// The sub-tabs inside the Materials page.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum MaterialTab {
    #[default]
    Settings,
    Cutouts,
    Meshes,
    UvAreas,
    Shader,
}

impl MaterialTab {
    pub const ALL: [MaterialTab; 5] = [
        MaterialTab::Settings,
        MaterialTab::Cutouts,
        MaterialTab::Meshes,
        MaterialTab::UvAreas,
        MaterialTab::Shader,
    ];

    pub fn label(self) -> &'static str {
        match self {
            MaterialTab::Settings => "Settings",
            MaterialTab::Cutouts => "Cutouts",
            MaterialTab::Meshes => "Meshes",
            MaterialTab::UvAreas => "UV Areas",
            MaterialTab::Shader => "Shader",
        }
    }

    /// The sub-tab named by `label`, in any case. The render tool uses this.
    pub fn from_label(label: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|tab| tab.label().eq_ignore_ascii_case(label.trim()))
    }
}

/// One of the twelve map slots under the Settings page.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MapSlot {
    pub name: String,
    /// The image in `assets/`. Empty shows an empty box.
    pub texture: String,
    /// The slot's own number. The renderer reads it where it means something.
    pub value: f32,
    /// The tick beside the slot.
    pub on: bool,
}

impl MapSlot {
    fn new(name: &str, value: f32) -> Self {
        Self {
            name: name.to_owned(),
            texture: String::new(),
            value,
            on: true,
        }
    }
}

/// A named set of materials. One set is the active one.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MaterialSet {
    pub name: String,
    pub materials: Materials,
}

/// One mask slot: a picture, a tick and a value.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MaskSlot {
    pub name: String,
    pub texture: String,
    pub on: bool,
    pub value: f32,
    /// What the mask acts on, in plain words.
    pub acts_on: String,
}

/// What a displacement moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DisplacementTarget {
    Trunk,
    Branches,
    Leaves,
}

impl DisplacementTarget {
    pub const ALL: [DisplacementTarget; 3] = [
        DisplacementTarget::Trunk,
        DisplacementTarget::Branches,
        DisplacementTarget::Leaves,
    ];

    pub fn label(self) -> &'static str {
        match self {
            DisplacementTarget::Trunk => "Trunk",
            DisplacementTarget::Branches => "Branches",
            DisplacementTarget::Leaves => "Leaves",
        }
    }
}

/// One displacement slot: a strength, a direction and what it acts on.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DisplacementSlot {
    pub name: String,
    pub strength: f32,
    pub direction: [f32; 3],
    pub target: DisplacementTarget,
}

/// When a rule fires.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RuleCondition {
    Always,
    HeightAbove,
    LevelAtLeast,
}

impl RuleCondition {
    pub const ALL: [RuleCondition; 3] = [
        RuleCondition::Always,
        RuleCondition::HeightAbove,
        RuleCondition::LevelAtLeast,
    ];

    pub fn label(self) -> &'static str {
        match self {
            RuleCondition::Always => "Always",
            RuleCondition::HeightAbove => "Height above",
            RuleCondition::LevelAtLeast => "Level at least",
        }
    }
}

/// What a rule changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RuleChange {
    LeafColour,
    LeafDensity,
    BranchSize,
}

impl RuleChange {
    pub const ALL: [RuleChange; 3] = [
        RuleChange::LeafColour,
        RuleChange::LeafDensity,
        RuleChange::BranchSize,
    ];

    pub fn label(self) -> &'static str {
        match self {
            RuleChange::LeafColour => "Colour",
            RuleChange::LeafDensity => "Density",
            RuleChange::BranchSize => "Size",
        }
    }
}

/// One UV area over the leaf card: the rectangle the mesh reads, in 0 to 1.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct UvArea {
    pub name: String,
    /// Left, top, right and bottom of the area, in 0 to 1.
    pub rect: [f32; 4],
}

impl UvArea {
    fn new(name: &str, rect: [f32; 4]) -> Self {
        Self {
            name: name.to_owned(),
            rect,
        }
    }

    /// The 4x4 atlas cell this area sits in, from the middle of the area.
    pub fn atlas_cell(&self) -> u32 {
        let u = ((self.rect[0] + self.rect[2]) * 0.5).clamp(0.0, 0.999);
        let v = ((self.rect[1] + self.rect[3]) * 0.5).clamp(0.0, 0.999);
        let column = (u * 4.0).floor() as u32;
        let row = (v * 4.0).floor() as u32;
        (row * 4 + column).min(15)
    }
}

/// A name, a condition and what it changes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rule {
    pub name: String,
    pub condition: RuleCondition,
    pub threshold: f32,
    pub change: RuleChange,
    pub amount: f32,
    /// The colour a Colour rule moves the leaves toward.
    pub colour: [f32; 3],
}

impl Default for Rule {
    fn default() -> Self {
        Self {
            name: "New rule".to_owned(),
            condition: RuleCondition::HeightAbove,
            threshold: 4.0,
            change: RuleChange::LeafDensity,
            amount: 0.5,
            colour: [0.62, 0.70, 0.24],
        }
    }
}

impl Rule {
    /// Whether the tree this rule is about passes its condition. The condition
    /// tests the whole tree, not one branch at a time.
    pub fn holds(&self, params: &crate::model::TreeParams) -> bool {
        match self.condition {
            RuleCondition::Always => true,
            RuleCondition::HeightAbove => params.trunk_height > self.threshold,
            RuleCondition::LevelAtLeast => params.levels as f32 >= self.threshold,
        }
    }
}

/// Everything the right column's pages hold, saved in the scene.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Studio {
    pub page: StudioPage,
    /// The sub-tab of the Materials page.
    pub tab: MaterialTab,
    pub material_sets: Vec<MaterialSet>,
    /// The index of the active set.
    pub active_set: usize,
    pub masks: Vec<MaskSlot>,
    pub displacements: Vec<DisplacementSlot>,
    pub rules: Vec<Rule>,
    /// Main.
    pub two_sided: bool,
    /// Variations: the gradient bar and its amount.
    pub variation_from: [f32; 3],
    pub variation_to: [f32; 3],
    pub variations_amount: f32,
    /// Back. `back_material` is "Same as front" or "Own colour"; `back_color`
    /// is the colour of that own material, and `back_spacing` the gap between
    /// the two faces, in metres.
    pub back_material: String,
    pub back_color: [f32; 3],
    pub back_spacing: f32,
    /// Atlas.
    pub atlas_scale: f32,
    pub atlas_handling: String,
    pub atlas_name: String,
    /// Other.
    pub max_resolution: u32,
    pub user_data: String,
    /// The twelve map slots, in the SpeedTree order.
    pub maps: Vec<MapSlot>,
    /// The UV areas of the UV Areas sub-tab, and the one the button applies.
    pub uv_areas: Vec<UvArea>,
    pub uv_active: usize,
}

impl Default for Studio {
    fn default() -> Self {
        Self {
            page: StudioPage::Materials,
            tab: MaterialTab::Settings,
            material_sets: vec![MaterialSet {
                name: "Default Set".to_owned(),
                materials: Materials::default(),
            }],
            active_set: 0,
            masks: vec![
                MaskSlot {
                    name: "Leaf mask".to_owned(),
                    texture: String::new(),
                    on: true,
                    value: 0.6,
                    acts_on: "the leaf card and the cutout".to_owned(),
                },
                MaskSlot {
                    name: "Bark mask".to_owned(),
                    texture: String::new(),
                    on: false,
                    value: 0.5,
                    acts_on: "the bark colour".to_owned(),
                },
            ],
            displacements: vec![DisplacementSlot {
                name: "Wind lean".to_owned(),
                strength: 0.0,
                direction: [1.0, 0.0, 0.0],
                target: DisplacementTarget::Trunk,
            }],
            rules: Vec::new(),
            two_sided: true,
            variation_from: [0.20, 0.38, 0.14],
            variation_to: [0.55, 0.72, 0.24],
            variations_amount: 0.35,
            back_material: "Same as front".to_owned(),
            back_color: [0.22, 0.40, 0.16],
            back_spacing: 0.0,
            atlas_scale: 1.0,
            atlas_handling: "Fit".to_owned(),
            atlas_name: "leaf".to_owned(),
            max_resolution: 2048,
            user_data: String::new(),
            maps: vec![
                MapSlot::new("Color", 1.0),
                MapSlot::new("Opacity", 0.6),
                MapSlot::new("Normal", 1.0),
                MapSlot::new("Gloss", 0.3),
                MapSlot::new("Specular", 0.2),
                MapSlot::new("Metallic", 0.0),
                MapSlot::new("Subsurface", 0.4),
                MapSlot::new("Subsurface%", 1.0),
                MapSlot::new("AO", 1.0),
                MapSlot::new("Height", 1.0),
                MapSlot::new("Custom", 1.0),
                MapSlot::new("Custom2", 1.0),
            ],
            uv_areas: vec![
                UvArea::new("Whole card", [0.0, 0.0, 1.0, 1.0]),
                UvArea::new("Top leaf", [0.25, 0.0, 0.5, 0.25]),
            ],
            uv_active: 0,
        }
    }
}

impl Studio {
    /// The leaf cutout threshold the shader uses. The Opacity slot and the leaf
    /// mask both feed it, so the ticks and the numbers do something.
    pub fn leaf_cutout(&self) -> f32 {
        let opacity = self
            .maps
            .iter()
            .find(|map| map.name == "Opacity")
            .filter(|map| map.on)
            .map(|map| map.value)
            .unwrap_or(0.6);
        let mask = self
            .masks
            .iter()
            .find(|mask| mask.acts_on.contains("cutout"))
            .filter(|mask| mask.on)
            .map(|mask| mask.value)
            .unwrap_or(1.0);
        (opacity * mask).clamp(0.05, 1.0)
    }

    /// The Subsurface slot, as the leaf shader reads it.
    pub fn subsurface(&self) -> f32 {
        self.map_value("Subsurface").unwrap_or(0.0).clamp(0.0, 1.0)
    }

    /// The Height slot, as the bark shader reads it.
    pub fn height_strength(&self) -> f32 {
        self.map_value("Height").unwrap_or(1.0).clamp(0.0, 1.0)
    }

    /// The gloss value the bark shader uses.
    pub fn bark_gloss(&self) -> f32 {
        self.map_value("Gloss").unwrap_or(0.0).clamp(0.0, 1.0)
    }

    /// The number of a map slot, or `None` when the slot is off.
    pub fn map_value(&self, name: &str) -> Option<f32> {
        self.maps
            .iter()
            .find(|map| map.name == name)
            .filter(|map| map.on)
            .map(|map| map.value)
    }

    /// The active set, if there is one.
    pub fn active(&self) -> Option<&MaterialSet> {
        self.material_sets.get(self.active_set)
    }

    /// The name of the active set, or a stand-in when there is none.
    pub fn active_name(&self) -> String {
        self.active()
            .map(|set| set.name.clone())
            .unwrap_or_else(|| "No set".to_owned())
    }

    /// Add a set that holds `materials` and make it the active one. Returns
    /// the index of the new set.
    pub fn new_set(&mut self, name: &str, materials: &Materials) -> usize {
        self.material_sets.push(MaterialSet {
            name: name.to_owned(),
            materials: materials.clone(),
        });
        self.active_set = self.material_sets.len() - 1;
        self.active_set
    }

    /// Copy the active set, name the copy and make it active. Returns its
    /// index, or `None` when there is no set to copy.
    pub fn duplicate_active(&mut self) -> Option<usize> {
        let copy = self.material_sets.get(self.active_set)?.clone();
        self.material_sets.push(MaterialSet {
            name: format!("{} copy", copy.name),
            materials: copy.materials,
        });
        self.active_set = self.material_sets.len() - 1;
        Some(self.active_set)
    }

    /// Remove the set at `index`. The last set stays, because the tree always
    /// needs one material.
    pub fn remove_set(&mut self, index: usize) -> Result<(), String> {
        if self.material_sets.len() <= 1 {
            return Err("The tree needs one material set, so the last set stays.".to_owned());
        }
        if index >= self.material_sets.len() {
            return Err("That set is not in the list.".to_owned());
        }
        self.material_sets.remove(index);
        self.active_set = self.active_set.min(self.material_sets.len() - 1);
        Ok(())
    }

    /// Store the current materials into the active set.
    pub fn store_active(&mut self, materials: &Materials) {
        if let Some(set) = self.material_sets.get_mut(self.active_set) {
            set.materials = materials.clone();
        }
    }
}

//! The node graph document: the tiles, their links, their places and their
//! settings. The tree is built from this document, so a change here changes the
//! tree in the viewport.

use crate::generator::GraphKind;
use crate::model::{LevelParams, TreeParams};
use serde::{Deserialize, Serialize};

/// One tile in the graph.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GraphNodeDoc {
    pub kind: GraphKind,
    /// Branch level for a branch tile, 0 for the others.
    #[serde(default)]
    pub level: u32,
    /// Where the user dragged the tile, as an offset from its place.
    #[serde(default)]
    pub pos: Option<[f32; 2]>,
    /// Branch settings.
    #[serde(default)]
    pub count: u32,
    #[serde(default)]
    pub angle: f32,
    #[serde(default)]
    pub length: f32,
    #[serde(default)]
    pub taper: f32,
    /// Use this tile's own count, angle and length instead of the shared
    /// numbers. A scene file written before this field loads as `true`, so the
    /// saved numbers keep working.
    #[serde(default = "default_custom")]
    pub custom: bool,
    /// The bend curve of this branch level. `None` keeps the branch straight.
    #[serde(default)]
    pub bend_curve: Option<Vec<[f32; 2]>>,
    /// Frond settings.
    #[serde(default = "default_density")]
    pub density: f32,
    #[serde(default = "default_leaf_size")]
    pub size: f32,
    /// Leaf bend, cup, twist and crown controls carried on the fronds tile.
    #[serde(default = "default_leaf_curl")]
    pub curl: f32,
    #[serde(default = "default_leaf_cup")]
    pub cup: f32,
    #[serde(default = "default_leaf_twist")]
    pub twist: f32,
    #[serde(default = "default_leaf_fill")]
    pub fill: f32,
    #[serde(default = "default_crown_variance")]
    pub crown_variance: f32,
}

fn default_custom() -> bool {
    true
}

fn default_density() -> f32 {
    0.8
}

fn default_leaf_size() -> f32 {
    0.16
}

fn default_leaf_curl() -> f32 {
    0.5
}

fn default_leaf_cup() -> f32 {
    0.35
}

fn default_leaf_twist() -> f32 {
    16.0
}

fn default_leaf_fill() -> f32 {
    0.35
}

fn default_crown_variance() -> f32 {
    0.55
}

impl GraphNodeDoc {
    fn new(kind: GraphKind, level: u32) -> Self {
        Self {
            kind,
            level,
            pos: None,
            count: 2,
            angle: 42.0,
            length: 0.62,
            taper: 0.2,
            custom: false,
            bend_curve: None,
            density: default_density(),
            size: default_leaf_size(),
            curl: default_leaf_curl(),
            cup: default_leaf_cup(),
            twist: default_leaf_twist(),
            fill: default_leaf_fill(),
            crown_variance: default_crown_variance(),
        }
    }
}

/// The tiles and the links between them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GraphDoc {
    pub nodes: Vec<GraphNodeDoc>,
    /// `(from, to)` pairs of node indices.
    pub links: Vec<(usize, usize)>,
}

impl GraphDoc {
    /// The graph that matches a set of parameters: a trunk, one tile per branch
    /// level, the fronds and the leaf mesh, linked in a chain.
    pub fn from_params(params: &TreeParams) -> Self {
        let mut nodes = vec![GraphNodeDoc::new(GraphKind::Trunk, 0)];
        let mut links = Vec::new();
        let mut previous = 0usize;
        for level in 1..=params.levels {
            let mut node = GraphNodeDoc::new(GraphKind::Branch, level);
            node.count = params.level_count(level);
            node.angle = params.level_angle(level);
            node.length = params.level_length(level);
            node.taper = params.level_taper(level);
            node.bend_curve = params
                .level_bend_curves
                .get(level.saturating_sub(1) as usize)
                .and_then(|curve| curve.clone());
            node.custom = params
                .level_overrides
                .get(level.saturating_sub(1) as usize)
                .map(|entry| entry.is_some())
                .unwrap_or(false);
            nodes.push(node);
            links.push((previous, nodes.len() - 1));
            previous = nodes.len() - 1;
        }
        if params.leaf_density > 0.0 {
            let mut node = GraphNodeDoc::new(GraphKind::Fronds, 0);
            node.density = params.leaf_density;
            node.size = params.leaf_size;
            node.curl = params.leaf_curl;
            node.cup = params.leaf_cup;
            node.twist = params.leaf_twist_degrees;
            node.fill = params.leaf_fill;
            node.crown_variance = params.crown_variance;
            nodes.push(node);
            links.push((previous, nodes.len() - 1));
            previous = nodes.len() - 1;
        }
        if params.leaf_mesh {
            nodes.push(GraphNodeDoc::new(GraphKind::LeafMesh, 0));
            links.push((previous, nodes.len() - 1));
        }
        Self { nodes, links }
    }

    /// The nodes the trunk reaches, in order. An unlinked tile is not here, so
    /// it is not generated.
    pub fn chain(&self) -> Vec<usize> {
        let Some(start) = self
            .nodes
            .iter()
            .position(|node| node.kind == GraphKind::Trunk)
        else {
            return Vec::new();
        };
        let mut chain = vec![start];
        let mut current = start;
        while let Some((_, next)) = self.links.iter().find(|(from, _)| *from == current) {
            if chain.contains(next) || *next >= self.nodes.len() {
                break;
            }
            chain.push(*next);
            current = *next;
        }
        chain
    }

    /// Write the graph into the parameters the generator reads.
    pub fn apply(&self, params: &mut TreeParams) {
        let mut levels = 0u32;
        let mut overrides = Vec::new();
        let mut density = 0.0;
        let mut mesh = false;
        let mut fronds: Option<&GraphNodeDoc> = None;
        for index in self.chain() {
            let node = &self.nodes[index];
            match node.kind {
                GraphKind::Branch => {
                    levels += 1;
                    overrides.push(if node.custom {
                        Some(LevelParams {
                            count: node.count,
                            angle: node.angle,
                            length: node.length,
                            taper: node.taper,
                        })
                    } else {
                        None
                    });
                }
                GraphKind::Fronds => {
                    density = node.density;
                    fronds = Some(node);
                }
                GraphKind::LeafMesh => mesh = true,
                GraphKind::Trunk => {}
            }
        }
        params.levels = levels.min(crate::model::MAX_BRANCH_LEVELS);
        params.level_overrides = overrides;
        params.level_bend_curves = self
            .chain()
            .into_iter()
            .filter(|index| self.nodes[*index].kind == GraphKind::Branch)
            .map(|index| self.nodes[index].bend_curve.clone())
            .collect();
        params.leaf_density = density;
        params.leaf_mesh = mesh;
        if let Some(node) = fronds {
            params.leaf_size = node.size.clamp(0.05, 2.0);
            params.leaf_curl = node.curl.clamp(0.0, 1.0);
            params.leaf_cup = node.cup.clamp(0.0, 1.0);
            params.leaf_twist_degrees = node.twist.clamp(0.0, 90.0);
            params.leaf_fill = node.fill.clamp(0.0, 1.0);
            params.crown_variance = node.crown_variance.clamp(0.0, 1.0);
        }
    }

    /// Why a link from `from` to `to` is not allowed, or `Ok` when it is.
    pub fn can_link(&self, from: usize, to: usize) -> Result<(), &'static str> {
        let (Some(source), Some(target)) = (self.nodes.get(from), self.nodes.get(to)) else {
            return Err("That tile is not in the graph.");
        };
        if from == to {
            return Err("A node cannot link to itself.");
        }
        if source.kind == GraphKind::LeafMesh {
            return Err("The leaf mesh has no output.");
        }
        if target.kind == GraphKind::Trunk {
            return Err("The trunk has no input.");
        }
        // A link is refused when the target already feeds the source.
        let mut current = Some(to);
        let mut guard = 0;
        while let Some(index) = current {
            if index == from {
                return Err("That link would make a cycle.");
            }
            guard += 1;
            if guard > self.nodes.len() + 1 {
                break;
            }
            current = self
                .links
                .iter()
                .find(|(start, _)| *start == index)
                .map(|(_, next)| *next);
        }
        if self.links.iter().any(|(_, into)| *into == to) {
            return Err("That input already has a link. Cut it first.");
        }
        Ok(())
    }

    /// Make a link, or say why not.
    pub fn link(&mut self, from: usize, to: usize) -> Result<(), &'static str> {
        self.can_link(from, to)?;
        self.links.push((from, to));
        Ok(())
    }

    /// Cut the link at `index`.
    pub fn cut(&mut self, index: usize) -> Result<(), &'static str> {
        if index >= self.links.len() {
            return Err("There is no link there.");
        }
        self.links.remove(index);
        Ok(())
    }

    /// Add a tile of `kind`, linked after the last tile in the chain.
    /// Why a tile of `kind` cannot be added, or `Ok` when it can.
    pub fn can_add(&self, kind: GraphKind) -> Result<(), &'static str> {
        match kind {
            GraphKind::Trunk => return Err("A tree has one trunk."),
            GraphKind::Branch => {
                let branches = self
                    .nodes
                    .iter()
                    .filter(|node| node.kind == GraphKind::Branch)
                    .count();
                if branches >= crate::model::MAX_BRANCH_LEVELS as usize {
                    return Err("The tree already has five branch levels.");
                }
            }
            GraphKind::Fronds => {
                if self.has_kind(GraphKind::Fronds) {
                    return Err("The graph already has fronds.");
                }
            }
            GraphKind::LeafMesh => {
                if self.has_kind(GraphKind::LeafMesh) {
                    return Err("The graph already has a leaf mesh.");
                }
            }
        }
        Ok(())
    }

    pub fn add(&mut self, kind: GraphKind) -> Result<usize, &'static str> {
        self.can_add(kind)?;
        let level = self
            .nodes
            .iter()
            .filter(|node| node.kind == GraphKind::Branch)
            .map(|node| node.level)
            .max()
            .unwrap_or(0)
            + 1;
        let node = GraphNodeDoc::new(kind, if kind == GraphKind::Branch { level } else { 0 });
        self.nodes.push(node);
        let index = self.nodes.len() - 1;
        self.relink_chain();
        Ok(index)
    }

    /// Why a tile cannot be removed, or `Ok` when it can.
    pub fn can_remove(&self, index: usize) -> Result<(), &'static str> {
        let Some(node) = self.nodes.get(index) else {
            return Err("That tile is not in the graph.");
        };
        match node.kind {
            GraphKind::Trunk => Err("A tree needs a trunk."),
            GraphKind::Branch => {
                let last = self
                    .chain()
                    .into_iter()
                    .rfind(|index| self.nodes[*index].kind == GraphKind::Branch);
                if last != Some(index) {
                    return Err("Only the last branch level can be removed.");
                }
                Ok(())
            }
            GraphKind::Fronds | GraphKind::LeafMesh => Ok(()),
        }
    }

    /// Remove a tile. The trunk stays, and only the last branch level can go.
    pub fn remove(&mut self, index: usize) -> Result<(), &'static str> {
        self.can_remove(index)?;
        self.nodes.remove(index);
        self.links
            .retain(|(from, to)| *from != index && *to != index);
        for (from, to) in &mut self.links {
            if *from > index {
                *from -= 1;
            }
            if *to > index {
                *to -= 1;
            }
        }
        self.relink_chain();
        Ok(())
    }

    /// Link the tiles in their natural order: trunk, branch levels, fronds,
    /// leaf mesh. Adding or removing a tile keeps the graph valid this way.
    pub fn relink_chain(&mut self) {
        let mut order: Vec<usize> = (0..self.nodes.len()).collect();
        order.sort_by_key(|index| {
            let node = &self.nodes[*index];
            let rank = match node.kind {
                GraphKind::Trunk => 0,
                GraphKind::Branch => 1,
                GraphKind::Fronds => 2,
                GraphKind::LeafMesh => 3,
            };
            (rank, node.level)
        });
        self.links = order.windows(2).map(|pair| (pair[0], pair[1])).collect();
    }

    /// Put every tile back in its place.
    pub fn tidy(&mut self) {
        for node in &mut self.nodes {
            node.pos = None;
        }
    }

    /// The place of a tile when it was never dragged, in graph units.
    pub fn default_pos(&self, index: usize) -> [f32; 2] {
        let Some(node) = self.nodes.get(index) else {
            return [0.0, 0.0];
        };
        match node.kind {
            GraphKind::Trunk => [0.0, 0.0],
            GraphKind::Branch => [1.0, (node.level.saturating_sub(1)) as f32],
            GraphKind::Fronds => [2.0, 0.0],
            GraphKind::LeafMesh => [3.0, 0.0],
        }
    }

    pub fn has_kind(&self, kind: GraphKind) -> bool {
        self.nodes.iter().any(|node| node.kind == kind)
    }

    /// The node of `kind`, if the graph has one.
    pub fn find(&self, kind: GraphKind) -> Option<usize> {
        self.nodes.iter().position(|node| node.kind == kind)
    }
}

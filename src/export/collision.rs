//! A simple collision proxy: one tapered box for the trunk and one tapered box
//! per branch level. It is a proxy, not the render mesh, so a game can test
//! against it cheaply.

use crate::mesh::{MeshData, TreeMesh};
use crate::model::{Materials, TreeParams};
use glam::Vec3;
use std::path::Path;

/// One tapered box. `bottom` and `top` are the half sizes in x and z at the
/// two ends, and `y` is the height range.
#[derive(Clone, Debug, PartialEq)]
pub struct Hull {
    pub name: String,
    pub center: [f32; 2],
    pub y: [f32; 2],
    pub bottom: f32,
    pub top: f32,
}

/// Build the hulls from the bark vertices, so the proxy follows the real tree.
pub fn build(tree: &TreeMesh, params: &TreeParams) -> Vec<Hull> {
    let mut hulls = Vec::new();
    let height = params.trunk_height.max(0.1);
    let trunk_top = (height * params.branch_start.clamp(0.0, 1.0)).max(0.2);
    hulls.push(Hull {
        name: "trunk".to_string(),
        center: [0.0, 0.0],
        y: [0.0, trunk_top],
        bottom: params.base_radius.max(0.02),
        top: (params.base_radius
            * params
                .taper_curve
                .as_ref()
                .map_or(params.taper, |curve| crate::model::curve_at(curve, 1.0)))
        .max(0.01),
    });

    // Split the bark above the trunk into one band per branch level and take
    // the extent of each band.
    let levels = params.levels.clamp(1, 4) as usize;
    let top = tree.bounds.max.y.max(trunk_top + 0.1);
    let step = (top - trunk_top) / levels as f32;
    for level in 0..levels {
        let low = trunk_top + step * level as f32;
        let high = low + step;
        let mut min = Vec3::splat(f32::MAX);
        let mut max = Vec3::splat(f32::MIN);
        for position in &tree.bark.positions {
            let point = Vec3::from_array(*position);
            if point.y >= low && point.y <= high {
                min = min.min(point);
                max = max.max(point);
            }
        }
        if min.x > max.x {
            continue;
        }
        let center = [(min.x + max.x) * 0.5, (min.z + max.z) * 0.5];
        let bottom = ((max.x - min.x).max(max.z - min.z) * 0.5).max(0.02);
        hulls.push(Hull {
            name: format!("level_{}", level + 1),
            center,
            y: [low, high],
            bottom,
            top: (bottom * 0.6).max(0.01),
        });
    }
    hulls
}

/// The hulls as one mesh of boxes, so the glTF writer can carry them.
pub fn to_mesh(hulls: &[Hull]) -> TreeMesh {
    let mut data = MeshData::default();
    for hull in hulls {
        let [cx, cz] = hull.center;
        let [y0, y1] = hull.y;
        let corners = [
            [cx - hull.bottom, y0, cz - hull.bottom],
            [cx + hull.bottom, y0, cz - hull.bottom],
            [cx + hull.bottom, y0, cz + hull.bottom],
            [cx - hull.bottom, y0, cz + hull.bottom],
            [cx - hull.top, y1, cz - hull.top],
            [cx + hull.top, y1, cz - hull.top],
            [cx + hull.top, y1, cz + hull.top],
            [cx - hull.top, y1, cz + hull.top],
        ];
        let faces = [
            [0, 1, 2, 3],
            [4, 5, 6, 7],
            [0, 1, 5, 4],
            [1, 2, 6, 5],
            [2, 3, 7, 6],
            [3, 0, 4, 7],
        ];
        for face in faces {
            let base = data.positions.len() as u32;
            for index in face {
                let point = corners[index];
                data.positions.push(point);
                data.normals.push([0.0, 1.0, 0.0]);
                data.uvs.push([0.0, 0.0]);
                data.sway.push(0.0);
                data.phase.push(0.0);
                data.pivots.push([0.0, 0.0, 0.0]);
                data.trunk.push(0.0);
                data.sway_response.push(1.0);
                data.flutter_response.push(1.0);
            }
            data.indices
                .extend([base, base + 1, base + 2, base, base + 2, base + 3]);
        }
    }
    let bounds = crate::mesh::Bounds::from_meshes(&[&data]);
    TreeMesh {
        bark: data,
        roots: MeshData::default(),
        leaves: MeshData::default(),
        bounds,
        skeleton: Default::default(),
        bark_tube: Vec::new(),
        leaf_tube: Vec::new(),
    }
}

/// Write the collision proxy as a glTF binary file.
pub fn export_collision(
    path: &Path,
    tree: &TreeMesh,
    params: &TreeParams,
    materials: &Materials,
) -> Result<usize, String> {
    let hulls = build(tree, params);
    let mesh = to_mesh(&hulls);
    crate::export::gltf::export_gltf_named(path, &mesh, materials, "Collision")?;
    Ok(hulls.len())
}

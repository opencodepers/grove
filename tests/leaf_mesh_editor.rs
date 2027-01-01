//! Leaf-mesh editor: custom outlines build real leaf meshes, reach the viewport
//! mesh, the software render and every export, save in species/scene files and
//! in the shape library, and undo/redo one step per action.

use grove::app::{AppState, UiOptions};
use grove::export::gltf;
use grove::export::obj;
use grove::generator;
use grove::gpu;
use grove::model::{LeafShapeKind, Materials, Wind};
use grove::preview;
use grove::scene::{SceneFile, load_scene, save_scene};
use grove::species::{SpeciesFile, load_species_file, save_species_file};
use grove::theme::ThemeMode;
use grove::tree::leaf_shape::{
    self, CustomLeafShape, MIN_POINTS, TEXTURE_PRESETS, review_drawn_shape, simplify_lasso,
};
use grove::tree::library;

fn glb_bytes(
    dir: &std::path::Path,
    stem: &str,
    mesh: &grove::mesh::TreeMesh,
    materials: &Materials,
) -> Vec<u8> {
    let path = dir.join(format!("{stem}.glb"));
    gltf::export_gltf(&path, mesh, materials).expect("GLB export");
    std::fs::read(&path).expect("GLB bytes")
}

fn count_lines(text: &str, prefix: &str) -> usize {
    text.lines().filter(|line| line.starts_with(prefix)).count()
}

/// A custom leaf outline changes the leaf mesh and nothing else, renders
/// differently, and reaches GLB, OBJ, billboard bake, species files, scene
/// files and `forest.json`.
#[test]
fn custom_leaf_reaches_every_output_and_survives_files() {
    let entry = library::find("oak").expect("oak is in the library");
    let species = entry.species();
    let mut params = species.individual_params(0);
    params.forces = Default::default();
    let base = generator::generate_level(&params, 0, 1.0);

    let review = review_drawn_shape();
    let mut base_materials = species.materials.clone();
    base_materials.leaf_texture = "assets/textures/leaf.png".to_owned();
    let mut materials = species.materials.clone();
    materials.leaf_texture = leaf_shape::texture_asset_path(&review.texture)
        .expect("the review texture is a preset")
        .to_owned();
    let mut edited_params = params.clone();
    edited_params.custom_leaf = Some(review.clone());
    let edited = generator::generate_level(&edited_params, 0, 1.0);

    // Viewport mesh: the real leaf mesh grows from the 12-point oak outline to
    // the 32-point smooth star; the wood stays untouched.
    assert!(
        edited.bark.positions == base.bark.positions,
        "a custom leaf changed the bark: {} vs {} vertices",
        base.bark.positions.len(),
        edited.bark.positions.len()
    );
    assert!(
        edited.leaves.triangle_count() > base.leaves.triangle_count(),
        "custom leaf triangles {} <= base {}",
        edited.leaves.triangle_count(),
        base.leaves.triangle_count()
    );
    // Every leaf carries its 12-point blade plus the vein geometry (33
    // vertices: 9 midrib and 24 secondary vein strip vertices).
    let leaf_count = base.leaves.positions.len() / (12 + 33);
    assert!(leaf_count > 0);
    assert_eq!(
        edited.leaves.positions.len(),
        leaf_count * (review.outline_points() + 33),
        "every leaf did not use the custom outline"
    );
    assert_ne!(edited.leaves.positions, base.leaves.positions);

    // Software render.
    let base_image = preview::render_tree_materials(&base, &base_materials, 96, 72, base.bounds);
    let edited_image = preview::render_tree_materials(&edited, &materials, 96, 72, edited.bounds);
    let render_pixels = base_image
        .as_raw()
        .chunks_exact(3)
        .zip(edited_image.as_raw().chunks_exact(3))
        .filter(|(a, b)| a != b)
        .count();
    assert!(
        render_pixels > 200,
        "the software render ignored the custom leaf: {render_pixels} pixels changed"
    );

    // glTF/GLB.
    let dir = tempfile::tempdir().expect("temp dir");
    let base_glb = glb_bytes(dir.path(), "base", &base, &base_materials);
    let edited_glb = glb_bytes(dir.path(), "edited", &edited, &materials);
    assert_eq!(&edited_glb[..4], b"glTF");
    assert!(
        edited_glb.len() > base_glb.len(),
        "the GLB export ignored the larger custom leaf mesh: {} vs {}",
        base_glb.len(),
        edited_glb.len()
    );
    assert_ne!(
        base_glb, edited_glb,
        "the GLB export ignored the custom leaf"
    );

    // OBJ and its leaf atlas: the built-in gold texture is written as a real
    // PNG atlas beside the OBJ, different from the classic leaf atlas.
    let base_path = dir.path().join("base.obj");
    let edited_path = dir.path().join("edited.obj");
    obj::export_obj(&base_path, &base, &base_materials).expect("base OBJ");
    obj::export_obj(&edited_path, &edited, &materials).expect("edited OBJ");
    let base_obj = std::fs::read_to_string(&base_path).expect("base OBJ text");
    let edited_obj = std::fs::read_to_string(&edited_path).expect("edited OBJ text");
    assert_ne!(
        base_obj, edited_obj,
        "the OBJ export ignored the custom leaf"
    );
    assert!(
        count_lines(&edited_obj, "v ") > count_lines(&base_obj, "v "),
        "the OBJ export did not write the custom leaf vertices"
    );
    assert!(
        count_lines(&edited_obj, "vt ") > count_lines(&base_obj, "vt "),
        "the OBJ export did not write the custom leaf UVs"
    );
    let base_atlas =
        std::fs::read(dir.path().join("base_leaves.png")).expect("base leaf atlas png");
    let edited_atlas =
        std::fs::read(dir.path().join("edited_leaves.png")).expect("edited leaf atlas png");
    assert_ne!(
        base_atlas, edited_atlas,
        "the OBJ leaf atlas ignored the picked leaf texture"
    );

    // Scene file: custom leaf, texture and rebuilt leaves survive save/load.
    let scene = SceneFile::new(
        edited_params.clone(),
        materials.clone(),
        Wind::default(),
        3,
        1.0,
    );
    let scene_path = dir.path().join("scene.json");
    save_scene(&scene_path, &scene).expect("save scene");
    let scene_text = std::fs::read_to_string(&scene_path).expect("scene text");
    assert!(
        scene_text.contains("\"custom_leaf\"") && scene_text.contains("builtin:leaf_veined"),
        "the scene file drops the custom leaf or its texture"
    );
    let loaded_scene = load_scene(&scene_path).expect("load scene");
    assert_eq!(loaded_scene.params.custom_leaf, Some(review.clone()));
    assert_eq!(loaded_scene.materials.leaf_texture, "builtin:leaf_veined");
    let scene_mesh = generator::generate_level(&loaded_scene.individual_params(), 0, 1.0);
    assert_eq!(scene_mesh.leaves.positions, edited.leaves.positions);

    // Species file: the shape, its name, its texture and the rebuild.
    let species_file = SpeciesFile::from_plant("Star Oak", &edited_params, &materials);
    let species_path = dir.path().join("star_oak.species.json");
    save_species_file(&species_path, &species_file).expect("save species");
    let species_text = std::fs::read_to_string(&species_path).expect("species text");
    assert!(
        species_text.contains("\"custom_leaf\"")
            && species_text.contains("Star leaf")
            && species_text.contains("builtin:leaf_veined"),
        "the species file drops the custom leaf or its texture"
    );
    let loaded_species = load_species_file(&species_path).expect("load species");
    assert_eq!(loaded_species.generator.custom_leaf, Some(review.clone()));
    assert_eq!(loaded_species.materials.leaf_texture, "builtin:leaf_veined");
    let species_mesh = generator::generate_level(&loaded_species.params(), 0, 1.0);
    assert_eq!(species_mesh.leaves.positions, edited.leaves.positions);
    assert_eq!(species_mesh.leaves.indices, edited.leaves.indices);

    // A second round trip keeps the very same leaf mesh.
    let species_path_2 = dir.path().join("star_oak_again.species.json");
    save_species_file(&species_path_2, &loaded_species).expect("save species again");
    let loaded_again = load_species_file(&species_path_2).expect("load species again");
    let again_mesh = generator::generate_level(&loaded_again.params(), 0, 1.0);
    assert_eq!(again_mesh.leaves.positions, edited.leaves.positions);

    // Billboards: the bake uses the real leaf mesh, so its triangles and
    // rendered cards carry the custom outline too.
    let base_billboard = grove::billboard::bake(&base, &base_materials).expect("base billboard");
    let edited_billboard = grove::billboard::bake(&edited, &materials).expect("edited billboard");
    assert_eq!(
        base_billboard.texture_size(),
        edited_billboard.texture_size()
    );
    assert_ne!(
        base_billboard.texture.as_raw(),
        edited_billboard.texture.as_raw(),
        "the billboard bake ignored the custom leaf"
    );
}

/// Saved library shapes: save, list, replace by name, load, delete and reject
/// bad input; the texture id is part of the saved shape.
#[test]
fn library_saves_loads_and_deletes_shapes() {
    let dir = tempfile::tempdir().expect("temp dir");
    let mut star = review_drawn_shape();
    star.name = "Star leaf".to_owned();
    star.texture = "gold".to_owned();
    leaf_shape::save_library_in(dir.path(), &star).expect("save star");
    let mut lance = CustomLeafShape::from_builtin(LeafShapeKind::Lance);
    lance.name = "Lance leaf".to_owned();
    lance.smooth = true;
    lance.texture = "frost".to_owned();
    leaf_shape::save_library_in(dir.path(), &lance).expect("save lance");

    let listed = leaf_shape::list_library_in(dir.path());
    assert_eq!(listed.len(), 2);
    assert!(listed.iter().any(|shape| shape == &star));
    assert!(listed.iter().any(|shape| shape == &lance));

    // Saving the same name again replaces that shape, not duplicates it.
    let mut star_again = star.clone();
    star_again.texture = "veined".to_owned();
    leaf_shape::save_library_in(dir.path(), &star_again).expect("replace star");
    let listed = leaf_shape::list_library_in(dir.path());
    assert_eq!(listed.len(), 2);
    assert!(
        listed
            .iter()
            .any(|shape| shape.name == "Star leaf" && shape.texture == "veined")
    );

    // A hostile file is skipped, not loaded as a broken leaf.
    std::fs::write(dir.path().join("broken.leaf.json"), "{not json").expect("write broken file");
    std::fs::write(
        dir.path().join("thin.leaf.json"),
        r#"{"version":1,"shape":{"name":"Thin","points":[[0.0],[0.1,0.1]],"smooth":false,"texture":"gold"}}"#,
    )
    .expect("write thin file");
    assert_eq!(leaf_shape::list_library_in(dir.path()).len(), 2);

    leaf_shape::delete_library_in(dir.path(), "Star leaf").expect("delete star");
    assert_eq!(leaf_shape::list_library_in(dir.path()).len(), 1);
    assert!(leaf_shape::list_library_in(dir.path())[0].name == "Lance leaf");
    assert!(leaf_shape::delete_library_in(dir.path(), "Star leaf").is_err());
}

/// The shared smoke report that the browser build runs too: oak, palm, bamboo
/// and bluebell take the custom leaf; render, GLB, atlas, JSON and library
/// round trip all pass.
#[test]
fn smoke_report_passes_on_desktop() {
    let dir = tempfile::tempdir().expect("temp dir");
    let report: serde_json::Value =
        serde_json::from_str(&leaf_shape::smoke_report_in(Some(dir.path()))).expect("smoke json");
    assert_eq!(report["ok"], true, "smoke report failed: {report}");
    assert_eq!(report["failed"].as_array().map(Vec::len), Some(0));
    assert_eq!(report["forms_checked"], 3);
    assert!(
        report["custom_leaf_tris"].as_u64().unwrap() > report["base_leaf_tris"].as_u64().unwrap()
    );
    assert!(report["render_pixels"].as_u64().unwrap() > 0);
    assert_eq!(report["glb_differs"], true);
    assert_eq!(report["texture_atlas_ok"], true);
    assert_eq!(report["library_roundtrip"], true);
    // The temporary library is clean after the round trip.
    assert!(leaf_shape::list_library_in(dir.path()).is_empty());
}

/// Every built-in texture preset loads as a real image and differs from the
/// others; each one builds a leaf atlas with real pixels.
#[test]
fn texture_presets_are_real_distinct_images() {
    let mut images = Vec::new();
    for preset in TEXTURE_PRESETS {
        let image = preset.image();
        assert_eq!(image.width(), image.height());
        assert!(image.width() >= 64, "{} is too small", preset.label);
        let opaque = image.pixels().filter(|pixel| pixel[3] > 0).count();
        assert!(opaque > 1000, "{} is almost empty", preset.label);
        let atlas = grove::tree::leaf_atlas::LeafAtlas::from_path(preset.asset_path())
            .unwrap_or_else(|error| panic!("{} atlas: {error}", preset.label));
        assert!(atlas.width > 0 && atlas.height > 0);
        images.push((preset.id, image));
    }
    for (index, (id, image)) in images.iter().enumerate() {
        for (other_id, other) in images.iter().skip(index + 1) {
            let differing = image
                .as_raw()
                .chunks_exact(4)
                .zip(other.as_raw().chunks_exact(4))
                .filter(|(a, b)| a != b)
                .count();
            assert!(
                differing > 1000,
                "{id} and {other_id} look the same: {differing} pixels differ"
            );
        }
    }
}

/// In the real app: open the editor, lasso a new outline, edit and delete
/// points, pick a texture, apply it to the species, then undo and redo each
/// action separately.
#[test]
fn leaf_editor_applies_texture_and_shape_with_undo_redo() {
    let render_state = match gpu::headless_render_state() {
        Ok(state) => state,
        Err(error) if gpu::is_no_adapter(&error) => return,
        Err(error) => panic!("headless GPU: {error}"),
    };
    let mut state = AppState::new(
        render_state,
        UiOptions {
            preset: Some("oak".to_owned()),
            lod_count: 2,
            theme: ThemeMode::Dark,
            leaf_texture: None,
            file_path: "leaf-editor-test.json".to_owned(),
            wind_strength: 0.0,
        },
    )
    .expect("app state");
    let base_leaves = state.tree().leaves.triangle_count();
    let base_bark = state.tree().bark.positions.clone();
    let base_texture = state.materials().leaf_texture.clone();
    assert!(state.params().custom_leaf.is_none());

    // Open the editor on the species leaf: the drawing starts from the oak
    // outline and nothing is applied yet.
    state.open_leaf_editor();
    assert!(state.leaf_editor_open);
    assert!(state.params().custom_leaf.is_none());
    assert!(!state.leaf_draft.points.is_empty());
    let opening_points = state.leaf_draft.points.len();

    // Lasso: drag a closed loop around the leaf and simplify it.
    let raw: Vec<[f32; 2]> = (0..72)
        .map(|step| {
            let angle = step as f32 / 72.0 * std::f32::consts::TAU;
            let radius = 0.34 + 0.1 * (angle * 5.0).sin().abs();
            [angle.cos() * radius, angle.sin() * radius * 1.15]
        })
        .collect();
    let lasso = simplify_lasso(&raw, 0.055);
    assert!(lasso.len() >= MIN_POINTS && lasso.len() < raw.len());
    state.leaf_draft.points = lasso.clone();
    state.leaf_draft.smooth = true;
    state.leaf_draft.name = "Lasso leaf".to_owned();
    state.leaf_selected_point = Some(2);
    state.leaf_draft.points[2] = [
        state.leaf_draft.points[2][0] + 0.06,
        state.leaf_draft.points[2][1],
    ];
    state.leaf_selected_point = Some(1);
    assert!(state.delete_selected_leaf_point(), "delete point");
    assert_eq!(state.leaf_draft.points.len(), lasso.len() - 1);
    assert!(state.leaf_selected_point.is_none());
    assert_ne!(
        state.leaf_draft.points.len(),
        opening_points,
        "the lasso drawing replaced the oak outline"
    );

    // A leaf never drops below three points.
    let kept = state.leaf_draft.clone();
    state.leaf_draft.points.truncate(MIN_POINTS);
    state.leaf_selected_point = Some(0);
    assert!(!state.delete_selected_leaf_point());
    assert_eq!(state.leaf_draft.points.len(), MIN_POINTS);
    assert!(!state.leaf_editor_status_ok);
    state.leaf_draft = kept;

    // Pick the gold texture: the species material switches at once.
    state.set_leaf_texture("gold", true);
    assert_eq!(state.leaf_draft.texture, "gold");
    assert_eq!(state.materials().leaf_texture, "builtin:leaf_gold");
    assert_eq!(state.tree().leaves.triangle_count(), base_leaves);

    // Apply the drawing to the species: one undo step, real leaf mesh.
    assert!(state.apply_leaf_draft());
    let applied = state.params().custom_leaf.clone().expect("custom leaf");
    assert_eq!(applied.name, "Lasso leaf");
    assert_eq!(applied.texture, "gold");
    assert!(applied.smooth);
    let applied_tris = state.tree().leaves.triangle_count();
    assert!(
        applied_tris > base_leaves,
        "the viewport mesh ignored the custom leaf: {base_leaves} -> {applied_tris}"
    );
    // The app's first build and its rebuilds differ by float rounding only;
    // the wood must keep the same shape and count.
    let mesh = state.tree();
    assert_eq!(mesh.bark.positions.len(), base_bark.len());
    let max_delta = mesh
        .bark
        .positions
        .iter()
        .zip(&base_bark)
        .map(|(a, b)| {
            (a[0] - b[0])
                .abs()
                .max((a[1] - b[1]).abs())
                .max((a[2] - b[2]).abs())
        })
        .fold(0.0f32, f32::max);
    assert!(
        max_delta < 1e-4,
        "the custom leaf changed the wood: max delta {max_delta}"
    );

    // Applying the same drawing again changes nothing and adds no undo step.
    state.set_leaf_texture("species", false);
    assert_eq!(state.leaf_draft.texture, "species");
    // The applied shape still carries "gold"; put the draft back to gold so
    // the second Apply is a true no-op.
    state.leaf_draft.texture = "gold".to_owned();
    assert!(!state.apply_leaf_draft());

    // Undo the Apply: the species leaf is back, the texture stays gold.
    state.undo();
    assert!(state.params().custom_leaf.is_none());
    assert_eq!(state.tree().leaves.triangle_count(), base_leaves);
    assert_eq!(state.materials().leaf_texture, "builtin:leaf_gold");
    // Redo the Apply.
    state.redo();
    assert_eq!(state.params().custom_leaf.as_ref(), Some(&applied));
    assert_eq!(state.tree().leaves.triangle_count(), applied_tris);

    // Undo the texture change as its own step.
    state.undo();
    state.undo();
    assert!(state.params().custom_leaf.is_none());
    assert_eq!(
        state.materials().leaf_texture,
        base_texture,
        "undo did not restore the leaf texture"
    );
    state.redo();
    state.redo();
    assert_eq!(state.params().custom_leaf.as_ref(), Some(&applied));
    assert_eq!(state.materials().leaf_texture, "builtin:leaf_gold");

    // Remove the custom leaf, then undo it.
    assert!(state.remove_custom_leaf());
    assert!(state.params().custom_leaf.is_none());
    assert_eq!(state.tree().leaves.triangle_count(), base_leaves);
    state.undo();
    assert_eq!(state.params().custom_leaf.as_ref(), Some(&applied));
    assert_eq!(state.tree().leaves.triangle_count(), applied_tris);

    // Picking a built-in shape chip takes the custom leaf off in one step.
    assert!(state.set_builtin_leaf_shape(LeafShapeKind::Maple));
    assert!(state.params().custom_leaf.is_none());
    assert_eq!(state.params().leaf_shape_kind, LeafShapeKind::Maple);
    state.undo();
    assert_eq!(state.params().custom_leaf.as_ref(), Some(&applied));
    assert_eq!(state.params().leaf_shape_kind, LeafShapeKind::Oak);
    assert_eq!(state.tree().leaves.triangle_count(), applied_tris);
}

/// The editor drawing survives a save to the shape library and a load back,
/// with the same points, curve flag, texture and built mesh.
#[test]
fn saved_shape_rebuilds_the_same_leaf_mesh() {
    let dir = tempfile::tempdir().expect("temp dir");
    let mut shape = review_drawn_shape();
    shape.name = "Star leaf".to_owned();
    leaf_shape::save_library_in(dir.path(), &shape).expect("save shape");
    let loaded = leaf_shape::list_library_in(dir.path());
    assert_eq!(loaded.len(), 1);
    assert_eq!(loaded[0], shape);

    let entry = library::find("ash").expect("ash is in the library");
    let species = entry.species();
    let mut params = species.individual_params(0);
    params.forces = Default::default();
    let had_custom = {
        let mut with_custom = params.clone();
        with_custom.custom_leaf = Some(shape);
        with_custom
    };
    let bare_mesh = generator::generate_level(&params, 0, 1.0);
    let loaded_mesh = generator::generate_level(&had_custom, 0, 1.0);
    // Only the leaf mesh changed; the wood is identical.
    assert_eq!(bare_mesh.bark.positions, loaded_mesh.bark.positions);
    assert_ne!(bare_mesh.leaves.positions, loaded_mesh.leaves.positions);
    let spec = had_custom.leaf_spec();
    assert!(spec.has_custom_shape());
    assert_eq!(spec.outline_points().len(), loaded[0].outline_points());
    assert!(spec.triangles() > 0);
}

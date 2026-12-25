//! Read a Grove `lod.json` and write a Unity or Unreal editor script that
//! builds the LOD group from the imported meshes.
//!
//! `lod.json` has one entry per level with `file`, `triangles` and
//! `screen_size`, plus an optional `kind: "billboard"` on the last entry and
//! an optional top-level `collision` file. The manifest screen sizes are the
//! heights where each level takes over, from LOD0 at 1.0 down. Unreal stores
//! the same values per LOD; Unity stores the height where a level switches to
//! the next one, so each Unity threshold is the next entry's screen size and
//! the last level uses zero (never culled).

use std::fs;
use std::path::{Path, PathBuf};

/// One level in `lod.json`.
#[derive(Debug, Clone, PartialEq)]
pub struct ImportEntry {
    pub file: String,
    pub triangles: usize,
    pub screen_size: f32,
    pub billboard: bool,
    /// Atlas layout and view angles when the billboard entry has them.
    pub billboard_meta: Option<crate::billboard::BillboardMeta>,
}

/// What the importer needs from `lod.json`.
#[derive(Debug, Clone, PartialEq)]
pub struct ImportManifest {
    pub lods: Vec<ImportEntry>,
    pub collision: Option<String>,
    /// Folder that holds the exported GLB files, made absolute.
    pub source_dir: PathBuf,
}

impl ImportManifest {
    /// The shared file stem, such as `tree` from `tree_LOD0.glb`.
    pub fn stem(&self) -> String {
        let first = self
            .lods
            .first()
            .map(|entry| entry.file.as_str())
            .unwrap_or("tree");
        let stem = Path::new(first)
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or("tree");
        let stem = stem.strip_suffix("_LOD0").unwrap_or(stem);
        if stem.is_empty() {
            "tree".to_owned()
        } else {
            stem.to_owned()
        }
    }

    /// Screen heights for Unity's `LOD[]`, one per entry, from LOD0 down.
    pub fn unity_thresholds(&self) -> Vec<f32> {
        let mut thresholds: Vec<f32> = self
            .lods
            .iter()
            .skip(1)
            .map(|entry| entry.screen_size)
            .collect();
        thresholds.push(0.0);
        thresholds
    }
}

/// Read and validate one `lod.json`.
pub fn read_lod_manifest(path: &Path) -> Result<ImportManifest, String> {
    let text = fs::read_to_string(path)
        .map_err(|error| format!("Cannot read {}: {error}", path.display()))?;
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let source_dir = fs::canonicalize(parent).unwrap_or_else(|_| parent.to_path_buf());
    parse_lod_manifest(&text, source_dir).map_err(|error| format!("{}: {error}", path.display()))
}

/// Parse manifest text. The folder that holds the files is passed separately
/// so the same check works on text read from memory.
pub fn parse_lod_manifest(text: &str, source_dir: PathBuf) -> Result<ImportManifest, String> {
    let value: serde_json::Value =
        serde_json::from_str(text).map_err(|error| format!("invalid JSON: {error}"))?;
    if !value.is_object() {
        return Err("the top level must be a JSON object with a 'lods' list".to_owned());
    }
    if let Some(version) = value.get("version") {
        if version.as_u64() != Some(1) {
            return Err(format!(
                "unsupported version {version}; Grove writes lod.json version 1"
            ));
        }
    }
    let raw_lods = value
        .get("lods")
        .and_then(|lods| lods.as_array())
        .ok_or_else(|| "field 'lods' is missing or not a list".to_owned())?;
    if raw_lods.is_empty() {
        return Err("field 'lods' has no entries".to_owned());
    }

    let mut lods: Vec<ImportEntry> = Vec::with_capacity(raw_lods.len());
    for (index, raw) in raw_lods.iter().enumerate() {
        let Some(object) = raw.as_object() else {
            return Err(format!("LOD {index} is not a JSON object"));
        };
        let file = match object.get("file") {
            Some(file) => file
                .as_str()
                .ok_or_else(|| format!("field 'file' in LOD {index} is not a string"))?,
            None => return Err(format!("field 'file' is missing in LOD {index}")),
        };
        check_file_name(file, index)?;

        let screen_size = match object.get("screen_size") {
            Some(size) => {
                let number = size
                    .as_f64()
                    .ok_or_else(|| format!("field 'screen_size' in LOD {index} is not a number"))?;
                if !number.is_finite() || !(0.0..=1.0).contains(&number) {
                    return Err(format!(
                        "field 'screen_size' in LOD {index} must be between 0 and 1, got {number}"
                    ));
                }
                number as f32
            }
            None => {
                return Err(format!(
                    "field 'screen_size' is missing in LOD {index}; Grove writes 1.0, 0.6, 0.3, 0.15 for four LODs and 0.075 for the billboard, so re-export the LOD set or add the value"
                ));
            }
        };
        if let Some(previous) = lods.last() {
            if screen_size >= previous.screen_size {
                return Err(format!(
                    "LOD {index} screen_size {screen_size} must be smaller than LOD {} screen_size {}; fix lod.json so levels run from near to far",
                    index - 1,
                    previous.screen_size
                ));
            }
        }

        let triangles = match object.get("triangles") {
            Some(triangles) => triangles
                .as_u64()
                .ok_or_else(|| format!("field 'triangles' in LOD {index} is not a whole number"))?
                as usize,
            // The count is only written into comments, so a missing count is safe.
            None => 0,
        };
        let billboard = object
            .get("kind")
            .and_then(|kind| kind.as_str())
            .is_some_and(|kind| kind == "billboard");
        let billboard_meta = match object.get("billboard") {
            Some(raw) if !raw.is_null() => Some(
                serde_json::from_value::<crate::billboard::BillboardMeta>(raw.clone()).map_err(
                    |error| format!("field 'billboard' in LOD {index} is invalid: {error}"),
                )?,
            ),
            _ => None,
        };
        lods.push(ImportEntry {
            file: file.to_owned(),
            triangles,
            screen_size,
            billboard,
            billboard_meta,
        });
    }

    let collision = value
        .get("collision")
        .and_then(|collision| collision.as_str())
        .map(str::to_owned);
    if let Some(collision) = &collision {
        check_file_name(collision, 0)
            .map_err(|_| "field 'collision' must be a plain file name".to_owned())?;
    }

    Ok(ImportManifest {
        lods,
        collision,
        source_dir,
    })
}

fn check_file_name(file: &str, index: usize) -> Result<(), String> {
    if file.is_empty()
        || file == "."
        || file == ".."
        || file.contains(['/', '\\'])
        || file.chars().any(char::is_control)
    {
        return Err(format!(
            "field 'file' in LOD {index} must be a plain file name inside the lod.json folder, got '{file}'"
        ));
    }
    Ok(())
}

/// Write the editor script for `engine` (`unity` or `unreal`) to `out`.
/// Returns the one-line result printed by the CLI.
pub fn write_script(lod_json: &Path, engine: &str, out: &Path) -> Result<String, String> {
    let manifest = read_lod_manifest(lod_json)?;
    let (script, label) = match engine.trim().to_ascii_lowercase().as_str() {
        "unity" => (unity_script(&manifest), "Unity"),
        "unreal" => (unreal_script(&manifest), "Unreal"),
        other => {
            return Err(format!("Unknown engine '{other}'. Use unity or unreal."));
        }
    };
    if let Some(parent) = out.parent().filter(|parent| !parent.as_os_str().is_empty()) {
        fs::create_dir_all(parent)
            .map_err(|error| format!("Cannot create {}: {error}", parent.display()))?;
    }
    fs::write(out, script).map_err(|error| format!("Cannot write {}: {error}", out.display()))?;
    Ok(format!(
        "Wrote {label} importer for {} LODs ({}) to {}.",
        manifest.lods.len(),
        manifest.stem(),
        out.display()
    ))
}

fn number(value: f32) -> String {
    let mut text = format!("{value:.6}");
    while text.ends_with('0') {
        text.pop();
    }
    if text.ends_with('.') {
        text.push('0');
    }
    text
}

fn csharp_string(text: &str) -> String {
    text.replace('\\', "\\\\").replace('"', "\\\"")
}

fn python_string(text: &str) -> String {
    text.replace('\\', "\\\\").replace('"', "\\\"")
}

fn identifier(stem: &str) -> String {
    let mut name = String::new();
    for character in stem.chars() {
        if character.is_ascii_alphanumeric() || character == '_' {
            name.push(character);
        } else {
            name.push('_');
        }
    }
    if name.is_empty() || name.starts_with(|c: char| c.is_ascii_digit()) {
        name.insert(0, '_');
    }
    name
}

const UNITY_TEMPLATE: &str = r#"// Generated by Grove from lod.json. Regenerate with:
//   grove import-lods lod.json --engine unity --out <file>.cs
// Tree set: @SET@
//
// @TABLE@
//
// Put this file in any folder under Assets/ of a Unity project that has
// glTFast installed, import the GLB files listed below, then run:
//   Tools > Grove > Build LOD Group (@SET@)
// The menu item creates one LOD Group root with one child per level and sets
// the thresholds from the manifest. Re-running it creates a fresh group; delete
// the old one first.
using System;
using System.Collections.Generic;
using System.IO;
using UnityEditor;
using UnityEngine;

public static class @CLASS@
{
    private const string GroveSetName = "@SET@";

    // Values from lod.json, in LOD order. A billboard entry is last.
    private static readonly string[] GroveFiles = { @FILES@ };
    private static readonly float[] GroveScreenSizes = { @SCREENS@ };
    private static readonly bool[] GroveBillboards = { @BILLBOARDS@ };
    private static readonly int[] GroveTriangles = { @TRIANGLES@ };
    private static readonly int GroveBillboardColumns = @COLUMNS@;
    private static readonly int GroveBillboardRows = @ROWS@;
    private static readonly float[] GroveBillboardAngles = { @ANGLES@ };

    [MenuItem("Tools/Grove/Build LOD Group (@MENU_SET@)")]
    public static void BuildLodGroup()
    {
        string[] modelPaths = new string[GroveFiles.Length];
        List<string> missing = new List<string>();
        for (int i = 0; i < GroveFiles.Length; i++)
        {
            modelPaths[i] = FindModelPath(GroveFiles[i]);
            if (modelPaths[i] == null)
            {
                missing.Add(GroveFiles[i]);
            }
        }
        if (missing.Count > 0)
        {
            Debug.LogError("Grove: cannot build the LOD group for '" + GroveSetName + "'. Import these GLB files into Assets first: " + string.Join(", ", missing));
            return;
        }

        GameObject root = new GameObject(GroveSetName + " LOD Group");
        Undo.RegisterCreatedObjectUndo(root, "Build Grove LOD Group");
        LOD[] lods = new LOD[GroveFiles.Length];
        for (int i = 0; i < GroveFiles.Length; i++)
        {
            GameObject asset = AssetDatabase.LoadAssetAtPath<GameObject>(modelPaths[i]);
            if (asset == null)
            {
                Debug.LogError("Grove: " + modelPaths[i] + " has no model GameObject. Import it as a glTF model and try again.");
                UnityEngine.Object.DestroyImmediate(root);
                return;
            }
            GameObject instance = PrefabUtility.InstantiatePrefab(asset) as GameObject;
            if (instance == null)
            {
                instance = UnityEngine.Object.Instantiate(asset);
            }
            instance.name = GroveBillboards[i] ? "Billboard" : "LOD" + i;
            instance.transform.SetParent(root.transform, false);
            instance.transform.localPosition = Vector3.zero;
            instance.transform.localRotation = Quaternion.identity;
            instance.transform.localScale = Vector3.one;

            Renderer[] renderers = instance.GetComponentsInChildren<Renderer>(true);
            if (renderers.Length == 0)
            {
                Debug.LogError("Grove: " + GroveFiles[i] + " has no Renderer components.");
                UnityEngine.Object.DestroyImmediate(root);
                return;
            }
            // A manifest screen size is the height where that level takes over.
            // Unity's LOD box holds the height where the level switches to the
            // next one, so use the next entry's screen size. The last level
            // gets zero, which keeps it visible instead of culling it.
            float threshold = i + 1 < GroveScreenSizes.Length ? GroveScreenSizes[i + 1] : 0.0f;
            lods[i] = new LOD(threshold, renderers);
        }

        LODGroup group = root.AddComponent<LODGroup>();
        group.SetLODs(lods);
        group.RecalculateBounds();
        Selection.activeGameObject = root;
        if (root.scene.IsValid())
        {
            UnityEditor.SceneManagement.EditorSceneManager.MarkSceneDirty(root.scene);
        }
        Debug.Log("Grove: built LOD group '" + GroveSetName + "' with " + GroveFiles.Length + " levels.");
    }

    // Pick the billboard atlas cell nearest the camera around the tree.
    // 0 degrees is the camera on the billboard's local +Z; angles turn to +X.
    public static int GroveBillboardCell(Vector3 cameraPosition, Transform billboard)
    {
        if (GroveBillboardAngles.Length <= 1)
        {
            return 0;
        }
        Vector3 local = billboard.InverseTransformPoint(cameraPosition);
        if (local.x * local.x + local.z * local.z < 1e-8f)
        {
            return 0;
        }
        float yaw = Mathf.Atan2(local.x, local.z) * Mathf.Rad2Deg;
        int best = 0;
        float bestDelta = float.MaxValue;
        for (int i = 0; i < GroveBillboardAngles.Length; i++)
        {
            float delta = Mathf.Abs(Mathf.DeltaAngle(yaw, GroveBillboardAngles[i]));
            if (delta < bestDelta)
            {
                bestDelta = delta;
                best = i;
            }
        }
        return best;
    }

    // The UV size and offset of one cell in the atlas, in image coordinates
    // with V down from the top. Unity's texture origin is bottom-left, so use
    // offset.y = 1 - v - dv when you set mainTextureScale and mainTextureOffset.
    public static Vector4 GroveBillboardUv(int cell)
    {
        int columns = Mathf.Max(1, GroveBillboardColumns);
        int rows = Mathf.Max(1, GroveBillboardRows);
        int cells = columns * rows;
        int index = ((cell % cells) + cells) % cells;
        float du = 1f / columns;
        float dv = 1f / rows;
        float u = (index % columns) * du;
        float v = (index / columns) * dv;
        return new Vector4(du, dv, u, v);
    }

    private static string FindModelPath(string fileName)
    {
        string filter = Path.GetFileNameWithoutExtension(fileName);
        List<string> matches = new List<string>();
        foreach (string guid in AssetDatabase.FindAssets(filter, new[] { "Assets" }))
        {
            string path = AssetDatabase.GUIDToAssetPath(guid);
            if (string.Equals(Path.GetFileName(path), fileName, StringComparison.OrdinalIgnoreCase))
            {
                matches.Add(path);
            }
        }
        if (matches.Count == 0)
        {
            return null;
        }
        matches.Sort(StringComparer.Ordinal);
        return matches[0];
    }
}
"#;

/// Generate a Unity C# editor script that builds the LOD group on the
/// imported models. The manifest's real values are embedded in the file.
pub fn unity_script(manifest: &ImportManifest) -> String {
    let stem = manifest.stem();
    let thresholds = manifest.unity_thresholds();
    let files = manifest
        .lods
        .iter()
        .map(|entry| format!("\"{}\"", csharp_string(&entry.file)))
        .collect::<Vec<_>>()
        .join(", ");
    let screens = manifest
        .lods
        .iter()
        .map(|entry| format!("{}f", number(entry.screen_size)))
        .collect::<Vec<_>>()
        .join(", ");
    let billboards = manifest
        .lods
        .iter()
        .map(|entry| entry.billboard.to_string())
        .collect::<Vec<_>>()
        .join(", ");
    let (columns, rows, angle_values) = billboard_grid(manifest);
    let angles = angle_values
        .iter()
        .map(|angle| format!("{}f", number(*angle)))
        .collect::<Vec<_>>()
        .join(", ");
    let triangles = manifest
        .lods
        .iter()
        .map(|entry| entry.triangles.to_string())
        .collect::<Vec<_>>()
        .join(", ");
    let mut table = Vec::new();
    for (index, entry) in manifest.lods.iter().enumerate() {
        let label = if entry.billboard {
            "billboard".to_owned()
        } else {
            format!("LOD{index}")
        };
        let triangles = if entry.triangles == 0 {
            "triangle count not listed".to_owned()
        } else {
            format!("{} triangles", entry.triangles)
        };
        table.push(format!(
            "// {label}: {}, {}, manifest screen_size {}, Unity threshold {}",
            entry.file,
            triangles,
            number(entry.screen_size),
            number(thresholds[index])
        ));
    }
    if let Some(collision) = &manifest.collision {
        table.push(format!("// Collision proxy (not a LOD): {collision}"));
    }
    UNITY_TEMPLATE
        .replace(
            "@CLASS@",
            &format!("GroveLodGroupImporter_{}", identifier(&stem)),
        )
        .replace("@SET@", &csharp_string(&stem))
        .replace("@MENU_SET@", &csharp_string(&stem))
        .replace("@TABLE@", &table.join("\n// "))
        .replace("@FILES@", &files)
        .replace("@SCREENS@", &screens)
        .replace("@BILLBOARDS@", &billboards)
        .replace("@TRIANGLES@", &triangles)
        .replace("@COLUMNS@", &columns.to_string())
        .replace("@ROWS@", &rows.to_string())
        .replace("@ANGLES@", &angles)
}

const UNREAL_TEMPLATE: &str = r#"# Generated by Grove from lod.json. Regenerate with:
#   grove import-lods lod.json --engine unreal --out <file>.py
# Tree set: @SET@
#
# @TABLE@
#
# Run this file with Unreal's Python Editor Script Plugin:
#   Tools > Execute Python Script...  (or the Python console: exec(open(r"<file>.py").read()))
# Before you run it, import the GLB files listed below into the Content Browser
# under @CONTENT_ROOT@ (or edit GROVE_CONTENT_ROOT). The base LOD is @BASE@;
# the script imports the other GLB files as LODs 1..@LAST@ with
# StaticMeshEditorSubsystem.import_lod and then sets every screen size.
# The source GLB files must stay in GROVE_SOURCE_DIR, because import_lod reads
# them from disk.
import math
import os
import unreal

GROVE_SET = "@SET@"
GROVE_SOURCE_DIR = "@SOURCE_DIR@"
GROVE_CONTENT_ROOT = "@CONTENT_ROOT@"
GROVE_FILES = [@FILES@]
GROVE_SCREEN_SIZES = [@SCREENS@]
GROVE_BILLBOARDS = [@BILLBOARDS@]
GROVE_TRIANGLES = [@TRIANGLES@]
GROVE_BILLBOARD_COLUMNS = @COLUMNS@
GROVE_BILLBOARD_ROWS = @ROWS@
GROVE_BILLBOARD_ANGLES = [@ANGLES@]

def _base_name(file_name):
    return os.path.splitext(file_name)[0]

def _find_static_mesh(asset_name):
    registry = unreal.AssetRegistryHelpers.get_asset_registry()
    assets = registry.get_assets_by_path(GROVE_CONTENT_ROOT, recursive=True)
    matches = []
    for asset in assets:
        if str(asset.asset_class_path.asset_name) == "StaticMesh" and str(asset.asset_name) == asset_name:
            matches.append(asset)
    if not matches:
        raise RuntimeError(
            "Grove: no StaticMesh named '" + asset_name + "' under " + GROVE_CONTENT_ROOT
            + ". Import the GLB files first, or edit GROVE_CONTENT_ROOT."
        )
    matches.sort(key=lambda item: str(item.package_name))
    if len(matches) > 1:
        unreal.log_warning(
            "Grove: several StaticMesh assets named '" + asset_name + "'; using " + str(matches[0].package_name)
        )
    mesh = matches[0].get_asset()
    if mesh is None:
        raise RuntimeError("Grove: cannot load the StaticMesh asset '" + asset_name + "'.")
    return mesh

def grove_billboard_cell(camera_local_x, camera_local_z):
    """Pick the atlas cell nearest the camera; local +Z is front, +X is right."""
    if len(GROVE_BILLBOARD_ANGLES) <= 1:
        return 0
    if camera_local_x * camera_local_x + camera_local_z * camera_local_z < 1e-8:
        return 0
    yaw = math.degrees(math.atan2(camera_local_x, camera_local_z))
    best = 0
    best_delta = 360.0
    for index, angle in enumerate(GROVE_BILLBOARD_ANGLES):
        delta = abs((yaw - angle + 180.0) % 360.0 - 180.0)
        if delta < best_delta:
            best_delta = delta
            best = index
    return best

def grove_billboard_uv(cell):
    """Return (u0, v0, u1, v1) of one cell; V runs down from the image top."""
    columns = max(1, GROVE_BILLBOARD_COLUMNS)
    rows = max(1, GROVE_BILLBOARD_ROWS)
    index = cell % (columns * rows)
    du = 1.0 / columns
    dv = 1.0 / rows
    u = (index % columns) * du
    v = (index // columns) * dv
    return (u, v, u + du, v + dv)

def _source_path(file_name):
    path = os.path.join(GROVE_SOURCE_DIR, file_name)
    if not os.path.isfile(path):
        raise RuntimeError(
            "Grove: missing source mesh " + path + ". Edit GROVE_SOURCE_DIR in this script if the export folder moved."
        )
    return path

def run():
    subsystem = unreal.get_editor_subsystem(unreal.StaticMeshEditorSubsystem)
    if subsystem is None:
        raise RuntimeError("Grove: StaticMeshEditorSubsystem is not available. Enable the Python Editor Script Plugin.")
    base_mesh_name = _base_name(GROVE_FILES[0])
    base_mesh = _find_static_mesh(base_mesh_name)

    # Keep Unreal from overwriting the explicit screen sizes below.
    try:
        base_mesh.set_editor_property("auto_compute_lod_distances", False)
    except Exception as error:
        unreal.log_warning("Grove: could not disable Auto Compute LOD Distances: %s" % error)

    # Clear old extra LODs so a second run starts clean.
    if hasattr(subsystem, "remove_lods"):
        try:
            subsystem.remove_lods(base_mesh)
        except Exception as error:
            unreal.log_warning("Grove: could not remove old LODs: %s" % error)

    for lod_index in range(1, len(GROVE_FILES)):
        source = _source_path(GROVE_FILES[lod_index])
        imported = subsystem.import_lod(base_mesh, lod_index, source)
        if imported != lod_index:
            raise RuntimeError(
                "Grove: could not import " + GROVE_FILES[lod_index] + " as LOD" + str(lod_index)
                + " (returned " + str(imported) + "). Check that the GLB is readable and that "
                + base_mesh_name + " is imported under " + GROVE_CONTENT_ROOT + "."
            )
        unreal.log("Grove: imported " + GROVE_FILES[lod_index] + " as LOD" + str(lod_index))

    if not subsystem.set_lod_screen_sizes(base_mesh, GROVE_SCREEN_SIZES):
        raise RuntimeError(
            "Grove: imported the LODs but could not set the screen sizes on " + base_mesh_name
            + ". Set them by hand: " + str(GROVE_SCREEN_SIZES)
        )
    if not unreal.EditorAssetLibrary.save_loaded_asset(base_mesh):
        raise RuntimeError("Grove: the LOD chain was built but " + base_mesh_name + " could not be saved.")
    unreal.log(
        "Grove: built LOD chain for '" + GROVE_SET + "' with " + str(len(GROVE_FILES))
        + " LODs on " + base_mesh_name + "."
    )

run()
"#;

/// Generate an Unreal Python editor script that imports the exported GLB
/// files as LODs of the LOD0 static mesh and sets their screen sizes.
pub fn unreal_script(manifest: &ImportManifest) -> String {
    let stem = manifest.stem();
    let files = manifest
        .lods
        .iter()
        .map(|entry| format!("\"{}\"", python_string(&entry.file)))
        .collect::<Vec<_>>()
        .join(", ");
    let screens = manifest
        .lods
        .iter()
        .map(|entry| number(entry.screen_size))
        .collect::<Vec<_>>()
        .join(", ");
    let billboards = manifest
        .lods
        .iter()
        .map(|entry| if entry.billboard { "True" } else { "False" })
        .collect::<Vec<_>>()
        .join(", ");
    let (columns, rows, angle_values) = billboard_grid(manifest);
    let angles = angle_values
        .iter()
        .map(|angle| number(*angle))
        .collect::<Vec<_>>()
        .join(", ");
    let triangles = manifest
        .lods
        .iter()
        .map(|entry| entry.triangles.to_string())
        .collect::<Vec<_>>()
        .join(", ");
    let mut table = Vec::new();
    for (index, entry) in manifest.lods.iter().enumerate() {
        let label = if entry.billboard {
            "billboard".to_owned()
        } else {
            format!("LOD{index}")
        };
        let triangles = if entry.triangles == 0 {
            "triangle count not listed".to_owned()
        } else {
            format!("{} triangles", entry.triangles)
        };
        table.push(format!(
            "# {label}: {}, {}, screen_size {}",
            entry.file,
            triangles,
            number(entry.screen_size)
        ));
    }
    if let Some(collision) = &manifest.collision {
        table.push(format!("# Collision proxy (not a LOD): {collision}"));
    }
    let source_dir = manifest.source_dir.to_string_lossy();
    let base = Path::new(&manifest.lods[0].file)
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("LOD0");
    UNREAL_TEMPLATE
        .replace("@SET@", &python_string(&stem))
        .replace("@SOURCE_DIR@", &python_string(&source_dir))
        .replace("@CONTENT_ROOT@", "/Game")
        .replace("@TABLE@", &table.join("\n# "))
        .replace("@BASE@", base)
        .replace("@LAST@", &(manifest.lods.len() - 1).to_string())
        .replace("@FILES@", &files)
        .replace("@SCREENS@", &screens)
        .replace("@BILLBOARDS@", &billboards)
        .replace("@TRIANGLES@", &triangles)
        .replace("@COLUMNS@", &columns.to_string())
        .replace("@ROWS@", &rows.to_string())
        .replace("@ANGLES@", &angles)
}

/// Atlas columns, rows and angle list from the billboard entry, or the
/// single-view fallback for old manifests.
fn billboard_grid(manifest: &ImportManifest) -> (u32, u32, Vec<f32>) {
    let Some(meta) = manifest
        .lods
        .iter()
        .find_map(|entry| entry.billboard_meta.as_ref())
    else {
        return (1, 1, vec![0.0]);
    };
    (
        meta.columns.max(1),
        meta.rows.max(1),
        meta.angles_degrees.clone(),
    )
}

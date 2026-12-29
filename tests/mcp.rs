//! MCP server tests: real stdio process, real JSON-RPC messages.

use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

struct Client {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
}

impl Client {
    fn start() -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_grove"))
            .arg("--mcp")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("start grove --mcp");
        let stdin = child.stdin.take().expect("stdin");
        let stdout = BufReader::new(child.stdout.take().expect("stdout"));
        Self {
            child,
            stdin,
            stdout,
        }
    }

    fn send(&mut self, message: &Value) {
        let line = serde_json::to_string(message).expect("json");
        writeln!(self.stdin, "{line}").expect("write request");
        self.stdin.flush().expect("flush request");
    }

    fn read(&mut self) -> Value {
        let mut line = String::new();
        self.stdout.read_line(&mut line).expect("read response");
        assert!(!line.trim().is_empty(), "server closed stdout");
        serde_json::from_str(&line).expect("response is JSON")
    }

    fn request(&mut self, id: u64, method: &str, params: Value) -> Value {
        self.send(&json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }));
        let response = self.read();
        assert_eq!(response["jsonrpc"], "2.0");
        assert_eq!(response["id"], id);
        response
    }

    fn call_tool(&mut self, id: u64, name: &str, arguments: Value) -> String {
        let response = self.request(
            id,
            "tools/call",
            json!({ "name": name, "arguments": arguments }),
        );
        let result = &response["result"];
        assert_eq!(result["isError"], false, "tool {name} failed: {result}");
        result["content"][0]["text"]
            .as_str()
            .unwrap_or_else(|| panic!("tool {name} returned no text: {result}"))
            .to_owned()
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn initialize(client: &mut Client) {
    let response = client.request(
        1,
        "initialize",
        json!({
            "protocolVersion": "2025-06-18",
            "capabilities": {},
            "clientInfo": { "name": "grove-test", "version": "1" },
        }),
    );
    let result = &response["result"];
    assert_eq!(result["serverInfo"]["name"], "grove");
    assert_eq!(result["serverInfo"]["version"], env!("CARGO_PKG_VERSION"));
    assert!(result["capabilities"]["tools"].is_object());
    // A notification gets no reply, so the next read is the next request.
    client.send(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }));
}

#[test]
fn mcp_initialize_lists_tools_and_calls_new_export_render() {
    let dir = tempfile::tempdir().expect("temp dir");
    let mut client = Client::start();
    initialize(&mut client);

    let response = client.request(2, "tools/list", json!({}));
    let tools = response["result"]["tools"].as_array().expect("tools array");
    let names: Vec<&str> = tools
        .iter()
        .filter_map(|tool| tool["name"].as_str())
        .collect();
    for expected in [
        "list_presets",
        "new_tree",
        "set_param",
        "get_params",
        "export",
        "render_preview",
        "load_scene",
        "save_scene",
    ] {
        assert!(
            names.contains(&expected),
            "missing tool {expected}: {names:?}"
        );
    }

    let scene_path = dir.path().join("tree.json");
    let created = client.call_tool(
        3,
        "new_tree",
        json!({
            "preset": "oak",
            "seed": 42,
            "out": scene_path.to_str().expect("path"),
        }),
    );
    assert!(created.contains("Created"), "new_tree text: {created}");
    assert!(scene_path.exists());

    let glb_path = dir.path().join("oak.glb");
    let exported = client.call_tool(
        4,
        "export",
        json!({ "format": "glb", "out": glb_path.to_str().expect("path") }),
    );
    assert!(exported.contains("oak.glb"), "export text: {exported}");
    assert!(
        std::fs::read(&glb_path)
            .expect("read glb")
            .starts_with(b"glTF")
    );

    let png_path = dir.path().join("oak.png");
    let rendered = client.call_tool(
        5,
        "render_preview",
        json!({
            "out": png_path.to_str().expect("path"),
            "size": "320x200",
            "mode": "lit",
        }),
    );
    assert!(rendered.contains("oak.png"), "render text: {rendered}");
    let image = image::open(&png_path).expect("open the preview PNG");
    assert_eq!(image.width(), 320);
    assert_eq!(image.height(), 200);
}

#[test]
fn mcp_tools_get_set_presets_and_scene_files() {
    let dir = tempfile::tempdir().expect("temp dir");
    let mut client = Client::start();
    initialize(&mut client);

    let presets = client.call_tool(2, "list_presets", json!({}));
    assert_eq!(presets.lines().count(), 8, "preset text:\n{presets}");
    assert!(presets.contains("oak"));

    client.call_tool(3, "new_tree", json!({ "preset": "pine", "seed": 3 }));
    let params = client.call_tool(4, "get_params", json!({}));
    let parsed: Value = serde_json::from_str(&params).expect("params JSON");
    assert_eq!(parsed["seed"], 3);

    client.call_tool(
        5,
        "set_param",
        json!({ "key": "trunk.height", "value": 12 }),
    );
    let params: Value =
        serde_json::from_str(&client.call_tool(6, "get_params", json!({}))).expect("params JSON");
    assert_eq!(params["trunk_height"], 12.0);

    let out = dir.path().join("saved.json");
    let saved = client.call_tool(
        7,
        "save_scene",
        json!({ "out": out.to_str().expect("path") }),
    );
    assert!(saved.contains("saved.json"), "save text: {saved}");
    assert!(out.exists());

    let loaded = client.call_tool(
        8,
        "load_scene",
        json!({ "path": out.to_str().expect("path") }),
    );
    assert!(loaded.contains("Loaded"), "load text: {loaded}");
    let params: Value =
        serde_json::from_str(&client.call_tool(9, "get_params", json!({}))).expect("params JSON");
    assert_eq!(params["trunk_height"], 12.0);

    // A bad call comes back as a tool error, not a crash.
    let response = client.request(
        10,
        "tools/call",
        json!({ "name": "new_tree", "arguments": { "preset": "nope" } }),
    );
    assert_eq!(response["result"]["isError"], true);
    assert!(
        response["result"]["content"][0]["text"]
            .as_str()
            .unwrap_or("")
            .contains("nope")
    );
}

#[test]
fn mcp_species_save_list_load_and_export() {
    let dir = tempfile::tempdir().expect("temp dir");
    let mut client = Client::start();
    initialize(&mut client);

    // The new tools are on the list.
    let response = client.request(2, "tools/list", json!({}));
    let tools = response["result"]["tools"].as_array().expect("tools array");
    let names: Vec<&str> = tools
        .iter()
        .filter_map(|tool| tool["name"].as_str())
        .collect();
    for expected in ["list_species", "save_species", "load_species"] {
        assert!(
            names.contains(&expected),
            "missing tool {expected}: {names:?}"
        );
    }

    let listed = client.call_tool(3, "list_species", json!({}));
    assert!(listed.contains("Built-in"), "list text:\n{listed}");
    assert!(listed.contains("oak"), "list text:\n{listed}");
    assert!(listed.contains("Meadow oak"), "list text:\n{listed}");

    // Make a plant, change it, save it as a species.
    client.call_tool(4, "new_tree", json!({ "preset": "palm", "seed": 55 }));
    client.call_tool(
        5,
        "set_param",
        json!({ "key": "trunk.height", "value": 7.5 }),
    );
    let species_path = dir.path().join("agent_palm.species.json");
    let saved = client.call_tool(
        6,
        "save_species",
        json!({
            "out": species_path.to_str().expect("species path"),
            "name": "Agent palm",
        }),
    );
    assert!(saved.contains("Agent palm"), "save text: {saved}");
    assert!(species_path.exists());

    // The saved folder lists the new species.
    let listed = client.call_tool(
        7,
        "list_species",
        json!({ "dir": dir.path().to_str().expect("dir path") }),
    );
    assert!(listed.contains("Agent palm"), "list text:\n{listed}");

    // Load the species into a fresh server and export it.
    let mut fresh = Client::start();
    initialize(&mut fresh);
    let loaded = fresh.call_tool(
        8,
        "load_species",
        json!({ "path": species_path.to_str().expect("species path") }),
    );
    assert!(loaded.contains("Agent palm"), "load text: {loaded}");
    assert!(loaded.contains("Palm"), "load text: {loaded}");
    let params: Value =
        serde_json::from_str(&fresh.call_tool(9, "get_params", json!({}))).expect("params JSON");
    assert_eq!(params["seed"], 55);
    assert_eq!(params["trunk_height"], 7.5);
    assert_eq!(params["form"], "palm");

    let glb = dir.path().join("agent_palm.glb");
    let exported = fresh.call_tool(
        10,
        "export",
        json!({ "format": "glb", "out": glb.to_str().expect("glb path") }),
    );
    assert!(
        exported.contains("agent_palm.glb"),
        "export text: {exported}"
    );
    assert!(std::fs::read(&glb).expect("read glb").starts_with(b"glTF"));

    // new_tree also takes a species file directly, and export can name one.
    let direct = client.call_tool(
        11,
        "new_tree",
        json!({"species": species_path.to_str().expect("species path")}),
    );
    assert!(direct.contains("Agent palm"), "new species text: {direct}");
    let direct_glb = dir.path().join("direct.glb");
    let exported = client.call_tool(
        12,
        "export",
        json!({
            "species": species_path.to_str().expect("species path"),
            "format": "glb",
            "out": direct_glb.to_str().expect("glb path"),
        }),
    );
    assert!(exported.contains("direct.glb"), "export text: {exported}");
    let a = std::fs::read(&glb).expect("read loaded glb");
    let b = std::fs::read(&direct_glb).expect("read direct glb");
    assert_eq!(a, b, "two MCP exports of one species differ");
}

#[test]
fn mcp_takes_a_variation_seed_and_individual_for_one_plant_and_a_forest() {
    let dir = tempfile::tempdir().expect("temp dir");
    let mut client = Client::start();
    initialize(&mut client);
    let species = std::path::Path::new("examples/species/meadow_oak.species.json");
    let species_text = species.to_str().expect("species path");
    let individual = |n: &str| -> String { dir.path().join(n).to_str().expect("path").to_owned() };

    // Same individual twice is identical; two individuals differ.
    for (name, index) in [("a.glb", 2), ("b.glb", 2), ("c.glb", 3)] {
        let out = individual(name);
        let text = client.call_tool(
            20 + index,
            "export",
            json!({
                "species": species_text,
                "format": "glb",
                "out": out,
                "variation_seed": 99,
                "individual": index,
                "seed_mode": "random",
            }),
        );
        assert!(text.contains(name), "export text: {text}");
    }
    let a = std::fs::read(individual("a.glb")).expect("a");
    let b = std::fs::read(individual("b.glb")).expect("b");
    let c = std::fs::read(individual("c.glb")).expect("c");
    assert_eq!(a, b, "same MCP individual differs");
    assert_ne!(a, c, "two MCP individuals are equal");

    // Forest export is reproducible from the forest seed and varies by seed.
    for (name, forest_seed, id) in [("f1.glb", 11, 31), ("f2.glb", 11, 32), ("f3.glb", 12, 33)] {
        let out = individual(name);
        let text = client.call_tool(
            id,
            "export",
            json!({
                "species": species_text,
                "format": "glb",
                "out": out,
                "forest": true,
                "forest_seed": forest_seed,
                "forest_count": 3,
                "variation_seed": 7,
                "individual": 1,
                "seed_mode": "random",
            }),
        );
        assert!(text.contains("forest glTF"), "forest export text: {text}");
    }
    let f1 = std::fs::read(individual("f1.glb")).expect("f1");
    let f2 = std::fs::read(individual("f2.glb")).expect("f2");
    let f3 = std::fs::read(individual("f3.glb")).expect("f3");
    assert_eq!(f1, f2, "same MCP forest seed differs");
    assert_ne!(f1, f3, "another MCP forest seed gave the same forest");

    // new_tree and load_species take the same options.
    let text = client.call_tool(
        40,
        "new_tree",
        json!({
            "species": species_text,
            "variation_seed": 123,
            "individual": 4,
            "seed_mode": "random",
        }),
    );
    assert!(text.contains("Meadow oak"), "new tree text: {text}");
    let params: Value =
        serde_json::from_str(&client.call_tool(41, "get_params", json!({}))).expect("params JSON");
    assert_eq!(params["form"], "tree");
}

#[test]
fn mcp_exports_and_renders_a_mixed_forest() {
    let dir = tempfile::tempdir().expect("temp dir");
    let mut client = Client::start();
    initialize(&mut client);

    let glb_path = dir.path().join("forest.glb");
    let exported = client.call_tool(
        2,
        "export",
        json!({
            "format": "glb",
            "out": glb_path.to_str().expect("path"),
            "species": "examples/species/meadow_oak.species.json",
            "forest_species": [
                "examples/species/meadow_oak.species.json:60",
                { "species": "examples/species/island_palm.species.json", "share": 40, "scale_min": 0.8, "scale_max": 1.2, "lod": 1, "billboards": false, "tint": [1.0, 0.9, 0.7] }
            ],
            "forest_width": 30.0,
            "forest_depth": 20.0,
            "forest_density": 2.0,
            "forest_spacing": 2.0,
            "forest_cluster": 0.8,
            "forest_cluster_size": 10.0,
            "forest_tilt": 4.0,
            "forest_seed": 19
        }),
    );
    assert!(exported.contains("forest.glb"), "export text: {exported}");
    let json_path = dir.path().join("forest.json");
    assert!(
        json_path.exists(),
        "MCP forest export must write forest.json"
    );
    let json: Value =
        serde_json::from_str(&std::fs::read_to_string(&json_path).expect("read json"))
            .expect("forest json parses");
    let trees = json["trees"].as_array().expect("trees");
    assert_eq!(trees.len(), 12, "density 2.0 over 30x20 m");
    let species: std::collections::BTreeSet<&str> = trees
        .iter()
        .map(|entry| entry["species"].as_str().expect("species"))
        .collect();
    assert!(species.contains("Meadow oak"));
    assert!(species.contains("Island palm"));
    let document = gltf::Gltf::open(&glb_path).expect("open glb");
    let node_names: std::collections::BTreeSet<String> = document
        .document
        .nodes()
        .map(|node| node.name().unwrap_or("").to_owned())
        .collect();
    assert_eq!(node_names.len(), trees.len());
    assert!(node_names.iter().any(|name| name.ends_with("meadow_oak")));
    assert!(node_names.iter().any(|name| name.ends_with("island_palm")));

    let png_path = dir.path().join("forest.png");
    let rendered = client.call_tool(
        3,
        "render_preview",
        json!({
            "out": png_path.to_str().expect("path"),
            "size": "320x200",
            "mode": "lit",
            "species": "examples/species/meadow_oak.species.json",
            "forest": true,
            "forest_species": [
                "examples/species/meadow_oak.species.json:50",
                "examples/species/island_palm.species.json:50"
            ],
            "forest_count": 5,
            "forest_cluster": 0.8,
            "forest_cluster_size": 9.0,
            "forest_seed": 5
        }),
    );
    assert!(rendered.contains("forest.png"), "render text: {rendered}");
    let image = image::open(&png_path).expect("open forest preview PNG");
    assert_eq!((image.width(), image.height()), (320, 200));
}

#[test]
fn mcp_preset_save_list_and_preset_file_export_are_repeatable() {
    let dir = tempfile::tempdir().expect("temp dir");
    let mut client = Client::start();
    initialize(&mut client);

    let preset_path = dir.path().join("mcp_wood.preset.json");
    let saved = client.call_tool(
        2,
        "preset_save",
        json!({
            "out": preset_path.to_str().expect("path"),
            "name": "MCP wood",
            "kind": "forest",
            "preset": "oak",
            "forest_species": [
                "examples/species/meadow_oak.species.json:60",
                "examples/species/island_palm.species.json:40"
            ],
            "forest_count": 6,
            "forest_width": 24.0,
            "forest_depth": 20.0,
            "forest_spacing": 2.0,
            "forest_cluster": 0.7,
            "forest_cluster_size": 9.0
        }),
    );
    assert!(saved.contains("Saved forest preset"), "save text: {saved}");
    assert!(preset_path.exists());
    let preset = grove::reuse::load_setup_file(&preset_path).expect("load saved preset");
    assert_eq!(preset.name, "MCP wood");
    assert_eq!(preset.species.len(), 2);
    assert!(
        preset
            .species
            .iter()
            .all(|entry| entry.definition.is_some())
    );

    let listed = client.call_tool(
        3,
        "preset_list",
        json!({ "dir": dir.path().to_str().expect("dir") }),
    );
    assert!(listed.contains("built-in"), "list text:\n{listed}");
    assert!(listed.contains("saved"), "list text:\n{listed}");
    assert!(listed.contains("MCP wood"), "list text:\n{listed}");

    // Build a scene from the preset with no source files needed.
    let scene_path = dir.path().join("mcp_scene.json");
    let built = client.call_tool(
        4,
        "new_tree",
        json!({
            "preset_file": preset_path.to_str().expect("preset"),
            "out": scene_path.to_str().expect("scene")
        }),
    );
    assert!(built.contains("MCP wood"), "new_tree text: {built}");
    let scene = grove::scene::load_scene(&scene_path).expect("load scene");
    assert_eq!(scene.forest.count, 6);
    assert_eq!(scene.forest.species.len(), 2);

    let mut bytes = Vec::new();
    for (id, name) in [(5, "a.glb"), (6, "b.glb")] {
        let out = dir.path().join(name);
        let exported = client.call_tool(
            id,
            "export",
            json!({
                "preset_file": preset_path.to_str().expect("preset"),
                "format": "glb",
                "out": out.to_str().expect("out")
            }),
        );
        assert!(exported.contains(name), "export text: {exported}");
        bytes.push(std::fs::read(&out).expect("read glb"));
        assert!(dir.path().join("forest.json").exists());
    }
    assert_eq!(bytes[0], bytes[1], "MCP preset export bytes differ");

    let png = dir.path().join("mcp_forest.png");
    let rendered = client.call_tool(
        7,
        "render_preview",
        json!({
            "preset_file": preset_path.to_str().expect("preset"),
            "out": png.to_str().expect("png"),
            "size": "320x200"
        }),
    );
    assert!(
        rendered.contains("mcp_forest.png"),
        "render text: {rendered}"
    );
    let image = image::open(&png).expect("open rendered preset forest");
    assert_eq!((image.width(), image.height()), (320, 200));
}

#[test]
fn mcp_captures_lists_opens_renames_and_deletes_individuals() {
    let dir = tempfile::tempdir().expect("temp dir");
    let library = dir.path().join("grove_individuals");
    let library_text = library.to_str().expect("path").to_owned();
    let mut client = Client::start();
    initialize(&mut client);

    let text = client.call_tool(
        60,
        "new_tree",
        json!({
            "species_library": "oak",
            "variation_seed": 12,
            "individual": 2,
            "seed_mode": "random",
        }),
    );
    assert!(
        text.contains("English Oak") || text.contains("Oak"),
        "new tree: {text}"
    );

    let saved = client.call_tool(
        61,
        "save_individual",
        json!({ "name": "MCP oak", "dir": library_text }),
    );
    assert!(saved.contains("MCP oak"), "save: {saved}");
    let json_file = library.join("mcp_oak.individual.json");
    assert!(json_file.is_file());
    assert!(library.join("mcp_oak.png").is_file(), "thumbnail saved");
    let stored: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&json_file).unwrap()).unwrap();
    assert_eq!(stored["version"], 1);
    assert_eq!(stored["species_id"], "oak");
    assert_eq!(stored["variation_seed"], 12);

    let listed = client.call_tool(62, "list_individuals", json!({ "dir": library_text }));
    assert!(listed.contains("MCP oak"), "list: {listed}");

    // Capture one tree of a forest in memory by tree index.
    client.call_tool(
        63,
        "new_tree",
        json!({
            "species_library": "birch",
            "forest": true,
            "forest_count": 5,
            "forest_seed": 3,
        }),
    );
    let forest_saved = client.call_tool(
        64,
        "save_individual",
        json!({ "name": "Forest birch", "tree": 2, "dir": library_text }),
    );
    assert!(
        forest_saved.contains("Forest birch"),
        "forest save: {forest_saved}"
    );
    assert!(library.join("forest_birch.individual.json").is_file());

    let renamed = client.call_tool(
        65,
        "rename_individual",
        json!({ "name": "MCP oak", "new_name": "Renamed oak", "dir": library_text }),
    );
    assert!(renamed.contains("Renamed oak"), "rename: {renamed}");
    assert!(library.join("renamed_oak.individual.json").is_file());
    assert!(!json_file.exists());

    let opened = client.call_tool(
        66,
        "open_individual",
        json!({ "name": "Renamed oak", "dir": library_text }),
    );
    assert!(opened.contains("Renamed oak"), "open: {opened}");

    let deleted = client.call_tool(
        67,
        "delete_individual",
        json!({ "name": "Forest birch", "dir": library_text }),
    );
    assert!(deleted.contains("Deleted"), "delete: {deleted}");
    let listed = client.call_tool(68, "list_individuals", json!({ "dir": library_text }));
    assert!(listed.contains("Renamed oak"), "list: {listed}");
    assert!(!listed.contains("Forest birch"), "list: {listed}");
}

#[test]
fn mcp_selects_regrows_swaps_ages_and_deletes_forest_trees() {
    let dir = tempfile::tempdir().expect("temp dir");
    let mut client = Client::start();
    initialize(&mut client);
    let text = client.call_tool(
        70,
        "new_tree",
        json!({
            "species_library": "oak",
            "forest": true,
            "forest_count": 6,
            "forest_seed": 4,
            "forest_spacing": 0.0,
        }),
    );
    assert!(
        text.contains("forest") || text.contains("6"),
        "new forest: {text}"
    );

    let selected = client.call_tool(71, "select_trees", json!({ "trees": "1,3" }));
    assert!(selected.contains("Selected 2"), "select: {selected}");
    let regrown = client.call_tool(72, "regrow_trees", json!({ "trees": [1, 3] }));
    assert!(regrown.contains("Regrew 2"), "regrow: {regrown}");
    let swapped = client.call_tool(
        73,
        "swap_trees",
        json!({ "trees": "2", "species_library": "birch" }),
    );
    assert!(swapped.contains("Swapped 1"), "swap: {swapped}");
    let aged = client.call_tool(74, "age_trees", json!({ "trees": "4", "age": 2.0 }));
    assert!(aged.contains("Set 1"), "age: {aged}");
    let deleted = client.call_tool(75, "delete_trees", json!({ "trees": "3" }));
    assert!(deleted.contains("Deleted 1"), "delete: {deleted}");
    assert!(deleted.contains("5 remain"), "delete: {deleted}");

    let out = dir.path().join("forest_actions.json");
    let saved = client.call_tool(76, "save_scene", json!({ "out": out.to_str().unwrap() }));
    assert!(saved.contains("forest_actions.json"), "save: {saved}");
    let scene = grove::scene::load_scene(&out).expect("scene");
    assert_eq!(
        scene.forest.selected_trees.len(),
        1,
        "selection saved; the deleted tree is gone from it"
    );
    let actions = &scene.forest.tree_actions;
    assert_eq!(
        actions.len(),
        5,
        "regrow x2, swap, age and delete are saved"
    );
    assert!(actions.iter().any(|action| matches!(
        &action.kind,
        grove::tree::forest::TreeActionKind::Regrow { .. }
    )));
    let swap = actions
        .iter()
        .find_map(|action| match &action.kind {
            grove::tree::forest::TreeActionKind::Swap {
                name, definition, ..
            } => Some((name.clone(), definition.is_some())),
            _ => None,
        })
        .expect("swap action");
    assert!(
        !swap.0.is_empty() && swap.1,
        "swap carries the library definition"
    );
    assert!(actions.iter().any(|action| matches!(
        &action.kind,
        grove::tree::forest::TreeActionKind::Age { age: Some(age) } if (*age - 2.0).abs() < 1e-4
    )));
    assert!(
        actions
            .iter()
            .any(|action| matches!(&action.kind, grove::tree::forest::TreeActionKind::Delete))
    );
    let params = grove::tree::forest::instances(&scene.forest);
    assert_eq!(params.len(), 5, "forest instances after the actions");
    let exported = client.call_tool(
        77,
        "export",
        json!({
            "format": "glb",
            "out": dir.path().join("stand.glb").to_str().unwrap(),
        }),
    );
    assert!(
        exported.contains("5 trees"),
        "export after actions: {exported}"
    );
}

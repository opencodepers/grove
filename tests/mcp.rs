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

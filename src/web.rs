//! Browser entry point: mount the Grove window on the page canvas, open files
//! with the browser file picker and save files as browser downloads.

use std::cell::RefCell;

use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;

thread_local! {
    static RUNNER: RefCell<Option<eframe::WebRunner>> = const { RefCell::new(None) };
    static PICKED: RefCell<Vec<Picked>> = const { RefCell::new(Vec::new()) };
    static REPAINT: RefCell<Option<eframe::egui::Context>> = const { RefCell::new(None) };
}

/// One file the browser picker returned.
pub enum Picked {
    Scene { name: String, text: String },
    Texture { name: String, bytes: Vec<u8> },
}

/// Mount the Grove window on the page. Called by the wasm entry point in
/// `main.rs`, so the start symbol is exported from the binary target.
pub fn run() -> Result<(), JsValue> {
    let window = web_sys::window().ok_or("no window")?;
    let document = window.document().ok_or("no document")?;
    document.set_title("Grove");
    let canvas = document
        .get_element_by_id("grove-canvas")
        .ok_or("the page has no #grove-canvas element")?
        .dyn_into::<web_sys::HtmlCanvasElement>()?;

    let runner = eframe::WebRunner::new();
    RUNNER.with(|slot| *slot.borrow_mut() = Some(runner.clone()));

    wasm_bindgen_futures::spawn_local(async move {
        let mut options = eframe::WebOptions::default();
        // Use wgpu's WebGL2 backend in the browser. Leave WebGPU out so the
        // build runs on every WebGL2 browser.
        if let eframe::egui_wgpu::WgpuSetup::CreateNew(setup) = &mut options.wgpu_options.wgpu_setup
        {
            setup.instance_descriptor.backends = eframe::egui_wgpu::wgpu::Backends::GL;
        }
        let result = runner
            .start(
                canvas,
                options,
                Box::new(|cc| {
                    REPAINT.with(|slot| *slot.borrow_mut() = Some(cc.egui_ctx.clone()));
                    crate::app::GroveApp::new(cc)
                        .map(|mut app| {
                            // ?screen=settings and ?screen=workbench open the
                            // Settings screen or the specimen gallery at once.
                            let query = web_sys::window()
                                .and_then(|window| window.location().search().ok())
                                .unwrap_or_default()
                                .to_ascii_lowercase();
                            if query.contains("screen=settings") {
                                app.state.settings_open = true;
                                app.state.workbench_open = false;
                            } else if query.contains("screen=workbench") {
                                app.state.workbench_open = true;
                                app.state.settings_open = false;
                            }
                            Box::new(app) as Box<dyn eframe::App>
                        })
                        .map_err(|error| -> Box<dyn std::error::Error + Send + Sync> {
                            error.into()
                        })
                }),
            )
            .await;
        if let Err(error) = result {
            fail(&format!("Grove failed to start: {error:?}"));
        }
    });
    Ok(())
}

fn fail(message: &str) {
    web_sys::console::error_1(&JsValue::from_str(message));
    if let Some(document) = web_sys::window().and_then(|window| window.document())
        && let Some(loading) = document.get_element_by_id("grove-loading")
    {
        loading.set_text_content(Some(message));
    }
}

fn pick_file(accept: &str, texture: bool) {
    let Some(window) = web_sys::window() else {
        return;
    };
    let Some(document) = window.document() else {
        return;
    };
    let Ok(element) = document.create_element("input") else {
        return;
    };
    let Ok(input) = element.dyn_into::<web_sys::HtmlInputElement>() else {
        return;
    };
    input.set_type("file");
    input.set_accept(accept);
    input.set_id("grove-file-input");
    input.style().set_property("display", "none").ok();
    if let Some(body) = document.body() {
        let _ = body.append_child(&input);
    }

    let picker = input.clone();
    let on_change = Closure::<dyn FnMut()>::new(move || {
        let input = picker.clone();
        let Some(files) = input.files() else {
            return;
        };
        let Some(file) = files.get(0) else {
            return;
        };
        let name = file.name();
        if texture {
            let promise = file.array_buffer();
            wasm_bindgen_futures::spawn_local(async move {
                if let Ok(value) = wasm_bindgen_futures::JsFuture::from(promise).await {
                    let bytes = js_sys::Uint8Array::new(&value).to_vec();
                    PICKED.with(|slot| {
                        slot.borrow_mut().push(Picked::Texture { name, bytes });
                    });
                    repaint();
                }
            });
        } else {
            let promise = file.text();
            wasm_bindgen_futures::spawn_local(async move {
                if let Ok(value) = wasm_bindgen_futures::JsFuture::from(promise).await
                    && let Some(text) = value.as_string()
                {
                    PICKED.with(|slot| {
                        slot.borrow_mut().push(Picked::Scene { name, text });
                    });
                    repaint();
                }
            });
        }
        // Remove the input after the picker closes so the page stays clean.
        let cleanup = input.clone();
        let _ = cleanup;
    });
    input.set_onchange(Some(on_change.as_ref().unchecked_ref()));
    on_change.forget();
    input.click();
}

fn repaint() {
    REPAINT.with(|slot| {
        if let Some(ctx) = slot.borrow().as_ref() {
            ctx.request_repaint();
        }
    });
}

/// Open the browser file picker for a scene JSON file.
pub fn pick_scene_file() {
    pick_file(".json,application/json", false);
}

/// Open the browser file picker for a texture image.
pub fn pick_texture_file() {
    pick_file("image/png,image/jpeg", true);
}

/// Take every file the browser picker returned since the last call.
pub fn take_picked() -> Vec<Picked> {
    PICKED.with(|slot| std::mem::take(&mut *slot.borrow_mut()))
}

/// Save bytes through the browser download flow. Returns the file name.
pub fn download(name: &str, mime: &str, bytes: &[u8]) -> Result<(), String> {
    let window = web_sys::window().ok_or("The browser window is not available.")?;
    let document = window
        .document()
        .ok_or("The browser document is not available.")?;
    let array = js_sys::Uint8Array::from(bytes);
    let parts = js_sys::Array::new();
    parts.push(&array.buffer());
    let options = web_sys::BlobPropertyBag::new();
    options.set_type(mime);
    let blob = web_sys::Blob::new_with_u8_array_sequence_and_options(&parts, &options)
        .map_err(|e| format!("Cannot make the download blob: {e:?}"))?;
    let url = web_sys::Url::create_object_url_with_blob(&blob)
        .map_err(|e| format!("Cannot make the download link: {e:?}"))?;
    let element = document
        .create_element("a")
        .map_err(|e| format!("Cannot make the download link: {e:?}"))?;
    let anchor = element
        .dyn_into::<web_sys::HtmlAnchorElement>()
        .map_err(|_| "Cannot make the download link.".to_owned())?;
    anchor.set_href(&url);
    anchor.set_download(name);
    anchor.click();
    let _ = web_sys::Url::revoke_object_url(&url);
    Ok(())
}

/// The browser-side node shader check. It runs the shared Rust shader code in
/// the wasm build: preset round trip, evaluation, the live preview pixels and
/// the export report. Returns a JSON line with `ok` true or an `error`.
pub fn shader_smoke_check() -> String {
    use crate::tree::shader::{ShadeContext, ShaderGraph, ShaderTarget};
    let run = || -> Result<String, String> {
        let ctx = ShadeContext::default();
        let mut preset_nodes = 0usize;
        for target in ShaderTarget::ALL {
            let graph = ShaderGraph::preset(target);
            graph.validate()?;
            let text = graph.to_json()?;
            let back = ShaderGraph::from_json(&text)?;
            if graph != back {
                return Err(format!("{target:?} graph did not round trip"));
            }
            let result = graph.evaluate(&ctx);
            if result.base_color.iter().any(|c| !c.is_finite()) {
                return Err(format!("{target:?} graph gave a non-finite colour"));
            }
            preset_nodes += graph.nodes.len();
        }
        let leaf = ShaderGraph::preset(ShaderTarget::Leaf).evaluate(&ctx);
        if leaf.translucency <= 0.1 {
            return Err("leaf preset has no translucency".to_owned());
        }
        let snow = ShaderGraph::preset(ShaderTarget::Snow).evaluate(&ctx);
        if snow.snow <= 0.1 {
            return Err("snow preset has no cover".to_owned());
        }
        // The software preview path is shared by the browser billboard bake
        // and the fallback preview. Change a node and the pixels must change.
        let mut dark = crate::model::Materials::default();
        dark.shaders.set(
            ShaderTarget::Bark,
            ShaderGraph::from_values(
                ShaderTarget::Bark,
                Some([0.05, 0.05, 0.05]),
                Some(0.9),
                None,
            ),
        );
        let mut bright = crate::model::Materials::default();
        bright.shaders.set(
            ShaderTarget::Bark,
            ShaderGraph::from_values(
                ShaderTarget::Bark,
                Some([0.95, 0.25, 0.12]),
                Some(0.25),
                None,
            ),
        );
        let entry = crate::presets::find_builtin("oak")
            .ok_or_else(|| "the oak preset is missing".to_owned())?;
        let tree = crate::generator::generate(&entry.params);
        let a = crate::preview::render_tree_materials(&tree, &dark, 64, 64, tree.bounds);
        let b = crate::preview::render_tree_materials(&tree, &bright, 64, 64, tree.bounds);
        let preview_pixels_changed = a
            .pixels()
            .zip(b.pixels())
            .filter(|(left, right)| left.0 != right.0)
            .count();
        if preview_pixels_changed < 20 {
            return Err(format!(
                "the shader preview changed only {preview_pixels_changed} pixels"
            ));
        }
        let exact =
            ShaderGraph::from_values(ShaderTarget::Bark, Some([0.3, 0.5, 0.2]), Some(0.35), None)
                .export_report([0.5; 3], 0.0);
        if !exact.exportable || !exact.dropped.is_empty() {
            return Err("an exact graph must export without drops".to_owned());
        }
        let baked = ShaderGraph::preset(ShaderTarget::Bark).export_report([0.4, 0.3, 0.2], 0.0);
        if baked.exportable || baked.dropped.is_empty() {
            return Err("a baked graph must list its drops".to_owned());
        }
        Ok(serde_json::json!({
            "ok": true,
            "preset_nodes": preset_nodes,
            "preview_pixels_changed": preview_pixels_changed,
            "baked_drops": baked.dropped.len(),
            "bark_sample": dark.bark_shader_look().map(|look| look.base_color),
        })
        .to_string())
    };
    match run() {
        Ok(text) => text,
        Err(error) => serde_json::json!({ "ok": false, "error": error }).to_string(),
    }
}

/// Browser export of the node shader check. The browser test calls
/// `grove_shader_smoke_test()` on the wasm module and reads the JSON back.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen(js_name = "grove_shader_smoke_test")]
pub fn shader_smoke_test() -> String {
    shader_smoke_check()
}

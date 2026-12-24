//! Renders `SpecView` scenes to PNGs offscreen: no window, display or
//! screen-recording permission needed.
//!
//! `cargo run --example screenshot [scene...]` writes `.screenshots/<scene>.png`,
//! for every scene when none are named.

use std::error::Error;
use std::path::Path;
use std::sync::Arc;

use gpui::{App, AppContext, Focusable, HeadlessAppContext, Window, px, size};
use gpui_platform::{current_headless_renderer, current_platform};
use spec_view::{SpecView, Submit};

const OUTPUT_DIR: &str = ".screenshots";
const WIDTH: f32 = 720.;
const HEIGHT: f32 = 560.;
const SAMPLE_SPEC: &str = include_str!("../assets/sample_spec.md");

/// One state of the view worth showing in a PR.
struct Scene {
    name: &'static str,
    text: &'static str,
    /// Submits before capturing, so the resulting error is visible.
    submit: bool,
}

const SCENES: [Scene; 3] = [
    Scene {
        name: "spec",
        text: SAMPLE_SPEC,
        submit: false,
    },
    Scene {
        name: "empty",
        text: "",
        submit: false,
    },
    Scene {
        name: "error",
        text: "",
        submit: true,
    },
];

fn main() -> Result<(), Box<dyn Error>> {
    let names: Vec<String> = std::env::args().skip(1).collect();
    if let Some(unknown) = names
        .iter()
        .find(|name| !SCENES.iter().any(|s| s.name == **name))
    {
        let known = SCENES.map(|scene| scene.name).join(", ");
        return Err(format!("unknown scene `{unknown}`; expected one of: {known}").into());
    }
    std::fs::create_dir_all(OUTPUT_DIR)?;
    for scene in &SCENES {
        if names.is_empty() || names.iter().any(|name| name == scene.name) {
            let path = Path::new(OUTPUT_DIR).join(scene.name).with_extension("png");
            capture(scene, &path)?;
            println!("{}", path.display());
        }
    }
    Ok(())
}

fn capture(scene: &Scene, path: &Path) -> Result<(), Box<dyn Error>> {
    let text_system = current_platform(true).text_system();
    let mut cx =
        HeadlessAppContext::with_platform(text_system, Arc::new(()), current_headless_renderer);
    cx.update(spec_view::bind_keys);
    let text = scene.text;
    let window = cx.open_window(size(px(WIDTH), px(HEIGHT)), |window, cx| {
        let view = cx.new(|cx| SpecView::new(cx).with_text(text, cx));
        window.focus(&view.focus_handle(cx), cx);
        view
    })?;
    cx.run_until_parked();
    if scene.submit {
        let submit = |window: &mut Window, cx: &mut App| {
            window.dispatch_action(Box::new(Submit), cx);
        };
        cx.update_window(window.into(), |_, window, cx| submit(window, cx))?;
        cx.run_until_parked();
    }
    cx.capture_screenshot(window.into())?.save(path)?;
    Ok(())
}

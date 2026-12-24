//! A small app that opens a [`SpecView`] for trying it out by hand.

use gpui::{
    App, AppContext, Bounds, Focusable, KeyBinding, TitlebarOptions, WindowBounds, WindowOptions,
    actions, px, size,
};
use gpui_platform::application;
use spec_view::SpecView;

const WINDOW_WIDTH: f32 = 720.;
const WINDOW_HEIGHT: f32 = 560.;
const SAMPLE_SPEC: &str = include_str!("../assets/sample_spec.md");

actions!(spec_view_app, [Quit]);

fn main() {
    application().run(|cx: &mut App| {
        spec_view::bind_keys(cx);
        cx.bind_keys([
            KeyBinding::new("escape", Quit, None),
            KeyBinding::new("cmd-w", Quit, None),
            KeyBinding::new("cmd-q", Quit, None),
        ]);
        cx.on_action(|_: &Quit, cx| cx.quit());
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        open_spec_window(cx);
        cx.activate(true);
    });
}

fn open_spec_window(cx: &mut App) {
    let bounds = Bounds::centered(None, size(px(WINDOW_WIDTH), px(WINDOW_HEIGHT)), cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions {
            title: Some("Spec View".into()),
            ..Default::default()
        }),
        ..Default::default()
    };
    let opening = cx.open_window(options, |window, cx| {
        let view = cx.new(|cx| {
            SpecView::new(cx)
                .with_text(SAMPLE_SPEC, cx)
                .on_submit(|spec, window, _| {
                    println!("{spec}");
                    window.remove_window();
                    Ok(())
                })
        });
        window.focus(&view.focus_handle(cx), cx);
        view
    });
    cx.spawn(async move |cx| {
        if let Err(error) = opening.await {
            eprintln!("failed to open the window: {error}");
            cx.update(|cx| cx.quit());
        }
    })
    .detach();
}

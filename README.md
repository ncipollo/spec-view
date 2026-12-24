# spec-view

A markdown-flavored spec editor view for [gpui](https://www.gpui.rs/), Zed's GPU-accelerated UI framework.

![spec-view](img/spec-view.png)

## Usage

`SpecView` is a gpui view. Register its key bindings once at startup, then create it as an entity:

```rust
use gpui::{App, AppContext, Entity};
use spec_view::SpecView;

fn build(cx: &mut App) -> Entity<SpecView> {
    spec_view::bind_keys(cx);
    cx.new(|cx| {
        SpecView::new(cx)
            .with_placeholder("Describe the change…", cx)
            .with_submit_label("Create")
            .on_submit(|spec, window, _cx| {
                println!("{spec}");
                window.remove_window();
                Ok(())
            })
    })
}
```

Return an `Err` from `on_submit` to show a message below the editor and keep the spec open.

Requires gpui 0.3, which tracks the latest stable Rust.

## Editing

Markdown is styled in place as you type, and the source text is never changed or hidden. Headings, bold, italic,
strikethrough, inline code, code fences, links, quotes, lists and task checkboxes are supported.

- `enter`: New line, continuing the current bullet or indent
- `shift-enter` or `cmd-enter`: Submit
- `cmd-z` / `cmd-shift-z`: Undo / redo

## Demo

```bash
cargo run
```

## Screenshots

```bash
cargo run --example screenshot
```

This renders each scene offscreen to `.screenshots/`.

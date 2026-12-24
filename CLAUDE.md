# spec-view

## Architecture

A spec editor view for gpui, provided as a library with a small app for trying it out:

- `src/lib.rs` — Library root; re-exports the public API and holds the crate docs.
- `src/view.rs` — `SpecView`, the public view: the editor, inline error text and submit button.
- `src/editor.rs` + `src/editor/` — `SpecEditor`, the multi-line text input: actions, IME support, wrapped layout, painting, scrolling and context menu.
- `src/markdown.rs` + `src/markdown/` — The highlighter. Turns source lines into styled spans. No gpui types.
- `src/text_edit.rs` + `src/text_edit/` — Pure text helpers: cursor movement, smart newlines, word selection and undo history. No gpui types.
- `src/theme.rs` — Colors, and the mapping from markdown styles to gpui text runs.
- `src/main.rs` — An app that opens a `SpecView`. No library logic lives here.
- `examples/screenshot.rs` — Renders `SpecView` scenes to PNGs offscreen.

## After Each Change
Run the following commands after every code change and fix any issues before considering the change complete:

1. `cargo fmt` - Format all code
2. `cargo test` - Run all tests
3. `cargo clippy --all-targets` - Run linter; fix all warnings and errors before completing the change

### Fixing Clippy Complexity Warnings
When clippy reports `cognitive_complexity`, `too_many_lines`, or `too_many_arguments` warnings, fix them by refactoring — never suppress with `#[allow]`:
- Extract logical sub-steps into well-named helper functions.
- When a file accumulates many functions, reorganize into helper files and structs (following the module conventions below).

## Screenshots

```bash
cargo run --example screenshot          # every scene -> .screenshots/<scene>.png
cargo run --example screenshot spec     # only the named scenes
```

Scenes render offscreen through gpui's `HeadlessAppContext`, so this needs no window, display or screen-recording permission. To capture a new state, add an entry to `SCENES` in `examples/screenshot.rs`.

`.screenshots/` is gitignored; never commit it. `img/spec-view.png` is the README image: refresh it from `.screenshots/spec.png` when the default look changes.

## Pull Requests

- Every PR MUST include at least one screenshot of the UI. If the change affects several states, attach one for each, adding scenes as needed.
- Take the screenshots from the branch's final code, look at them, and only then open the PR.
- After pushing further UI changes to an open PR, retake the screenshots and attach the new ones.

Attach them with `gh`, which uploads the files:

```bash
gh pr create --draft --repo ncipollo/spec-view --attach '.screenshots/spec.png#Spec editor'
gh pr edit <number> --repo ncipollo/spec-view --attach '.screenshots/error.png#Submit error'
```

An image reference in the PR body that points at the relative `.screenshots/<scene>.png` path is rewritten to the uploaded file.

## Dependencies
Always use exact versions for dependencies in `Cargo.toml` (e.g., `"4.5.60"` not `"4"`). Check `Cargo.lock` for the resolved version when pinning.

gpui tracks the latest stable Rust, so upgrading it may also need a newer `channel` in `rust-toolchain.toml`.

## Module Conventions
Never use `mod.rs`. Always use the modern Rust style: create a top-level file (e.g., `foo.rs`) as the module root, and a matching folder (`foo/`) for any submodules.

## Imports
Always use `use` imports rather than full crate paths at call sites. For example, prefer `use crate::editor::layout;` + `layout::TextLayout` over `crate::editor::layout::TextLayout`.

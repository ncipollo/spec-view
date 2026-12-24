use std::rc::Rc;

use gpui::{
    App, Context, Entity, FocusHandle, Focusable, KeyBinding, MouseButton, MouseUpEvent, Render,
    SharedString, Window, actions, div, prelude::*, px, rgb,
};

use crate::editor::{self, SpecEditor};
use crate::theme;

const KEY_CONTEXT: &str = "SpecView";
const DEFAULT_PLACEHOLDER: &str = "Write a spec…";
const DEFAULT_SUBMIT_LABEL: &str = "Submit";
const EMPTY_SPEC_ERROR: &str = "Enter a spec before submitting";

actions!(spec_view, [Submit]);

type OnSubmit = Rc<dyn Fn(&str, &mut Window, &mut App) -> Result<(), SharedString>>;

/// Registers the key bindings used by [`SpecView`]. Call once at app startup.
pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("shift-enter", Submit, Some(KEY_CONTEXT)),
        KeyBinding::new("cmd-enter", Submit, Some(KEY_CONTEXT)),
    ]);
    editor::bind_keys(cx);
}

/// A markdown-flavored spec editor with a submit button and inline error text.
pub struct SpecView {
    editor: Entity<SpecEditor>,
    submit_label: SharedString,
    on_submit: Option<OnSubmit>,
    error: Option<SharedString>,
}

impl SpecView {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            editor: cx.new(|cx| SpecEditor::new(DEFAULT_PLACEHOLDER, cx)),
            submit_label: DEFAULT_SUBMIT_LABEL.into(),
            on_submit: None,
            error: None,
        }
    }

    /// Sets the text shown while the spec is empty.
    pub fn with_placeholder(
        self,
        placeholder: impl Into<SharedString>,
        cx: &mut Context<Self>,
    ) -> Self {
        self.editor
            .update(cx, |editor, cx| editor.set_placeholder(placeholder, cx));
        self
    }

    /// Seeds the spec and puts the cursor at its end.
    pub fn with_text(self, text: impl Into<SharedString>, cx: &mut Context<Self>) -> Self {
        self.editor
            .update(cx, |editor, cx| editor.set_text(text, cx));
        self
    }

    pub fn with_submit_label(mut self, label: impl Into<SharedString>) -> Self {
        self.submit_label = label.into();
        self
    }

    /// Sets the handler that receives a non-blank spec on submit. An `Err` is shown inline.
    pub fn on_submit(
        mut self,
        handler: impl Fn(&str, &mut Window, &mut App) -> Result<(), SharedString> + 'static,
    ) -> Self {
        self.on_submit = Some(Rc::new(handler));
        self
    }

    /// The spec as currently written.
    pub fn text(&self, cx: &App) -> SharedString {
        self.editor.read(cx).text()
    }

    /// Shows `error` below the editor, or clears it with `None`.
    pub fn set_error(&mut self, error: Option<SharedString>, cx: &mut Context<Self>) {
        self.error = error;
        cx.notify();
    }

    fn submit(&mut self, _: &Submit, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.text(cx);
        let result = if text.trim().is_empty() {
            Err(EMPTY_SPEC_ERROR.into())
        } else {
            self.on_submit
                .clone()
                .map_or(Ok(()), |handler| handler(&text, window, cx))
        };
        self.set_error(result.err(), cx);
    }

    fn on_submit_click(&mut self, _: &MouseUpEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.submit(&Submit, window, cx);
    }

    fn render_submit(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .px_4()
            .py_1()
            .rounded_md()
            .bg(rgb(theme::ACCENT))
            .hover(|style| style.bg(rgb(theme::ACCENT_HOVER)).cursor_pointer())
            .child(self.submit_label.clone())
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_submit_click))
    }
}

impl Focusable for SpecView {
    /// Focusing the view focuses its editor.
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.editor.focus_handle(cx)
    }
}

impl Render for SpecView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let error = self
            .error
            .clone()
            .map(|error| div().text_color(rgb(theme::ERROR)).child(error));
        div()
            .key_context(KEY_CONTEXT)
            .on_action(cx.listener(Self::submit))
            .flex()
            .flex_col()
            .gap_3()
            .size_full()
            .p_4()
            .bg(rgb(theme::BACKGROUND))
            .text_color(rgb(theme::TEXT))
            .text_size(px(14.))
            .child(div().flex_1().min_h_0().child(self.editor.clone()))
            .children(error)
            .child(div().flex().justify_end().child(self.render_submit(cx)))
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use gpui::{TestAppContext, VisualTestContext};

    use super::*;

    type Submitted = Rc<RefCell<Vec<String>>>;

    /// Opens a focused view whose handler records specs and rejects the text "bad".
    fn open(cx: &mut TestAppContext) -> (Entity<SpecView>, Submitted, &mut VisualTestContext) {
        let submitted = Submitted::default();
        let record = submitted.clone();
        cx.update(bind_keys);
        let (view, cx) = cx.add_window_view(|window, cx| {
            let view = SpecView::new(cx).on_submit(move |spec, _, _| {
                if spec == "bad" {
                    return Err("rejected".into());
                }
                record.borrow_mut().push(spec.to_string());
                Ok(())
            });
            window.focus(&view.focus_handle(cx), cx);
            view
        });
        (view, submitted, cx)
    }

    #[gpui::test]
    fn typing_then_submitting_passes_the_spec(cx: &mut TestAppContext) {
        let (_, submitted, cx) = open(cx);
        cx.simulate_input("- one");
        cx.simulate_keystrokes("enter");
        cx.simulate_input("two");
        cx.simulate_keystrokes("shift-enter");
        assert_eq!(*submitted.borrow(), vec!["- one\n- two"]);
    }

    #[gpui::test]
    fn blank_spec_shows_an_error_and_is_not_submitted(cx: &mut TestAppContext) {
        let (view, submitted, cx) = open(cx);
        cx.simulate_input("  ");
        cx.simulate_keystrokes("shift-enter");
        assert!(submitted.borrow().is_empty());
        let error = view.read_with(cx, |view, _| view.error.clone());
        assert_eq!(error, Some(EMPTY_SPEC_ERROR.into()));
    }

    #[gpui::test]
    fn handler_error_is_shown_until_a_submit_succeeds(cx: &mut TestAppContext) {
        let (view, _, cx) = open(cx);
        cx.simulate_input("bad");
        cx.simulate_keystrokes("shift-enter");
        let error = view.read_with(cx, |view, _| view.error.clone());
        assert_eq!(error, Some("rejected".into()));

        cx.simulate_input("ly");
        cx.simulate_keystrokes("shift-enter");
        assert_eq!(view.read_with(cx, |view, _| view.error.clone()), None);
    }

    #[gpui::test]
    fn undo_reverts_typing(cx: &mut TestAppContext) {
        let (view, _, cx) = open(cx);
        cx.simulate_input("a");
        cx.simulate_keystrokes("cmd-z");
        assert_eq!(view.read_with(cx, |view, cx| view.text(cx)), "");
    }
}

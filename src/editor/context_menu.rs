use gpui::{
    AnyElement, Context, MouseButton, MouseDownEvent, Pixels, Point, Window, anchored, deferred,
    div, prelude::*, px, rgb,
};

use crate::editor::{
    Copy, Cut, DismissContextMenu, MENU_KEY_CONTEXT, Paste, SelectAll, SpecEditor, actions,
};
use crate::theme;

type MenuAction = fn(&mut SpecEditor, &mut Window, &mut Context<SpecEditor>);

impl SpecEditor {
    pub(super) fn open_context_menu(
        &mut self,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.context_menu = Some(position);
        window.focus(&self.menu_focus, cx);
        cx.notify();
    }

    pub(super) fn close_context_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.context_menu.take().is_some() {
            window.focus(&self.focus_handle, cx);
            cx.notify();
        }
    }

    /// The right-click menu, anchored at the click position, when it is open.
    pub(super) fn render_context_menu(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let position = self.context_menu?;
        let has_selection = !self.selected_range.is_empty();
        let has_clipboard = cx
            .read_from_clipboard()
            .and_then(|item| item.text())
            .is_some();
        let menu = div()
            .id("spec-editor-context-menu")
            .track_focus(&self.menu_focus)
            .key_context(MENU_KEY_CONTEXT)
            .on_action(cx.listener(|this, _: &DismissContextMenu, window, cx| {
                this.close_context_menu(window, cx);
            }))
            .on_mouse_down_out(cx.listener(|this, _: &MouseDownEvent, window, cx| {
                this.close_context_menu(window, cx);
            }))
            .min_w(px(120.))
            .py_1()
            .rounded_md()
            .border_1()
            .border_color(rgb(theme::BORDER))
            .bg(rgb(theme::MENU_BACKGROUND))
            .child(menu_item("Cut", has_selection, cut, cx))
            .child(menu_item("Copy", has_selection, copy, cx))
            .child(menu_item("Paste", has_clipboard, paste, cx))
            .child(div().my_1().h(px(1.)).bg(rgb(theme::BORDER)))
            .child(menu_item("Select All", true, select_all, cx));
        Some(
            deferred(anchored().position(position).snap_to_window().child(menu))
                .priority(1)
                .into_any_element(),
        )
    }
}

fn menu_item(
    label: &'static str,
    enabled: bool,
    run: MenuAction,
    cx: &mut Context<SpecEditor>,
) -> impl IntoElement {
    let item = div()
        .id(label)
        .px_3()
        .py_1()
        .whitespace_nowrap()
        .child(label);
    if !enabled {
        return item.text_color(rgb(theme::DISABLED));
    }
    item.hover(|style| style.bg(rgb(theme::ACCENT)).cursor_pointer())
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, _: &MouseDownEvent, window, cx| {
                run(this, window, cx);
                this.close_context_menu(window, cx);
                cx.stop_propagation();
            }),
        )
}

fn cut(input: &mut SpecEditor, window: &mut Window, cx: &mut Context<SpecEditor>) {
    actions::cut(input, &Cut, window, cx);
}

fn copy(input: &mut SpecEditor, window: &mut Window, cx: &mut Context<SpecEditor>) {
    actions::copy(input, &Copy, window, cx);
}

fn paste(input: &mut SpecEditor, window: &mut Window, cx: &mut Context<SpecEditor>) {
    actions::paste(input, &Paste, window, cx);
}

fn select_all(input: &mut SpecEditor, window: &mut Window, cx: &mut Context<SpecEditor>) {
    actions::select_all(input, &SelectAll, window, cx);
}

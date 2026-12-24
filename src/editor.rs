mod actions;
mod context_menu;
mod element;
mod layout;
mod scroll;
mod utf16;

use std::ops::Range;

use gpui::{
    App, Bounds, Context, CursorStyle, EntityInputHandler, FocusHandle, Focusable, KeyBinding,
    MouseButton, Pixels, Point, Render, ScrollHandle, SharedString, UTF16Selection, Window,
    actions, div, point, prelude::*, px, rgb,
};

use crate::editor::element::EditorElement;
use crate::editor::layout::TextLayout;
use crate::text_edit::history::{History, Snapshot};
use crate::text_edit::move_vertical;
use crate::theme;

const KEY_CONTEXT: &str = "SpecEditor";
const MENU_KEY_CONTEXT: &str = "SpecEditorContextMenu";
/// Padding between the editor's border and its text.
const EDITOR_PADDING: Pixels = px(8.);
/// Border plus padding: the distance from the editor's bounds to its text area.
const EDITOR_INSET: Pixels = px(9.);

actions!(
    spec_editor,
    [
        Backspace,
        Delete,
        Left,
        Right,
        Up,
        Down,
        SelectLeft,
        SelectRight,
        SelectAll,
        SelectToHome,
        SelectToEnd,
        Home,
        End,
        Newline,
        ShowCharacterPalette,
        Paste,
        Cut,
        Copy,
        Undo,
        Redo,
        DismissContextMenu,
    ]
);

pub fn bind_keys(cx: &mut App) {
    let context = Some(KEY_CONTEXT);
    cx.bind_keys([
        KeyBinding::new("backspace", Backspace, context),
        KeyBinding::new("delete", Delete, context),
        KeyBinding::new("left", Left, context),
        KeyBinding::new("right", Right, context),
        KeyBinding::new("up", Up, context),
        KeyBinding::new("down", Down, context),
        KeyBinding::new("shift-left", SelectLeft, context),
        KeyBinding::new("shift-right", SelectRight, context),
        KeyBinding::new("cmd-shift-left", SelectToHome, context),
        KeyBinding::new("cmd-shift-right", SelectToEnd, context),
        KeyBinding::new("shift-home", SelectToHome, context),
        KeyBinding::new("shift-end", SelectToEnd, context),
        KeyBinding::new("cmd-a", SelectAll, context),
        KeyBinding::new("cmd-v", Paste, context),
        KeyBinding::new("cmd-c", Copy, context),
        KeyBinding::new("cmd-x", Cut, context),
        KeyBinding::new("cmd-z", Undo, context),
        KeyBinding::new("cmd-shift-z", Redo, context),
        KeyBinding::new("home", Home, context),
        KeyBinding::new("cmd-left", Home, context),
        KeyBinding::new("end", End, context),
        KeyBinding::new("cmd-right", End, context),
        KeyBinding::new("enter", Newline, context),
        KeyBinding::new("ctrl-cmd-space", ShowCharacterPalette, context),
        KeyBinding::new("escape", DismissContextMenu, Some(MENU_KEY_CONTEXT)),
    ]);
}

/// A multi-line markdown text input; Enter inserts a bullet/indent-continuing newline.
pub struct SpecEditor {
    focus_handle: FocusHandle,
    content: SharedString,
    placeholder: SharedString,
    selected_range: Range<usize>,
    selection_reversed: bool,
    marked_range: Option<Range<usize>>,
    /// Wrapped layout from the last paint.
    last_layout: Option<TextLayout>,
    last_bounds: Option<Bounds<Pixels>>,
    is_selecting: bool,
    /// The word picked by a double-click, so dragging extends by whole words.
    word_anchor: Option<Range<usize>>,
    context_menu: Option<Point<Pixels>>,
    menu_focus: FocusHandle,
    history: History,
    scroll_handle: ScrollHandle,
    /// Set by edits and cursor moves so the next paint scrolls the cursor into view.
    scroll_to_cursor: bool,
}

impl SpecEditor {
    pub fn new(placeholder: &str, cx: &mut Context<Self>) -> Self {
        Self {
            focus_handle: cx.focus_handle(),
            content: SharedString::default(),
            placeholder: SharedString::from(placeholder.to_string()),
            selected_range: 0..0,
            selection_reversed: false,
            marked_range: None,
            last_layout: None,
            last_bounds: None,
            is_selecting: false,
            word_anchor: None,
            context_menu: None,
            menu_focus: cx.focus_handle(),
            history: History::default(),
            scroll_handle: ScrollHandle::new(),
            scroll_to_cursor: false,
        }
    }

    /// Replaces the content, clearing undo history, and puts the cursor at its end.
    pub fn set_text(&mut self, text: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.content = text.into();
        self.marked_range = None;
        self.history = History::default();
        self.move_to(self.content.len(), cx);
    }

    pub fn set_placeholder(&mut self, text: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.placeholder = text.into();
        cx.notify();
    }

    pub fn text(&self) -> SharedString {
        self.content.clone()
    }

    fn move_to(&mut self, offset: usize, cx: &mut Context<Self>) {
        self.selected_range = offset..offset;
        self.selection_reversed = false;
        self.scroll_to_cursor = true;
        cx.notify();
    }

    fn cursor_offset(&self) -> usize {
        if self.selection_reversed {
            self.selected_range.start
        } else {
            self.selected_range.end
        }
    }

    fn select_to(&mut self, offset: usize, cx: &mut Context<Self>) {
        if self.selection_reversed {
            self.selected_range.start = offset;
        } else {
            self.selected_range.end = offset;
        }
        if self.selected_range.end < self.selected_range.start {
            self.selection_reversed = !self.selection_reversed;
            self.selected_range = self.selected_range.end..self.selected_range.start;
        }
        self.scroll_to_cursor = true;
        cx.notify();
    }

    fn index_for_mouse_position(&self, position: Point<Pixels>) -> usize {
        let (Some(bounds), Some(layout)) = (self.last_bounds.as_ref(), self.last_layout.as_ref())
        else {
            return 0;
        };
        layout
            .offset_for_position(position - bounds.origin)
            .min(self.content.len())
    }

    /// Where Up/Down moves the cursor, by visual row when a layout is available.
    fn vertical_target(&self, up: bool) -> usize {
        let cursor = self.cursor_offset();
        let Some(layout) = self.last_layout.as_ref() else {
            return move_vertical(&self.content, cursor, up);
        };
        let Some((row, x)) = layout.visual_row_of(cursor) else {
            return move_vertical(&self.content, cursor, up);
        };
        let target = if up {
            row.checked_sub(1)
        } else {
            Some(row + 1)
        };
        match target.filter(|target| *target < layout.row_count()) {
            Some(target) => layout.offset_at_row_x(target, x).min(self.content.len()),
            None if up => 0,
            None => self.content.len(),
        }
    }

    fn snapshot(&self) -> Snapshot {
        Snapshot {
            content: self.content.to_string(),
            selection: self.selected_range.clone(),
            reversed: self.selection_reversed,
        }
    }

    fn restore(&mut self, snapshot: Snapshot, cx: &mut Context<Self>) {
        self.content = snapshot.content.into();
        self.selected_range = snapshot.selection;
        self.selection_reversed = snapshot.reversed;
        self.marked_range = None;
        self.scroll_to_cursor = true;
        cx.notify();
    }

    fn range_to_replace(&self, range_utf16: Option<Range<usize>>) -> Range<usize> {
        range_utf16
            .as_ref()
            .map(|range| utf16::range_from(&self.content, range))
            .or_else(|| self.marked_range.clone())
            .unwrap_or_else(|| self.selected_range.clone())
    }
}

/// `text` with `range` replaced by `new_text`.
fn splice(text: &str, range: &Range<usize>, new_text: &str) -> SharedString {
    format!("{}{new_text}{}", &text[..range.start], &text[range.end..]).into()
}

impl EntityInputHandler for SpecEditor {
    fn text_for_range(
        &mut self,
        range_utf16: Range<usize>,
        actual_range: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let range = utf16::range_from(&self.content, &range_utf16);
        actual_range.replace(utf16::range_to(&self.content, &range));
        Some(self.content[range].to_string())
    }

    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: utf16::range_to(&self.content, &self.selected_range),
            reversed: self.selection_reversed,
        })
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        self.marked_range
            .as_ref()
            .map(|range| utf16::range_to(&self.content, range))
    }

    fn unmark_text(&mut self, _: &mut Window, _: &mut Context<Self>) {
        self.marked_range = None;
    }

    fn replace_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = self.range_to_replace(range_utf16);
        // A commit that ends IME composition continues the step recorded when composing began.
        if self.marked_range.is_none() {
            self.history.record_insert(self.snapshot(), new_text);
        }
        self.content = splice(&self.content, &range, new_text);
        let end = range.start + new_text.len();
        self.selected_range = end..end;
        self.selection_reversed = false;
        self.marked_range = None;
        self.scroll_to_cursor = true;
        cx.notify();
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        new_selected_range_utf16: Option<Range<usize>>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = self.range_to_replace(range_utf16);
        if self.marked_range.is_none() {
            self.history.record(self.snapshot());
        }
        self.content = splice(&self.content, &range, new_text);
        self.marked_range =
            (!new_text.is_empty()).then(|| range.start..range.start + new_text.len());
        self.selected_range = new_selected_range_utf16
            .as_ref()
            .map(|selected| utf16::range_from(new_text, selected))
            .map(|selected| selected.start + range.start..selected.end + range.start)
            .unwrap_or_else(|| range.start + new_text.len()..range.start + new_text.len());
        self.selection_reversed = false;
        self.scroll_to_cursor = true;
        cx.notify();
    }

    fn bounds_for_range(
        &mut self,
        range_utf16: Range<usize>,
        bounds: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let range = utf16::range_from(&self.content, &range_utf16);
        let layout = self.last_layout.as_ref()?;
        let start = layout.position_for_offset(range.start)?;
        let end = layout.position_for_offset(range.end.max(range.start))?;
        // The candidate window sits on the first row; clamp the right edge when the range wraps.
        let right = if end.y == start.y {
            end.x
        } else {
            start.x + px(2.)
        };
        Some(Bounds::from_corners(
            bounds.origin + start,
            bounds.origin + point(right, start.y + layout.line_height),
        ))
    }

    fn character_index_for_point(
        &mut self,
        position: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        self.last_bounds?;
        Some(utf16::offset_to(
            &self.content,
            self.index_for_mouse_position(position),
        ))
    }
}

impl Focusable for SpecEditor {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for SpecEditor {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let menu = self.render_context_menu(cx);
        div()
            .id("spec-editor")
            .key_context(KEY_CONTEXT)
            .track_focus(&self.focus_handle(cx))
            .cursor(CursorStyle::IBeam)
            .on_action(cx.listener(actions::backspace))
            .on_action(cx.listener(actions::delete))
            .on_action(cx.listener(actions::left))
            .on_action(cx.listener(actions::right))
            .on_action(cx.listener(actions::up))
            .on_action(cx.listener(actions::down))
            .on_action(cx.listener(actions::select_left))
            .on_action(cx.listener(actions::select_right))
            .on_action(cx.listener(actions::select_all))
            .on_action(cx.listener(actions::select_to_home))
            .on_action(cx.listener(actions::select_to_end))
            .on_action(cx.listener(actions::home))
            .on_action(cx.listener(actions::end))
            .on_action(cx.listener(actions::newline))
            .on_action(cx.listener(actions::show_character_palette))
            .on_action(cx.listener(actions::paste))
            .on_action(cx.listener(actions::cut))
            .on_action(cx.listener(actions::copy))
            .on_action(cx.listener(actions::undo))
            .on_action(cx.listener(actions::redo))
            .on_mouse_down(MouseButton::Left, cx.listener(actions::on_mouse_down))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(actions::on_right_mouse_down),
            )
            .on_mouse_up(MouseButton::Left, cx.listener(actions::on_mouse_up))
            .on_mouse_up_out(MouseButton::Left, cx.listener(actions::on_mouse_up))
            .on_mouse_move(cx.listener(actions::on_mouse_move))
            .size_full()
            .p(EDITOR_PADDING)
            .rounded_md()
            .border_1()
            .border_color(rgb(theme::BORDER))
            .bg(rgb(theme::EDITOR_BACKGROUND))
            .overflow_y_scroll()
            .track_scroll(&self.scroll_handle)
            .line_height(px(20.))
            .child(EditorElement::new(cx.entity()))
            .children(menu)
    }
}

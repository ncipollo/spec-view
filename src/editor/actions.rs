use std::ops::Range;

use gpui::{ClipboardItem, Context, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Window};

use crate::editor::{
    Backspace, Copy, Cut, Delete, Down, End, Home, Left, Newline, Paste, Redo, Right, SelectAll,
    SelectLeft, SelectRight, SelectToEnd, SelectToHome, ShowCharacterPalette, SpecEditor, Undo, Up,
};
use crate::text_edit::word::word_range_at;
use crate::text_edit::{
    line_end, line_start, next_char_boundary, prev_char_boundary, smart_newline,
};
use gpui::EntityInputHandler;

pub fn left(input: &mut SpecEditor, _: &Left, _: &mut Window, cx: &mut Context<SpecEditor>) {
    if input.selected_range.is_empty() {
        input.move_to(
            prev_char_boundary(&input.content, input.cursor_offset()),
            cx,
        );
    } else {
        input.move_to(input.selected_range.start, cx);
    }
}

pub fn right(input: &mut SpecEditor, _: &Right, _: &mut Window, cx: &mut Context<SpecEditor>) {
    if input.selected_range.is_empty() {
        input.move_to(
            next_char_boundary(&input.content, input.selected_range.end),
            cx,
        );
    } else {
        input.move_to(input.selected_range.end, cx);
    }
}

pub fn up(input: &mut SpecEditor, _: &Up, _: &mut Window, cx: &mut Context<SpecEditor>) {
    input.move_to(input.vertical_target(true), cx);
}

pub fn down(input: &mut SpecEditor, _: &Down, _: &mut Window, cx: &mut Context<SpecEditor>) {
    input.move_to(input.vertical_target(false), cx);
}

pub fn select_left(
    input: &mut SpecEditor,
    _: &SelectLeft,
    _: &mut Window,
    cx: &mut Context<SpecEditor>,
) {
    input.select_to(
        prev_char_boundary(&input.content, input.cursor_offset()),
        cx,
    );
}

pub fn select_right(
    input: &mut SpecEditor,
    _: &SelectRight,
    _: &mut Window,
    cx: &mut Context<SpecEditor>,
) {
    input.select_to(
        next_char_boundary(&input.content, input.cursor_offset()),
        cx,
    );
}

pub fn select_all(
    input: &mut SpecEditor,
    _: &SelectAll,
    _: &mut Window,
    cx: &mut Context<SpecEditor>,
) {
    input.move_to(0, cx);
    input.select_to(input.content.len(), cx);
}

pub fn select_to_home(
    input: &mut SpecEditor,
    _: &SelectToHome,
    _: &mut Window,
    cx: &mut Context<SpecEditor>,
) {
    input.select_to(line_start(&input.content, input.cursor_offset()), cx);
}

pub fn select_to_end(
    input: &mut SpecEditor,
    _: &SelectToEnd,
    _: &mut Window,
    cx: &mut Context<SpecEditor>,
) {
    input.select_to(line_end(&input.content, input.cursor_offset()), cx);
}

pub fn home(input: &mut SpecEditor, _: &Home, _: &mut Window, cx: &mut Context<SpecEditor>) {
    input.move_to(line_start(&input.content, input.cursor_offset()), cx);
}

pub fn end(input: &mut SpecEditor, _: &End, _: &mut Window, cx: &mut Context<SpecEditor>) {
    input.move_to(line_end(&input.content, input.cursor_offset()), cx);
}

pub fn newline(
    input: &mut SpecEditor,
    _: &Newline,
    window: &mut Window,
    cx: &mut Context<SpecEditor>,
) {
    let insert = smart_newline(&input.content, input.selected_range.start);
    input.replace_text_in_range(None, &insert, window, cx);
}

pub fn backspace(
    input: &mut SpecEditor,
    _: &Backspace,
    window: &mut Window,
    cx: &mut Context<SpecEditor>,
) {
    if input.selected_range.is_empty() {
        input.select_to(
            prev_char_boundary(&input.content, input.cursor_offset()),
            cx,
        );
    }
    input.replace_text_in_range(None, "", window, cx);
}

pub fn delete(
    input: &mut SpecEditor,
    _: &Delete,
    window: &mut Window,
    cx: &mut Context<SpecEditor>,
) {
    if input.selected_range.is_empty() {
        input.select_to(
            next_char_boundary(&input.content, input.cursor_offset()),
            cx,
        );
    }
    input.replace_text_in_range(None, "", window, cx);
}

pub fn paste(input: &mut SpecEditor, _: &Paste, window: &mut Window, cx: &mut Context<SpecEditor>) {
    if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
        input.replace_text_in_range(None, &text, window, cx);
    }
}

pub fn copy(input: &mut SpecEditor, _: &Copy, _: &mut Window, cx: &mut Context<SpecEditor>) {
    if !input.selected_range.is_empty() {
        let selected = input.content[input.selected_range.clone()].to_string();
        cx.write_to_clipboard(ClipboardItem::new_string(selected));
    }
}

pub fn cut(input: &mut SpecEditor, _: &Cut, window: &mut Window, cx: &mut Context<SpecEditor>) {
    if !input.selected_range.is_empty() {
        let selected = input.content[input.selected_range.clone()].to_string();
        cx.write_to_clipboard(ClipboardItem::new_string(selected));
        input.replace_text_in_range(None, "", window, cx);
    }
}

pub fn undo(input: &mut SpecEditor, _: &Undo, _: &mut Window, cx: &mut Context<SpecEditor>) {
    if let Some(snapshot) = input.history.undo(input.snapshot()) {
        input.restore(snapshot, cx);
    }
}

pub fn redo(input: &mut SpecEditor, _: &Redo, _: &mut Window, cx: &mut Context<SpecEditor>) {
    if let Some(snapshot) = input.history.redo(input.snapshot()) {
        input.restore(snapshot, cx);
    }
}

pub fn show_character_palette(
    _input: &mut SpecEditor,
    _: &ShowCharacterPalette,
    window: &mut Window,
    _: &mut Context<SpecEditor>,
) {
    window.show_character_palette();
}

pub fn on_mouse_down(
    input: &mut SpecEditor,
    event: &MouseDownEvent,
    window: &mut Window,
    cx: &mut Context<SpecEditor>,
) {
    window.focus(&input.focus_handle, cx);
    input.is_selecting = true;
    let offset = input.index_for_mouse_position(event.position);
    if event.click_count >= 2 {
        let range = word_range_at(&input.content, offset);
        input.word_anchor = Some(range.clone());
        select_range(input, range, false, cx);
        return;
    }
    input.word_anchor = None;
    if event.modifiers.shift {
        input.select_to(offset, cx);
    } else {
        input.move_to(offset, cx);
    }
}

pub fn on_right_mouse_down(
    input: &mut SpecEditor,
    event: &MouseDownEvent,
    window: &mut Window,
    cx: &mut Context<SpecEditor>,
) {
    window.focus(&input.focus_handle, cx);
    let offset = input.index_for_mouse_position(event.position);
    let inside_selection = !input.selected_range.is_empty()
        && input.selected_range.start <= offset
        && offset <= input.selected_range.end;
    if !inside_selection {
        input.move_to(offset, cx);
    }
    input.open_context_menu(event.position, window, cx);
    cx.stop_propagation();
}

pub fn on_mouse_up(
    input: &mut SpecEditor,
    _: &MouseUpEvent,
    _: &mut Window,
    _: &mut Context<SpecEditor>,
) {
    input.is_selecting = false;
    input.word_anchor = None;
}

pub fn on_mouse_move(
    input: &mut SpecEditor,
    event: &MouseMoveEvent,
    _: &mut Window,
    cx: &mut Context<SpecEditor>,
) {
    if !input.is_selecting {
        return;
    }
    let offset = input.index_for_mouse_position(event.position);
    let Some(anchor) = input.word_anchor.clone() else {
        input.select_to(offset, cx);
        return;
    };
    let word = word_range_at(&input.content, offset);
    if word.start < anchor.start {
        select_range(input, word.start..anchor.end, true, cx);
    } else {
        select_range(input, anchor.start..word.end.max(anchor.end), false, cx);
    }
}

fn select_range(
    input: &mut SpecEditor,
    range: Range<usize>,
    reversed: bool,
    cx: &mut Context<SpecEditor>,
) {
    input.selected_range = range;
    input.selection_reversed = reversed;
    cx.notify();
}

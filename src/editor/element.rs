use std::ops::Range;

use gpui::{
    App, AvailableSpace, Bounds, Element, ElementId, ElementInputHandler, Entity, GlobalElementId,
    InspectorElementId, LayoutId, PaintQuad, Pixels, SharedString, Style, TextAlign, TextRun,
    UnderlineStyle, Window, WrappedLine, fill, hsla, point, px, relative, rgb, rgba, size,
};

use crate::editor::layout::{LaidOutLine, TextLayout};
use crate::editor::scroll::offset_to_reveal;
use crate::editor::{EDITOR_INSET, SpecEditor};
use crate::markdown::Highlighter;
use crate::theme;

/// Width of the stub drawn for a selected newline.
const NEWLINE_STUB: Pixels = px(6.);

/// Paints a [`SpecEditor`]'s lines, selection and cursor, and registers it for text input.
pub struct EditorElement {
    input: Entity<SpecEditor>,
}

impl EditorElement {
    pub fn new(input: Entity<SpecEditor>) -> Self {
        Self { input }
    }
}

pub struct PrepaintState {
    layout: TextLayout,
    /// The element's bounds, shifted by any scroll applied to reveal the cursor this frame.
    bounds: Bounds<Pixels>,
    /// Shown instead of the content's lines while the content is empty.
    placeholder: Option<WrappedLine>,
    cursor: Option<PaintQuad>,
    selections: Vec<PaintQuad>,
}

impl Element for EditorElement {
    type RequestLayoutState = ();
    type PrepaintState = PrepaintState;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let (content, placeholder, last_width) = {
            let input = self.input.read(cx);
            let last_width = input.last_bounds.map(|bounds| bounds.size.width);
            (input.content.clone(), input.placeholder.clone(), last_width)
        };
        let font_size = window.text_style().font_size.to_pixels(window.rem_size());
        let base = base_run(window);
        let line_height = window.line_height();
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        let layout_id =
            window.request_measured_layout(style, move |known, available, window, _| {
                let width = known
                    .width
                    .or(match available.width {
                        AvailableSpace::Definite(width) => Some(width),
                        _ => None,
                    })
                    .or(last_width);
                let rows = if content.is_empty() {
                    count_rows(window, &placeholder, &base, font_size, width)
                } else {
                    // Styled runs differ in width, so measure the same lines that get painted.
                    let lines = shape_lines(window, &content, &base, None, font_size, width);
                    lines.iter().map(LaidOutLine::row_count).sum()
                };
                size(width.unwrap_or_default(), line_height * rows as f32)
            });
        (layout_id, ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let input = self.input.read(cx);
        let font_size = window.text_style().font_size.to_pixels(window.rem_size());
        let base = base_run(window);
        let line_height = window.line_height();
        let wrap_width = Some(bounds.size.width);

        // Hit-testing and the cursor always use the content's lines, never the placeholder's.
        let lines = shape_lines(
            window,
            &input.content,
            &base,
            input.marked_range.as_ref(),
            font_size,
            wrap_width,
        );
        let layout = TextLayout { lines, line_height };
        let placeholder = input.content.is_empty().then(|| {
            let dimmed = TextRun {
                color: hsla(0., 0., 1., 0.35),
                ..base.clone()
            };
            let text = input.placeholder.clone();
            let runs = [TextRun {
                len: text.len(),
                ..dimmed
            }];
            shape_wrapped(window, text, &runs, font_size, wrap_width)
        });
        let placeholder = placeholder.flatten();

        let scrolled = reveal_cursor(input, &layout);
        let bounds = scrolled.map_or(bounds, |delta| {
            Bounds::new(bounds.origin + point(px(0.), delta), bounds.size)
        });
        let wants_reveal = input.scroll_to_cursor;

        let (selections, cursor) = if input.selected_range.is_empty() {
            let cursor = cursor_quad(&layout, input.cursor_offset(), bounds);
            (Vec::new(), cursor)
        } else {
            let selected = &input.selected_range;
            (selection_quads(&layout, selected, bounds), None)
        };
        if wants_reveal {
            self.input
                .update(cx, |input, _| input.scroll_to_cursor = false);
        }
        PrepaintState {
            layout,
            bounds,
            placeholder,
            cursor,
            selections,
        }
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let bounds = prepaint.bounds;
        let focus_handle = self.input.read(cx).focus_handle.clone();
        window.handle_input(
            &focus_handle,
            ElementInputHandler::new(bounds, self.input.clone()),
            cx,
        );
        for selection in prepaint.selections.drain(..) {
            window.paint_quad(selection);
        }
        let line_height = window.line_height();
        if let Some(placeholder) = prepaint.placeholder.as_ref() {
            placeholder
                .paint(
                    bounds.origin,
                    line_height,
                    TextAlign::Left,
                    None,
                    window,
                    cx,
                )
                .ok();
        } else {
            for laid_out in &prepaint.layout.lines {
                let origin = point(
                    bounds.left(),
                    bounds.top() + line_height * laid_out.first_row as f32,
                );
                laid_out
                    .line
                    .paint(origin, line_height, TextAlign::Left, None, window, cx)
                    .ok();
            }
        }
        if focus_handle.is_focused(window)
            && let Some(cursor) = prepaint.cursor.take()
        {
            window.paint_quad(cursor);
        }

        let layout = std::mem::take(&mut prepaint.layout);
        self.input.update(cx, |input, _| {
            input.last_layout = Some(layout);
            input.last_bounds = Some(bounds);
        });
    }
}

/// Scrolls the editor so the cursor row is visible when requested; returns the applied offset change.
fn reveal_cursor(input: &SpecEditor, layout: &TextLayout) -> Option<Pixels> {
    if !input.scroll_to_cursor || input.content.is_empty() {
        return None;
    }
    let position = layout.position_for_offset(input.cursor_offset())?;
    let handle = &input.scroll_handle;
    let viewport = handle.bounds().size.height - EDITOR_INSET * 2.;
    let content = layout.line_height * layout.row_count() as f32;
    let offset = handle.offset();
    let target = offset_to_reveal(offset.y, position.y, layout.line_height, viewport, content)?;
    handle.set_offset(point(offset.x, target));
    Some(target - offset.y)
}

/// The base run for the window's current text style; its `len` is filled in per use.
fn base_run(window: &Window) -> TextRun {
    let style = window.text_style();
    TextRun {
        len: 0,
        font: style.font(),
        color: style.color,
        background_color: None,
        underline: None,
        strikethrough: None,
    }
}

/// Shapes `text` (a single logical line), wrapping at `wrap_width` when it is positive.
fn shape_wrapped(
    window: &mut Window,
    text: SharedString,
    runs: &[TextRun],
    font_size: Pixels,
    wrap_width: Option<Pixels>,
) -> Option<WrappedLine> {
    let wrap_width = wrap_width.filter(|width| *width > Pixels::ZERO);
    window
        .text_system()
        .shape_text(text, font_size, runs, wrap_width, None)
        .ok()?
        .into_iter()
        .next()
}

/// Number of visual rows `text` takes when wrapped at `wrap_width`.
fn count_rows(
    window: &mut Window,
    text: &SharedString,
    base: &TextRun,
    font_size: Pixels,
    wrap_width: Option<Pixels>,
) -> usize {
    let wrap_width = wrap_width.filter(|width| *width > Pixels::ZERO);
    let run = TextRun {
        len: text.len(),
        ..base.clone()
    };
    window
        .text_system()
        .shape_text(text.clone(), font_size, &[run], wrap_width, None)
        .map(|lines| {
            lines
                .iter()
                .map(|line| line.wrap_boundaries().len() + 1)
                .sum::<usize>()
        })
        .unwrap_or(1)
        .max(1)
}

/// Shapes and wraps each `\n`-separated line of `text`, tracking where each one starts.
fn shape_lines(
    window: &mut Window,
    text: &str,
    base: &TextRun,
    marked: Option<&Range<usize>>,
    font_size: Pixels,
    wrap_width: Option<Pixels>,
) -> Vec<LaidOutLine> {
    let mut lines = Vec::new();
    let mut start = 0;
    let mut first_row = 0;
    let mut highlighter = Highlighter::default();
    for line_text in text.split('\n') {
        let range = start..start + line_text.len();
        let runs = highlighter
            .highlight_line(line_text)
            .into_iter()
            .map(|span| theme::styled_run(base, span.style, span.range.len()))
            .collect();
        let runs = underline_marked(runs, &range, marked);
        let text = SharedString::from(line_text.to_string());
        if let Some(line) = shape_wrapped(window, text, &runs, font_size, wrap_width) {
            let laid_out = LaidOutLine::new(start, first_row, line);
            first_row += laid_out.row_count();
            lines.push(laid_out);
        }
        start = range.end + 1;
    }
    lines
}

/// Underlines the part of a line's `runs` inside `marked`, splitting runs at its edges.
fn underline_marked(
    runs: Vec<TextRun>,
    line: &Range<usize>,
    marked: Option<&Range<usize>>,
) -> Vec<TextRun> {
    let Some(marked) = marked else {
        return runs;
    };
    let mut split = Vec::new();
    let mut start = line.start;
    for run in runs {
        let end = start + run.len;
        let from = marked.start.clamp(start, end);
        let to = marked.end.clamp(from, end);
        let underline = Some(UnderlineStyle {
            color: Some(run.color),
            thickness: px(1.),
            wavy: false,
        });
        let part = |len: usize, underline| TextRun {
            len,
            underline,
            ..run.clone()
        };
        split.push(part(from - start, run.underline));
        split.push(part(to - from, underline));
        split.push(part(end - to, run.underline));
        start = end;
    }
    split.retain(|run| run.len > 0);
    split
}

fn cursor_quad(layout: &TextLayout, offset: usize, bounds: Bounds<Pixels>) -> Option<PaintQuad> {
    let position = layout.position_for_offset(offset)?;
    Some(fill(
        Bounds::new(bounds.origin + position, size(px(2.), layout.line_height)),
        rgb(theme::CURSOR),
    ))
}

fn selection_quads(
    layout: &TextLayout,
    selected: &Range<usize>,
    bounds: Bounds<Pixels>,
) -> Vec<PaintQuad> {
    let mut quads = Vec::new();
    for laid_out in &layout.lines {
        let end = laid_out.start + laid_out.line.len();
        // A selected newline is drawn as a small stub on the line's last row.
        let spans_newline = selected.start <= end && selected.end > end;
        let ranges = laid_out.row_ranges();
        let last_row = ranges.len() - 1;
        for (row_ix, range) in ranges.iter().enumerate() {
            let row_start = laid_out.start + range.start;
            let row_end = laid_out.start + range.end;
            let from = selected.start.max(row_start);
            let to = selected.end.min(row_end);
            let stub = spans_newline && row_ix == last_row;
            if from > to || (from == to && !stub) {
                continue;
            }
            let left = laid_out.x_in_row(row_ix, from - laid_out.start);
            let right = laid_out.x_in_row(row_ix, to - laid_out.start)
                + if stub { NEWLINE_STUB } else { px(0.) };
            let top = layout.line_height * (laid_out.first_row + row_ix) as f32;
            quads.push(fill(
                Bounds::new(
                    bounds.origin + point(left, top),
                    size(right - left, layout.line_height),
                ),
                rgba(theme::SELECTION),
            ));
        }
    }
    quads
}

#[cfg(test)]
mod tests {
    use gpui::font;

    use super::*;

    fn run(len: usize) -> TextRun {
        TextRun {
            len,
            font: font("Helvetica"),
            color: hsla(0., 0., 1., 1.),
            background_color: None,
            underline: None,
            strikethrough: None,
        }
    }

    fn underlined(marked: Option<Range<usize>>) -> Vec<(usize, bool)> {
        underline_marked(vec![run(3), run(4)], &(10..17), marked.as_ref())
            .iter()
            .map(|run| (run.len, run.underline.is_some()))
            .collect()
    }

    #[test]
    fn marked_text_is_underlined_across_runs() {
        assert_eq!(
            underlined(Some(12..15)),
            vec![(2, false), (1, true), (2, true), (2, false)]
        );
    }

    #[test]
    fn marked_text_on_another_line_changes_nothing() {
        let plain = vec![(3, false), (4, false)];
        assert_eq!(underlined(Some(2..5)), plain);
        assert_eq!(underlined(Some(20..22)), plain);
        assert_eq!(underlined(None), plain);
    }
}

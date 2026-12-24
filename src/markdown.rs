//! A small, forgiving markdown highlighter: it styles source text in place and
//! never changes, hides or rejects any of it.

mod inline;

use std::ops::Range;

/// How a span of markdown source should look. Styles nest, so several can apply at once.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SpanStyle {
    /// Syntax characters such as `#`, `**` or a list bullet.
    pub marker: bool,
    pub heading: bool,
    pub strong: bool,
    pub emphasis: bool,
    pub strikethrough: bool,
    pub code: bool,
    pub link: bool,
    pub quote: bool,
}

/// A styled byte range within one line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Span {
    pub range: Range<usize>,
    pub style: SpanStyle,
}

/// Highlights a document one line at a time, top to bottom, tracking open code fences.
#[derive(Debug, Default)]
pub struct Highlighter {
    fence: Option<Fence>,
}

#[derive(Clone, Copy, Debug)]
struct Fence {
    marker: char,
    len: usize,
}

impl Highlighter {
    /// Spans covering all of `line` (which excludes its newline), in order and without gaps.
    pub fn highlight_line(&mut self, line: &str) -> Vec<Span> {
        let mut spans = Spans::default();
        if self.advance_fence(line) {
            spans.push(line.len(), marker(SpanStyle::default()));
        } else if self.fence.is_some() {
            let code = SpanStyle {
                code: true,
                ..Default::default()
            };
            spans.push(line.len(), code);
        } else {
            highlight_block(line, &mut spans);
        }
        spans.0
    }

    /// Opens or closes a fence if `line` is a fence delimiter, reporting whether it was one.
    fn advance_fence(&mut self, line: &str) -> bool {
        let text = line.trim_start();
        let Some(marker @ ('`' | '~')) = text.chars().next() else {
            return false;
        };
        let len = text.len() - text.trim_start_matches(marker).len();
        let info = text[len..].trim();
        match self.fence {
            Some(open) if marker == open.marker && len >= open.len && info.is_empty() => {
                self.fence = None;
                true
            }
            None if len >= 3 && !info.contains(marker) => {
                self.fence = Some(Fence { marker, len });
                true
            }
            _ => false,
        }
    }
}

/// Collects adjacent spans, merging neighbours that share a style.
#[derive(Default)]
struct Spans(Vec<Span>);

impl Spans {
    fn push(&mut self, len: usize, style: SpanStyle) {
        if len == 0 {
            return;
        }
        let start = self.0.last().map_or(0, |span| span.range.end);
        match self.0.last_mut() {
            Some(last) if last.style == style => last.range.end += len,
            _ => self.0.push(Span {
                range: start..start + len,
                style,
            }),
        }
    }
}

fn marker(style: SpanStyle) -> SpanStyle {
    SpanStyle {
        marker: true,
        ..style
    }
}

fn highlight_block(line: &str, spans: &mut Spans) {
    let mut style = SpanStyle::default();
    let indent = line.len() - line.trim_start().len();
    spans.push(indent, style);
    let mut rest = &line[indent..];

    if is_rule(rest) {
        spans.push(rest.len(), marker(style));
        return;
    }
    while rest.starts_with('>') {
        let len = if rest.starts_with("> ") { 2 } else { 1 };
        style.quote = true;
        spans.push(len, marker(style));
        rest = &rest[len..];
    }
    if let Some(len) = heading_marker(rest) {
        style.heading = true;
        spans.push(len, marker(style));
        rest = &rest[len..];
    } else if let Some(len) = list_marker(rest) {
        spans.push(len, marker(style));
        rest = &rest[len..];
    }
    inline::highlight(rest, style, spans);
}

/// Whether `text` is a thematic break such as `---` or `* * *`.
fn is_rule(text: &str) -> bool {
    let mut chars = text.chars().filter(|c| !c.is_whitespace());
    let Some(first @ ('-' | '*' | '_')) = chars.next() else {
        return false;
    };
    let others = chars.clone().count();
    others >= 2 && chars.all(|c| c == first)
}

fn heading_marker(text: &str) -> Option<usize> {
    let hashes = text.len() - text.trim_start_matches('#').len();
    let followed_by_space = text[hashes..].starts_with(' ');
    ((1..=6).contains(&hashes) && followed_by_space).then_some(hashes + 1)
}

/// Length of a leading bullet or number, including any task checkbox after it.
fn list_marker(text: &str) -> Option<usize> {
    let digits = text.len() - text.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    let bullet = if digits > 0 { digits + 1 } else { 1 };
    let delimiter = text[digits..].chars().next()?;
    let valid = match digits {
        0 => matches!(delimiter, '-' | '*' | '+'),
        _ => matches!(delimiter, '.' | ')'),
    };
    if !valid || !text[bullet..].starts_with(' ') {
        return None;
    }
    let len = bullet + 1;
    let has_checkbox = ["[ ] ", "[x] ", "[X] "]
        .iter()
        .any(|checkbox| text[len..].starts_with(checkbox));
    Some(if has_checkbox { len + 4 } else { len })
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLAIN: SpanStyle = SpanStyle {
        marker: false,
        heading: false,
        strong: false,
        emphasis: false,
        strikethrough: false,
        code: false,
        link: false,
        quote: false,
    };

    fn highlight(line: &str) -> Vec<(&str, SpanStyle)> {
        Highlighter::default()
            .highlight_line(line)
            .into_iter()
            .map(|span| (&line[span.range], span.style))
            .collect()
    }

    #[test]
    fn plain_text_is_one_span() {
        assert_eq!(highlight("just text"), vec![("just text", PLAIN)]);
        assert_eq!(highlight(""), vec![]);
    }

    #[test]
    fn heading_marks_hashes_and_text() {
        let heading = SpanStyle {
            heading: true,
            ..PLAIN
        };
        assert_eq!(
            highlight("## Goal"),
            vec![("## ", marker(heading)), ("Goal", heading)]
        );
    }

    #[test]
    fn hashes_without_a_space_are_not_a_heading() {
        assert_eq!(highlight("#tag"), vec![("#tag", PLAIN)]);
        assert_eq!(highlight("####### x"), vec![("####### x", PLAIN)]);
    }

    #[test]
    fn list_markers_include_checkboxes() {
        for line in ["- item", "* item", "+ item", "1. item", "12) item"] {
            let spans = highlight(line);
            assert_eq!(spans.last(), Some(&("item", PLAIN)), "{line}");
            assert!(spans[0].1.marker, "{line}");
        }
        assert_eq!(
            highlight("- [x] done"),
            vec![("- [x] ", marker(PLAIN)), ("done", PLAIN)]
        );
    }

    #[test]
    fn numbers_in_prose_are_not_lists() {
        assert_eq!(highlight("3.5 seconds"), vec![("3.5 seconds", PLAIN)]);
        assert_eq!(highlight("42"), vec![("42", PLAIN)]);
    }

    #[test]
    fn quotes_nest_other_blocks() {
        let quote = SpanStyle {
            quote: true,
            ..PLAIN
        };
        assert_eq!(
            highlight("> - a"),
            vec![("> - ", marker(quote)), ("a", quote)]
        );
    }

    #[test]
    fn rules_are_markers() {
        assert_eq!(highlight("---"), vec![("---", marker(PLAIN))]);
        assert_eq!(highlight("* * *"), vec![("* * *", marker(PLAIN))]);
        assert_eq!(highlight("--"), vec![("--", PLAIN)]);
    }

    #[test]
    fn fences_style_lines_until_closed() {
        let mut highlighter = Highlighter::default();
        let mut style = |line: &str| highlighter.highlight_line(line)[0].style;
        let code = SpanStyle {
            code: true,
            ..PLAIN
        };
        assert_eq!(style("```rust"), marker(PLAIN));
        assert_eq!(style("# not a heading"), code);
        assert_eq!(style("~~~"), code);
        assert_eq!(style("```"), marker(PLAIN));
        assert_eq!(style("text"), PLAIN);
    }

    #[test]
    fn spans_cover_every_byte_in_order() {
        let lines = [
            "é **bö** `c` _d_",
            "> ## *a **b*** [é](u) ~~x~~",
            "**open `tick [link](",
            "\\*é\\",
        ];
        for line in lines {
            let mut end = 0;
            for span in Highlighter::default().highlight_line(line) {
                assert_eq!(span.range.start, end, "{line}");
                assert!(line.is_char_boundary(span.range.end), "{line}");
                end = span.range.end;
            }
            assert_eq!(end, line.len(), "{line}");
        }
    }
}

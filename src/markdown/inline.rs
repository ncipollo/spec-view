use crate::markdown::{SpanStyle, Spans, marker};

/// Emphasis delimiters, longest first so `**` is not read as two `*`.
const DELIMITERS: [(&str, Delimiter); 5] = [
    ("**", Delimiter::Strong),
    ("__", Delimiter::Strong),
    ("~~", Delimiter::Strikethrough),
    ("*", Delimiter::Emphasis),
    ("_", Delimiter::Emphasis),
];

#[derive(Clone, Copy)]
enum Delimiter {
    Strong,
    Emphasis,
    Strikethrough,
}

impl Delimiter {
    fn apply(self, mut style: SpanStyle) -> SpanStyle {
        match self {
            Self::Strong => style.strong = true,
            Self::Emphasis => style.emphasis = true,
            Self::Strikethrough => style.strikethrough = true,
        }
        style
    }
}

/// Pushes spans for the inline markdown in `text`, layered on top of `style`.
pub fn highlight(text: &str, style: SpanStyle, spans: &mut Spans) {
    let mut at = 0;
    while let Some(next) = text[at..].chars().next() {
        let consumed = push_escape(&text[at..], style, spans)
            .or_else(|| push_code(&text[at..], style, spans))
            .or_else(|| push_link(&text[at..], style, spans))
            .or_else(|| push_emphasis(text, at, style, spans));
        at += consumed.unwrap_or_else(|| {
            spans.push(next.len_utf8(), style);
            next.len_utf8()
        });
    }
}

fn push_escape(text: &str, style: SpanStyle, spans: &mut Spans) -> Option<usize> {
    let escaped = text.strip_prefix('\\')?.chars().next()?;
    if !escaped.is_ascii_punctuation() {
        return None;
    }
    spans.push(1, marker(style));
    spans.push(1, style);
    Some(2)
}

fn push_code(text: &str, style: SpanStyle, spans: &mut Spans) -> Option<usize> {
    let ticks = text.len() - text.trim_start_matches('`').len();
    if ticks == 0 {
        return None;
    }
    let Some(len) = closing_ticks(&text[ticks..], ticks) else {
        // Consume the whole run, so its tail is not mistaken for a shorter opener.
        spans.push(ticks, style);
        return Some(ticks);
    };
    spans.push(ticks, marker(style));
    spans.push(
        len,
        SpanStyle {
            code: true,
            ..style
        },
    );
    spans.push(ticks, marker(style));
    Some(len + ticks * 2)
}

/// Offset in `text` of the first run of exactly `ticks` backticks.
fn closing_ticks(text: &str, ticks: usize) -> Option<usize> {
    let mut at = 0;
    while let Some(found) = text[at..].find('`') {
        let start = at + found;
        let run = text[start..].len() - text[start..].trim_start_matches('`').len();
        if run == ticks {
            return Some(start);
        }
        at = start + run;
    }
    None
}

fn push_link(text: &str, style: SpanStyle, spans: &mut Spans) -> Option<usize> {
    let label_len = text.strip_prefix('[')?.find("](")?;
    let target = &text[label_len + 3..];
    let target_len = target.find(')')?;
    let link = SpanStyle {
        link: true,
        ..style
    };
    spans.push(1, marker(style));
    highlight(&text[1..1 + label_len], link, spans);
    spans.push(target_len + 3, marker(style));
    Some(label_len + target_len + 4)
}

fn push_emphasis(text: &str, at: usize, style: SpanStyle, spans: &mut Spans) -> Option<usize> {
    let (token, delimiter) = DELIMITERS
        .into_iter()
        .find(|(token, _)| text[at..].starts_with(token))?;
    let before = text[..at].chars().next_back();
    // Keeps identifiers such as snake_case plain.
    if token.starts_with('_') && before.is_some_and(char::is_alphanumeric) {
        return None;
    }
    let body = &text[at + token.len()..];
    let len = closing_delimiter(body, token)?;
    spans.push(token.len(), marker(style));
    highlight(&body[..len], delimiter.apply(style), spans);
    spans.push(token.len(), marker(style));
    Some(len + token.len() * 2)
}

/// Offset in `body` of the `token` that closes the emphasis opened just before it.
fn closing_delimiter(body: &str, token: &str) -> Option<usize> {
    if body.starts_with(char::is_whitespace) {
        return None;
    }
    let symbol = token.chars().next()?;
    let mut at = 0;
    while let Some(found) = body[at..].find(symbol) {
        let start = at + found;
        let run = body[start..].len() - body[start..].trim_start_matches(symbol).len();
        let end = start + run;
        if closes(body, start, end, token) {
            return Some(end - token.len());
        }
        at = end;
    }
    None
}

/// Whether the delimiter run at `start..end` can close `token`.
fn closes(body: &str, start: usize, end: usize, token: &str) -> bool {
    let run = end - start;
    let long_enough = run == token.len() || run >= 3;
    let after_text = body[..start]
        .chars()
        .next_back()
        .is_some_and(|c| !c.is_whitespace() && c != '\\');
    let inside_word = token.starts_with('_') && body[end..].starts_with(char::is_alphanumeric);
    long_enough && after_text && !inside_word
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
    const STRONG: SpanStyle = SpanStyle {
        strong: true,
        ..PLAIN
    };
    const EMPHASIS: SpanStyle = SpanStyle {
        emphasis: true,
        ..PLAIN
    };
    const CODE: SpanStyle = SpanStyle {
        code: true,
        ..PLAIN
    };

    /// The non-marker spans of `text`.
    fn styled(text: &str) -> Vec<(&str, SpanStyle)> {
        let mut spans = Spans::default();
        highlight(text, PLAIN, &mut spans);
        spans
            .0
            .into_iter()
            .filter(|span| !span.style.marker)
            .map(|span| (&text[span.range], span.style))
            .collect()
    }

    #[test]
    fn styles_strong_and_emphasis() {
        assert_eq!(
            styled("**a** *b*"),
            vec![("a", STRONG), (" ", PLAIN), ("b", EMPHASIS)]
        );
        assert_eq!(
            styled("__a__ _b_"),
            vec![("a", STRONG), (" ", PLAIN), ("b", EMPHASIS)]
        );
    }

    #[test]
    fn nests_emphasis_inside_strong() {
        let both = SpanStyle {
            emphasis: true,
            ..STRONG
        };
        assert_eq!(styled("**a *b***"), vec![("a ", STRONG), ("b", both)]);
    }

    #[test]
    fn styles_strikethrough() {
        let strikethrough = SpanStyle {
            strikethrough: true,
            ..PLAIN
        };
        assert_eq!(styled("~~a~~"), vec![("a", strikethrough)]);
    }

    #[test]
    fn code_ignores_markdown_inside() {
        assert_eq!(styled("`a **b**`"), vec![("a **b**", CODE)]);
        assert_eq!(styled("``a ` b``"), vec![("a ` b", CODE)]);
    }

    #[test]
    fn link_label_is_styled() {
        let link = SpanStyle {
            link: true,
            ..PLAIN
        };
        assert_eq!(styled("[docs](https://x.com)"), vec![("docs", link)]);
    }

    #[test]
    fn unclosed_syntax_stays_plain() {
        for text in [
            "**open",
            "`open",
            "```open`",
            "[open](",
            "2 * 3 * 4",
            "snake_case_name",
        ] {
            assert_eq!(styled(text), vec![(text, PLAIN)]);
        }
    }

    #[test]
    fn escapes_suppress_syntax() {
        assert_eq!(styled("\\*a\\*"), vec![("*a", PLAIN), ("*", PLAIN)]);
    }
}

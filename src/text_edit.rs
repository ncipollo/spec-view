pub mod history;
pub mod word;

/// Returns the leading indentation of `line`, plus a `"- "` bullet if the
/// line starts one, so a newline can continue the current list/indent context.
pub fn bullet_or_indent_prefix(line: &str) -> String {
    let indent_len = line.len() - line.trim_start().len();
    let rest = &line[indent_len..];
    if rest.starts_with("- ") {
        line[..indent_len + 2].to_string()
    } else {
        line[..indent_len].to_string()
    }
}

/// Returns the text to insert at byte offset `cursor` for a newline that continues the
/// current line's bullet/indent prefix.
pub fn smart_newline(text: &str, cursor: usize) -> String {
    let line_start = text[..cursor].rfind('\n').map_or(0, |i| i + 1);
    let line_end = text[line_start..]
        .find('\n')
        .map_or(text.len(), |i| line_start + i);
    format!("\n{}", bullet_or_indent_prefix(&text[line_start..line_end]))
}

/// Byte offset of the start of the line containing `offset`.
pub fn line_start(text: &str, offset: usize) -> usize {
    text[..offset].rfind('\n').map_or(0, |i| i + 1)
}

/// Byte offset of the end (before the `\n`, if any) of the line containing `offset`.
pub fn line_end(text: &str, offset: usize) -> usize {
    text[offset..].find('\n').map_or(text.len(), |i| offset + i)
}

/// Byte offset of the character boundary before `offset` (0 at the start).
pub fn prev_char_boundary(text: &str, offset: usize) -> usize {
    text[..offset]
        .char_indices()
        .next_back()
        .map_or(0, |(i, _)| i)
}

/// Byte offset of the character boundary after `offset` (end of text at the end).
pub fn next_char_boundary(text: &str, offset: usize) -> usize {
    text[offset..]
        .chars()
        .next()
        .map_or(text.len(), |c| offset + c.len_utf8())
}

/// Moves `offset` one line up or down, keeping its character column where the target line is
/// long enough. Moving past the first/last line goes to the start/end of the text.
pub fn move_vertical(text: &str, offset: usize, up: bool) -> usize {
    let start = line_start(text, offset);
    let column = text[start..offset].chars().count();
    let target_start = if up {
        if start == 0 {
            return 0;
        }
        line_start(text, start - 1)
    } else {
        let end = line_end(text, offset);
        if end == text.len() {
            return text.len();
        }
        end + 1
    };
    let target_end = line_end(text, target_start);
    text[target_start..target_end]
        .char_indices()
        .nth(column)
        .map_or(target_end, |(i, _)| target_start + i)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefix_plain_line_is_empty() {
        assert_eq!(bullet_or_indent_prefix("hello"), "");
    }

    #[test]
    fn prefix_empty_line_is_empty() {
        assert_eq!(bullet_or_indent_prefix(""), "");
    }

    #[test]
    fn prefix_bullet_line_keeps_bullet() {
        assert_eq!(bullet_or_indent_prefix("- item"), "- ");
    }

    #[test]
    fn prefix_indented_bullet_keeps_indent_and_bullet() {
        assert_eq!(bullet_or_indent_prefix("  - item"), "  - ");
    }

    #[test]
    fn prefix_indented_text_keeps_indent_only() {
        assert_eq!(bullet_or_indent_prefix("    text"), "    ");
    }

    #[test]
    fn newline_plain_line_is_bare() {
        assert_eq!(smart_newline("hello", 5), "\n");
    }

    #[test]
    fn newline_continues_bullet() {
        assert_eq!(smart_newline("- item", 6), "\n- ");
    }

    #[test]
    fn newline_continues_indented_bullet() {
        assert_eq!(smart_newline("  - item", 8), "\n  - ");
    }

    #[test]
    fn newline_continues_indent_only() {
        assert_eq!(smart_newline("    text", 8), "\n    ");
    }

    #[test]
    fn newline_mid_text_uses_cursor_line() {
        assert_eq!(smart_newline("- item", 3), "\n- ");
    }

    #[test]
    fn newline_on_second_line_uses_that_line() {
        assert_eq!(smart_newline("plain\n  - b", 11), "\n  - ");
        assert_eq!(smart_newline("- a\nplain", 9), "\n");
    }

    #[test]
    fn newline_at_end_of_first_line_ignores_following_lines() {
        assert_eq!(smart_newline("- a\nplain", 3), "\n- ");
    }

    #[test]
    fn line_bounds_cover_the_cursor_line() {
        let text = "ab\ncde\nf";
        assert_eq!((line_start(text, 4), line_end(text, 4)), (3, 6));
        assert_eq!((line_start(text, 0), line_end(text, 0)), (0, 2));
        assert_eq!((line_start(text, 8), line_end(text, 8)), (7, 8));
    }

    #[test]
    fn char_boundaries_respect_multibyte_chars() {
        let text = "aéb";
        assert_eq!(next_char_boundary(text, 1), 3);
        assert_eq!(prev_char_boundary(text, 3), 1);
        assert_eq!(prev_char_boundary(text, 0), 0);
        assert_eq!(next_char_boundary(text, text.len()), text.len());
    }

    #[test]
    fn move_vertical_keeps_column() {
        let text = "abcd\nef\nghij";
        assert_eq!(move_vertical(text, 3, false), 7);
        assert_eq!(move_vertical(text, 7, false), 10);
        assert_eq!(move_vertical(text, 11, true), 7);
        assert_eq!(move_vertical(text, 7, true), 2);
    }

    #[test]
    fn move_vertical_clamps_at_text_edges() {
        let text = "ab\ncd";
        assert_eq!(move_vertical(text, 1, true), 0);
        assert_eq!(move_vertical(text, 4, false), text.len());
    }
}

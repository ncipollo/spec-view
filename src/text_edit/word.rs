use std::ops::Range;

/// Byte range of the word, URL, whitespace run or punctuation char under `offset`,
/// as picked by a double-click.
pub fn word_range_at(text: &str, offset: usize) -> Range<usize> {
    let Some(offset) = click_offset(text, offset) else {
        let end = offset.min(text.len());
        return end..end;
    };
    if let Some(url) = url_range_at(text, offset) {
        return url;
    }
    let class = CharClass::of(char_at(text, offset));
    if class == CharClass::Other {
        return offset..offset + char_at(text, offset).len_utf8();
    }
    let start = text[..offset]
        .char_indices()
        .rev()
        .take_while(|(_, c)| CharClass::of(*c) == class)
        .last()
        .map_or(offset, |(i, _)| i);
    let end = text[offset..]
        .char_indices()
        .find(|(_, c)| CharClass::of(*c) != class)
        .map_or(text.len(), |(i, _)| offset + i);
    start..end
}

/// Byte range of the URL under `offset`, if it sits inside a `scheme://` token.
pub fn url_range_at(text: &str, offset: usize) -> Option<Range<usize>> {
    let token_start = text[..offset]
        .char_indices()
        .rev()
        .find(|(_, c)| c.is_whitespace())
        .map_or(0, |(i, c)| i + c.len_utf8());
    let token_end = text[offset..]
        .char_indices()
        .find(|(_, c)| c.is_whitespace())
        .map_or(text.len(), |(i, _)| offset + i);
    let token = &text[token_start..token_end];
    let rel_start = scheme_start(token)?;
    let start = token_start + rel_start;
    let end = start + trimmed_end(&token[rel_start..]);
    (start <= offset && offset < end).then_some(start..end)
}

#[derive(PartialEq, Clone, Copy)]
enum CharClass {
    Word,
    Space,
    Other,
}

impl CharClass {
    fn of(c: char) -> Self {
        if c.is_alphanumeric() || c == '_' {
            Self::Word
        } else if c.is_whitespace() && c != '\n' {
            Self::Space
        } else {
            Self::Other
        }
    }
}

/// Clamps `offset` onto a character; at the end of text or a line it uses the previous char.
fn click_offset(text: &str, offset: usize) -> Option<usize> {
    let offset = offset.min(text.len());
    let at_line_end = offset == text.len() || text[offset..].starts_with('\n');
    if !at_line_end {
        return Some(offset);
    }
    match text[..offset].char_indices().next_back() {
        Some((prev, c)) if c != '\n' => Some(prev),
        _ => (offset < text.len()).then_some(offset),
    }
}

fn char_at(text: &str, offset: usize) -> char {
    text[offset..].chars().next().unwrap_or(' ')
}

/// Index in `token` where the scheme of its first `://` begins.
fn scheme_start(token: &str) -> Option<usize> {
    let sep = token.find("://")?;
    let is_scheme_char = |c: char| c.is_ascii_alphanumeric() || matches!(c, '+' | '.' | '-');
    let start = token[..sep]
        .char_indices()
        .rev()
        .take_while(|(_, c)| is_scheme_char(*c))
        .last()
        .map_or(sep, |(i, _)| i);
    let first_letter = token[start..sep].find(|c: char| c.is_ascii_alphabetic())?;
    Some(start + first_letter)
}

/// End index of `url` after trimming trailing punctuation and unbalanced closers.
fn trimmed_end(url: &str) -> usize {
    let mut end = url.len();
    while let Some(last) = url[..end].chars().next_back() {
        let trim = match last {
            '.' | ',' | ';' | ':' | '!' | '?' | '\'' | '"' => true,
            ')' | ']' | '}' | '>' => is_unbalanced(&url[..end], last),
            _ => false,
        };
        if !trim {
            break;
        }
        end -= last.len_utf8();
    }
    end
}

fn is_unbalanced(url: &str, closer: char) -> bool {
    let opener = match closer {
        ')' => '(',
        ']' => '[',
        '}' => '{',
        _ => '<',
    };
    url.matches(closer).count() > url.matches(opener).count()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picked(text: &str, at: &str) -> String {
        let offset = text.find(at).expect("marker in text");
        text[word_range_at(text, offset)].to_string()
    }

    #[test]
    fn selects_ascii_word() {
        assert_eq!(picked("foo bar baz", "ar"), "bar");
    }

    #[test]
    fn selects_word_at_start_and_end() {
        assert_eq!(picked("foo bar", "foo"), "foo");
        assert_eq!(word_range_at("foo bar", 7), 4..7);
    }

    #[test]
    fn empty_text_is_empty_range() {
        assert_eq!(word_range_at("", 0), 0..0);
    }

    #[test]
    fn underscores_are_word_chars() {
        assert_eq!(picked("a snake_case b", "case"), "snake_case");
    }

    #[test]
    fn handles_unicode() {
        assert_eq!(picked("héllo wörld", "ö"), "wörld");
        assert_eq!(picked("a 😀 b", "😀"), "😀");
        assert_eq!(picked("你好 world", "好"), "你好");
    }

    #[test]
    fn punctuation_selects_single_char() {
        assert_eq!(picked("a,, b", ","), ",");
    }

    #[test]
    fn whitespace_run_is_selected() {
        assert_eq!(picked("a   b", " "), "   ");
    }

    #[test]
    fn newline_uses_char_before_it() {
        let text = "foo\nbar";
        assert_eq!(word_range_at(text, 3), 0..3);
        assert_eq!(word_range_at("\n\n", 2), 2..2);
    }

    #[test]
    fn selects_whole_url() {
        let text = "go https://example.com/path?q=1&r=2#frag now";
        assert_eq!(
            picked(text, "path"),
            "https://example.com/path?q=1&r=2#frag"
        );
        assert_eq!(
            picked(text, "https"),
            "https://example.com/path?q=1&r=2#frag"
        );
    }

    #[test]
    fn url_trims_trailing_punctuation() {
        assert_eq!(picked("see https://x.com/a.", "x.com"), "https://x.com/a");
        assert_eq!(
            picked("see https://x.com/a, ok", "x.com"),
            "https://x.com/a"
        );
    }

    #[test]
    fn url_in_parens_drops_unbalanced_closer() {
        assert_eq!(picked("(see https://x.com/a)", "x.com"), "https://x.com/a");
        assert_eq!(picked("(https://x.com/a)", "x.com"), "https://x.com/a");
    }

    #[test]
    fn url_keeps_balanced_parens() {
        assert_eq!(
            picked("(see https://x.com/a_(b))", "x.com"),
            "https://x.com/a_(b)"
        );
    }

    #[test]
    fn trailing_punctuation_is_not_part_of_url() {
        let text = "https://x.com.";
        assert_eq!(
            word_range_at(text, text.len() - 1),
            text.len() - 1..text.len()
        );
    }

    #[test]
    fn non_url_colon_selects_word() {
        assert_eq!(picked("foo:bar", "oo"), "foo");
    }
}

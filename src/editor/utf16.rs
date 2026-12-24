use std::ops::Range;

/// UTF-8 byte offset in `text` for a UTF-16 code-unit `offset` (the platform IME's unit).
pub fn offset_from(text: &str, offset: usize) -> usize {
    let mut utf8_offset = 0;
    let mut utf16_count = 0;
    for ch in text.chars() {
        if utf16_count >= offset {
            break;
        }
        utf16_count += ch.len_utf16();
        utf8_offset += ch.len_utf8();
    }
    utf8_offset
}

/// UTF-16 code-unit offset in `text` for a UTF-8 byte `offset`.
pub fn offset_to(text: &str, offset: usize) -> usize {
    let mut utf16_offset = 0;
    let mut utf8_count = 0;
    for ch in text.chars() {
        if utf8_count >= offset {
            break;
        }
        utf8_count += ch.len_utf8();
        utf16_offset += ch.len_utf16();
    }
    utf16_offset
}

pub fn range_to(text: &str, range: &Range<usize>) -> Range<usize> {
    offset_to(text, range.start)..offset_to(text, range.end)
}

pub fn range_from(text: &str, range: &Range<usize>) -> Range<usize> {
    offset_from(text, range.start)..offset_from(text, range.end)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offsets_convert_between_utf8_and_utf16() {
        let text = "a😀b";
        assert_eq!(offset_to(text, 5), 3);
        assert_eq!(offset_from(text, 3), 5);
        assert_eq!(range_to(text, &(1..5)), 1..3);
        assert_eq!(range_from(text, &(1..3)), 1..5);
    }
}

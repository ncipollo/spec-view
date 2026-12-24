use gpui::{FontStyle, FontWeight, StrikethroughStyle, TextRun, UnderlineStyle, px, rgb};

use crate::markdown::SpanStyle;

pub const BACKGROUND: u32 = 0x1e1e1e;
pub const TEXT: u32 = 0xeeeeee;
pub const ERROR: u32 = 0xff6b6b;
pub const ACCENT: u32 = 0x3a6ea5;
pub const ACCENT_HOVER: u32 = 0x4a80bb;
pub const BORDER: u32 = 0x555555;
pub const EDITOR_BACKGROUND: u32 = 0x252526;
pub const MENU_BACKGROUND: u32 = 0x2d2d2d;
pub const DISABLED: u32 = 0x777777;
pub const CURSOR: u32 = 0x6cb6ff;
/// RGBA, unlike the other colors.
pub const SELECTION: u32 = 0x3a6ea580;

const MARKER: u32 = 0x7f848e;
const HEADING: u32 = 0x6cb6ff;
const CODE: u32 = 0xe5a97b;
const LINK: u32 = 0x7ec8a9;
const QUOTE: u32 = 0xa9b1bd;

/// `base` restyled for a markdown span of `len` bytes.
pub fn styled_run(base: &TextRun, style: SpanStyle, len: usize) -> TextRun {
    let mut run = TextRun {
        len,
        ..base.clone()
    };
    if let Some(color) = span_color(style) {
        run.color = rgb(color).into();
    }
    if style.heading || style.strong {
        run.font.weight = FontWeight::BOLD;
    }
    if style.emphasis {
        run.font.style = FontStyle::Italic;
    }
    if style.strikethrough {
        run.strikethrough = Some(StrikethroughStyle {
            thickness: px(1.),
            color: Some(run.color),
        });
    }
    if style.link && !style.marker {
        run.underline = Some(UnderlineStyle {
            thickness: px(1.),
            color: Some(run.color),
            wavy: false,
        });
    }
    run
}

fn span_color(style: SpanStyle) -> Option<u32> {
    [
        (style.marker, MARKER),
        (style.code, CODE),
        (style.link, LINK),
        (style.heading, HEADING),
        (style.quote, QUOTE),
    ]
    .into_iter()
    .find_map(|(applies, color)| applies.then_some(color))
}

use gpui::{Pixels, px};

/// The scroll offset (≤ 0) that reveals the row at `row_top`, or `None` if it is already visible.
///
/// `current` is the present offset, `viewport` the visible height and `content` the full content
/// height; the result is clamped to `[-(content - viewport), 0]`.
pub fn offset_to_reveal(
    current: Pixels,
    row_top: Pixels,
    row_height: Pixels,
    viewport: Pixels,
    content: Pixels,
) -> Option<Pixels> {
    if viewport <= Pixels::ZERO {
        return None;
    }
    let min_offset = -(content - viewport).max(Pixels::ZERO);
    let visible_top = -current;
    let visible_bottom = visible_top + viewport;
    let wanted = if row_top < visible_top {
        -row_top
    } else if row_top + row_height > visible_bottom {
        viewport - (row_top + row_height)
    } else {
        return None;
    };
    let clamped = wanted.clamp(min_offset, px(0.));
    (clamped != current).then_some(clamped)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROW: Pixels = px(20.);
    const VIEWPORT: Pixels = px(100.);
    const CONTENT: Pixels = px(400.);

    fn reveal(current: f32, row: usize) -> Option<Pixels> {
        offset_to_reveal(px(current), ROW * row as f32, ROW, VIEWPORT, CONTENT)
    }

    #[test]
    fn visible_row_needs_no_scroll() {
        assert_eq!(reveal(0., 2), None);
    }

    #[test]
    fn rows_at_the_edges_are_visible() {
        assert_eq!(reveal(0., 0), None);
        assert_eq!(reveal(0., 4), None);
    }

    #[test]
    fn row_below_aligns_its_bottom_with_the_viewport() {
        assert_eq!(reveal(0., 10), Some(px(-120.)));
    }

    #[test]
    fn row_above_aligns_its_top_with_the_viewport() {
        assert_eq!(reveal(-200., 3), Some(px(-60.)));
    }

    #[test]
    fn offset_is_clamped_to_the_content_end() {
        let result = offset_to_reveal(px(0.), px(390.), px(20.), VIEWPORT, CONTENT);
        assert_eq!(result, Some(px(-300.)));
    }

    #[test]
    fn short_content_never_scrolls() {
        let result = offset_to_reveal(px(0.), px(0.), ROW, VIEWPORT, px(60.));
        assert_eq!(result, None);
    }

    #[test]
    fn stale_offset_with_short_content_resets_to_zero() {
        let result = offset_to_reveal(px(-50.), px(0.), ROW, VIEWPORT, px(60.));
        assert_eq!(result, Some(px(0.)));
    }

    #[test]
    fn empty_viewport_is_ignored() {
        assert_eq!(
            offset_to_reveal(px(0.), px(500.), ROW, px(0.), CONTENT),
            None
        );
    }
}

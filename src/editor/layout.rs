use std::ops::Range;

use gpui::{Pixels, Point, WrappedLine, point};

/// The wrapped lines of a [`SpecEditor`](super::SpecEditor) as last laid out, measured in visual rows.
#[derive(Default)]
pub struct TextLayout {
    pub lines: Vec<LaidOutLine>,
    pub line_height: Pixels,
}

/// One `\n`-separated line, wrapped into one or more visual rows.
pub struct LaidOutLine {
    /// Byte offset of the line within the content.
    pub start: usize,
    /// Number of visual rows in the lines before this one.
    pub first_row: usize,
    pub line: WrappedLine,
}

impl LaidOutLine {
    pub fn new(start: usize, first_row: usize, line: WrappedLine) -> Self {
        Self {
            start,
            first_row,
            line,
        }
    }

    /// Byte ranges (relative to the line) of each visual row.
    pub fn row_ranges(&self) -> Vec<Range<usize>> {
        row_ranges(&self.row_starts(), self.line.len())
    }

    pub fn row_count(&self) -> usize {
        self.line.wrap_boundaries().len() + 1
    }

    /// Horizontal distance from the start of the visual row `row_ix` to `index` (line-relative).
    pub fn x_in_row(&self, row_ix: usize, index: usize) -> Pixels {
        let starts = self.row_starts();
        let layout = &self.line.unwrapped_layout;
        layout.x_for_index(index) - layout.x_for_index(starts[row_ix])
    }

    fn row_starts(&self) -> Vec<usize> {
        let layout = &self.line.unwrapped_layout;
        std::iter::once(0)
            .chain(
                self.line
                    .wrap_boundaries()
                    .iter()
                    .map(|boundary| layout.runs[boundary.run_ix].glyphs[boundary.glyph_ix].index),
            )
            .collect()
    }
}

impl TextLayout {
    pub fn row_count(&self) -> usize {
        self.lines
            .last()
            .map_or(1, |last| last.first_row + last.row_count())
    }

    /// The visual row containing `offset` and its x position within that row. An offset on a wrap
    /// boundary belongs to the row that starts there.
    pub fn visual_row_of(&self, offset: usize) -> Option<(usize, Pixels)> {
        let line = self.lines.iter().rfind(|line| line.start <= offset)?;
        let relative = (offset - line.start).min(line.line.len());
        let ranges = line.row_ranges();
        let row_ix = row_index(&ranges, relative);
        Some((line.first_row + row_ix, line.x_in_row(row_ix, relative)))
    }

    /// Position of `offset` relative to the layout's origin.
    pub fn position_for_offset(&self, offset: usize) -> Option<Point<Pixels>> {
        let (row, x) = self.visual_row_of(offset)?;
        Some(point(x, self.line_height * row as f32))
    }

    /// The byte offset nearest to `x` on the visual row `row` (clamped to the last row).
    pub fn offset_at_row_x(&self, row: usize, x: Pixels) -> usize {
        let row = row.min(self.row_count() - 1);
        let Some(line) = self.lines.iter().rfind(|line| line.first_row <= row) else {
            return 0;
        };
        let local = point(x, self.line_height * (row - line.first_row) as f32);
        let index = line
            .line
            .closest_index_for_position(local, self.line_height)
            .unwrap_or_else(|index| index);
        line.start + index
    }

    /// The byte offset nearest to `position`, relative to the layout's origin.
    pub fn offset_for_position(&self, position: Point<Pixels>) -> usize {
        if self.line_height <= Pixels::ZERO {
            return 0;
        }
        let row = (position.y / self.line_height).floor().max(0.) as usize;
        self.offset_at_row_x(row, position.x)
    }
}

/// Row ranges for a line of `len` bytes whose rows start at `starts`.
fn row_ranges(starts: &[usize], len: usize) -> Vec<Range<usize>> {
    starts
        .iter()
        .enumerate()
        .map(|(ix, start)| *start..starts.get(ix + 1).copied().unwrap_or(len))
        .collect()
}

/// Index of the row containing `offset`; a boundary offset belongs to the row starting there.
fn row_index(ranges: &[Range<usize>], offset: usize) -> usize {
    ranges
        .iter()
        .rposition(|range| range.start <= offset)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn row_ranges_without_wrapping_is_one_row() {
        assert_eq!(row_ranges(&[0], 5), vec![0..5]);
        assert_eq!(row_ranges(&[0], 0), vec![0..0]);
    }

    #[test]
    fn row_ranges_split_at_boundaries() {
        assert_eq!(row_ranges(&[0, 4, 9], 12), vec![0..4, 4..9, 9..12]);
    }

    #[test]
    fn boundary_offset_belongs_to_next_row() {
        let ranges = row_ranges(&[0, 4, 9], 12);
        assert_eq!(row_index(&ranges, 0), 0);
        assert_eq!(row_index(&ranges, 3), 0);
        assert_eq!(row_index(&ranges, 4), 1);
        assert_eq!(row_index(&ranges, 12), 2);
    }
}

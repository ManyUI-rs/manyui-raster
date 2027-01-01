//! Text areas (MUI-059, stage 1): the label, then a box of whole rows as
//! wide as the column, holding the value wrapped at the box's width at
//! UAX #14 opportunities and grapheme clusters (TA-52), each logical line
//! shaped whole as one field, so that its rows keep its direction;
//! scrolled inside the box to keep the caret's row in view with one row of
//! margin where the box is more than three rows high (TA-62); while the
//! area has the focus, the caret and the focus ring, as a text entry's
//! (MUI-048 §5); the error under the box.
//!
//! The box's height is the renderer's (TA-61, TA-63): the height left in
//! its region, or in the body, once every other widget there has its own,
//! shared between the areas there in whole rows, at least three rows (or
//! `max_lines` when fewer) and at most `max_lines`; see
//! [`super::share_heights`]. On a full-view document (MUI-072) each area
//! takes every row of its value and is never scrolled, or the frame is
//! refused (TA-64).
//!
//! Only the lines that changed since the previous frame are shaped again
//! (TA-54, [`crate::text::TextEngine::area`]), and only the rows in view
//! are drawn. Marks and a selection are not drawn in stage 1: an area that
//! holds either is refused, never drawn without them (TA-59).
//!
//! In a right-to-left document, the label and the error end at the
//! column's right edge, and a logical line whose own direction is right to
//! left starts its rows at the box's right edge.

use manyui_core::Widget;

use super::{text_error, Builder, Op, PlanCaret, PlanTarget};
use crate::controller::{AreaMoves, EntryHit, EntryScroll, HitRow, Target};
use crate::font::Weight;
use crate::style::MARK_CONTRAST;
use crate::text::{AreaText, Row};
use crate::DrawError;

/// The fewest rows an area gets, or `max_lines` when that is fewer
/// (TA-61).
pub(crate) const MIN_ROWS: usize = 3;

/// What a frame laid out of one text area, for sharing the height left
/// (TA-61): the scrolling area it is in, as [`PlanTarget::pane`], the
/// fewest and most rows it takes, and the rows it was given.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct AreaDrawn {
    pub id: String,
    pub pane: usize,
    pub min: usize,
    pub cap: usize,
    pub height: usize,
}

/// Why a text area cannot be drawn in stage 1 (TA-59): it holds marks, or
/// its anchor is not its caret (a selection), which this renderer does not
/// draw yet. CR-02's explicit error: [`DrawError::Unsupported`], before
/// any pixel changes. The core refuses a selection itself until stage 2;
/// this guard keeps the renderer from drawing one without it should the
/// core accept it first.
pub(crate) fn refusal(widget: &Widget) -> Option<DrawError> {
    match widget {
        Widget::TextArea {
            caret,
            anchor,
            marks,
            ..
        } if !marks.is_empty() || anchor != caret => Some(DrawError::Unsupported),
        _ => None,
    }
}

/// The scroll position that keeps the caret's row in view (TA-62): the
/// one given, unless the caret's row would leave the view, with one row of
/// margin where the area is more than three rows high; never past the
/// last row.
pub(crate) fn scroll(previous: usize, rows: usize, height: usize, caret_row: usize) -> usize {
    let height = height.max(1);
    let margin = usize::from(height > MIN_ROWS);
    let mut scroll = previous;
    if caret_row < scroll + margin {
        scroll = caret_row.saturating_sub(margin);
    }
    if caret_row + margin >= scroll + height {
        scroll = caret_row + margin + 1 - height;
    }
    scroll.min(rows.saturating_sub(height))
}

/// The heights of `areas` once `extra` rows are shared among them (TA-61):
/// equal shares in whole rows, an area capped keeping its cap and leaving
/// what it does not take to the others, the odd rows one each to the areas
/// in document order, the first first.
pub(crate) fn share(areas: &[&AreaDrawn], mut extra: usize) -> Vec<usize> {
    let mut heights: Vec<usize> = areas.iter().map(|area| area.min).collect();
    loop {
        let open: Vec<usize> = (0..areas.len())
            .filter(|&index| heights[index] < areas[index].cap)
            .collect();
        if extra == 0 || open.is_empty() {
            break;
        }
        let each = extra / open.len();
        if each == 0 {
            for &index in open.iter().take(extra) {
                heights[index] += 1;
            }
            break;
        }
        for &index in &open {
            let add = each.min(areas[index].cap - heights[index]);
            heights[index] += add;
            extra -= add;
        }
    }
    heights
}

/// The rows of an area's value as one list: where each logical line's rows
/// start in it.
struct Rows<'t> {
    text: &'t AreaText,
    /// The first row of each logical line, and the count of rows last.
    firsts: Vec<usize>,
}

impl<'t> Rows<'t> {
    fn new(text: &'t AreaText) -> Self {
        let mut firsts = Vec::with_capacity(text.lines.len() + 1);
        let mut count = 0;
        for (_, wrapped) in &text.lines {
            firsts.push(count);
            count += wrapped.rows.len();
        }
        firsts.push(count);
        Self { text, firsts }
    }

    fn len(&self) -> usize {
        self.firsts.last().copied().unwrap_or(0)
    }

    /// Row `index`: the line's start in the value, whether the line is
    /// right to left, and the row.
    fn get(&self, index: usize) -> (u32, bool, &'t Row) {
        let line = self.firsts.partition_point(|&first| first <= index) - 1;
        let (start, wrapped) = &self.text.lines[line];
        (
            *start,
            wrapped.rtl,
            &wrapped.rows[index - self.firsts[line]],
        )
    }

    /// The row that holds `caret`: the last that starts at or before it, so
    /// that a caret where a row wraps is on the next row's start.
    fn of(&self, caret: u32) -> usize {
        let lines = &self.text.lines;
        let line = lines
            .partition_point(|(start, _)| *start <= caret)
            .saturating_sub(1);
        let Some((start, wrapped)) = lines.get(line) else {
            return 0;
        };
        let at = caret.saturating_sub(*start);
        let row = wrapped
            .rows
            .partition_point(|row| row.start <= at)
            .saturating_sub(1);
        self.firsts[line] + row
    }
}

impl Builder<'_, '_> {
    /// A text area: its label, its box and its error. A disabled area is
    /// drawn muted and marked unavailable, and is no target.
    pub(super) fn text_area(&mut self, widget: &Widget) -> Result<(), DrawError> {
        if let Some(refused) = refusal(widget) {
            return Err(refused);
        }
        let Widget::TextArea {
            id,
            label,
            value,
            caret,
            max_lines,
            enabled,
            error,
            ..
        } = widget
        else {
            return Ok(());
        };
        let (m, s) = (self.m, self.s);
        let literal = self.literal(widget);
        let label = self.field(label, literal)?;
        let label = if *enabled {
            label.into_owned()
        } else {
            format!("{label} [{}]", self.labels.unavailable)
        };
        let colour = if *enabled { s.text } else { s.muted };
        let top = self.y;
        let mark = self.mark();
        let lines = self.lines(Weight::Regular, m.body, &label, self.w)?;
        self.y += self.emit(lines, self.x, self.y, Weight::Regular, m.body, colour);
        self.mirror_since(mark);

        let (x, y, w) = (self.x, self.y, self.w);
        let room = (w - 2 * m.unit).max(1);
        let text = self
            .engine
            .area(id, (Weight::Regular, m.body), value, literal, room as f32)
            .map_err(text_error)?;
        let rows = Rows::new(&text);
        let count = rows.len();
        let line = m.body_line.height;
        let base = MIN_ROWS.min((*max_lines).max(1) as usize);
        let whole = self.document.requires_full_view();
        let (min, cap) = if whole {
            (count.max(base), usize::MAX)
        } else {
            (base, ((*max_lines).max(1) as usize).max(base))
        };
        let height = self
            .area_heights
            .iter()
            .find(|(area, _)| area == id)
            .map_or(min, |(_, height)| (*height).clamp(min, cap));
        let at_caret = rows.of(*caret);
        let previous = self
            .scrolls
            .iter()
            .find(|entry| entry.id == *id)
            .map_or(0, |entry| entry.scroll.max(0) as usize);
        let offset = if whole {
            0
        } else {
            scroll(previous, count, height, at_caret)
        };
        self.areas.push(AreaDrawn {
            id: id.clone(),
            pane: self.pane,
            min,
            cap,
            height,
        });
        self.entry_scrolls.push(EntryScroll {
            id: id.clone(),
            scroll: offset as i32,
            caret: *caret,
            rows: height,
        });

        let h = height as i32 * line + m.unit;
        let invalid = error.is_some();
        let b = if invalid { 2 * m.border } else { m.border };
        let edge = if invalid && s.error.contrast(s.background) >= MARK_CONTRAST {
            s.error
        } else {
            s.muted
        };
        let focused = *enabled && self.entry_focus.as_deref() == Some(id.as_str());
        if focused {
            // The focus never rests on the caret alone.
            self.focus_ring(x, y, w, h);
            self.focus = Some((top - 2 * m.ring, y + h + 2 * m.ring));
        }
        self.ops.push(Op::RoundRect {
            x,
            y,
            w,
            h,
            radius: m.radius,
            colour: edge,
        });
        self.ops.push(Op::RoundRect {
            x: x + b,
            y: y + b,
            w: w - 2 * b,
            h: h - 2 * b,
            radius: (m.radius - b as f32).max(0.0),
            colour: s.background,
        });
        // Where row `index` of the value starts on the canvas: at the box's
        // right edge for a right-to-left line of a right-to-left document.
        let rtl = self.rtl;
        let left_of = |row: &Row, line_rtl: bool| {
            if rtl && line_rtl {
                x + w - m.unit - row.line.width.ceil() as i32
            } else {
                x + m.unit
            }
        };
        let row_top = |index: usize| y + m.unit / 2 + (index - offset) as i32 * line;
        let mut hits = Vec::new();
        let mut caret_at = None;
        for index in offset..count.min(offset + height) {
            let (start, line_rtl, row) = rows.get(index);
            let text_x = left_of(row, line_rtl);
            let top = row_top(index);
            self.ops.push(Op::ClipX {
                x0: x + m.unit,
                x1: x + w - m.unit,
                op: Box::new(Op::Text {
                    x: text_x,
                    baseline: top + m.body_line.ascent,
                    line: row.line.clone(),
                    weight: Weight::Regular,
                    size: m.body,
                    colour,
                }),
            });
            let carets: Vec<(u32, i32)> = row
                .carets
                .iter()
                .map(|(at, pen)| (start + at, text_x + pen.round() as i32))
                .collect();
            if index == at_caret {
                caret_at = carets
                    .iter()
                    .find(|(at, _)| at == caret)
                    .or(carets.first())
                    .map(|(_, x)| (*x, top));
            }
            hits.push(HitRow {
                top,
                bottom: top + line,
                carets,
            });
        }
        if focused {
            if let Some((caret_x, top)) = caret_at {
                // A bar in the text colour, as a text entry's: it does not
                // blink, and is centred on the cluster boundary.
                let caret_w = m.ring;
                let caret_h = line * 4 / 5;
                let left = (caret_x - caret_w / 2).min(x + w - b - caret_w).max(x + b);
                let bar = (left, top + (line - caret_h) / 2, caret_w, caret_h);
                self.ops.push(Op::Rect {
                    x: bar.0,
                    y: bar.1,
                    w: bar.2,
                    h: bar.3,
                    colour: s.text,
                });
                let inside = (x + b, y + b, w - 2 * b, h - 2 * b);
                self.caret = PlanCaret::clipped(bar, inside, true, self.pane);
            }
            self.area_moves = Some(self.moves(&rows, *caret, at_caret, height, left_of, id));
        }
        let index = self.entry_ids.iter().position(|known| known == id);
        if let Some(entry) = index.filter(|_| *enabled) {
            self.targets.push(PlanTarget {
                target: Target::Entry {
                    entry,
                    caret: *caret,
                },
                id: id.clone(),
                widget: String::new(),
                rect: (x, y, w, h),
                content: true,
                pane: self.pane,
            });
            self.entry_hits.push(EntryHit {
                entry,
                carets: Vec::new(),
                rows: hits,
                pane: self.pane,
            });
        }
        self.y += h;
        if let Some(error) = error {
            let error = self.field(error, literal)?;
            self.entry_error(&error)?;
        }
        self.y += m.unit;
        Ok(())
    }

    /// The caret moves of the focused area as this frame lays it out
    /// (TA-21): Up and Down to the rows beside the caret's, at the stop
    /// nearest the goal column (the one Up and Down keep, else the
    /// caret's); Page Up and Page Down by the area's height in rows; Home
    /// and End to the ends of its row, End before the last cluster of a row
    /// that wraps, whose end is the next row's start. Up on the first row
    /// goes to the value's start, Down on the last to its end. A move that
    /// would not move the caret is `None`.
    fn moves(
        &self,
        rows: &Rows<'_>,
        caret: u32,
        at_caret: usize,
        height: usize,
        left_of: impl Fn(&Row, bool) -> i32,
        id: &str,
    ) -> AreaMoves {
        let stops = |index: usize| -> Vec<(u32, i32)> {
            let (start, line_rtl, row) = rows.get(index);
            let left = left_of(row, line_rtl);
            row.carets
                .iter()
                .map(|(at, pen)| (start + at, left + pen.round() as i32))
                .collect()
        };
        let own = stops(at_caret);
        let column = own
            .iter()
            .find(|(at, _)| *at == caret)
            .or(own.first())
            .map_or(0, |(_, x)| *x);
        let goal = self.area_goal.unwrap_or(column);
        let nearest = |index: usize| {
            stops(index)
                .into_iter()
                .min_by_key(|(_, x)| (x - goal).abs())
                .map_or(0, |(at, _)| at)
        };
        let last = rows.len().saturating_sub(1);
        let end_of_value = rows
            .text
            .lines
            .last()
            .map_or(0, |(start, wrapped)| start + wrapped.chars);
        let page = height.max(1);
        let up = if at_caret > 0 {
            nearest(at_caret - 1)
        } else {
            0
        };
        let down = if at_caret < last {
            nearest(at_caret + 1)
        } else {
            end_of_value
        };
        let page_up = if at_caret > 0 {
            nearest(at_caret.saturating_sub(page))
        } else {
            0
        };
        let page_down = if at_caret < last {
            nearest((at_caret + page).min(last))
        } else {
            end_of_value
        };
        let (start, _, row) = rows.get(at_caret);
        let home = start + row.start;
        let end = own.last().map_or(start + row.end, |(at, _)| *at);
        let moved = |target: u32| (target != caret).then_some(target);
        AreaMoves {
            id: id.to_owned(),
            revision: self.document.revision(),
            up: moved(up),
            down: moved(down),
            page_up: moved(page_up),
            page_down: moved(page_down),
            home: moved(home),
            end: moved(end),
            goal,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drawn(min: usize, cap: usize) -> AreaDrawn {
        AreaDrawn {
            id: String::new(),
            pane: 0,
            min,
            cap,
            height: min,
        }
    }

    #[test]
    fn the_scroll_keeps_the_caret_row_in_view_with_a_margin() {
        // Three rows high: no margin.
        assert_eq!(scroll(0, 10, 3, 2), 0);
        assert_eq!(scroll(0, 10, 3, 3), 1);
        assert_eq!(scroll(5, 10, 3, 5), 5);
        assert_eq!(scroll(5, 10, 3, 4), 4);
        // Five rows: one row of margin on the side the caret moves to.
        assert_eq!(scroll(0, 10, 5, 3), 0);
        assert_eq!(scroll(0, 10, 5, 4), 1);
        assert_eq!(scroll(4, 10, 5, 4), 3);
        // Never past the last row, and kept while the caret is in view.
        assert_eq!(scroll(0, 10, 5, 9), 5);
        assert_eq!(scroll(8, 4, 5, 0), 0);
        assert_eq!(scroll(2, 10, 5, 4), 2);
    }

    #[test]
    fn the_rows_left_are_shared_equally_the_odd_ones_first() {
        let (a, b) = (drawn(3, 100), drawn(3, 100));
        assert_eq!(share(&[&a, &b], 5), vec![6, 5]);
        assert_eq!(share(&[&a, &b], 4), vec![5, 5]);
        // A capped area keeps its cap; the other takes what it leaves.
        let capped = drawn(3, 4);
        assert_eq!(share(&[&capped, &b], 9), vec![4, 11]);
        // Full view: the minimums are the whole values; only what is left
        // is shared (TA-64: 20 rows, areas of 15 and 3 rows).
        let (long, short) = (drawn(15, usize::MAX), drawn(3, usize::MAX));
        assert_eq!(share(&[&long, &short], 2), vec![16, 4]);
    }

    #[test]
    fn marks_and_a_selection_are_refused() {
        let area = |anchor: u32, marks: Vec<manyui_core::TextMark>| Widget::TextArea {
            id: "body".into(),
            label: "Message".into(),
            value: "Helo world".into(),
            caret: 2,
            anchor,
            max_length: 100,
            max_lines: 10,
            enabled: true,
            error: None,
            marks,
        };
        assert_eq!(refusal(&area(2, Vec::new())), None);
        assert_eq!(refusal(&area(5, Vec::new())), Some(DrawError::Unsupported));
        let mark = manyui_core::TextMark {
            start: 0,
            end: 4,
            kind: manyui_core::MarkKind::Spelling,
            note: None,
        };
        assert_eq!(refusal(&area(2, vec![mark])), Some(DrawError::Unsupported));
    }
}

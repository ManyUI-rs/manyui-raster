//! Text entries (MUI-048): the label, then a one-line box as wide as the
//! column holding the value, scrolled by a pinned rule to keep the caret in
//! view; while the entry has the focus, the caret and the focus ring; the
//! error under the box. In a column narrower than [`MIN_EMS`] body ems, the
//! text form instead, and the frame is never refused for the width. The
//! value is drawn from the document only: the renderer keeps none.
//!
//! In a right-to-left document (UT-20), the label, the text form and the
//! error end at the column's right edge, and a value whose own direction
//! is right to left (its first strong character, else the screen's)
//! starts at the box's right edge: the pinned rule then scrolls it from
//! there, as measured from the value's right end. A left-to-right value
//! keeps its start on the left, and a left-to-right document draws as
//! before.

use manyui_core::{text_entry_text, Widget};

use super::{text_error, Builder, Op, PlanCaret, PlanTarget};
use crate::controller::{EntryHit, EntryScroll, Target};
use crate::font::Weight;
use crate::style::{MARK_CONTRAST, TEXT_CONTRAST};
use crate::DrawError;

/// The narrowest column a box is drawn in, in body ems.
pub(crate) const MIN_EMS: i32 = 12;

/// What the scroll of a box depends on, in pixels.
#[derive(Clone, Copy, Debug)]
pub(crate) struct View {
    /// The value's width.
    pub width: i32,
    /// The room for the value inside the box.
    pub room: i32,
    /// The caret, in scalar values.
    pub caret: u32,
    /// The caret's x in the value.
    pub caret_x: i32,
    /// Kept beside the caret on the side it moves towards: one body em.
    pub margin: i32,
}

/// The pinned scroll rule (MUI-048), so that every renderer and golden
/// agrees. A value that fits is never scrolled. Otherwise the box scrolls
/// as little as it can to keep the caret in view, with `margin` on the side
/// the caret moved towards since `previous` (that frame's scroll and
/// caret): so Home shows the value's start and End its end. Without a
/// previous frame, the caret is kept in view with the margin on its right.
pub(crate) fn scroll(view: View, previous: Option<(i32, u32)>) -> i32 {
    let View {
        width,
        room,
        caret,
        caret_x: x,
        margin,
    } = view;
    let max = (width - room).max(0);
    if max == 0 {
        return 0;
    }
    let scroll = match previous {
        // Towards the start: the margin on the caret's left.
        Some((scroll, before)) if caret < before => scroll.min(x - margin).max(x - room),
        // Towards the end: the margin on its right.
        Some((scroll, before)) if caret > before => scroll.max(x + margin - room).min(x),
        // Still: only as far as keeps it in view.
        Some((scroll, _)) => scroll.max(x - room).min(x),
        None => x + margin - room,
    };
    scroll.clamp(0, max)
}

impl Builder<'_, '_> {
    /// A text entry: its label and box, or its text form in a narrow
    /// column, then its error. A disabled entry is drawn muted and marked
    /// unavailable, and is no target.
    pub(super) fn text_entry(&mut self, widget: &Widget) -> Result<(), DrawError> {
        let Widget::TextEntry {
            id,
            label,
            value,
            caret,
            enabled,
            error,
            ..
        } = widget
        else {
            return Ok(());
        };
        let (m, s) = (self.m, self.s);
        // The label, the value and the error are fields of their own
        // (MUI-057).
        let literal = self.literal(widget);
        let label = self.field(label, literal)?;
        let label = if *enabled {
            label.into_owned()
        } else {
            format!("{label} [{}]", self.labels.unavailable)
        };
        if self.w < MIN_EMS * i32::from(m.body) {
            // The text form, as an instrument falls back to its text.
            let shown = self.field_line(value, literal)?;
            let text = text_entry_text(self.labels.separator, &label, &shown);
            let colour = if *enabled { s.text } else { s.muted };
            let mark = self.mark();
            let lines = self.lines(Weight::Regular, m.body, &text, self.w)?;
            self.y += self.emit(lines, self.x, self.y, Weight::Regular, m.body, colour);
            self.mirror_since(mark);
        } else {
            let state = (*enabled, error.is_some());
            self.entry_box(id, (label.as_str(), value.as_str(), *caret), state, literal)?;
        }
        if let Some(error) = error {
            let error = self.field(error, literal)?;
            self.entry_error(&error)?;
        }
        self.y += m.unit;
        Ok(())
    }

    /// The label, then the box holding the value, scrolled; the caret and
    /// the focus ring while the entry has the focus. A box in error has a
    /// thicker border, in the error colour where it stands out as a mark,
    /// so that sighted people find the field the message is about.
    fn entry_box(
        &mut self,
        id: &str,
        (label, value, caret): (&str, &str, u32),
        (enabled, invalid): (bool, bool),
        literal: bool,
    ) -> Result<(), DrawError> {
        let (m, s) = (self.m, self.s);
        let colour = if enabled { s.text } else { s.muted };
        let top = self.y;
        let mark = self.mark();
        let lines = self.lines(Weight::Regular, m.body, label, self.w)?;
        self.y += self.emit(lines, self.x, self.y, Weight::Regular, m.body, colour);
        self.mirror_since(mark);
        let run = self
            .engine
            .run(Weight::Regular, m.body, value, literal)
            .map_err(text_error)?;
        let line = m.body_line.height;
        let h = line + m.unit;
        let (x, y, w) = (self.x, self.y, self.w);
        let b = if invalid { 2 * m.border } else { m.border };
        let edge = if invalid && s.error.contrast(s.background) >= MARK_CONTRAST {
            s.error
        } else {
            s.muted
        };
        let focused = enabled && self.entry_focus.as_deref() == Some(id);
        if focused {
            // The focus never rests on the caret alone.
            self.focus_ring(x, y, w, h);
            if !self.in_footer {
                self.focus = Some((top - 2 * m.ring, y + h + 2 * m.ring));
            }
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
        let caret_x = run
            .carets
            .iter()
            .find(|(at, _)| *at == caret)
            .map_or(0.0, |(_, pen)| *pen)
            .round() as i32;
        let previous = self
            .scrolls
            .iter()
            .find(|entry| entry.id == id)
            .map(|entry| (entry.scroll, entry.caret));
        // From the right edge: the scroll is measured from the value's
        // right end, and kept so in the next frame's `previous`.
        let mirrored = self.rtl && run.rtl;
        let width = run.line.width.ceil() as i32;
        let view = View {
            width,
            room: w - 2 * m.unit,
            caret,
            caret_x: if mirrored { width - caret_x } else { caret_x },
            margin: i32::from(m.body),
        };
        let offset = scroll(view, previous);
        self.entry_scrolls.push(EntryScroll {
            id: id.to_owned(),
            scroll: offset,
            caret,
            rows: 0,
        });
        let text_x = if mirrored {
            x + w - m.unit + offset - width
        } else {
            x + m.unit - offset
        };
        let carets: Vec<(u32, i32)> = run
            .carets
            .iter()
            .map(|(at, pen)| (*at, text_x + pen.round() as i32))
            .collect();
        // Clipped at the padded content, so that a scrolled value keeps the
        // same padding on both sides.
        self.ops.push(Op::ClipX {
            x0: x + m.unit,
            x1: x + w - m.unit,
            op: Box::new(Op::Text {
                x: text_x,
                baseline: y + (h - line) / 2 + m.body_line.ascent,
                line: run.line,
                weight: Weight::Regular,
                size: m.body,
                colour,
            }),
        });
        if focused {
            // A bar in the text colour, which keeps at least 4.5:1 against
            // the box's fill; it does not blink.
            let caret_w = m.ring;
            let caret_h = line * 4 / 5;
            // Centred on the cluster boundary, so that it touches neither
            // glyph beside it.
            let left = (text_x + caret_x - caret_w / 2)
                .min(x + w - b - caret_w)
                .max(x + b);
            let bar = (left, y + (h - caret_h) / 2, caret_w, caret_h);
            self.ops.push(Op::Rect {
                x: bar.0,
                y: bar.1,
                w: bar.2,
                h: bar.3,
                colour: s.text,
            });
            let inside = (x + b, y + b, w - 2 * b, h - 2 * b);
            self.caret = PlanCaret::clipped(bar, inside, !self.in_footer, self.pane);
        }
        let index = self.entry_ids.iter().position(|known| known.as_str() == id);
        if let Some(entry) = index.filter(|_| enabled) {
            self.targets.push(PlanTarget {
                target: Target::Entry { entry, caret },
                id: id.to_owned(),
                widget: String::new(),
                rect: (x, y, w, h),
                content: !self.in_footer,
                pane: self.pane,
            });
            self.entry_hits.push(EntryHit {
                entry,
                carets,
                rows: Vec::new(),
                pane: self.pane,
            });
        }
        self.y += h;
        Ok(())
    }

    /// The error under the box, with the warning prefix so that it does
    /// not rely on colour, in the error colour where it reads as text, else
    /// in the text colour.
    pub(super) fn entry_error(&mut self, error: &str) -> Result<(), DrawError> {
        let (m, s, labels) = (self.m, self.s, self.labels);
        let text = if labels.warning.is_empty() {
            error.to_owned()
        } else {
            format!("{}{}{error}", labels.warning, labels.separator)
        };
        let band = if self.in_footer {
            s.surface
        } else {
            s.background
        };
        let colour = if s.error.contrast(band) >= TEXT_CONTRAST {
            s.error
        } else {
            s.text
        };
        let lines = self.lines(Weight::Regular, m.body, &text, self.w)?;
        self.y += m.unit / 2;
        let mark = self.mark();
        self.y += self.emit(lines, self.x, self.y, Weight::Regular, m.body, colour);
        self.mirror_since(mark);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::controller::Zone;
    use crate::font::Fonts;
    use crate::layout::{Metrics, Scale};
    use crate::style::Scheme;
    use crate::text::TextEngine;
    use manyui_core::{Document, Labels};

    fn entry(value: &str) -> Widget {
        Widget::TextEntry {
            id: "host".into(),
            label: "Host name".into(),
            value: value.into(),
            caret: 4,
            max_length: 63,
            enabled: true,
            error: None,
        }
    }

    fn body() -> i32 {
        let engine = TextEngine::new(Fonts::noto_sans().unwrap());
        i32::from(Metrics::new(&engine, Scale::ONE).body)
    }

    /// The paint operations and targets of `widget` laid out alone in a
    /// column `w` pixels wide, focused or not.
    fn laid_out(widget: &Widget, w: i32, focused: bool) -> (Vec<Op>, Vec<PlanTarget>) {
        let mut engine = TextEngine::new(Fonts::noto_sans().unwrap());
        let m = Metrics::new(&engine, Scale::ONE);
        let root = widget.clone();
        let document = Document::new("s".into(), "T".into(), root).unwrap();
        let labels = Labels::english();
        let mut builder = Builder {
            engine: &mut engine,
            m,
            s: Scheme::light(),
            labels: &labels,
            x: 0,
            w,
            y: 0,
            ops: Vec::new(),
            selected: None,
            list_focused: false,
            choice_ids: Vec::new(),
            targets: Vec::new(),
            buttons: &[],
            slots: &[],
            focus: None,
            in_footer: false,
            document: &document,
            rtl: false,
            items: Vec::new(),
            zone: Zone::Entry(0),
            collection: 0,
            item_focus: None,
            cursor_moved: false,
            cursor_answers: false,
            cursor_row: None,
            row_height: None,
            tiles_h: 0,
            boxes: Vec::new(),
            drawings: Vec::new(),
            fallbacks: Vec::new(),
            entry_focus: focused.then(|| "host".to_owned()),
            entry_ids: vec!["host".into()],
            scrolls: &[],
            entry_scrolls: Vec::new(),
            entry_hits: Vec::new(),
            area_heights: Vec::new(),
            areas: Vec::new(),
            area_moves: None,
            caret: None,
            area_goal: None,
            pane: 0,
            cursor_pane: 0,
            marked: None,
            secrets: Vec::new(),
            named: Vec::new(),
            hidden: Vec::new(),
        };
        builder.widget(widget).unwrap();
        (builder.ops, builder.targets)
    }

    fn boxed(ops: &[Op]) -> bool {
        ops.iter().any(|op| matches!(op, Op::ClipX { .. }))
    }

    #[test]
    fn a_column_narrower_than_twelve_ems_draws_the_text_form() {
        let widget = entry("kmsconsole-01");
        let (ops, targets) = laid_out(&widget, MIN_EMS * body(), true);
        assert!(boxed(&ops));
        assert_eq!(targets.len(), 1);
        // One pixel narrower: the text form, no box and no target, and the
        // frame is not refused.
        let (ops, targets) = laid_out(&widget, MIN_EMS * body() - 1, true);
        assert!(!boxed(&ops));
        assert!(targets.is_empty());
        assert!(ops.iter().any(|op| matches!(op, Op::Text { .. })));
    }

    #[test]
    fn a_box_in_error_has_a_thicker_border_in_the_error_colour() {
        let error = Scheme::light().error;
        let edged = |ops: &[Op]| {
            ops.iter()
                .any(|op| matches!(op, Op::RoundRect { colour, .. } if *colour == error))
        };
        let mut widget = entry("kmsconsole_01");
        let (ops, _) = laid_out(&widget, 600, false);
        assert!(!edged(&ops));
        if let Widget::TextEntry { error, .. } = &mut widget {
            *error = Some("Letters, digits and hyphens only".into());
        }
        let (ops, _) = laid_out(&widget, 600, false);
        assert!(edged(&ops));
    }

    #[test]
    fn the_caret_is_a_bar_in_the_text_colour_only_while_focused() {
        let widget = entry("kmsconsole-01");
        let text = Scheme::light().text;
        let caret = |ops: &[Op]| {
            ops.iter()
                .filter(|op| matches!(op, Op::Rect { w: 2, colour, .. } if *colour == text))
                .count()
        };
        let (ops, _) = laid_out(&widget, 40 * body(), true);
        assert_eq!(caret(&ops), 1);
        let (ops, _) = laid_out(&widget, 40 * body(), false);
        assert_eq!(caret(&ops), 0);
    }

    /// A value 1000 pixels wide in a box with room for 300.
    fn view(caret: u32, caret_x: i32) -> View {
        View {
            width: 1000,
            room: 300,
            caret,
            caret_x,
            margin: 18,
        }
    }

    #[test]
    fn a_value_that_fits_is_never_scrolled() {
        let fits = View {
            width: 300,
            ..view(10, 300)
        };
        assert_eq!(scroll(fits, None), 0);
        assert_eq!(scroll(fits, Some((40, 0))), 0);
    }

    #[test]
    fn without_a_previous_frame_the_margin_is_on_the_right() {
        // The caret at the end: the end is shown.
        assert_eq!(scroll(view(100, 1000), None), 700);
        // At the start: the start.
        assert_eq!(scroll(view(0, 0), None), 0);
        // In the middle: in view, one em before the right edge.
        assert_eq!(scroll(view(50, 500), None), 218);
    }

    #[test]
    fn the_box_scrolls_as_little_as_it_can() {
        // Moving right inside the view: no scroll.
        assert_eq!(scroll(view(51, 400), Some((218, 50))), 218);
        // Past the right edge: the margin on the right.
        assert_eq!(scroll(view(60, 600), Some((218, 51))), 318);
        // Moving left inside the view: no scroll.
        assert_eq!(scroll(view(55, 500), Some((318, 60))), 318);
        // Past the left edge: the margin on the left.
        assert_eq!(scroll(view(30, 320), Some((318, 55))), 302);
        // The value shrinks under a still caret: no further than its end.
        let shorter = View {
            width: 500,
            ..view(30, 320)
        };
        assert_eq!(scroll(shorter, Some((302, 30))), 200);
    }

    #[test]
    fn home_shows_the_start_and_end_the_end() {
        assert_eq!(scroll(view(0, 0), Some((302, 30))), 0);
        assert_eq!(scroll(view(100, 1000), Some((0, 0))), 700);
    }
}

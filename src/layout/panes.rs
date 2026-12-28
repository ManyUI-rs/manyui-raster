// SPDX-FileCopyrightText: 2026 ManyUI-rs contributors
// SPDX-License-Identifier: MIT

//! Layout regions side by side and one at a time (MUI-070 §4): the title
//! above everything, `Toolbar` under it in the column, then the regions of
//! the row, each in a pane of its own that scrolls apart, with a splitter
//! between a sidebar and `Main` (LR-26 to LR-31), and the region bar above
//! the buttons and the footer, naming the collapsed regions (LR-12).
//!
//! Each region is drawn under its title, its group's label (LR-06), the
//! one that holds the focus underlined with a bar: a shape, not only a
//! colour (LR-25). A right-to-left document mirrors the row (LR-09):
//! `Navigation` on the right, `Aside` on the left.

use manyui_core::{RegionRole, Widget};

use super::{Builder, Op, Pane, PlanBox, PlanTarget};
use crate::controller::Target;
use crate::font::Weight;
use crate::regions::{self, Drawn, Frame, Region, Row, Splitter, REGION_PIXELS, SPLITTER_PIXELS};
use crate::DrawError;

/// The region bar, laid out.
pub(super) struct Bar {
    /// Its height, taken from the content area.
    pub height: i32,
    /// Each region's button on the canvas: x, y, width, height.
    pub buttons: Vec<(usize, (i32, i32, i32, i32))>,
    /// The bar on the canvas.
    pub rect: (i32, i32, i32, i32),
}

/// The regions laid out in panes.
pub(super) struct Panes {
    /// The title and the splitters, on the canvas.
    pub fixed: Vec<Op>,
    /// The content of the pane with the focus, else `Main`'s.
    pub content: Vec<Op>,
    /// That pane's rows and columns on the canvas.
    pub area: (i32, i32),
    pub area_x: (i32, i32),
    /// Its column: left edge and width.
    pub column: (i32, i32),
    pub content_height: i32,
    /// The other panes, in the order of their [`PlanTarget::pane`].
    pub panes: Vec<Pane>,
    /// The region of the pane with the focus.
    pub pane_key: usize,
    pub drawn: Drawn,
}

/// What laying the regions out in panes gave.
pub(super) enum Outcome {
    Panes(Box<Panes>),
    /// They cannot be drawn so: draw them stacked (LR-13, LR-14).
    Stacked,
    /// `Toolbar` takes more than a third of the height and may be
    /// collapsed (LR-11).
    WithoutToolbar,
}

/// One pane laid out: its region, its area as [`PlanTarget::pane`] names
/// it, its content, its place on the canvas (left, top, right, bottom),
/// its column and its content's height.
struct Laid {
    region: usize,
    pane: usize,
    ops: Vec<Op>,
    rect: (i32, i32, i32, i32),
    column: (i32, i32),
    height: i32,
}

/// How many trees, tables and tiles `widget` holds, itself included: the
/// collections counted before a region, so that a region laid out apart
/// names its collections as the document orders them ([`Target::Item`]).
fn collections_in(widget: &Widget) -> usize {
    match widget {
        Widget::Tree { .. } | Widget::Table { .. } | Widget::Tiles { .. } => 1,
        Widget::Group { children, .. } => children.iter().map(collections_in).sum(),
        _ => 0,
    }
}

impl Builder<'_, '_> {
    /// A region's title (MUI-070 LR-06), bold as a group's label, across
    /// the column, then a gap; the one that holds the focus, or is shown
    /// read-only, is underlined with a bar as wide as its text (LR-25).
    /// Unmarked, it is drawn exactly as a group's label.
    pub(super) fn region_title(&mut self, label: &str, marked: bool) -> Result<(), DrawError> {
        let (m, s) = (self.m, self.s);
        let mark = self.mark();
        let lines = self.lines(Weight::Bold, m.heading, label, self.w)?;
        let width = lines
            .iter()
            .map(|line| line.width.ceil() as i32)
            .max()
            .unwrap_or(0);
        let height = self.emit(lines, self.x, self.y, Weight::Bold, m.heading, s.text);
        if marked {
            self.ops.push(Op::Rect {
                x: self.x,
                y: self.y + height,
                w: width.min(self.w),
                h: m.ring,
                colour: s.focus,
            });
        }
        self.y += height + m.unit;
        self.mirror_since(mark);
        Ok(())
    }

    /// The region bar (MUI-070 LR-12) whose bottom is canvas row
    /// `bottom`, across a canvas `width` wide: the key that reaches the
    /// collapsed regions, then a button per region in `row.collapsed`,
    /// named by its label, in document order; mirrored in a right-to-left
    /// document. `None` when it does not fit the column on one line: it is
    /// never cut.
    pub(super) fn region_bar(
        &mut self,
        regions: &[Region<'_>],
        row: &Row,
        (bottom, width): (i32, i32),
    ) -> Result<Option<Bar>, DrawError> {
        let (m, s) = (self.m, self.s);
        let key = format!("{}6", self.labels.key_function);
        let hint = self.lines(Weight::Regular, m.body, &key, self.w)?;
        if hint.len() != 1 {
            return Ok(None);
        }
        let mut laid = Vec::new();
        for &index in &row.collapsed {
            let Some(region) = regions.get(index) else {
                continue;
            };
            let literal = self.document.is_literal(region.id);
            let label = self.field(region.label, literal)?.into_owned();
            let lines = self.lines(Weight::Bold, m.body, &label, self.w)?;
            if lines.len() != 1 {
                return Ok(None);
            }
            let w = lines[0].width.ceil() as i32 + 4 * m.unit;
            laid.push((index, region.id.to_owned(), lines, w));
        }
        let hint_w = hint[0].width.ceil() as i32;
        let gap = m.unit + 4 * m.ring;
        let total = hint_w + laid.iter().map(|(_, _, _, w)| gap + w).sum::<i32>();
        if total > self.w {
            return Ok(None);
        }
        let button_h = m.body_line.height + m.unit + m.unit / 2;
        let height = button_h + 2 * m.unit;
        let top = bottom - height;
        let y = top + m.unit;
        let mark = self.mark();
        let text_y = y + (button_h - m.body_line.height) / 2;
        self.emit(hint, self.x, text_y, Weight::Regular, m.body, s.muted);
        let mut x = self.x + hint_w + gap;
        let first = self.targets.len();
        for (index, id, lines, w) in laid {
            self.ops.push(Op::RoundRect {
                x,
                y,
                w,
                h: button_h,
                radius: m.radius,
                colour: s.muted,
            });
            self.ops.push(Op::RoundRect {
                x: x + m.border,
                y: y + m.border,
                w: w - 2 * m.border,
                h: button_h - 2 * m.border,
                radius: (m.radius - m.border as f32).max(0.0),
                colour: s.surface,
            });
            let text_w = lines[0].width.ceil() as i32;
            self.emit(
                lines,
                x + (w - text_w) / 2,
                text_y,
                Weight::Bold,
                m.body,
                s.text,
            );
            self.targets.push(PlanTarget {
                target: Target::Region(index),
                id,
                widget: String::new(),
                rect: (x, y, w, button_h),
                content: false,
                pane: 0,
            });
            x += w + gap;
        }
        self.mirror_since(mark);
        // A rule above it, across the canvas.
        self.ops.push(Op::Rect {
            x: 0,
            y: top,
            w: width,
            h: m.border,
            colour: s.muted,
        });
        let buttons = self.targets[first..]
            .iter()
            .filter_map(|placed| match placed.target {
                Target::Region(index) => Some((index, placed.rect)),
                _ => None,
            })
            .collect();
        Ok(Some(Bar {
            height,
            buttons,
            rect: (0, top, width, height),
        }))
    }

    /// The content of region `index` in column `(x, w)`, laid out as area
    /// `pane` from its top: its title, marked when `marked`, then what its
    /// group holds. Returns its operations and its height.
    fn region_pane(
        &mut self,
        regions: &[Region<'_>],
        index: usize,
        (x, w): (i32, i32),
        pane: usize,
        marked: bool,
    ) -> Result<(Vec<Op>, i32), DrawError> {
        let region = &regions[index];
        self.pane = pane;
        self.collection = regions[..index]
            .iter()
            .map(|before| collections_in(before.group))
            .sum();
        self.x = x;
        self.w = w;
        self.y = self.m.unit;
        let label = self.field(region.label, self.document.is_literal(region.id))?;
        self.region_title(&label, marked)?;
        if let Widget::Group { children, .. } = region.group {
            for child in children {
                self.widget(child)?;
            }
        }
        let height = self.y + self.m.unit;
        Ok((std::mem::take(&mut self.ops), height))
    }

    /// The regions of `row` in panes, in the content area rows
    /// `top..bottom` of a `width` × `height` canvas (MUI-070 §4).
    pub(super) fn panes(
        &mut self,
        regions: &[Region<'_>],
        frame: &Frame,
        row: &Row,
        ((top, bottom), (width, height)): ((i32, i32), (i32, i32)),
    ) -> Result<Outcome, DrawError> {
        let (m, s) = (self.m, self.s);
        let (column_x, column_w) = (self.x, self.w);
        let document = self.document;
        // The screen's title, above the regions, in the column.
        let title_top = top + m.unit;
        self.y = title_top;
        let title = self.field(document.title(), false)?;
        self.text_block(&title, Weight::Bold, m.title, s.text)?;
        self.boxes.push(PlanBox {
            id: "manyui.title".into(),
            rect: (column_x, title_top, column_w, self.y - title_top),
            content: false,
            pane: 0,
        });
        let mut fixed = std::mem::take(&mut self.ops);
        let mut y = self.y;

        let is_main = |index: usize| regions[index].role == RegionRole::Main;
        let in_row = |index: usize| row.row.iter().any(|(shown, _)| *shown == index);
        let Some(main) = row
            .row
            .iter()
            .map(|(index, _)| *index)
            .find(|&index| is_main(index))
            .or_else(|| row.row.first().map(|(index, _)| *index))
        else {
            return Ok(Outcome::Stacked);
        };
        // The pane with the focus scrolls with the controller's offset.
        let active = match frame.marked {
            Some(index) if in_row(index) || row.toolbar == Some(index) => index,
            _ => main,
        };
        let mut next = 1;
        let mut pane_of = |index: usize| {
            if index == active {
                0
            } else {
                next += 1;
                next - 1
            }
        };
        let mut laid: Vec<Laid> = Vec::new();

        // `Toolbar`, in the column under the title (LR-11).
        if let Some(index) = row.toolbar {
            let pane = pane_of(index);
            let marked = frame.marked == Some(index);
            let column = (column_x, column_w);
            let (ops, h) = self.region_pane(regions, index, column, pane, marked)?;
            if h > height / 3 {
                let kept = marked || regions::pinned(document, regions[index].group);
                return Ok(if kept {
                    Outcome::Stacked
                } else {
                    Outcome::WithoutToolbar
                });
            }
            laid.push(Laid {
                region: index,
                pane,
                ops,
                rect: (0, y, width, y + h),
                column,
                height: h,
            });
            y += h;
        }

        // The row, under a rule.
        fixed.push(Op::Rect {
            x: 0,
            y,
            w: width,
            h: m.border,
            colour: s.muted,
        });
        let row_top = y + m.border;
        if bottom - row_top < 3 * m.body_line.height {
            return Ok(Outcome::Stacked);
        }
        let factor = frame.factor;
        let px = |logical: u32| (logical as f32 * factor).round() as i32;
        let gap = px(u32::from(SPLITTER_PIXELS)).max(2);
        let sides: i32 = row
            .row
            .iter()
            .filter(|(index, _)| !is_main(*index))
            .map(|(_, logical)| px(*logical))
            .sum();
        let gaps = row.row.len().saturating_sub(1) as i32 * gap;
        let mut visual = row.row.clone();
        if self.rtl {
            visual.reverse();
        }
        // Each pane from the left: region, logical width, left and right.
        let mut placed: Vec<(usize, u32, i32, i32)> = Vec::new();
        let mut x = 0;
        for &(index, logical) in &visual {
            let w = if visual.len() == 1 {
                width
            } else if is_main(index) {
                (width - sides - gaps).max(1)
            } else {
                px(logical)
            };
            placed.push((index, logical, x, x + w));
            x += w + gap;
        }
        for &(index, _, x0, x1) in &placed {
            // Every pane's column at most as wide as a screen's (46 body
            // ems), centred in it, with room for its scroll bar.
            let pad = 2 * m.unit;
            let inner = (x1 - x0 - 2 * pad).max(1);
            let w = (i32::from(m.body) * 46).min(inner);
            let column = (x0 + (x1 - x0 - w) / 2, w);
            let pane = pane_of(index);
            let marked = frame.marked == Some(index);
            let (ops, h) = self.region_pane(regions, index, column, pane, marked)?;
            laid.push(Laid {
                region: index,
                pane,
                ops,
                rect: (x0, row_top, x1, bottom),
                column,
                height: h,
            });
        }
        // Each region's landmark is its pane (LR-33).
        for pane in &laid {
            let (x0, y0, x1, y1) = pane.rect;
            self.boxes.push(PlanBox {
                id: regions[pane.region].id.to_owned(),
                rect: (x0, y0, x1 - x0, y1 - y0),
                content: false,
                pane: 0,
            });
        }

        // A splitter between a sidebar and its neighbour (LR-27, LR-30).
        let main_logical = row
            .row
            .iter()
            .find(|(index, _)| is_main(*index))
            .map_or(0, |(_, logical)| *logical);
        let mut splitters = Vec::new();
        for pair in placed.windows(2) {
            let (left, right) = (pair[0], pair[1]);
            let (owner, logical, edge, grows) = if is_main(left.0) {
                (right.0, right.1, right.3, -1)
            } else {
                (left.0, left.1, left.2, 1)
            };
            let rect = (left.3, row_top, gap, bottom - row_top);
            let spare = main_logical.saturating_sub(frame.rule.main_least());
            let to_u16 = |value: u32| value.min(u32::from(u16::MAX)) as u16;
            let least = REGION_PIXELS;
            let splitter = Splitter {
                region: owner,
                rect,
                edge,
                grows,
                pixels: to_u16(logical),
                least,
                most: to_u16(logical + spare).max(least),
                factor,
            };
            let focused = frame.splitter == Some(owner);
            let line = if focused { 2 * m.ring } else { m.border };
            if focused {
                self.focus_ring(rect.0, rect.1 + 2 * m.ring, rect.2, rect.3 - 4 * m.ring);
                fixed.append(&mut self.ops);
            }
            fixed.push(Op::Rect {
                x: rect.0 + (rect.2 - line) / 2,
                y: rect.1,
                w: line,
                h: rect.3,
                colour: if focused { s.focus } else { s.muted },
            });
            self.targets.push(PlanTarget {
                target: Target::Splitter(owner),
                id: regions[owner].id.to_owned(),
                widget: String::new(),
                rect,
                content: false,
                pane: 0,
            });
            splitters.push(splitter);
        }

        let shown: Vec<usize> = laid.iter().map(|pane| pane.region).collect();
        let mut content = None;
        let mut panes = Vec::new();
        for pane in laid {
            if pane.pane == 0 {
                content = Some(pane);
            } else {
                panes.push(Pane {
                    ops: pane.ops,
                    rect: pane.rect,
                    content_height: pane.height,
                    column: pane.column,
                    region: pane.region,
                    offset: 0,
                });
            }
        }
        let Some(active) = content else {
            return Ok(Outcome::Stacked);
        };
        Ok(Outcome::Panes(Box::new(Panes {
            fixed,
            content: active.ops,
            area: (active.rect.1, active.rect.3),
            area_x: (active.rect.0, active.rect.2),
            column: active.column,
            content_height: active.height,
            panes,
            pane_key: active.region,
            drawn: Drawn {
                shown,
                collapsed: row.collapsed.clone(),
                splitters,
                ..Drawn::default()
            },
        })))
    }
}

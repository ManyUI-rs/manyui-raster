//! Trees, tables and tiles in the content column (MUI-024 to MUI-031).
//!
//! A tree or table is drawn as rows under column headers: real columns of
//! proportional text, measured. The other columns keep their width; the
//! name (a tree's first column, a table's first start-aligned one, else
//! its first centred one, GV-31) takes the room left and is cut with an ellipsis when it needs more, then columns are
//! dropped from the right, and the header counts them (`+2`). The sort
//! direction is a drawn triangle, not a colour (MUI-025). A tree row is
//! indented by depth up to [`TREE_INDENT_LEVELS`], deeper rows show their
//! depth as `(17)`, and an expandable row has an expander, a triangle
//! pointing right (collapsed) or down (expanded), which is a pointer
//! target of its own. A windowed tree starts with its ancestors as a path
//! (`home > alice`) and a window ends with `[first-last/total]`. The
//! focused row is filled and ringed while its zone has the focus, and
//! outlined otherwise; when it was cut, its whole text is written under
//! the rows (MUI-031).
//!
//! Tiles are drawn in an area as wide as the column and half the display
//! high ([`super::tiles_size`]), in preorder, each clipped to the inside of
//! the frame holding it. A frame is outlined, its label in the band above
//! its children when it fits whole; a file is filled with its tone, its
//! label and detail inside when they fit whole, and ends one pixel short
//! of its right and bottom edges, so that neighbours of one tone stay
//! apart (MUI-029). Shading is flat: a renderer that cannot shade draws
//! flat. The selected tile is ringed twice, dark then light, on at least a
//! few pixels however small, and its label and detail are written under
//! the tiles.
//!
//! Text the font cannot draw anywhere in a row, header or label refuses
//! the whole frame, as everywhere in this renderer.
//!
//! In a right-to-left document (UT-20), a tree or table is laid out as
//! from the left, then mirrored whole with the widget: its first column on
//! the right, `start` cells aligned right and `end` cells left, the dropped
//! columns' count on the left, rows indented leftwards and a collapsed
//! row's triangle pointing left. A cut cell keeps its ellipsis at the
//! field's logical end (UT-21): on the left of a right-to-left name. Tiles
//! keep the host's geometry, laid out for the area (MUI-037); only their
//! labels start at each tile's right edge, and the text under them follows
//! the direction.

use manyui_core::{
    whole_escapes, Align, Column, Sort, SortDirection, TreeRow, Widget, Window, TILE_GRID,
    TREE_INDENT_LEVELS,
};

use super::{text_error, Builder, Direction, MarkKind, Op, PlanTarget};
use crate::controller::{Target, Zone};
use crate::font::Weight;
use crate::style::{text_on, tone_colour, Rgb};
use crate::text::Line;
use crate::DrawError;

/// Ends a cell cut to fit.
const ELLIPSIS: &str = "\u{2026}";

/// What a name keeps before columns are dropped, in body text sizes
/// (MUI-031).
const NAME_EMS: i32 = 8;

/// Whether a cut may not fall before `c`: combining marks, joiners and
/// variation selectors stay with the character before them.
fn joins(c: char) -> bool {
    matches!(
        u32::from(c),
        0x0300..=0x036F
            | 0x1AB0..=0x1AFF
            | 0x1DC0..=0x1DFF
            | 0x200C..=0x200D
            | 0x20D0..=0x20FF
            | 0xFE00..=0xFE0F
            | 0xFE20..=0xFE2F
            | 0xE0100..=0xE01EF
    )
}

/// One row held by a tree or table.
struct HeldRow<'w> {
    id: &'w str,
    tree: Option<&'w TreeRow>,
    cells: &'w [String],
}

/// What a tree or table shows.
struct Held<'w> {
    id: &'w str,
    tree: bool,
    columns: &'w [Column],
    sort: Option<Sort>,
    window: Option<Window>,
    ancestors: &'w [String],
    rows: Vec<HeldRow<'w>>,
}

fn held(widget: &Widget) -> Option<Held<'_>> {
    Some(match widget {
        Widget::Tree {
            id,
            columns,
            rows,
            window,
            ancestors,
            ..
        } => Held {
            id,
            tree: true,
            columns,
            sort: None,
            window: *window,
            ancestors,
            rows: rows
                .iter()
                .map(|row| HeldRow {
                    id: &row.id,
                    tree: Some(row),
                    cells: &row.cells,
                })
                .collect(),
        },
        Widget::Table {
            id,
            columns,
            sort,
            rows,
            window,
            ..
        } => Held {
            id,
            tree: false,
            columns,
            sort: *sort,
            window: *window,
            ancestors: &[],
            rows: rows
                .iter()
                .map(|row| HeldRow {
                    id: &row.id,
                    tree: None,
                    cells: &row.cells,
                })
                .collect(),
        },
        _ => return None,
    })
}

/// The rows a window holds, as the CLI and TUI show them.
fn range(window: &Window, held: usize) -> String {
    if held == 0 {
        format!("[0/{}]", window.total)
    } else {
        let last = window.offset + held as u64;
        format!("[{}-{last}/{}]", window.offset + 1, window.total)
    }
}

/// A rectangle by its edges: x0, y0, x1, y1.
type Edges = (i32, i32, i32, i32);

/// Clip `rect` to `within`; an empty result keeps its corner inside.
/// Where a text `text_w` wide starts in a cell of `width` from `start`.
/// `Center` is centred, the odd pixel at the end (GV-31). `Number` and
/// `Decimal` are drawn as `End` (GV-32, GV-40): this renderer has no
/// tabular figures nor decimal alignment yet, and a cell without a mark
/// aligns at its end under GV-33 too.
fn aligned(align: Align, start: i32, width: i32, text_w: i32) -> i32 {
    match align {
        Align::Start => start,
        Align::Center => start + (width - text_w).max(0) / 2,
        _ => start + width - text_w,
    }
}

fn clip((x0, y0, x1, y1): Edges, (wx0, wy0, wx1, wy1): Edges) -> Edges {
    let x0 = x0.max(wx0).min(wx1);
    let y0 = y0.max(wy0).min(wy1);
    (x0, y0, x1.min(wx1).max(x0), y1.min(wy1).max(y0))
}

fn drawn((x0, y0, x1, y1): Edges) -> bool {
    x1 > x0 && y1 > y0
}

impl Builder<'_, '_> {
    /// The next tree, table or tiles: its index, its focused row or
    /// selected tile, and whether its zone has the focus.
    fn next_collection(&mut self) -> (usize, Option<String>, bool) {
        let index = self.collection;
        self.collection += 1;
        let item = self.items.get(index).cloned().flatten();
        (index, item, self.zone == Zone::Collection(index))
    }

    /// `text` as one line; a line feed is refused, since rows, headers
    /// and labels are one line.
    fn one_line(&mut self, weight: Weight, size: u16, text: &str) -> Result<Line, DrawError> {
        if text.contains('\n') {
            return Err(DrawError::ControlCharacter);
        }
        let mut lines = self
            .engine
            .lines(weight, size, text, f32::INFINITY)
            .map_err(text_error)?;
        Ok(lines.swap_remove(0))
    }

    fn text_width(&mut self, weight: Weight, size: u16, text: &str) -> Result<i32, DrawError> {
        Ok(self.one_line(weight, size, text)?.width.ceil() as i32)
    }

    /// `text` on one line at most `width` pixels wide: whole, or cut
    /// between characters and ended with an ellipsis; an untrusted cell is
    /// cut between its escapes. Returns the line and whether it was cut.
    fn fitted(
        &mut self,
        (weight, size): (Weight, u16),
        text: &str,
        width: i32,
        untrusted: bool,
    ) -> Result<(Line, bool), DrawError> {
        let line = self.one_line(weight, size, text)?;
        if line.width.ceil() as i32 <= width {
            return Ok((line, false));
        }
        let bounds: Vec<usize> = text
            .char_indices()
            .filter(|&(at, c)| at > 0 && !joins(c))
            .map(|(at, _)| at)
            .collect();
        let mut best = self.one_line(weight, size, ELLIPSIS)?;
        let (mut low, mut high) = (0, bounds.len());
        while low < high {
            let mid = (low + high).div_ceil(2);
            let prefix = &text[..bounds[mid - 1]];
            let prefix = if untrusted {
                whole_escapes(text, prefix)
            } else {
                prefix
            };
            let line = self.one_line(weight, size, &format!("{}{ELLIPSIS}", prefix.trim_end()))?;
            if line.width.ceil() as i32 <= width {
                low = mid;
                best = line;
            } else {
                high = mid - 1;
            }
        }
        Ok((best, true))
    }

    fn text_op(
        &mut self,
        line: Line,
        (x, top): (i32, i32),
        (weight, size): (Weight, u16),
        colour: Rgb,
    ) {
        let ascent = if size == self.m.small {
            self.m.small_line.ascent
        } else {
            self.m.body_line.ascent
        };
        self.ops.push(Op::Text {
            x,
            baseline: top + ascent,
            line,
            weight,
            size,
            colour,
        });
    }

    /// Where `line` starts in the room `(x, w)`: at its left edge, or its
    /// right edge in a right-to-left document (UT-20).
    fn start_in(&self, (x, w): (i32, i32), line: &Line) -> i32 {
        if self.rtl {
            x + w - line.width.ceil() as i32
        } else {
            x
        }
    }

    /// An outline `thickness` pixels wide inside the rectangle.
    fn outline(&mut self, (x, y, w, h): (i32, i32, i32, i32), thickness: i32, colour: Rgb) {
        let t = thickness.min(w / 2).min(h / 2).max(1);
        for (x, y, w, h) in [
            (x, y, w, t),
            (x, y + h - t, w, t),
            (x, y, t, h),
            (x + w - t, y, t, h),
        ] {
            self.ops.push(Op::Rect { x, y, w, h, colour });
        }
    }

    /// The whole text of a cut focused row or the selected tile, under its
    /// widget: up to three lines, else `position …` and the end of the
    /// text (MUI-031).
    fn named(&mut self, text: &str, position: Option<u64>) -> Result<(), DrawError> {
        let (m, s) = (self.m, self.s);
        let mut lines = self.lines(Weight::Regular, m.body, text, self.w)?;
        if lines.len() > 3 {
            let tail = lines.split_off(lines.len() - 2);
            let lead = match position {
                Some(position) => format!("{position} {ELLIPSIS}"),
                None => ELLIPSIS.to_owned(),
            };
            lines = vec![self.one_line(Weight::Regular, m.body, &lead)?];
            lines.extend(tail);
        }
        let height = self.emit(lines, self.x, self.y, Weight::Regular, m.body, s.text);
        self.y += height + m.unit;
        #[cfg(test)]
        self.named.push(text.to_owned());
        Ok(())
    }

    /// A tree or table.
    pub(super) fn list(&mut self, widget: &Widget) -> Result<(), DrawError> {
        let Some(held) = held(widget) else {
            return Ok(());
        };
        let (collection, focused_item, zone_focused) = self.next_collection();
        let (m, s, labels, document) = (self.m, self.s, self.labels, self.document);
        // Each ancestor, header and cell is a field of its own (MUI-057):
        // literal when the host marks it so, escaped and never applied
        // when untrusted too (UT-12, UT-13).
        let whole = document.is_literal(held.id);
        if !held.ancestors.is_empty() {
            let path = held
                .ancestors
                .iter()
                .map(|ancestor| Ok(self.field_line(ancestor, whole)?.into_owned()))
                .collect::<Result<Vec<String>, DrawError>>()?
                .join(" > ");
            self.paragraph(&path, Weight::Regular, m.body, s.muted)?;
        }
        let count = held.columns.len();
        let untrusted: Vec<bool> = (0..count)
            .map(|index| document.is_untrusted_column(held.id, index))
            .collect();
        // Cut between escapes: untrusted or literal.
        let escaped: Vec<bool> = (0..count)
            .map(|index| untrusted[index] || document.is_literal_column(held.id, index))
            .collect();
        let headers: Vec<String> = held
            .columns
            .iter()
            .zip(&untrusted)
            .map(|(column, untrusted)| {
                let header = self.field_line(&column.header, whole)?;
                Ok(if *untrusted {
                    format!("{header} ({})", labels.untrusted)
                } else {
                    header.into_owned()
                })
            })
            .collect::<Result<_, DrawError>>()?;
        let texts: Vec<Vec<String>> = held
            .rows
            .iter()
            .map(|row| {
                row.cells
                    .iter()
                    .zip(&escaped)
                    .map(|(cell, literal)| Ok(self.field_line(cell, *literal)?.into_owned()))
                    .collect::<Result<Vec<String>, DrawError>>()
            })
            .collect::<Result<_, DrawError>>()?;
        let pad = m.unit;
        let gap = 2 * m.unit;
        let inner_w = self.w - 2 * pad;
        let level_w = (i32::from(m.body) * 6 / 5).max(1);
        let sort_mark = (m.body_line.height * 2 / 5).max(4);
        let name = if held.tree {
            (count > 0).then_some(0)
        } else {
            // The first `Start` column, else the first `Center` one (GV-31).
            let first = |align: Align| held.columns.iter().position(|column| column.align == align);
            first(Align::Start).or_else(|| first(Align::Center))
        };
        // Each row's indentation, expander and depth, before its name.
        let mut leads = Vec::with_capacity(held.rows.len());
        for row in &held.rows {
            let lead = match row.tree {
                Some(tree) => {
                    let deep = if tree.depth > TREE_INDENT_LEVELS {
                        self.text_width(Weight::Regular, m.body, &format!("({}) ", tree.depth))?
                    } else {
                        0
                    };
                    tree.depth.min(TREE_INDENT_LEVELS) as i32 * level_w + level_w + deep
                }
                None => 0,
            };
            leads.push(lead);
        }
        let lead_max = leads.iter().copied().max().unwrap_or(0);
        // Natural widths: the widest header or cell.
        let sorted = |index: usize| held.sort.is_some_and(|sort| sort.column == index);
        let mut widths = Vec::with_capacity(count);
        for (index, header) in headers.iter().enumerate() {
            let mut width = self.text_width(Weight::Bold, m.body, header)?;
            if sorted(index) {
                width += m.unit / 2 + sort_mark;
            }
            for (row, lead) in texts.iter().zip(&leads) {
                let lead = if Some(index) == name { *lead } else { 0 };
                width = width.max(lead + self.text_width(Weight::Regular, m.body, &row[index])?);
            }
            widths.push(width);
        }
        let name_min = |widths: &[i32], index: usize| {
            let floor = i32::from(m.body) * NAME_EMS + if held.tree { lead_max } else { 0 };
            widths[index].min(floor)
        };
        let mut note = |hidden: usize| -> Result<i32, DrawError> {
            Ok(if hidden == 0 {
                0
            } else {
                gap + self.text_width(Weight::Regular, m.body, &format!("+{hidden}"))?
            })
        };
        let total = |shown: usize| -> i32 {
            (0..shown)
                .map(|index| {
                    if Some(index) == name {
                        name_min(&widths, index)
                    } else {
                        widths[index]
                    }
                })
                .sum::<i32>()
                + gap * (shown as i32 - 1).max(0)
        };
        // Columns after the name go first, from the right.
        let keep = name.map_or(1, |name| name + 1).min(count);
        let mut shown = count;
        while shown > keep && total(shown) + note(count - shown)? > inner_w {
            shown -= 1;
        }
        let note_w = note(count - shown)?;
        if total(shown) + note_w > inner_w {
            return Err(DrawError::TooSmall);
        }
        let mut column_w = widths.clone();
        if let Some(name) = name.filter(|name| *name < shown) {
            let others: i32 = (0..shown)
                .filter(|index| *index != name)
                .map(|index| widths[index])
                .sum::<i32>()
                + gap * (shown as i32 - 1).max(0)
                + note_w;
            // The name takes the room left, so that the other columns end
            // at the right edge.
            column_w[name] = (inner_w - others).max(name_min(&widths, name));
        }
        let mut xs = Vec::with_capacity(shown);
        let mut x = self.x + pad;
        for width in &column_w[..shown] {
            xs.push(x);
            x += width + gap;
        }
        #[cfg(test)]
        self.hidden.push(count - shown);

        // Headers, with the sort mark, and the hidden columns' count.
        let row_h = m.body_line.height + m.unit;
        let text_dy = m.unit / 2;
        let body = (Weight::Regular, m.body);
        if count > 0 {
            let y = self.y;
            for index in 0..shown {
                let mark = if sorted(index) {
                    m.unit / 2 + sort_mark
                } else {
                    0
                };
                let (line, _) = self.fitted(
                    (Weight::Bold, m.body),
                    &headers[index],
                    column_w[index] - mark,
                    false,
                )?;
                let text_w = line.width.ceil() as i32;
                let x = aligned(
                    held.columns[index].align,
                    xs[index],
                    column_w[index] - mark,
                    text_w,
                );
                self.text_op(line, (x, y + text_dy), (Weight::Bold, m.body), s.muted);
                if let Some(sort) = held.sort.filter(|_| mark > 0) {
                    let direction = match sort.direction {
                        SortDirection::Ascending => Direction::Up,
                        SortDirection::Descending => Direction::Down,
                    };
                    self.ops.push(Op::Mark {
                        kind: MarkKind::Triangle(direction),
                        x: x + text_w + m.unit / 2,
                        y: y + (row_h - sort_mark) / 2,
                        size: sort_mark,
                        colour: s.muted,
                        inner: s.muted,
                    });
                }
            }
            if shown < count {
                let line =
                    self.one_line(Weight::Regular, m.body, &format!("+{}", count - shown))?;
                let x = self.x + self.w - pad - line.width.ceil() as i32;
                self.text_op(line, (x, y + text_dy), body, s.muted);
            }
            self.ops.push(Op::Rect {
                x: self.x,
                y: y + row_h - m.border,
                w: self.w,
                h: m.border,
                colour: s.muted,
            });
            self.y += row_h + m.ring;
        }

        // Rows.
        if !held.rows.is_empty() {
            self.row_height = Some(self.row_height.map_or(row_h, |h| h.min(row_h)));
        }
        let offset = held.window.map_or(0, |window| window.offset);
        let mut detail = None;
        let ring = m.ring;
        for (index, ((row, cells), lead)) in held.rows.iter().zip(&texts).zip(&leads).enumerate() {
            let y = self.y;
            let focused = focused_item.as_deref() == Some(row.id);
            let colour = if focused && zone_focused {
                self.focus_ring(self.x, y, self.w, row_h);
                self.focus = Some((y - 2 * ring, y + row_h + 2 * ring));
                self.item_focus = Some((y, y + row_h));
                self.ops.push(Op::RoundRect {
                    x: self.x,
                    y,
                    w: self.w,
                    h: row_h,
                    radius: m.radius,
                    colour: s.accent,
                });
                s.on_accent
            } else {
                if focused {
                    // The selection, while another zone has the focus.
                    self.ops.push(Op::RoundRect {
                        x: self.x,
                        y,
                        w: self.w,
                        h: row_h,
                        radius: m.radius,
                        colour: s.muted,
                    });
                    self.ops.push(Op::RoundRect {
                        x: self.x + m.border,
                        y: y + m.border,
                        w: self.w - 2 * m.border,
                        h: row_h - 2 * m.border,
                        radius: (m.radius - m.border as f32).max(0.0),
                        colour: s.surface,
                    });
                }
                s.text
            };
            let marks = if focused && zone_focused {
                s.on_accent
            } else {
                s.muted
            };
            self.targets.push(PlanTarget {
                target: Target::Item { collection, index },
                id: row.id.to_owned(),
                widget: held.id.to_owned(),
                rect: (self.x, y, self.w, row_h),
                content: true,
                pane: self.pane,
            });
            if let (Some(tree), Some(&first)) = (row.tree, xs.first()) {
                let lead_x = first + tree.depth.min(TREE_INDENT_LEVELS) as i32 * level_w;
                if tree.expandable {
                    let size = (m.body_line.height / 2).max(4);
                    let direction = if tree.expanded {
                        Direction::Down
                    } else {
                        Direction::Right
                    };
                    self.ops.push(Op::Mark {
                        kind: MarkKind::Triangle(direction),
                        x: lead_x + (level_w - size) / 2,
                        y: y + (row_h - size) / 2,
                        size,
                        colour: marks,
                        inner: marks,
                    });
                    self.targets.push(PlanTarget {
                        target: Target::Expander { collection, index },
                        id: row.id.to_owned(),
                        widget: held.id.to_owned(),
                        rect: (lead_x - pad / 2, y, level_w + pad / 2, row_h),
                        content: true,
                        pane: self.pane,
                    });
                }
                if tree.depth > TREE_INDENT_LEVELS {
                    let line =
                        self.one_line(Weight::Regular, m.body, &format!("({}) ", tree.depth))?;
                    self.text_op(line, (lead_x + level_w, y + text_dy), body, marks);
                }
            }
            let mut cut = shown < count;
            for column in 0..shown {
                let lead = if Some(column) == name { *lead } else { 0 };
                let (line, was_cut) = self.fitted(
                    body,
                    &cells[column],
                    column_w[column] - lead,
                    escaped[column],
                )?;
                cut |= was_cut;
                let x = aligned(
                    held.columns[column].align,
                    xs[column] + lead,
                    column_w[column] - lead,
                    line.width.ceil() as i32,
                );
                self.text_op(line, (x, y + text_dy), body, colour);
            }
            if focused && zone_focused && cut {
                let parts: Vec<String> = cells
                    .iter()
                    .enumerate()
                    .map(|(column, text)| match &held.columns[column].header {
                        header if Some(column) != name && !header.is_empty() => {
                            format!("{header}{}{text}", labels.separator)
                        }
                        _ => text.clone(),
                    })
                    .collect();
                detail = Some((parts.join(", "), offset + index as u64 + 1));
            }
            self.y += row_h;
        }
        self.y += m.unit / 2;
        if let Some(window) = held.window {
            self.paragraph(
                &range(&window, held.rows.len()),
                Weight::Regular,
                m.body,
                s.muted,
            )?;
        }
        if let Some((text, position)) = detail {
            self.named(&text, Some(position))?;
        }
        Ok(())
    }

    /// Tiles.
    pub(super) fn tiles(&mut self, widget: &Widget) -> Result<(), DrawError> {
        let Widget::Tiles { id, tiles, .. } = widget else {
            return Ok(());
        };
        let (collection, selected, zone_focused) = self.next_collection();
        let (m, s) = (self.m, self.s);
        let literal = self.document.is_literal(id);
        let (ax, ay, aw, ah) = (self.x, self.y, self.w, self.tiles_h);
        let ring = m.ring;
        if zone_focused {
            self.focus_ring(ax, ay, aw, ah);
            self.focus = Some((ay - 2 * ring, ay + ah + 2 * ring));
        }
        self.ops.push(Op::Rect {
            x: ax,
            y: ay,
            w: aw,
            h: ah,
            colour: s.surface,
        });
        let sep = m.border;
        let grid = i64::from(TILE_GRID);
        let edge = |value: u32, origin: i32, size: i32| {
            origin + ((i64::from(value) * i64::from(size) + grid / 2) / grid) as i32
        };
        // Each tile clipped to the inside of the frame holding it: the
        // nearest earlier frame one level up (preorder, MUI-028).
        let mut rects: Vec<Edges> = Vec::with_capacity(tiles.len());
        let mut frames: Vec<(usize, Edges)> = Vec::new();
        for tile in tiles {
            while frames.last().is_some_and(|&(depth, _)| depth >= tile.depth) {
                frames.pop();
            }
            let right = (u32::from(tile.x) + u32::from(tile.w)).min(u32::from(TILE_GRID));
            let bottom = (u32::from(tile.y) + u32::from(tile.h)).min(u32::from(TILE_GRID));
            let mut rect = (
                edge(u32::from(tile.x), ax, aw),
                edge(u32::from(tile.y), ay, ah),
                edge(right, ax, aw),
                edge(bottom, ay, ah),
            );
            if let Some(&(_, inner)) = frames.last() {
                rect = clip(rect, inner);
            }
            rects.push(rect);
            if tile.frame {
                let (x0, y0, x1, y1) = rect;
                let inner = if x1 - x0 > 2 * sep && y1 - y0 > 2 * sep {
                    (x0 + sep, y0 + sep, x1 - sep, y1 - sep)
                } else {
                    (x0, y0, x0, y0)
                };
                frames.push((tile.depth, inner));
            }
        }
        // The top of each frame's highest drawn child: its label band ends
        // there.
        let mut child_top: Vec<Option<i32>> = vec![None; tiles.len()];
        let mut open: Vec<usize> = Vec::new();
        for (index, tile) in tiles.iter().enumerate() {
            while open
                .last()
                .is_some_and(|&frame| tiles[frame].depth >= tile.depth)
            {
                open.pop();
            }
            if let Some(&frame) = open.last() {
                if drawn(rects[index]) {
                    let top = rects[index].1;
                    child_top[frame] = Some(child_top[frame].map_or(top, |t| t.min(top)));
                }
            }
            if tile.frame {
                open.push(index);
            }
        }
        let small = (Weight::Regular, m.small);
        let line_h = m.small_line.height;
        let label_pad = (m.unit / 2).max(1);
        for (index, (tile, &rect)) in tiles.iter().zip(&rects).enumerate() {
            let (x0, y0, x1, y1) = rect;
            // Labels are checked even when they are not drawn: the whole
            // frame or nothing.
            let label = self.field_line(tile.label.as_deref().unwrap_or_default(), literal)?;
            let detail = self.field_line(tile.detail.as_deref().unwrap_or_default(), literal)?;
            let label_line = self.one_line(small.0, small.1, &label)?;
            let detail_line = self.one_line(small.0, small.1, &detail)?;
            if !drawn(rect) {
                continue;
            }
            let (w, h) = (x1 - x0, y1 - y0);
            let fits = |line: &Line, room: i32| {
                !line.glyphs.is_empty() && line.width.ceil() as i32 <= room
            };
            if tile.frame {
                self.ops.push(Op::Rect {
                    x: x0,
                    y: y0,
                    w,
                    h,
                    colour: s.muted,
                });
                if w > 2 * sep && h > 2 * sep {
                    self.ops.push(Op::Rect {
                        x: x0 + sep,
                        y: y0 + sep,
                        w: w - 2 * sep,
                        h: h - 2 * sep,
                        colour: s.surface,
                    });
                }
                let band = child_top[index].unwrap_or(y1 - sep) - (y0 + sep);
                let room = w - 2 * sep - 2 * label_pad;
                if band >= line_h {
                    let both = format!("{label}  {detail}");
                    let line = if !detail.is_empty() {
                        Some(self.one_line(small.0, small.1, &both)?)
                            .filter(|line| fits(line, room))
                    } else {
                        None
                    };
                    let line = line.or_else(|| Some(label_line).filter(|line| fits(line, room)));
                    if let Some(line) = line {
                        let top = y0 + sep + (band - line_h) / 2;
                        let x = self.start_in((x0 + sep + label_pad, room), &line);
                        self.text_op(line, (x, top), small, s.text);
                    }
                }
            } else {
                let fill = tone_colour(tile.tone);
                let fw = if w > 2 * sep { w - sep } else { w };
                let fh = if h > 2 * sep { h - sep } else { h };
                self.ops.push(Op::Rect {
                    x: x0,
                    y: y0,
                    w: fw,
                    h: fh,
                    colour: fill,
                });
                let ink = text_on(fill);
                let room = fw - 2 * label_pad;
                if fh >= line_h + 2 * label_pad && fits(&label_line, room) {
                    let x = self.start_in((x0 + label_pad, room), &label_line);
                    self.text_op(label_line, (x, y0 + label_pad), small, ink);
                    if fh >= 2 * line_h + 2 * label_pad && fits(&detail_line, room) {
                        let x = self.start_in((x0 + label_pad, room), &detail_line);
                        self.text_op(detail_line, (x, y0 + label_pad + line_h), small, ink);
                    }
                }
            }
            self.targets.push(PlanTarget {
                target: Target::Item { collection, index },
                id: tile.id.clone(),
                widget: id.clone(),
                rect: (x0, y0, w, h),
                content: true,
                pane: self.pane,
            });
        }
        // The selection, last, ringed on at least a few pixels (MUI-029).
        let chosen = selected
            .as_deref()
            .and_then(|selected| tiles.iter().position(|tile| tile.id == selected));
        if let Some(index) = chosen {
            let (mut x0, mut y0, mut x1, mut y1) = rects[index];
            let least = 4 * ring + 2;
            let grow = |a: &mut i32, b: &mut i32, low: i32, high: i32| {
                if *b - *a < least {
                    let centre = (*a + *b) / 2;
                    *a = (centre - least / 2).clamp(low, (high - least).max(low));
                    *b = (*a + least).min(high);
                }
            };
            grow(&mut x0, &mut x1, ax, ax + aw);
            grow(&mut y0, &mut y1, ay, ay + ah);
            let rect = (x0, y0, x1 - x0, y1 - y0);
            self.outline(rect, ring, s.text);
            self.outline(
                (x0 + ring, y0 + ring, rect.2 - 2 * ring, rect.3 - 2 * ring),
                ring,
                s.background,
            );
            if zone_focused {
                self.item_focus = Some((y0, y1));
            }
        }
        self.y += ah + m.unit;
        if let Some(tile) = chosen.map(|index| &tiles[index]) {
            let text = [&tile.label, &tile.detail]
                .into_iter()
                .flatten()
                .filter(|text| !text.is_empty())
                .map(|text| Ok(self.field_line(text, literal)?.into_owned()))
                .collect::<Result<Vec<_>, DrawError>>()?
                .join("  ");
            if !text.is_empty() {
                let mark = self.mark();
                self.named(&text, None)?;
                self.mirror_since(mark);
            }
        }
        Ok(())
    }
}

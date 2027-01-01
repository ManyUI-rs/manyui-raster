//! Page layout: header, content column, action buttons and footer, as a
//! list of paint operations.
//!
//! The content column is centred and at most 46 body ems wide (about 85
//! characters of body text). Only choices the document marks as actions
//! (MUI-051: continue, back, cancel, quit) may be buttons: the trailing
//! actions, at most three after the last other widget or option, are
//! buttons at the bottom right of the column, above the footer, when they
//! are short: each label on one line and at most a quarter of the column
//! wide, and the row fits. Every other choice is a list row (design,
//! section 6.3): the options that answer a question (a language, a
//! keyboard, a disk) are always a list, whatever their number or length,
//! and a question is never refused for its options.
//!
//! OK and Back (MUI-052) are drawn on the same row, Back first and OK
//! last: they are the renderer's, not choices of the document. Every row
//! and button drawn is a pointer target of the plan.
//!
//! While the document's base direction is right to left, the layout is
//! mirrored (MUI-057, UT-20): each widget is laid out as from the left,
//! then mirrored about the column, so that start and end swap. Text blocks
//! end at the column's right edge, a choice's mark and a field's label
//! stand on the right, trees indent leftwards, table columns run from the
//! right, and the buttons stand at the bottom left, OK first. Text keeps
//! its own order inside its line; only where the line stands changes.
//! Instruments keep their face as drawn (a bar fills from left to right),
//! and their name and text follow the direction; tiles keep the host's
//! geometry, their labels at each tile's right edge; a text entry's value
//! starts on the side of its own direction.
//!
//! Trees, tables and tiles are laid out in `collections`, text entries
//! in `text_entry`, and layout regions side by side or one at a time in
//! `panes` (MUI-070): a document without regions is laid out as before,
//! in one scrolling content area, and so is a document with regions drawn
//! stacked (LR-14).

mod collections;
pub(crate) mod instruments;
mod panes;
pub(crate) mod text_area;
pub(crate) mod text_entry;

use std::borrow::Cow;

use manyui_cli::bidi;
use manyui_core::{
    elapsed_text_with, filter_text_with, link_text, pager_text, progress_amount, status_text,
    CheckState, Choice, Document, FilterOption, Labels, LinkTarget, SecretRepeat, StepState,
    Stroke, Widget,
};

use crate::controller::{picks_cursor, AreaMoves, EntryHit, EntryScroll, Target, Zone};
use crate::font::Weight;
use crate::logo::Logo;
use crate::regions::{self, Arrangement, Drawn, Row};
use crate::style::{Rgb, Scheme};
use crate::text::{Line, LineMetrics, MissingGlyphs, TextEngine, TextIssue};
use crate::DrawError;

/// The display's text scale, fixed for a session: 1, 1.25, 1.5 or 2.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Scale {
    quarters: u8,
}

impl Scale {
    /// 1×.
    pub const ONE: Scale = Scale { quarters: 4 };

    /// From the connector's physical size when it is plausible (72 to 400
    /// dots per inch), else from the mode's height: below 1080 → 1×,
    /// below 1440 → 1.25×, below 2160 → 1.5×, else 2×. A size of 0 means
    /// unknown, as under QEMU.
    pub fn for_display(width: u32, height: u32, physical_mm: Option<(u32, u32)>) -> Scale {
        let by_dpi = physical_mm
            .filter(|(w, h)| *w > 0 && *h > 0)
            .map(|(w, h)| {
                let horizontal = f64::from(width) * 25.4 / f64::from(w);
                let vertical = f64::from(height) * 25.4 / f64::from(h);
                (horizontal + vertical) / 2.0
            })
            .filter(|dpi| (72.0..=400.0).contains(dpi));
        let quarters = match by_dpi {
            Some(dpi) if dpi < 108.0 => 4,
            Some(dpi) if dpi < 132.0 => 5,
            Some(dpi) if dpi < 168.0 => 6,
            Some(_) => 8,
            None if height < 1080 => 4,
            None if height < 1440 => 5,
            None if height < 2160 => 6,
            None => 8,
        };
        Scale { quarters }
    }

    /// The factor, as 1.0, 1.25, 1.5 or 2.0.
    pub fn factor(self) -> f32 {
        f32::from(self.quarters) / 4.0
    }

    fn px(self, at_one: u32) -> i32 {
        ((at_one * u32::from(self.quarters) + 2) / 4) as i32
    }
}

/// Sizes in whole pixels for one scale.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Metrics {
    pub body: u16,
    /// Tile labels.
    pub small: u16,
    pub heading: u16,
    pub title: u16,
    /// An instrument's large digits (MUI-056): 56 px at scale 1.
    pub digits: u16,
    pub body_line: LineMetrics,
    pub small_line: LineMetrics,
    pub heading_line: LineMetrics,
    pub title_line: LineMetrics,
    pub digits_line: LineMetrics,
    /// The display's text scale as a factor.
    pub factor: f32,
    /// The spacing unit: half a body size.
    pub unit: i32,
    pub border: i32,
    pub ring: i32,
    pub radius: f32,
}

impl Metrics {
    pub fn new(engine: &TextEngine, scale: Scale) -> Self {
        let size = |at_one| scale.px(at_one) as u16;
        let body = size(18);
        let small = size(14);
        let heading = size(21);
        let title = size(28);
        let digits = size(56);
        Self {
            body,
            small,
            heading,
            title,
            digits,
            body_line: engine.metrics(Weight::Regular, body),
            small_line: engine.metrics(Weight::Regular, small),
            heading_line: engine.metrics(Weight::Bold, heading),
            title_line: engine.metrics(Weight::Bold, title),
            digits_line: engine.metrics(Weight::Bold, digits),
            factor: scale.factor(),
            unit: scale.px(9),
            border: scale.px(1).max(1),
            ring: scale.px(2).max(2),
            radius: 6.0 * scale.factor(),
        }
    }
}

/// A mark drawn as shapes, never as a glyph.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MarkKind {
    Check,
    Cross,
    Dash,
    Ring,
    /// A ring with a dot: a selected radio button, a step in progress.
    RingDot,
    Dot,
    Plus,
    /// Activity: a ring with a dot at a quarter turn per frame.
    Activity(u8),
    /// A warning triangle with an exclamation mark in `inner`.
    Warning,
    /// A filled triangle pointing that way: a collapsed tree row (right),
    /// an expanded one (down), a sort direction (up, down).
    Triangle(Direction),
}

/// Where a triangle points.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Direction {
    Up,
    Down,
    Right,
    /// A collapsed tree row in a right-to-left document (UT-20).
    Left,
}

/// One paint operation, in the coordinates of its layer.
#[derive(Clone, Debug)]
pub(crate) enum Op {
    Rect {
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        colour: Rgb,
    },
    RoundRect {
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        radius: f32,
        colour: Rgb,
    },
    Mark {
        kind: MarkKind,
        x: i32,
        y: i32,
        size: i32,
        colour: Rgb,
        inner: Rgb,
    },
    /// The look's logo, its top-left corner here.
    Logo { x: i32, y: i32 },
    /// Room for the content of slot `index` of the private draw (MUI-050):
    /// geometry only, never the content. A public draw paints nothing here.
    #[cfg_attr(not(feature = "private"), allow(dead_code))]
    Slot { index: usize, x: i32, y: i32 },
    Text {
        x: i32,
        baseline: i32,
        line: Line,
        weight: Weight,
        size: u16,
        colour: Rgb,
    },
    /// The strokes of a drawing area (MUI-055), painted in `ink` inside
    /// the area `x, y, w, h` and clipped to it; widths from `widths.0` to
    /// `widths.1` pixels. A copy of the document's strokes, dropped with
    /// the plan. `id` is the drawing area's widget ID, under which the
    /// renderer may keep the pixels of its strokes (the stroke cache,
    /// `drawing::StrokeCache`); `None` for an instrument's strokes, never
    /// kept.
    Strokes {
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        strokes: Vec<Stroke>,
        widths: (f32, f32),
        ink: Rgb,
        id: Option<String>,
    },
    /// `op` painted only in the columns `x0..x1`: a text entry's value,
    /// scrolled in its box (MUI-048).
    ClipX { x0: i32, x1: i32, op: Box<Op> },
}

impl Op {
    fn shift(&mut self, dy: i32) {
        match self {
            Op::Rect { y, .. }
            | Op::RoundRect { y, .. }
            | Op::Mark { y, .. }
            | Op::Strokes { y, .. } => *y += dy,
            Op::Text { baseline, .. } => *baseline += dy,
            Op::Logo { y, .. } | Op::Slot { y, .. } => *y += dy,
            Op::ClipX { op, .. } => op.shift(dy),
        }
    }

    /// Mirrored about the vertical line at `axis / 2` (UT-20): `axis` is
    /// twice that line's x. A text keeps its own order and a mark its
    /// shape, but a triangle pointing right then points left. The logo and
    /// a slot are placed where they are laid out.
    pub(crate) fn mirror(&mut self, axis: i32) {
        match self {
            Op::Rect { x, w, .. } | Op::RoundRect { x, w, .. } | Op::Strokes { x, w, .. } => {
                *x = axis - *x - *w;
            }
            Op::Mark { kind, x, size, .. } => {
                *x = axis - *x - *size;
                if *kind == MarkKind::Triangle(Direction::Right) {
                    *kind = MarkKind::Triangle(Direction::Left);
                }
            }
            Op::Text { x, line, .. } => *x = axis - *x - line.width.ceil() as i32,
            Op::ClipX { x0, x1, op } => {
                let (left, right) = (axis - *x1, axis - *x0);
                *x0 = left;
                *x1 = right;
                op.mirror(axis);
            }
            Op::Logo { .. } | Op::Slot { .. } => {}
        }
    }
}

/// How documents look on one display.
pub(crate) struct Look {
    pub metrics: Metrics,
    pub scheme: Scheme,
    /// Public text for the header.
    pub product: Option<String>,
    /// The product's logo, rasterised once.
    pub logo: Option<Logo>,
}

/// The room a slot's private content takes (MUI-050). A public draw has
/// none, so a slot refuses it.
#[derive(Clone, Debug)]
pub(crate) struct SlotSize {
    /// The slot's widget ID: public.
    pub id: String,
    pub w: i32,
    pub h: i32,
    /// Centred in the column (a QR code), else at its left edge.
    pub centred: bool,
}

/// The focus to draw: the selected choice, the focused row or selected
/// tile of each tree, table or tiles in document order, which zone has
/// the focus, the focused text entry, each entry's scroll in the last
/// frame (MUI-048), and whether a revision moved the selected choice and
/// no key of the person's has acknowledged it (KG-08d).
#[derive(Clone, Debug)]
pub(crate) struct Focus<'a> {
    pub selected: Option<&'a str>,
    pub items: Vec<Option<&'a str>>,
    pub zone: Zone,
    pub entry: Option<&'a str>,
    pub scrolls: &'a [EntryScroll],
    pub cursor_moved: bool,
    /// The selected choice is the screen's answer for OK and Enter in a
    /// text entry (MUI-052): the first choice, or one the person chose.
    pub cursor_answers: bool,
    /// On a screen with layout regions (MUI-070), how this frame arranges
    /// them and whose title it marks; `None` draws them stacked, unmarked.
    pub regions: Option<&'a regions::Frame>,
    /// The column, in canvas pixels, that Up and Down keep in the focused
    /// text area while they are pressed one after the other (MUI-059
    /// TA-21).
    pub goal: Option<i32>,
}

impl<'a> From<Option<&'a str>> for Focus<'a> {
    fn from(selected: Option<&'a str>) -> Self {
        Focus {
            selected,
            items: Vec::new(),
            zone: Zone::Choices,
            entry: None,
            scrolls: &[],
            cursor_moved: false,
            cursor_answers: false,
            regions: None,
            goal: None,
        }
    }
}

/// A pointer target of a plan: a list row in content coordinates, or a
/// button in canvas coordinates.
#[derive(Clone, Debug)]
pub(crate) struct PlanTarget {
    pub target: Target,
    /// The choice's ID, `manyui.ok` and `manyui.back`, or the item's ID:
    /// public.
    pub id: String,
    /// The tree, table or tiles holding the item; empty for a choice.
    pub widget: String,
    pub rect: (i32, i32, i32, i32),
    /// In the scrolling content.
    pub content: bool,
    /// The scrolling area it is in, when `content`: 0 for the one with the
    /// focus, `i` for [`Plan::panes`]`[i - 1]` (MUI-070).
    pub pane: usize,
}

/// The caret bar of the focused text entry or text area, as drawn
/// (MUI-048, MUI-059 TA-53), clipped to the field's box.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PlanCaret {
    /// The bar: x, y, width and height, as the field's box is placed.
    pub rect: (i32, i32, i32, i32),
    /// In the scrolling content.
    pub content: bool,
    /// The scrolling area it is in, when `content`, as for a target.
    pub pane: usize,
}

impl PlanCaret {
    /// The bar `bar` clipped to the box `field`, both x, y, width and
    /// height; `None` when nothing of it is inside.
    pub(crate) fn clipped(
        bar: (i32, i32, i32, i32),
        field: (i32, i32, i32, i32),
        content: bool,
        pane: usize,
    ) -> Option<Self> {
        let x0 = bar.0.max(field.0);
        let y0 = bar.1.max(field.1);
        let x1 = (bar.0 + bar.2).min(field.0 + field.2);
        let y1 = (bar.1 + bar.3).min(field.1 + field.3);
        (x1 > x0 && y1 > y0).then_some(Self {
            rect: (x0, y0, x1 - x0, y1 - y0),
            content,
            pane,
        })
    }
}

/// Where a widget, the title or the product name was laid out, for the
/// accessibility tree: the widget's ID, or `manyui.title`,
/// `manyui.product` and `manyui.footer`.
#[derive(Clone, Debug)]
pub(crate) struct PlanBox {
    pub id: String,
    pub rect: (i32, i32, i32, i32),
    /// In the scrolling content.
    pub content: bool,
    /// The scrolling area it is in, when `content`, as for a target.
    pub pane: usize,
}

/// Where a drawing area's strokes go, inside its frame, in content
/// coordinates: a drawing area is never in the footer (MUI-055).
#[derive(Clone, Debug)]
pub(crate) struct PlanDrawing {
    /// The widget's ID: public.
    pub id: String,
    pub rect: (i32, i32, i32, i32),
    /// The scrolling area it is in, as for a target.
    pub pane: usize,
}

/// A scrolling area of its own, beside the one with the focus: a layout
/// region drawn side by side, or `Toolbar` above the others (MUI-070).
#[derive(Clone, Debug)]
pub(crate) struct Pane {
    pub ops: Vec<Op>,
    /// On the canvas: left, top, right, bottom.
    pub rect: (i32, i32, i32, i32),
    pub content_height: i32,
    /// Its column: left edge and width.
    pub column: (i32, i32),
    /// The region it draws, as an index of `regions::ordered`.
    pub region: usize,
    /// Its scroll offset, chosen once it is laid out.
    pub offset: u32,
}

/// Where a scrolling area is on the canvas, and how far its content moves
/// down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct View {
    pub x0: i32,
    pub x1: i32,
    pub top: i32,
    pub bottom: i32,
    pub dy: i32,
}

/// A laid-out document.
pub(crate) struct Plan {
    /// Header, buttons and footer, in canvas coordinates.
    pub fixed: Vec<Op>,
    /// The scrolling content, from 0 at the top of the content: the area
    /// with the focus, or, on a screen with layout regions drawn side by
    /// side or one at a time, the region with the focus, else `Main`.
    pub content: Vec<Op>,
    /// Canvas rows of the content area: `top..bottom`.
    pub area: (i32, i32),
    /// Canvas columns of the content area: `left..right`, the whole width
    /// unless regions stand side by side.
    pub area_x: (i32, i32),
    pub content_height: i32,
    /// The other scrolling areas: the regions drawn beside the one with
    /// the focus, and `Toolbar` (MUI-070). Empty otherwise.
    pub panes: Vec<Pane>,
    /// The scroll the controller's offset is: the region of the content
    /// area, as an index of `regions::ordered`, or the number of regions
    /// for the body drawn whole (0 on a screen without regions).
    pub pane_key: usize,
    /// The area holding [`Self::cursor_row`], as [`PlanTarget::pane`].
    pub cursor_pane: usize,
    /// What this frame drew of the layout regions; `None` without them.
    pub regions: Option<Drawn>,
    /// The focused list row, in content coordinates: `top..bottom`.
    pub focus: Option<(i32, i32)>,
    /// The focused tree or table row or selected tile, while its zone has
    /// the focus, in content coordinates: `top..bottom`. Activation needs it
    /// whole in view.
    pub item_focus: Option<(i32, i32)>,
    /// The list's cursor drawn as a row, whatever has the focus, in content
    /// coordinates: `top..bottom`. Enter and OK act on it only once it is
    /// drawn whole in view.
    pub cursor_row: Option<(i32, i32)>,
    /// The height of a tree or table row, when there is one: a page key
    /// moves as many rows as the content area shows.
    pub row_height: Option<i32>,
    /// The column: left edge and width.
    pub column: (i32, i32),
    /// Laid out right to left (UT-20): the scroll bar goes on the left.
    pub mirrored: bool,
    /// Rows and buttons, in drawing order.
    pub targets: Vec<PlanTarget>,
    /// Where each widget, the title and the product name were laid out.
    pub boxes: Vec<PlanBox>,
    /// Every drawing area, in document order.
    pub drawings: Vec<PlanDrawing>,
    /// Every instrument drawn as its text equivalent instead (MUI-056), in
    /// document order: its widget ID and kind.
    pub fallbacks: Vec<(String, manyui_core::InstrumentKind)>,
    /// Each text entry drawn as a box: its scroll (MUI-048).
    pub entry_scrolls: Vec<EntryScroll>,
    /// Where a press puts the caret in each enabled entry's box.
    pub entry_hits: Vec<EntryHit>,
    /// Every text area, in document order: its height and bounds (MUI-059
    /// TA-61).
    pub areas: Vec<text_area::AreaDrawn>,
    /// The focused text area's caret moves (TA-21).
    pub area_moves: Option<AreaMoves>,
    /// The caret bar of the focused text entry or area, as drawn.
    pub caret: Option<PlanCaret>,
    /// The open row menu, drawn over the frame (MUI-068 CM-18): its
    /// operations are the last of `fixed`. While it is open, it is the
    /// frame's only pointer target.
    pub menu: Option<crate::menu::MenuPlan>,
    /// Why a row menu closed by itself, said once (CM-13): its operations
    /// are the last of `fixed`.
    pub notice: Option<crate::menu::Notice>,
    /// Every masked field's box, in canvas coordinates when fixed or
    /// content coordinates otherwise: (fixed, x, y, w, h).
    #[cfg(test)]
    pub secrets: Vec<(bool, i32, i32, i32, i32)>,
    /// The whole text of each cut focused row and selected tile, as drawn
    /// under its tree, table or tiles.
    #[cfg(test)]
    pub named: Vec<String>,
    /// The columns each tree or table left out to fit.
    #[cfg(test)]
    pub hidden: Vec<usize>,
}

impl Plan {
    /// Where area `pane` is on the canvas, as [`PlanTarget::pane`] names
    /// it, with the content area scrolled to `offset`.
    pub(crate) fn view(&self, pane: usize, offset: u32) -> View {
        match pane.checked_sub(1).and_then(|index| self.panes.get(index)) {
            Some(other) => View {
                x0: other.rect.0,
                x1: other.rect.2,
                top: other.rect.1,
                bottom: other.rect.3,
                dy: other.rect.1 - other.offset as i32,
            },
            None => View {
                x0: self.area_x.0,
                x1: self.area_x.1,
                top: self.area.0,
                bottom: self.area.1,
                dy: self.area.0 - offset as i32,
            },
        }
    }
}

/// One field of host text as it is drawn (MUI-057): checked while the
/// renderer refuses missing glyphs, so that a refusal gives the offset in
/// the field itself, then prepared as the text renderers prepare it, its
/// controls escaped (and, when `literal`, its formatting characters too,
/// UT-13), in an isolate of its first-strong direction, else `base`
/// (UT-05, UT-10, UT-11). Fields joined into one text, such as a label, a
/// separator and a value, are each prepared first, so that none reorders
/// another. A line feed breaks the line when `breaks`; otherwise it is
/// escaped, as in a cell or a label.
pub(crate) fn field<'t>(
    engine: &TextEngine,
    base: manyui_core::Direction,
    text: &'t str,
    (literal, breaks): (bool, bool),
) -> Result<Cow<'t, str>, DrawError> {
    engine.check_field(text).map_err(text_error)?;
    let field = bidi::Field {
        base,
        literal,
        breaks,
        // No console placeholders or escapes: the raster renderer has
        // its own `MissingGlyphs`.
        ..bidi::Field::default()
    };
    Ok(bidi::prepare(text, field))
}

pub(crate) fn text_error(issue: TextIssue) -> DrawError {
    match issue {
        TextIssue::Glyph { script, offset } => DrawError::MissingGlyph { script, offset },
        TextIssue::Bidi => DrawError::Bidirectional,
        TextIssue::Control => DrawError::ControlCharacter,
    }
}

/// The IDs of the choices that may be drawn as buttons: one to three
/// trailing choices, each marked as an action (MUI-051). An option is
/// never a button. `fitting_buttons` then checks that they are short.
pub(crate) fn buttons(document: &Document) -> Vec<String> {
    // On a screen with layout regions, every choice is a row of its
    // region: a button at the bottom would act on a region the frame may
    // have collapsed (MUI-070 LR-10a).
    if !document.regions().is_empty() {
        return Vec::new();
    }
    fn walk<'a>(widget: &'a Widget, out: &mut Vec<Option<&'a Choice>>) {
        match widget {
            Widget::Group {
                label, children, ..
            } => {
                if !label.is_empty() {
                    out.push(None);
                }
                for child in children {
                    walk(child, out);
                }
            }
            Widget::Choice(choice) => out.push(Some(choice)),
            _ => out.push(None),
        }
    }
    let mut sequence = Vec::new();
    walk(document.root(), &mut sequence);
    // An option ends the trailing actions, as any other widget does.
    for entry in &mut sequence {
        if entry.is_some_and(|choice| !document.is_action(&choice.id)) {
            *entry = None;
        }
    }
    let trailing: Vec<&Choice> = sequence.iter().rev().map_while(|entry| *entry).collect();
    if (1..=3).contains(&trailing.len()) {
        trailing
            .iter()
            .rev()
            .map(|choice| choice.id.clone())
            .collect()
    } else {
        Vec::new()
    }
}

/// The text of a choice drawn as a button or a row, its label prepared
/// as a field (see [`field`]).
fn choice_text(
    engine: &TextEngine,
    document: &Document,
    choice: &Choice,
    labels: &Labels<'_>,
) -> Result<String, DrawError> {
    let literal = document.is_literal(&choice.id);
    let label = field(
        engine,
        document.base_direction(),
        &choice.label,
        (literal, true),
    )?;
    Ok(if choice.enabled {
        label.into_owned()
    } else {
        format!("{label} [{}]", labels.unavailable)
    })
}

/// The candidate buttons, if they are short actions that fit one row of
/// the column; none otherwise, so that they are drawn as list rows.
fn fitting_buttons(
    engine: &mut TextEngine,
    m: &Metrics,
    labels: &Labels<'_>,
    document: &Document,
    column_w: i32,
) -> Result<Vec<String>, DrawError> {
    let candidates = buttons(document);
    if candidates.is_empty() {
        return Ok(candidates);
    }
    let choices = document.choice_screen().choices;
    let mut total = 0;
    for id in &candidates {
        let Some(choice) = choices.iter().find(|choice| &choice.id == id) else {
            return Ok(Vec::new());
        };
        let text = choice_text(engine, document, choice, labels)?;
        if text.contains('\n') {
            return Ok(Vec::new());
        }
        let text_w = engine
            .width(Weight::Bold, m.body, &text)
            .map_err(text_error)?
            .ceil() as i32;
        if text_w > column_w / 4 {
            return Ok(Vec::new());
        }
        total += text_w + 4 * m.unit + m.unit + 4 * m.ring;
    }
    Ok(if total > column_w {
        Vec::new()
    } else {
        candidates
    })
}

/// How many operations, targets and drawing areas a builder held at some
/// point, so that what it laid out since can be mirrored (UT-20).
#[derive(Clone, Copy)]
struct Mark {
    ops: usize,
    targets: usize,
    drawings: usize,
}

struct Builder<'a, 'l> {
    engine: &'a mut TextEngine,
    m: Metrics,
    s: Scheme,
    labels: &'a Labels<'l>,
    x: i32,
    w: i32,
    y: i32,
    ops: Vec<Op>,
    /// The selected choice, and whether it has the focus.
    selected: Option<String>,
    list_focused: bool,
    /// Every choice's ID, in the order of `Document::choice_screen`.
    choice_ids: Vec<String>,
    targets: Vec<PlanTarget>,
    buttons: &'a [String],
    slots: &'a [SlotSize],
    focus: Option<(i32, i32)>,
    /// Laying out the footer, drawn on the surface colour.
    in_footer: bool,
    document: &'a Document,
    /// The document's base direction is right to left: mirror (UT-20).
    rtl: bool,
    /// The focused row or selected tile of each tree, table or tiles.
    items: Vec<Option<String>>,
    zone: Zone,
    /// A revision moved the selected choice, unacknowledged (KG-08d).
    cursor_moved: bool,
    /// The selected choice answers OK and Enter in a text entry (MUI-052).
    cursor_answers: bool,
    /// The next tree, table or tiles' index, in document order.
    collection: usize,
    item_focus: Option<(i32, i32)>,
    cursor_row: Option<(i32, i32)>,
    row_height: Option<i32>,
    /// The tiles' area height.
    tiles_h: i32,
    boxes: Vec<PlanBox>,
    drawings: Vec<PlanDrawing>,
    fallbacks: Vec<(String, manyui_core::InstrumentKind)>,
    /// The focused text entry's ID (MUI-048).
    entry_focus: Option<String>,
    /// Every text entry's ID, body then footer: the order of
    /// [`Target::Entry`].
    entry_ids: Vec<String>,
    /// Each text entry's scroll in the last frame.
    scrolls: &'a [EntryScroll],
    entry_scrolls: Vec<EntryScroll>,
    entry_hits: Vec<EntryHit>,
    /// The rows each text area is given, by ID (MUI-059 TA-61): its
    /// minimum when it is not named.
    area_heights: Vec<(String, usize)>,
    areas: Vec<text_area::AreaDrawn>,
    area_moves: Option<AreaMoves>,
    /// The caret bar of the focused text entry or area, as drawn.
    caret: Option<PlanCaret>,
    /// The column Up and Down keep in the focused text area.
    area_goal: Option<i32>,
    /// The scrolling area being laid out, as [`PlanTarget::pane`].
    pane: usize,
    /// The area holding the list's cursor row.
    cursor_pane: usize,
    /// The region whose title is marked, by group ID (MUI-070 LR-25).
    marked: Option<String>,
    #[cfg(test)]
    secrets: Vec<(bool, i32, i32, i32, i32)>,
    #[cfg(test)]
    named: Vec<String>,
    #[cfg(test)]
    hidden: Vec<usize>,
}

impl Builder<'_, '_> {
    fn mark(&self) -> Mark {
        Mark {
            ops: self.ops.len(),
            targets: self.targets.len(),
            drawings: self.drawings.len(),
        }
    }

    /// In a right-to-left document, mirror what was laid out since `mark`
    /// about the column (UT-20): its operations, its pointer targets and
    /// its drawing areas. A text entry's carets are placed by the entry
    /// itself.
    fn mirror_since(&mut self, mark: Mark) {
        if !self.rtl {
            return;
        }
        let axis = 2 * self.x + self.w;
        for op in &mut self.ops[mark.ops..] {
            op.mirror(axis);
        }
        for placed in &mut self.targets[mark.targets..] {
            placed.rect.0 = axis - placed.rect.0 - placed.rect.2;
        }
        for drawing in &mut self.drawings[mark.drawings..] {
            drawing.rect.0 = axis - drawing.rect.0 - drawing.rect.2;
        }
    }

    /// A paragraph that follows the text direction: from the column's
    /// right edge in a right-to-left document. For a widget's own text
    /// where the widget is not mirrored whole.
    fn text_block(
        &mut self,
        text: &str,
        weight: Weight,
        size: u16,
        colour: Rgb,
    ) -> Result<(), DrawError> {
        let mark = self.mark();
        self.paragraph(text, weight, size, colour)?;
        self.mirror_since(mark);
        Ok(())
    }

    /// One field of the document as drawn (see [`field`]).
    fn field<'t>(&self, text: &'t str, literal: bool) -> Result<Cow<'t, str>, DrawError> {
        field(
            self.engine,
            self.document.base_direction(),
            text,
            (literal, true),
        )
    }

    /// One field drawn on one line, such as a cell: a line feed in it is
    /// escaped.
    fn field_line<'t>(&self, text: &'t str, literal: bool) -> Result<Cow<'t, str>, DrawError> {
        field(
            self.engine,
            self.document.base_direction(),
            text,
            (literal, false),
        )
    }

    /// An instrument's trait with each text in it prepared as a field
    /// drawn on one line; keywords, which are left to right and hold no
    /// control, are unchanged.
    fn trait_field(
        &self,
        value: &manyui_core::TraitValue,
        literal: bool,
    ) -> Result<manyui_core::TraitValue, DrawError> {
        use manyui_core::TraitValue;
        Ok(match value {
            TraitValue::Text(text) => {
                TraitValue::Text(self.field_line(text, literal)?.into_owned())
            }
            TraitValue::Array(values) => TraitValue::Array(
                values
                    .iter()
                    .map(|value| self.trait_field(value, literal))
                    .collect::<Result<_, DrawError>>()?,
            ),
            other => other.clone(),
        })
    }

    /// Whether the host marks `widget` literal (UT-13).
    fn literal(&self, widget: &Widget) -> bool {
        self.document.is_literal(widget.id())
    }

    fn lines(
        &mut self,
        weight: Weight,
        size: u16,
        text: &str,
        width: i32,
    ) -> Result<Vec<Line>, DrawError> {
        self.engine
            .lines(weight, size, text, width.max(1) as f32)
            .map_err(text_error)
    }

    fn line_metrics(&self, size: u16) -> LineMetrics {
        if size == self.m.digits {
            self.m.digits_line
        } else if size == self.m.title {
            self.m.title_line
        } else if size == self.m.heading {
            self.m.heading_line
        } else {
            self.m.body_line
        }
    }

    /// Emit laid-out lines from `y` down; returns the height used.
    fn emit(
        &mut self,
        lines: Vec<Line>,
        x: i32,
        y: i32,
        weight: Weight,
        size: u16,
        colour: Rgb,
    ) -> i32 {
        let metrics = self.line_metrics(size);
        let mut top = y;
        for line in lines {
            self.ops.push(Op::Text {
                x,
                baseline: top + metrics.ascent,
                line,
                weight,
                size,
                colour,
            });
            top += metrics.height;
        }
        top - y
    }

    /// A paragraph across the column, then a gap.
    fn paragraph(
        &mut self,
        text: &str,
        weight: Weight,
        size: u16,
        colour: Rgb,
    ) -> Result<(), DrawError> {
        let lines = self.lines(weight, size, text, self.w)?;
        let height = self.emit(lines, self.x, self.y, weight, size, colour);
        self.y += height + self.m.unit;
        Ok(())
    }

    fn widget(&mut self, widget: &Widget) -> Result<(), DrawError> {
        let top = self.y;
        let mark = self.mark();
        self.widget_ops(widget)?;
        // A group's children are widgets of their own; text entries,
        // instruments and tiles mirror their parts themselves, since each
        // keeps one as it is (UT-20).
        let own = matches!(
            widget,
            Widget::Group { .. }
                | Widget::TextEntry { .. }
                | Widget::TextArea { .. }
                | Widget::Instrument { .. }
                | Widget::Tiles { .. }
        );
        if !own {
            self.mirror_since(mark);
        }
        let unlabelled = matches!(widget, Widget::Group { label, .. } if label.is_empty());
        if !unlabelled {
            self.boxes.push(PlanBox {
                id: widget.id().to_owned(),
                rect: (self.x, top, self.w, (self.y - top).max(0)),
                content: !self.in_footer,
                pane: self.pane,
            });
        }
        Ok(())
    }

    fn widget_ops(&mut self, widget: &Widget) -> Result<(), DrawError> {
        let (body, s, labels) = (self.m.body, self.s, self.labels);
        let literal = self.literal(widget);
        match widget {
            Widget::Group {
                id,
                label,
                children,
            } => {
                if !label.is_empty() {
                    let label = self.field(label, literal)?;
                    if self.marked.as_deref() == Some(id.as_str()) {
                        // The region that holds the focus (MUI-070 LR-25).
                        self.region_title(&label, true)?;
                    } else {
                        self.text_block(&label, Weight::Bold, self.m.heading, s.text)?;
                    }
                }
                for child in children {
                    self.widget(child)?;
                }
            }
            Widget::Text { text, .. } => {
                let text = self.field(text, literal)?;
                self.paragraph(&text, Weight::Regular, body, s.text)?;
            }
            Widget::Muted { text, .. } => {
                let text = self.field(text, literal)?;
                self.paragraph(&text, Weight::Regular, body, s.muted)?;
            }
            Widget::Warning { text, .. } => {
                let text = self.field(text, literal)?;
                self.warning(&text)?;
            }
            Widget::Field { label, value, .. } => {
                let label = self.field(label, literal)?;
                let value = self.field(value.display(labels), literal)?;
                let label_w = self.w * 2 / 5;
                let value_x = self.x + label_w + self.m.unit;
                let value_w = self.w - label_w - self.m.unit;
                let left = self.lines(Weight::Regular, body, &label, label_w)?;
                let right = self.lines(Weight::Regular, body, &value, value_w)?;
                let a = self.emit(left, self.x, self.y, Weight::Regular, body, s.muted);
                let b = self.emit(right, value_x, self.y, Weight::Regular, body, s.text);
                self.y += a.max(b) + self.m.unit / 2;
            }
            Widget::Check { label, state, .. } => {
                let (kind, colour) = match state {
                    CheckState::Passed => (MarkKind::Check, s.accent),
                    CheckState::Failed => (MarkKind::Cross, s.error),
                    CheckState::Skipped => (MarkKind::Dash, s.muted),
                    CheckState::Pending => (MarkKind::Ring, s.muted),
                };
                let label = self.field(label, literal)?;
                let text = format!("{label}{}{}", labels.separator, state.display(labels));
                self.marked(kind, colour, &text)?;
            }
            Widget::Step { label, state, .. } => {
                let (kind, colour) = match state {
                    StepState::Done => (MarkKind::Check, s.accent),
                    StepState::Failed => (MarkKind::Cross, s.error),
                    StepState::Started => (MarkKind::RingDot, s.accent),
                };
                let label = self.field(label, literal)?;
                self.marked(kind, colour, &label)?;
            }
            Widget::Choice(choice) => {
                if !self.buttons.contains(&choice.id) {
                    self.row(choice)?;
                }
            }
            Widget::Progress {
                label,
                done,
                total,
                unit,
                ..
            } => {
                let label = self.field(label, literal)?;
                let unit = unit
                    .as_deref()
                    .map(|unit| self.field(unit, literal))
                    .transpose()?;
                self.progress(&label, *done, *total, unit.as_deref())?;
            }
            Widget::Elapsed {
                label,
                seconds,
                running,
                frame,
                ..
            } => {
                // The time as text; the activity mark drawn, from `frame`.
                let label = self.field(label, literal)?;
                let time = elapsed_text_with(labels, &label, *seconds, false, 0);
                if *running {
                    self.marked(MarkKind::Activity(*frame % 4), s.accent, &time)?;
                } else {
                    self.paragraph(&time, Weight::Regular, body, s.text)?;
                }
            }
            Widget::SecretEntry {
                label,
                repeat,
                length,
                cursor,
                ..
            } => self.secret(label, literal, *repeat, *length, *cursor)?,
            Widget::Link { label, target, .. } => {
                let label = self.field(label, literal)?;
                let target = match target {
                    LinkTarget::Route(to) => LinkTarget::Route(self.field(to, false)?.into()),
                    LinkTarget::External(to) => LinkTarget::External(self.field(to, false)?.into()),
                };
                self.paragraph(&link_text(&label, &target), Weight::Regular, body, s.link)?;
            }
            Widget::Status {
                label, value, tone, ..
            } => {
                let label = self.field(label, literal)?;
                let value = self.field(value, literal)?;
                self.paragraph(
                    &status_text(&label, &value, *tone, labels),
                    Weight::Regular,
                    body,
                    s.text,
                )?;
            }
            Widget::Filter {
                label,
                options,
                selected,
                ..
            } => {
                let label = self.field(label, literal)?;
                let options = options
                    .iter()
                    .map(|option| {
                        Ok(FilterOption {
                            id: option.id.clone(),
                            label: self.field(&option.label, literal)?.into_owned(),
                        })
                    })
                    .collect::<Result<Vec<_>, DrawError>>()?;
                self.paragraph(
                    &filter_text_with(labels, &label, &options, selected.as_deref()),
                    Weight::Regular,
                    body,
                    s.text,
                )?;
            }
            Widget::Pager {
                label,
                previous,
                next,
                ..
            } => {
                let label = self.field(label, literal)?;
                self.paragraph(
                    &pager_text(&label, *previous, *next),
                    Weight::Regular,
                    body,
                    s.text,
                )?;
            }
            Widget::Untrusted { label, lines, .. } => {
                let label = self.field(label, literal)?;
                let heading = format!(
                    "{label} ({}){}",
                    labels.untrusted,
                    labels.separator.trim_end()
                );
                self.paragraph(&heading, Weight::Bold, body, s.muted)?;
                // Escaped totally and visibly, never applied (UT-12).
                for line in lines {
                    let line = self.field(line, true)?;
                    self.paragraph(&line, Weight::Regular, body, s.muted)?;
                }
            }
            Widget::Drawing {
                id, name, strokes, ..
            } => {
                let name = self.field(name, literal)?;
                self.drawing(id, &name, strokes)?;
            }
            Widget::Instrument {
                id,
                kind,
                name,
                text,
                display,
                ranges,
                traits,
            } => {
                // The name, the text, the display and every text trait (a
                // unit, a bar's or a tier's name) are fields of their own.
                let name = self.field(name, literal)?;
                let text = self.field(text, literal)?;
                let display = display
                    .as_deref()
                    .map(|display| self.field_line(display, literal))
                    .transpose()?;
                let traits = traits
                    .iter()
                    .map(|(key, value)| Ok((key.clone(), self.trait_field(value, literal)?)))
                    .collect::<Result<Vec<_>, DrawError>>()?;
                self.instrument(
                    id,
                    *kind,
                    (&name, &text, display.as_deref()),
                    ranges,
                    &traits,
                )?;
            }
            Widget::TextEntry { .. } => self.text_entry(widget)?,
            Widget::TextArea { .. } => self.text_area(widget)?,
            Widget::Slot { id } => {
                let slots = self.slots;
                let Some(index) = slots.iter().position(|slot| slot.id == *id) else {
                    return Err(DrawError::OnScreenOnly);
                };
                let slot = &slots[index];
                let x = if slot.centred {
                    self.x + (self.w - slot.w).max(0) / 2
                } else if self.rtl {
                    // At the start: the right edge (UT-20).
                    self.x + self.w - slot.w
                } else {
                    self.x
                };
                self.ops.push(Op::Slot {
                    index,
                    x,
                    y: self.y,
                });
                self.y += slot.h + self.m.unit;
            }
            Widget::Tree { .. } | Widget::Table { .. } => self.list(widget)?,
            Widget::Tiles { .. } => self.tiles(widget)?,
        }
        Ok(())
    }

    /// A mark, then text beside it.
    fn marked(&mut self, kind: MarkKind, colour: Rgb, text: &str) -> Result<(), DrawError> {
        let line = self.m.body_line.height;
        let size = line * 4 / 5;
        let indent = line + self.m.unit / 2;
        let lines = self.lines(Weight::Regular, self.m.body, text, self.w - indent)?;
        self.ops.push(Op::Mark {
            kind,
            x: self.x,
            y: self.y + (line - size) / 2,
            size,
            colour,
            inner: colour,
        });
        let height = self.emit(
            lines,
            self.x + indent,
            self.y,
            Weight::Regular,
            self.m.body,
            self.s.text,
        );
        self.y += height + self.m.unit / 2;
        Ok(())
    }

    fn warning(&mut self, text: &str) -> Result<(), DrawError> {
        let (m, s) = (self.m, self.s);
        let text = if self.labels.warning.is_empty() {
            text.to_owned()
        } else {
            format!("{}{}{text}", self.labels.warning, self.labels.separator)
        };
        let icon = m.body_line.height;
        let stripe = m.ring * 2;
        // A box that stands out from the band it is in.
        let box_colour = if self.in_footer {
            s.background
        } else {
            s.surface
        };
        let text_x = self.x + stripe + m.unit + icon + m.unit;
        let lines = self.lines(
            Weight::Regular,
            m.body,
            &text,
            self.x + self.w - m.unit - text_x,
        )?;
        let height = (lines.len() as i32 * m.body_line.height).max(icon) + 2 * m.unit;
        self.ops.push(Op::RoundRect {
            x: self.x,
            y: self.y,
            w: self.w,
            h: height,
            radius: m.radius,
            colour: box_colour,
        });
        self.ops.push(Op::Rect {
            x: self.x,
            y: self.y,
            w: stripe,
            h: height,
            colour: s.warning,
        });
        self.ops.push(Op::Mark {
            kind: MarkKind::Warning,
            x: self.x + stripe + m.unit,
            y: self.y + m.unit,
            size: icon,
            colour: s.warning,
            inner: box_colour,
        });
        let y = self.y + m.unit;
        self.emit(lines, text_x, y, Weight::Regular, m.body, s.text);
        self.y += height + m.unit;
        Ok(())
    }

    /// A choice as a full-width list row.
    fn row(&mut self, choice: &Choice) -> Result<(), DrawError> {
        let (m, s) = (self.m, self.s);
        let selected = choice.enabled && self.selected.as_deref() == Some(choice.id.as_str());
        let focused = selected && self.list_focused;
        let text = choice_text(self.engine, self.document, choice, self.labels)?;
        let dot = m.body_line.height * 3 / 4;
        let text_x = self.x + m.unit + dot + m.unit;
        let lines = self.lines(
            Weight::Regular,
            m.body,
            &text,
            self.x + self.w - m.unit - text_x,
        )?;
        let height = lines.len() as i32 * m.body_line.height + m.unit;
        // The dot marks the list's cursor whenever Enter or OK would act on
        // it: in the list, and an option from OK or a text entry. Where
        // nothing acts on it (from Back, a tree, table or tiles, or an
        // action from outside the list), every ring is empty, so that the
        // first enabled choice, the cursor by default, never reads as the
        // current option (the owner, 2026-12-26). A cursor a revision moved
        // keeps its highlight and an empty ring until a press confirms it
        // (KG-08d): the dot appearing is what that press shows.
        let (moved, answers) = (self.cursor_moved, self.cursor_answers);
        let marked = selected && picks_cursor(self.document, self.zone, &choice.id, moved, answers);
        let (fill, colour, mark, mark_colour) = match (choice.enabled, focused, marked) {
            (true, true, true) => (Some(s.accent), s.on_accent, MarkKind::RingDot, s.on_accent),
            (true, true, false) => (Some(s.accent), s.on_accent, MarkKind::Ring, s.on_accent),
            (true, false, true) => (Some(s.surface), s.text, MarkKind::RingDot, s.accent),
            (true, false, false) => (Some(s.surface), s.text, MarkKind::Ring, s.text),
            (false, _, _) => (None, s.muted, MarkKind::Ring, s.muted),
        };
        if selected {
            self.cursor_row = Some((self.y, self.y + height));
            self.cursor_pane = self.pane;
        }
        let index = self.choice_ids.iter().position(|id| *id == choice.id);
        if let Some(index) = index.filter(|_| choice.enabled) {
            self.targets.push(PlanTarget {
                target: Target::Row(index),
                id: choice.id.clone(),
                widget: String::new(),
                rect: (self.x, self.y, self.w, height),
                content: true,
                pane: self.pane,
            });
        }
        // Keep the ring outside the row inside the column.
        let ring = m.ring;
        if focused {
            self.focus_ring(self.x, self.y, self.w, height);
            self.focus = Some((self.y - 2 * ring, self.y + height + 2 * ring));
        }
        if let Some(fill) = fill {
            self.ops.push(Op::RoundRect {
                x: self.x,
                y: self.y,
                w: self.w,
                h: height,
                radius: m.radius,
                colour: fill,
            });
        }
        self.ops.push(Op::Mark {
            kind: mark,
            x: self.x + m.unit,
            y: self.y + (m.unit + m.body_line.height - dot) / 2,
            size: dot,
            colour: mark_colour,
            inner: mark_colour,
        });
        let y = self.y + m.unit / 2;
        self.emit(lines, text_x, y, Weight::Regular, m.body, colour);
        self.y += height + m.unit / 2 + 2 * ring;
        Ok(())
    }

    /// A ring around a box, with a gap of background: focus never relies
    /// on the fill colour alone.
    fn focus_ring(&mut self, x: i32, y: i32, w: i32, h: i32) {
        let (ring, radius) = (self.m.ring, self.m.radius);
        self.ops.push(Op::RoundRect {
            x: x - 2 * ring,
            y: y - 2 * ring,
            w: w + 4 * ring,
            h: h + 4 * ring,
            radius: radius + 2.0 * ring as f32,
            colour: self.s.focus,
        });
        self.ops.push(Op::RoundRect {
            x: x - ring,
            y: y - ring,
            w: w + 2 * ring,
            h: h + 2 * ring,
            radius: radius + ring as f32,
            colour: self.s.background,
        });
    }

    fn progress(
        &mut self,
        label: &str,
        done: u64,
        total: Option<u64>,
        unit: Option<&str>,
    ) -> Result<(), DrawError> {
        let (m, s) = (self.m, self.s);
        if !label.is_empty() {
            let lines = self.lines(Weight::Regular, m.body, label, self.w)?;
            self.y += self.emit(lines, self.x, self.y, Weight::Regular, m.body, s.text);
        }
        let amount = progress_amount(done, total, unit);
        let amount_w = self
            .engine
            .width(Weight::Regular, m.body, &amount)
            .map_err(text_error)?
            .ceil() as i32;
        let bar_w = self.w - amount_w - m.unit;
        if bar_w < 4 * m.unit {
            return Err(DrawError::TooSmall);
        }
        let line = m.body_line.height;
        let bar_h = m.unit;
        let bar_y = self.y + (line - bar_h) / 2;
        self.ops.push(Op::RoundRect {
            x: self.x,
            y: bar_y,
            w: bar_w,
            h: bar_h,
            radius: bar_h as f32 / 2.0,
            colour: s.muted,
        });
        self.ops.push(Op::RoundRect {
            x: self.x + m.border,
            y: bar_y + m.border,
            w: bar_w - 2 * m.border,
            h: bar_h - 2 * m.border,
            radius: (bar_h - 2 * m.border) as f32 / 2.0,
            colour: s.surface,
        });
        if let Some(total) = total.filter(|total| *total > 0) {
            let done = done.min(total);
            let filled = (u128::from(bar_w as u64) * u128::from(done) / u128::from(total)) as i32;
            if filled > 0 {
                self.ops.push(Op::RoundRect {
                    x: self.x,
                    y: bar_y,
                    w: filled,
                    h: bar_h,
                    radius: bar_h as f32 / 2.0,
                    colour: s.accent,
                });
            }
        }
        let lines = self.lines(Weight::Regular, m.body, &amount, amount_w + 1)?;
        self.emit(
            lines,
            self.x + self.w - amount_w,
            self.y,
            Weight::Regular,
            m.body,
            s.text,
        );
        self.y += line + m.unit;
        Ok(())
    }

    /// A drawing area (MUI-055): its name, then a framed area as wide as
    /// the column and as high as the tiles' area, holding the strokes.
    /// The text equivalent is for the accessibility tree.
    fn drawing(&mut self, id: &str, name: &str, strokes: &[Stroke]) -> Result<(), DrawError> {
        let (m, s) = (self.m, self.s);
        self.paragraph(name, Weight::Regular, m.body, s.muted)?;
        let (x, y, w, h) = (self.x, self.y, self.w, self.tiles_h);
        let b = m.border;
        self.ops.push(Op::Rect {
            x,
            y,
            w,
            h,
            colour: s.muted,
        });
        let inner = (x + b, y + b, w - 2 * b, h - 2 * b);
        self.ops.push(Op::Rect {
            x: inner.0,
            y: inner.1,
            w: inner.2,
            h: inner.3,
            colour: s.surface,
        });
        self.ops.push(Op::Strokes {
            x: inner.0,
            y: inner.1,
            w: inner.2,
            h: inner.3,
            strokes: strokes.to_vec(),
            widths: (b as f32, 2.0 * m.unit as f32),
            ink: s.text,
            id: Some(id.to_owned()),
        });
        self.drawings.push(PlanDrawing {
            id: id.to_owned(),
            rect: inner,
            pane: self.pane,
        });
        self.y += h + m.unit;
        Ok(())
    }

    /// A masked field: its label, then a box with one dot per character
    /// typed, drawn as shapes (MUI-047). Only the count reaches here.
    fn secret(
        &mut self,
        label: &str,
        literal: bool,
        repeat: Option<SecretRepeat>,
        length: u32,
        cursor: bool,
    ) -> Result<(), DrawError> {
        let (m, s) = (self.m, self.s);
        let entry = match repeat {
            None => "",
            Some(SecretRepeat::First) => " (1/2)",
            Some(SecretRepeat::Second) => " (2/2)",
        };
        if !label.is_empty() {
            // Never a replacement inside a masked field: refused whole.
            let missing = self.engine.set_missing(MissingGlyphs::Refuse);
            let lines = self.field(label, literal).and_then(|label| {
                let text = format!("{label}{entry}");
                self.lines(Weight::Regular, m.body, &text, self.w)
            });
            self.engine.set_missing(missing);
            let lines = lines?;
            self.y += self.emit(lines, self.x, self.y, Weight::Regular, m.body, s.text);
        }
        let line = m.body_line.height;
        let h = line + m.unit;
        let (x, y, w) = (self.x, self.y, self.w);
        // While OK or Back has the focus, the box loses its focus colour,
        // so that Enter's target is never in doubt; the caret stays, since
        // typing still goes to the field.
        let ringed = cursor && self.list_focused;
        let edge = if ringed { m.ring } else { m.border };
        self.ops.push(Op::RoundRect {
            x,
            y,
            w,
            h,
            radius: m.radius,
            colour: if ringed { s.focus } else { s.muted },
        });
        self.ops.push(Op::RoundRect {
            x: x + edge,
            y: y + edge,
            w: w - 2 * edge,
            h: h - 2 * edge,
            radius: (m.radius - edge as f32).max(0.0),
            colour: s.background,
        });
        let dot = (i32::from(m.body) / 2).max(4);
        let step = dot + dot * 3 / 5;
        let caret = m.ring;
        let room = w - 2 * m.unit - caret - m.unit;
        let fit = (room / step).max(1) as u32;
        let (dots, plus) = if length > fit {
            (fit - 1, true)
        } else {
            (length, false)
        };
        let dot_y = y + (h - dot) / 2;
        let mut pen = x + m.unit;
        for _ in 0..dots {
            self.ops.push(Op::Mark {
                kind: MarkKind::Dot,
                x: pen,
                y: dot_y,
                size: dot,
                colour: s.text,
                inner: s.text,
            });
            pen += step;
        }
        if plus {
            self.ops.push(Op::Mark {
                kind: MarkKind::Plus,
                x: pen,
                y: dot_y,
                size: dot,
                colour: s.text,
                inner: s.text,
            });
            pen += step;
        }
        if cursor {
            let caret_h = line * 4 / 5;
            self.ops.push(Op::Rect {
                x: pen,
                y: y + (h - caret_h) / 2,
                w: caret,
                h: caret_h,
                colour: s.text,
            });
        }
        #[cfg(test)]
        self.secrets.push((false, x, y, w, h));
        self.y += h + m.unit;
        Ok(())
    }
}

/// The content column for a canvas `width` pixels wide: left edge and
/// width.
pub(crate) fn column(m: &Metrics, width: u32) -> Result<(i32, i32), DrawError> {
    let width = width as i32;
    let margin = (m.unit * 3).min(width / 16).max(m.unit);
    let column_w = (i32::from(m.body) * 46).min(width - 2 * margin);
    if column_w < i32::from(m.body) * 12 {
        return Err(DrawError::TooSmall);
    }
    Ok(((width - column_w) / 2, column_w))
}

/// The tiles' area on a `width` × `height` canvas: the column's width by
/// half the height, at least three body lines; hosts lay tiles out for
/// it (MUI-037).
pub(crate) fn tiles_size(m: &Metrics, width: u32, height: u32) -> Result<(i32, i32), DrawError> {
    let (_, column_w) = column(m, width)?;
    Ok((column_w, (height as i32 / 2).max(3 * m.body_line.height)))
}

/// Lay `document` out for a `width` × `height` canvas. `slots` gives the
/// room of each slot's private content; without it, a slot is refused.
///
/// On a screen with layout regions arranged side by side or one at a time
/// (MUI-070), the regions are laid out in panes; where that cannot be
/// drawn (a region bar wider than the column, a toolbar holding the focus
/// and taller than a third of the canvas), they are drawn stacked, as
/// groups are (LR-14). A toolbar taller than that which does not hold the
/// focus is collapsed into the region bar first (LR-11).
pub(crate) fn plan<'f>(
    engine: &mut TextEngine,
    look: &Look,
    labels: &Labels<'_>,
    (document, slots): (&Document, &[SlotSize]),
    focus: impl Into<Focus<'f>>,
    size: (u32, u32),
) -> Result<Plan, DrawError> {
    let focus = focus.into();
    let row = focus.regions.and_then(|frame| match &frame.arrangement {
        Arrangement::Arranged(row) => Some(row.clone()),
        Arrangement::Stacked => None,
    });
    if let Some(row) = row {
        let input = (document, slots);
        match lay_out_sized(engine, look, labels, input, &focus, size, Some(&row))? {
            Laid::Plan(plan) => return Ok(*plan),
            Laid::Stacked => {}
            Laid::WithoutToolbar => {
                let row = row.without_toolbar();
                let laid = lay_out_sized(engine, look, labels, input, &focus, size, Some(&row))?;
                if let Laid::Plan(plan) = laid {
                    return Ok(*plan);
                }
            }
        }
    }
    match lay_out_sized(engine, look, labels, (document, slots), &focus, size, None)? {
        Laid::Plan(plan) => Ok(*plan),
        // Never given for the stacked arrangement.
        Laid::Stacked | Laid::WithoutToolbar => Err(DrawError::TooSmall),
    }
}

/// What an arrangement gave.
enum Laid {
    Plan(Box<Plan>),
    /// The regions cannot be drawn so: draw them stacked.
    Stacked,
    /// `Toolbar` takes more than a third of the height without holding the
    /// focus: collapse it into the region bar (LR-11).
    WithoutToolbar,
}

/// [`lay_out_plan`], each text area given its share of the height left in
/// its region or the body (MUI-059 TA-61). The areas first get the rows
/// the previous frame gave them (`Focus::scrolls`), so that a frame whose
/// shares did not change, such as one more key typed, is laid out once;
/// otherwise once more with the shares, from the rows already wrapped. A
/// full-view document that does not fit then is refused (TA-64).
fn lay_out_sized(
    engine: &mut TextEngine,
    look: &Look,
    labels: &Labels<'_>,
    input: (&Document, &[SlotSize]),
    focus: &Focus<'_>,
    size: (u32, u32),
    row: Option<&Row>,
) -> Result<Laid, DrawError> {
    let given: Vec<(String, usize)> = focus
        .scrolls
        .iter()
        .filter(|scroll| scroll.rows > 0)
        .map(|scroll| (scroll.id.clone(), scroll.rows))
        .collect();
    let laid = lay_out_plan(engine, look, labels, input, focus, size, row, &given)?;
    let Laid::Plan(plan) = laid else {
        return Ok(laid);
    };
    if plan.areas.is_empty() {
        return Ok(Laid::Plan(plan));
    }
    let line = look.metrics.body_line.height;
    let regions = regions::ordered(input.0);
    let heights = share_heights(&plan, &regions, line);
    let same = plan
        .areas
        .iter()
        .zip(&heights)
        .all(|(area, (_, height))| area.height == *height);
    let plan = if same {
        plan
    } else {
        match lay_out_plan(engine, look, labels, input, focus, size, row, &heights)? {
            Laid::Plan(plan) => plan,
            other => return Ok(other),
        }
    };
    // A full-view document is never scrolled (FV-06, TA-64): its areas
    // hold their whole values, and the page must hold them.
    if input.0.requires_full_view() && plan.content_height > plan.area.1 - plan.area.0 {
        return Err(DrawError::TooSmall);
    }
    Ok(Laid::Plan(plan))
}

/// The rows each text area of `plan` takes (MUI-059 TA-61): in each
/// scrolling area, the height left once every other widget has its own,
/// in whole rows, shared among the areas there as [`text_area::share`]
/// says; nothing more than its minimum in `Toolbar`, which is as high as
/// its content.
pub(crate) fn share_heights(
    plan: &Plan,
    regions: &[regions::Region<'_>],
    line: i32,
) -> Vec<(String, usize)> {
    let mut heights: Vec<(String, usize)> = plan
        .areas
        .iter()
        .map(|area| (area.id.clone(), area.min))
        .collect();
    let mut panes: Vec<usize> = plan.areas.iter().map(|area| area.pane).collect();
    panes.sort_unstable();
    panes.dedup();
    let line = line.max(1);
    for pane in panes {
        let (visible, content) = match pane.checked_sub(1).and_then(|at| plan.panes.get(at)) {
            Some(other) => {
                let toolbar = regions
                    .get(other.region)
                    .is_some_and(|region| region.role == manyui_core::RegionRole::Toolbar);
                if toolbar {
                    continue;
                }
                (other.rect.3 - other.rect.1, other.content_height)
            }
            None => (plan.area.1 - plan.area.0, plan.content_height),
        };
        let here: Vec<usize> = (0..plan.areas.len())
            .filter(|&at| plan.areas[at].pane == pane)
            .collect();
        let given: i32 = here
            .iter()
            .map(|&at| plan.areas[at].height as i32 * line)
            .sum();
        let least: i32 = here.iter().map(|&at| plan.areas[at].min as i32).sum();
        let rows = ((visible - (content - given)) / line).max(0);
        let extra = (rows - least).max(0) as usize;
        let areas: Vec<&text_area::AreaDrawn> = here.iter().map(|&at| &plan.areas[at]).collect();
        for (&at, height) in here.iter().zip(text_area::share(&areas, extra)) {
            heights[at].1 = height;
        }
    }
    heights
}

/// Lay `document` out for a `width` × `height` canvas, its regions in
/// `row` when they are arranged, else stacked or as plain groups, each
/// text area of `heights` that many rows high.
#[allow(clippy::too_many_arguments)]
fn lay_out_plan(
    engine: &mut TextEngine,
    look: &Look,
    labels: &Labels<'_>,
    (document, slots): (&Document, &[SlotSize]),
    focus: &Focus<'_>,
    (width, height): (u32, u32),
    row: Option<&Row>,
    heights: &[(String, usize)],
) -> Result<Laid, DrawError> {
    // The screen's direction and language (UT-03, UT-04), and the host's
    // labels prepared once, each as a field.
    engine.set_base(document.base_direction());
    engine.set_language(document.lang());
    let label_field = bidi::Field {
        base: document.base_direction(),
        literal: false,
        breaks: true,
        // No console placeholders or escapes: the raster renderer has
        // its own `MissingGlyphs`.
        ..bidi::Field::default()
    };
    let label_texts =
        bidi::LabelTexts::new(labels, |text| bidi::prepare(text, label_field).into_owned());
    let labels = &label_texts.labels();
    let choices = document.choice_screen().choices;
    let (ok, back) = crate::controller::chrome(document);
    let (m, scheme, product) = (look.metrics, look.scheme, look.product.as_deref());
    let (column_x, column_w) = column(&m, width)?;
    let (width, height) = (width as i32, height as i32);
    let buttons = fitting_buttons(engine, &m, labels, document, column_w)?;
    let (_, tiles_h) = tiles_size(&m, width as u32, height as u32)?;
    let mut builder = Builder {
        engine,
        m,
        s: scheme,
        labels,
        x: column_x,
        w: column_w,
        y: 0,
        ops: Vec::new(),
        selected: focus.selected.map(str::to_owned),
        list_focused: focus.zone == Zone::Choices,
        choice_ids: choices.iter().map(|choice| choice.id.clone()).collect(),
        targets: Vec::new(),
        buttons: &buttons,
        slots,
        focus: None,
        in_footer: false,
        document,
        rtl: document.base_direction() == manyui_core::Direction::Rtl,
        items: focus
            .items
            .iter()
            .map(|item| item.map(str::to_owned))
            .collect(),
        zone: focus.zone,
        cursor_moved: focus.cursor_moved,
        cursor_answers: focus.cursor_answers,
        collection: 0,
        item_focus: None,
        cursor_row: None,
        row_height: None,
        tiles_h,
        boxes: Vec::new(),
        drawings: Vec::new(),
        fallbacks: Vec::new(),
        entry_focus: focus.entry.map(str::to_owned),
        entry_ids: crate::controller::text_entries(document)
            .iter()
            .map(|widget| widget.id().to_owned())
            .collect(),
        scrolls: focus.scrolls,
        entry_scrolls: Vec::new(),
        entry_hits: Vec::new(),
        area_heights: heights.to_vec(),
        areas: Vec::new(),
        area_moves: None,
        caret: None,
        area_goal: focus.goal,
        pane: 0,
        cursor_pane: 0,
        marked: None,
        #[cfg(test)]
        secrets: Vec::new(),
        #[cfg(test)]
        named: Vec::new(),
        #[cfg(test)]
        hidden: Vec::new(),
    };

    // Header: the logo and the product's name on the surface colour.
    let mut fixed = Vec::new();
    let mut header_h = 0;
    let product = product.filter(|p| !p.is_empty());
    if product.is_some() || look.logo.is_some() {
        let (logo_w, logo_h) = look.logo.as_ref().map_or((0, 0), |logo| {
            (logo.width as i32 + m.unit, logo.height as i32)
        });
        let lines = match product {
            Some(product) => {
                let product = builder.field(product, false)?;
                builder.lines(Weight::Bold, m.heading, &product, column_w - logo_w)?
            }
            None => Vec::new(),
        };
        let text_h = lines.len() as i32 * m.heading_line.height;
        let inner = text_h.max(logo_h);
        header_h = inner + 2 * m.unit;
        if let Some(logo) = &look.logo {
            // At the start of the column: its right edge in a right-to-left
            // document (UT-20), the name before it.
            let x = if builder.rtl {
                column_x + column_w - logo.width as i32
            } else {
                column_x
            };
            builder.ops.push(Op::Logo {
                x,
                y: m.unit + (inner - logo_h) / 2,
            });
        }
        fixed.push(Op::Rect {
            x: 0,
            y: 0,
            w: width,
            h: header_h,
            colour: scheme.surface,
        });
        fixed.push(Op::Rect {
            x: 0,
            y: header_h - m.border,
            w: width,
            h: m.border,
            colour: scheme.muted,
        });
        let mut header = std::mem::take(&mut builder.ops);
        let mark = builder.mark();
        builder.emit(
            lines,
            column_x + logo_w,
            m.unit + (inner - text_h) / 2,
            Weight::Bold,
            m.heading,
            scheme.text,
        );
        builder.mirror_since(mark);
        fixed.append(&mut header);
        fixed.append(&mut builder.ops);
        if product.is_some() {
            builder.boxes.push(PlanBox {
                id: "manyui.product".into(),
                rect: (column_x, 0, column_w, header_h),
                content: false,
                pane: 0,
            });
        }
    }

    // Footer: always shown whole, at the bottom.
    let mut footer_h = 0;
    if !document.footer().is_empty() {
        builder.y = m.unit;
        builder.in_footer = true;
        for widget in document.footer() {
            builder.widget(widget)?;
        }
        builder.in_footer = false;
        footer_h = builder.y;
        let top = height - footer_h;
        let mut ops = std::mem::take(&mut builder.ops);
        for op in &mut ops {
            op.shift(top);
        }
        fixed.push(Op::Rect {
            x: 0,
            y: top,
            w: width,
            h: footer_h,
            colour: scheme.surface,
        });
        fixed.push(Op::Rect {
            x: 0,
            y: top,
            w: width,
            h: m.border,
            colour: scheme.muted,
        });
        #[cfg(test)]
        for secret in &mut builder.secrets {
            *secret = (true, secret.1, secret.2 + top, secret.3, secret.4);
        }
        for placed in builder.boxes.iter_mut().filter(|placed| !placed.content) {
            placed.rect.1 += top;
        }
        if let Some(caret) = builder.caret.as_mut().filter(|caret| !caret.content) {
            caret.rect.1 += top;
        }
        // A text entry's box: the only targets of the footer.
        for placed in builder.targets.iter_mut().filter(|placed| !placed.content) {
            placed.rect.1 += top;
        }
        fixed.append(&mut ops);
        if !document.regions().is_empty() {
            // A labelled group, not a landmark (MUI-070 §3, LR-34a).
            builder.boxes.push(PlanBox {
                id: "manyui.footer".into(),
                rect: (0, top, width, footer_h),
                content: false,
                pane: 0,
            });
        }
    }

    // Buttons: at the bottom right of the column, above the footer: Back,
    // the document's actions, then OK. Mirrored in a right-to-left
    // document (UT-20): at the bottom left, OK first, as the platforms
    // put the primary action on the left there.
    let mut actions_h = 0;
    if !buttons.is_empty() || ok || back {
        // Each: target, ID, text, enabled, focused.
        let mut entries: Vec<(Target, String, String, bool, bool)> = Vec::new();
        if back {
            entries.push((
                Target::Back,
                "manyui.back".into(),
                labels.back.to_owned(),
                true,
                focus.zone == Zone::Back,
            ));
        }
        for id in &buttons {
            let Some(index) = choices.iter().position(|choice| &choice.id == id) else {
                continue;
            };
            let choice = &choices[index];
            let focused = choice.enabled
                && focus.zone == Zone::Choices
                && focus.selected == Some(choice.id.as_str());
            entries.push((
                Target::Button(index),
                choice.id.clone(),
                choice_text(builder.engine, document, choice, labels)?,
                choice.enabled,
                focused,
            ));
        }
        if ok {
            entries.push((
                Target::Ok,
                "manyui.ok".into(),
                labels.ok.to_owned(),
                true,
                focus.zone == Zone::Ok,
            ));
        }
        let mut laid = Vec::new();
        for (target, id, text, enabled, focused) in entries {
            let lines = builder.lines(Weight::Bold, m.body, &text, column_w)?;
            if lines.len() != 1 {
                return Err(DrawError::TooSmall);
            }
            let text_w = lines[0].width.ceil() as i32;
            laid.push((target, id, enabled, focused, lines, text_w + 4 * m.unit));
        }
        let button_h = m.body_line.height + m.unit + m.unit / 2;
        actions_h = button_h + 2 * m.unit + 4 * m.ring;
        let total: i32 = laid.iter().map(|entry| entry.5 + m.unit + 4 * m.ring).sum();
        if total > column_w {
            return Err(DrawError::TooSmall);
        }
        let y = height - footer_h - actions_h + m.unit + 2 * m.ring;
        let mut x = column_x + column_w - total + m.unit + 2 * m.ring;
        let mark = builder.mark();
        for (target, id, enabled, focused, lines, w) in laid {
            if focused {
                builder.focus_ring(x, y, w, button_h);
            }
            let (fill, colour) = match (enabled, focused) {
                (true, true) => (scheme.accent, scheme.on_accent),
                (true, false) => (scheme.surface, scheme.text),
                (false, _) => (scheme.surface, scheme.muted),
            };
            if !focused {
                builder.ops.push(Op::RoundRect {
                    x,
                    y,
                    w,
                    h: button_h,
                    radius: m.radius,
                    colour: scheme.muted,
                });
            }
            let inset = if focused { 0 } else { m.border };
            builder.ops.push(Op::RoundRect {
                x: x + inset,
                y: y + inset,
                w: w - 2 * inset,
                h: button_h - 2 * inset,
                radius: (m.radius - inset as f32).max(0.0),
                colour: fill,
            });
            let text_w = lines[0].width.ceil() as i32;
            builder.emit(
                lines,
                x + (w - text_w) / 2,
                y + (button_h - m.body_line.height) / 2,
                Weight::Bold,
                m.body,
                colour,
            );
            if enabled {
                builder.targets.push(PlanTarget {
                    target,
                    id,
                    widget: String::new(),
                    rect: (x, y, w, button_h),
                    content: false,
                    pane: 0,
                });
            }
            x += w + m.unit + 4 * m.ring;
        }
        builder.mirror_since(mark);
        fixed.append(&mut builder.ops);
    }

    // The region bar, above the buttons, naming the regions collapsed
    // into it (MUI-070 LR-12); never cut: one wider than the column makes
    // the frame stacked.
    let regions = regions::ordered(document);
    let mut bar = None;
    if let Some(row) = row.filter(|row| !row.collapsed.is_empty()) {
        let bottom = height - footer_h - actions_h;
        let Some(laid) = builder.region_bar(&regions, row, (bottom, width))? else {
            return Ok(Laid::Stacked);
        };
        fixed.append(&mut builder.ops);
        bar = Some(laid);
    }
    let bar_h = bar.as_ref().map_or(0, |bar| bar.height);
    // The buttons' targets go after the rows', in drawing order.
    let button_targets = std::mem::take(&mut builder.targets);

    let area = (header_h, height - footer_h - actions_h - bar_h);
    if area.1 - area.0 < 3 * m.body_line.height {
        return Err(DrawError::TooSmall);
    }

    let marked = focus
        .regions
        .and_then(|frame| frame.marked)
        .and_then(|index| regions.get(index));
    builder.marked = marked.map(|region| region.id.to_owned());
    let footer_rect = (!document.regions().is_empty() && footer_h > 0).then_some((
        0,
        height - footer_h,
        width,
        footer_h,
    ));
    let laid = match (row, focus.regions) {
        (Some(row), Some(frame)) => {
            let room = (area, (width, height));
            match builder.panes(&regions, frame, row, room)? {
                panes::Outcome::Panes(panes) => Some(panes),
                panes::Outcome::Stacked => return Ok(Laid::Stacked),
                panes::Outcome::WithoutToolbar => return Ok(Laid::WithoutToolbar),
            }
        }
        _ => None,
    };
    let (content, area, area_x, column, content_height, panes, pane_key, drawn) = match laid {
        Some(panes) => {
            fixed.extend(panes.fixed);
            let mut drawn = panes.drawn;
            drawn.footer = footer_rect;
            if let Some(bar) = bar {
                drawn.bar = bar.buttons;
                drawn.bar_rect = Some(bar.rect);
            }
            (
                panes.content,
                panes.area,
                panes.area_x,
                panes.column,
                panes.content_height,
                panes.panes,
                panes.pane_key,
                Some(drawn),
            )
        }
        None => {
            // Content: the title, then the body.
            builder.y = m.unit * 2;
            let title_top = builder.y;
            let title = builder.field(document.title(), false)?;
            builder.text_block(&title, Weight::Bold, m.title, scheme.text)?;
            builder.boxes.push(PlanBox {
                id: "manyui.title".into(),
                rect: (column_x, title_top, column_w, builder.y - title_top),
                content: true,
                pane: 0,
            });
            builder.widget(document.root())?;
            let content_height = builder.y + m.unit;
            // Stacked, every region drawn (LR-14).
            let drawn = (!regions.is_empty()).then(|| Drawn {
                shown: (0..regions.len()).collect(),
                footer: footer_rect,
                ..Drawn::default()
            });
            (
                std::mem::take(&mut builder.ops),
                area,
                (0, width),
                (column_x, column_w),
                content_height,
                Vec::new(),
                regions.len(),
                drawn,
            )
        }
    };
    builder.targets.extend(button_targets);

    Ok(Laid::Plan(Box::new(Plan {
        fixed,
        content,
        area,
        area_x,
        content_height,
        panes,
        pane_key,
        cursor_pane: builder.cursor_pane,
        regions: drawn,
        focus: builder.focus,
        item_focus: builder.item_focus,
        cursor_row: builder.cursor_row,
        row_height: builder.row_height,
        column,
        mirrored: builder.rtl,
        targets: builder.targets,
        boxes: builder.boxes,
        drawings: builder.drawings,
        fallbacks: builder.fallbacks,
        entry_scrolls: builder.entry_scrolls,
        entry_hits: builder.entry_hits,
        areas: builder.areas,
        area_moves: builder.area_moves,
        caret: builder.caret,
        menu: None,
        notice: None,
        #[cfg(test)]
        secrets: builder.secrets,
        #[cfg(test)]
        named: builder.named,
        #[cfg(test)]
        hidden: builder.hidden,
    })))
}

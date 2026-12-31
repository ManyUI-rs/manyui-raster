// SPDX-FileCopyrightText: 2026 ManyUI-rs contributors
// SPDX-License-Identifier: MIT

//! Layout regions on a pixel target (MUI-070 §4 to §7): which arrangement
//! a frame uses, how wide each region is, and where the splitters are.
//! The layout draws them (`crate::layout`), and [`crate::RasterController`]
//! moves the focus between them and turns the person's moves of a
//! splitter into a [`manyui_core::SplitIntent`].
//!
//! Widths are in logical pixels: canvas pixels divided by the display's
//! scale ([`crate::Scale::factor`]). `Navigation` and `Aside` keep their
//! width when the canvas grows, and `Main` takes the rest (LR-07, LR-29).
//!
//! - **Side by side**: on KMS ([`SideBySide::Kms`], the default) whenever
//!   `Main` keeps [`KMS_MAIN_PIXELS`] beside the sidebars that stand with
//!   it; on the desktop ([`SideBySide::Expanded`]) from
//!   [`EXPANDED_PIXELS`] (MUI-044's expanded class), `Main` keeping
//!   [`MAIN_PIXELS`] (LR-10). Where the sidebars do not fit, `Aside` is
//!   collapsed first, then `Navigation` (LR-11), into the region bar.
//! - **One at a time**: otherwise, the region that holds the focus in
//!   full width, else `Main` (LR-21); the others are collapsed into the
//!   region bar, `Main` included while the focus is elsewhere (LR-10a).
//! - **Stacked**: under LR-13, where a sidebar that must not be collapsed
//!   cannot stand beside `Main`, and where a region bar wider than the
//!   column or a toolbar that holds the focus and takes more than a third
//!   of the height cannot be drawn: every region in document order, each
//!   under its title, as groups are drawn (LR-14).
use manyui_core::{Document, RegionRole, SplitHint, StatusTone, Widget};

/// `Main`'s least width beside another region (MUI-070 LR-10), in logical
/// pixels: the rule of [`SideBySide::Expanded`], and the least width a
/// sidebar's hint leaves it (LR-07).
pub const MAIN_PIXELS: u16 = 320;
/// The width `Main` keeps beside the sidebars on KMS (MUI-070 §4), in
/// logical pixels: [`SideBySide::Kms`].
pub const KMS_MAIN_PIXELS: u16 = 640;
/// The width from which regions stand side by side on the desktop: the
/// expanded class of MUI-044, in logical pixels ([`SideBySide::Expanded`]).
pub const EXPANDED_PIXELS: u16 = 960;
/// The least width of a `Navigation` or `Aside` region (LR-07), in logical
/// pixels: a split hint's `pixels` is clamped to it.
pub const REGION_PIXELS: u16 = 120;
/// The width of `Navigation` where the host gives no `pixels` (LR-07).
pub const NAVIGATION_PIXELS: u16 = 220;
/// The width of `Aside` where the host gives no `pixels` (LR-07).
pub const ASIDE_PIXELS: u16 = 280;
/// How far Left, Right, `Increment` and `Decrement` move a splitter
/// (LR-30), in logical pixels.
pub const SPLIT_STEP: u16 = 16;
/// The room of a splitter between two regions, in logical pixels: its
/// pointer target.
pub(crate) const SPLITTER_PIXELS: u16 = 8;

/// When regions stand side by side (MUI-070 §4), set with
/// [`crate::GraphicalRenderer::set_side_by_side`]. More rules may come:
/// match with a wildcard arm.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SideBySide {
    /// KMS: whenever `Main` keeps [`KMS_MAIN_PIXELS`] beside the sidebars
    /// that stand with it; one at a time otherwise. The default.
    #[default]
    Kms,
    /// The desktop: from [`EXPANDED_PIXELS`], `Main` keeping
    /// [`MAIN_PIXELS`], with draggable splits; one at a time in the
    /// medium and compact classes.
    Expanded,
}

impl SideBySide {
    /// The width `Main` keeps beside the sidebars.
    pub(crate) fn main_least(self) -> u32 {
        u32::from(match self {
            Self::Kms => KMS_MAIN_PIXELS,
            Self::Expanded => MAIN_PIXELS,
        })
    }

    /// The width from which regions may stand side by side.
    fn beside_from(self) -> u32 {
        match self {
            Self::Kms => 0,
            Self::Expanded => u32::from(EXPANDED_PIXELS),
        }
    }
}

/// A region of a document: a child of the body's root group that a mark
/// names (MUI-070 LR-04).
pub(crate) struct Region<'d> {
    pub id: &'d str,
    /// Its group's label: the region's name and title (LR-06).
    pub label: &'d str,
    pub role: RegionRole,
    pub group: &'d Widget,
}

/// The regions of `document` in document order, the root group's children
/// order, which is the order F6 follows (LR-18); empty without regions.
pub(crate) fn ordered(document: &Document) -> Vec<Region<'_>> {
    if document.regions().is_empty() {
        return Vec::new();
    }
    let Widget::Group { children, .. } = document.root() else {
        return Vec::new();
    };
    children
        .iter()
        .filter_map(|child| {
            let role = document.region(child.id())?;
            let Widget::Group { id, label, .. } = child else {
                return None;
            };
            Some(Region {
                id,
                label,
                role,
                group: child,
            })
        })
        .collect()
}

/// Where a widget is on a screen with regions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Place {
    /// In the region at this index of [`ordered`].
    Region(usize),
    /// In the footer, or OK and Back, which are pinned below the regions.
    Footer,
    /// Nowhere: no focus, or an ID the document does not hold.
    Nowhere,
}

/// Whether `widget` is `id` or holds it.
fn holds(widget: &Widget, id: &str) -> bool {
    let mut pending = vec![widget];
    while let Some(widget) = pending.pop() {
        if widget.id() == id {
            return true;
        }
        if let Widget::Group { children, .. } = widget {
            pending.extend(children);
        }
    }
    false
}

/// Where the widget or choice `id` of `document` is.
pub(crate) fn place_of(document: &Document, regions: &[Region<'_>], id: &str) -> Place {
    if let Some(index) = regions.iter().position(|region| holds(region.group, id)) {
        Place::Region(index)
    } else if document.footer().iter().any(|widget| holds(widget, id)) {
        Place::Footer
    } else {
        Place::Nowhere
    }
}

/// The index of `place` among the regions, `count` (the number of
/// regions) for the footer: the order of F6 (LR-18).
pub(crate) fn index_of(place: Place, count: usize) -> Option<usize> {
    match place {
        Place::Region(index) => Some(index),
        Place::Footer => Some(count),
        Place::Nowhere => None,
    }
}

/// Whether the region `group` holds what LR-13 never lets a renderer
/// collapse, the focus aside: a warning (a warning, a text entry's error, a
/// critical status, each drawn as a warning), a tree, table or tiles with a
/// command the host marks destructive (MUI-061), or text marked literal
/// (UT-13), a widget or a column. The text console's rule.
pub(crate) fn pinned(document: &Document, group: &Widget) -> bool {
    let destructive = |id: &str| {
        document
            .item_command_marks()
            .iter()
            .any(|(widget, commands)| widget == id && commands.iter().any(|c| c.destructive))
    };
    let literal_column = |id: &str| {
        document
            .literal_columns()
            .iter()
            .any(|(widget, _)| widget == id)
    };
    let mut pending = vec![group];
    while let Some(widget) = pending.pop() {
        let id = widget.id();
        if document.is_literal(id) || literal_column(id) || destructive(id) {
            return true;
        }
        match widget {
            Widget::Warning { .. }
            | Widget::TextEntry { error: Some(_), .. }
            | Widget::TextArea { error: Some(_), .. } => return true,
            Widget::Status {
                tone: StatusTone::Critical,
                ..
            } => return true,
            Widget::Group { children, .. } => pending.extend(children),
            _ => {}
        }
    }
    false
}

/// The renderer's split of one `Navigation` or `Aside` region (MUI-070
/// LR-26, LR-28): its width and whether the person collapsed it, from the
/// host's hint, then from the person's moves, until a later revision
/// changes the hint.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Split {
    /// The region's group ID.
    pub region: String,
    /// Its width in logical pixels; `None` for the renderer's default.
    pub pixels: Option<u16>,
    /// The person collapsed it (LR-31).
    pub collapsed: bool,
}

/// The width of a region of `role` without a hint's `pixels` (LR-07).
pub(crate) fn default_pixels(role: RegionRole) -> u16 {
    match role {
        RegionRole::Navigation => NAVIGATION_PIXELS,
        _ => ASIDE_PIXELS,
    }
}

/// Follow the split hints of `document` (LR-28): a region whose hint
/// changed from `hints`, those of the document followed before, takes the
/// new one, as the focus follows `focused` (MUI-027); every other keeps
/// the renderer's split. `hints` becomes the document's. Returns whether
/// any split changed.
pub(crate) fn follow_splits(
    splits: &mut Vec<Split>,
    hints: &mut Vec<(String, Option<SplitHint>)>,
    document: &Document,
) -> bool {
    let mut changed = false;
    let mut next = Vec::new();
    let mut seen = Vec::new();
    for (id, role) in document.regions() {
        if !role.takes_split() {
            continue;
        }
        let hint = document.split_hint(id);
        let before = hints.iter().find(|(region, _)| region == id);
        let kept = splits.iter().find(|split| split.region == *id);
        let split = match (kept, before) {
            (Some(kept), Some((_, before))) if *before == hint => kept.clone(),
            _ => {
                changed = true;
                Split {
                    region: id.clone(),
                    pixels: hint.and_then(|hint| hint.pixels),
                    collapsed: hint.is_some_and(|hint| hint.collapsed),
                }
            }
        };
        next.push(split);
        seen.push((id.clone(), hint));
    }
    *splits = next;
    *hints = seen;
    changed
}

/// How a frame arranges the regions (MUI-070 §4): renderer state, never in
/// the document or an intent (LR-26).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Arrangement {
    /// Every region in document order under its title, scrolled as one
    /// column with the footer pinned: how groups are drawn (LR-14).
    Stacked,
    /// Side by side or one at a time.
    Arranged(Row),
}

/// The regions a frame draws side by side or one at a time.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Row {
    /// The regions drawn in a row, as indices of [`ordered`], from the
    /// start side: `Navigation`, `Main`, `Aside`, mirrored when drawn in a
    /// right-to-left document (LR-09); each with its width in logical
    /// pixels, `Main`'s the rest. One region in full width when they are
    /// drawn one at a time.
    pub row: Vec<(usize, u32)>,
    /// `Toolbar`, drawn above the row in full width; `None` without one or
    /// once collapsed (LR-11).
    pub toolbar: Option<usize>,
    /// The regions collapsed into the region bar, in document order (LR-12).
    pub collapsed: Vec<usize>,
}

impl Row {
    /// The same row with `Toolbar` collapsed into the region bar, because
    /// it would take more than a third of the height (LR-11).
    pub(crate) fn without_toolbar(&self) -> Row {
        let mut row = self.clone();
        if let Some(toolbar) = row.toolbar.take() {
            row.collapsed.push(toolbar);
            row.collapsed.sort_unstable();
        }
        row
    }
}

/// The arrangement of a canvas `width` logical pixels wide, whose focus,
/// or region shown read-only, is in `place` (MUI-070 §4, LR-10 to LR-13,
/// LR-21, LR-31), with the renderer's `splits`. The toolbar's own rule, a
/// third of the height, is the layout's, which knows its height.
pub(crate) fn arrange(
    document: &Document,
    regions: &[Region<'_>],
    rule: SideBySide,
    width: u32,
    place: Place,
    splits: &[Split],
) -> Arrangement {
    let at = |role: RegionRole| regions.iter().position(|region| region.role == role);
    let Some(main) = at(RegionRole::Main) else {
        return Arrangement::Stacked;
    };
    // Never collapsed (LR-13). `Main` gives way to the region the person
    // moved to, one at a time, and is never collapsed for room (LR-10,
    // LR-10a, LR-13a).
    let kept =
        |index: usize| place == Place::Region(index) || pinned(document, regions[index].group);
    let sides: Vec<usize> = [RegionRole::Navigation, RegionRole::Aside]
        .into_iter()
        .filter_map(at)
        .collect();
    let beside = if width >= rule.beside_from() {
        side_by_side(regions, rule, width, (&sides, main), &kept, splits)
    } else {
        None
    };
    let row = match beside {
        Some(row) => row,
        None => {
            let shown = match place {
                Place::Region(index) if regions[index].role != RegionRole::Toolbar => index,
                _ => main,
            };
            if sides.iter().any(|&index| index != shown && kept(index)) {
                return Arrangement::Stacked;
            }
            vec![(shown, width)]
        }
    };
    let collapsed = (0..regions.len())
        .filter(|&index| regions[index].role != RegionRole::Toolbar)
        .filter(|&index| !row.iter().any(|(shown, _)| *shown == index))
        .collect();
    Arrangement::Arranged(Row {
        row,
        toolbar: at(RegionRole::Toolbar),
        collapsed,
    })
}

/// The width of the sidebar `index` beside `Main` on a canvas `width`
/// logical pixels wide: the renderer's split, else the default, clamped to
/// [`REGION_PIXELS`] and to what leaves `Main` [`MAIN_PIXELS`] (LR-07).
pub(crate) fn sidebar_pixels(
    regions: &[Region<'_>],
    index: usize,
    width: u32,
    splits: &[Split],
) -> u32 {
    let region = &regions[index];
    let pixels = splits
        .iter()
        .find(|split| split.region == region.id)
        .and_then(|split| split.pixels)
        .unwrap_or_else(|| default_pixels(region.role));
    let least = u32::from(REGION_PIXELS);
    let most = width
        .saturating_sub(u32::from(MAIN_PIXELS) + u32::from(SPLITTER_PIXELS))
        .max(least);
    u32::from(pixels).clamp(least, most)
}

/// The row side by side, `None` where `Main` cannot keep its width beside
/// the sidebars that must stay (LR-10, LR-11, LR-13, LR-31).
fn side_by_side(
    regions: &[Region<'_>],
    rule: SideBySide,
    width: u32,
    (sides, main): (&[usize], usize),
    kept: &dyn Fn(usize) -> bool,
    splits: &[Split],
) -> Option<Vec<(usize, u32)>> {
    let room = width.checked_sub(rule.main_least())?;
    let gap = u32::from(SPLITTER_PIXELS);
    let pixels = |index: usize| sidebar_pixels(regions, index, width, splits);
    let collapsed = |index: usize| {
        splits
            .iter()
            .any(|split| split.region == regions[index].id && split.collapsed)
    };
    let mut beside: Vec<usize> = sides
        .iter()
        .copied()
        .filter(|&index| kept(index) || !collapsed(index))
        .collect();
    let used = |beside: &[usize]| beside.iter().map(|&i| pixels(i) + gap).sum::<u32>();
    for role in [RegionRole::Aside, RegionRole::Navigation] {
        if used(&beside) <= room {
            break;
        }
        beside.retain(|&index| regions[index].role != role || kept(index));
    }
    if used(&beside) > room {
        return None;
    }
    let main_pixels = width - used(&beside);
    let order = [RegionRole::Navigation, RegionRole::Main, RegionRole::Aside];
    Some(
        order
            .into_iter()
            .filter_map(|role| regions.iter().position(|region| region.role == role))
            .filter_map(|index| {
                if index == main {
                    Some((main, main_pixels))
                } else {
                    beside.contains(&index).then(|| (index, pixels(index)))
                }
            })
            .collect(),
    )
}

/// What the layout needs of the regions for one frame, from the
/// controller's state.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Frame {
    pub arrangement: Arrangement,
    /// The region whose title is marked: the one that holds the focus, or
    /// shown read-only (LR-25).
    pub marked: Option<usize>,
    /// The region whose splitter has the focus.
    pub splitter: Option<usize>,
    /// The width rule, for the splitters' bounds.
    pub rule: SideBySide,
    /// The display's scale: canvas pixels per logical pixel.
    pub factor: f32,
}

/// A splitter as a frame drew it: where the pointer moves it from, and its
/// bounds (LR-27, LR-30).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Splitter {
    /// The region it resizes, as an index of [`ordered`].
    pub region: usize,
    /// Its pointer target on the canvas: x, y, width, height.
    pub rect: (i32, i32, i32, i32),
    /// The region's outer edge on the canvas, from which its width is
    /// measured.
    pub edge: i32,
    /// 1 when the region grows as the pointer moves right, -1 otherwise.
    pub grows: i32,
    /// The region's width drawn, in logical pixels.
    pub pixels: u16,
    /// Its least and greatest width, in logical pixels: the greatest keeps
    /// the arrangement drawn (LR-10).
    pub least: u16,
    pub most: u16,
    /// Canvas pixels per logical pixel.
    pub factor: f32,
}

impl Splitter {
    /// The width the region takes with the splitter's middle at canvas
    /// column `x`, clamped to its bounds.
    pub(crate) fn pixels_at(&self, x: i32) -> u16 {
        let half = self.rect.2 / 2;
        let canvas = (x - self.edge) * self.grows - half;
        let logical = (canvas.max(0) as f32 / self.factor.max(0.25)).round() as i64;
        let most = self.most.max(self.least);
        logical.clamp(i64::from(self.least), i64::from(most)) as u16
    }

    /// The width after Left (`-1`) or Right (`1`): [`SPLIT_STEP`] as the
    /// splitter moves on the canvas, mirrored for a region on the end
    /// side.
    pub(crate) fn pixels_by(&self, towards: i32) -> u16 {
        let step = i32::from(SPLIT_STEP) * towards * self.grows;
        let most = self.most.max(self.least);
        (i32::from(self.pixels) + step).clamp(i32::from(self.least), i32::from(most)) as u16
    }

    /// `pixels` clamped to the splitter's bounds.
    pub(crate) fn clamp(&self, pixels: u16) -> u16 {
        pixels.clamp(self.least, self.most.max(self.least))
    }
}

/// What a frame drew of the regions (MUI-070), for the controller and
/// assistive technology.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Drawn {
    /// The regions whose content this frame draws, as indices of
    /// [`ordered`]: every one when stacked.
    pub shown: Vec<usize>,
    /// The regions the region bar names (LR-12).
    pub collapsed: Vec<usize>,
    /// Each splitter drawn.
    pub splitters: Vec<Splitter>,
    /// The region bar's buttons: region and rectangle on the canvas.
    pub bar: Vec<(usize, (i32, i32, i32, i32))>,
    /// The region bar on the canvas, when drawn.
    pub bar_rect: Option<(i32, i32, i32, i32)>,
    /// The footer on the canvas, when the document has one.
    pub footer: Option<(i32, i32, i32, i32)>,
}

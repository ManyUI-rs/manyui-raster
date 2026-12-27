// SPDX-FileCopyrightText: 2026 ManyUI-rs contributors
// SPDX-License-Identifier: MIT

//! The row menu (MUI-068 §7, CM-18): the commands of the focused row or
//! tile of a tree, table or tiles, in a box drawn in the frame.
//!
//! A menu is renderer state, never part of the document or of an intent
//! until an entry is chosen (MUI-061 IA-23); the controller keeps it
//! ([`crate::RasterController`]). Its entries are the commands the
//! document declares for the row, and nothing else (CM-01): the widget's
//! Copy, Cut and Paste first (SC-11), then the host's commands that apply
//! to the row (IA-02) in the host's order, then its destructive ones after
//! a separator (IA-24). They are the same entries, in the same order, as
//! the text console's menu.
//!
//! The box is drawn over the frame with a border and no shadow or effect,
//! within the canvas: below the focused row when it fits, else above it,
//! else from the top of the canvas, paged around its focused entry when it
//! is taller than the canvas (CM-16). An entry is never cut: a page shows
//! whole entries, with a triangle on the side where more are. Its title is
//! the target (CM-04), wrapped, never cut; each entry is one line or more,
//! its label at the start and the hint of its shortcut at the end (MK-19);
//! the focused entry is filled in the accent and marked with a triangle,
//! so not by colour alone; a disabled entry is muted and followed by
//! `Labels::unavailable` (CM-07); a rule separates the sections. The keys
//! of the open menu (`Labels::menu_hints`) close the box. A right-to-left
//! document mirrors it, as the rest of the layout (UT-20): the box stands
//! at the column's end, labels on the right and hints on the left.
//!
//! The letters drawn in an open menu, its hints included, are no
//! accelerators inside it (CM-09): a printable key does nothing while the
//! menu is open.

use std::borrow::Cow;

use manyui_core::{
    CommandName, CommandTarget, Document, Labels, Shortcut, ShortcutKey, StandardCommand, Widget,
};

use crate::font::Weight;
use crate::layout::{field, text_error, Direction, Look, MarkKind, Op};
use crate::text::{Line, LineMetrics, TextEngine};
use crate::DrawError;

/// Which keys the platform gives the standard commands (MUI-068 SC-05,
/// SC-07), so that the row menu shows the hint of a key that arrives, and
/// only of one: set it with [`crate::GraphicalRenderer::set_key_platform`].
///
/// More platforms may come: match with a wildcard arm.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum KeyPlatform {
    /// Linux KMS (`manyui-kms`): Ctrl+X, Ctrl+V, Ctrl+A and Ctrl+Z for
    /// Cut, Paste, Select all and Undo. Ctrl+C stays Interrupt whatever
    /// the document declares (SC-07), so Copy has only the host's key. The
    /// default: no hint is shown for a key that may not arrive.
    #[default]
    Kms,
    /// The desktop (`manyui-desktop`): Ctrl+C for Copy too, on a screen
    /// that declares it (SC-06), with the others of [`Self::Kms`].
    Desktop,
}

/// The key `platform` itself gives the standard command `command`
/// (MUI-068 SC-05), on a tree, table or tiles that declares it: Primary
/// with C (on the desktop only, SC-07), X, V, A and Z for Copy, Cut,
/// Paste, Select all and Undo. Back and Forward are Alt+Left and Alt+Right
/// (Cmd+[ and Cmd+] on macOS) and the mouse's buttons, outside
/// [`ShortcutKey`]'s vocabulary: `None`, as for Copy on KMS.
pub fn standard_key(platform: KeyPlatform, command: StandardCommand) -> Option<Shortcut> {
    let letter = match (command, platform) {
        (StandardCommand::Copy, KeyPlatform::Desktop) => 'c',
        (StandardCommand::Cut, _) => 'x',
        (StandardCommand::Paste, _) => 'v',
        (StandardCommand::SelectAll, _) => 'a',
        (StandardCommand::Undo, _) => 'z',
        _ => return None,
    };
    Some(Shortcut::new(ShortcutKey::Letter(letter)).with_primary())
}

/// A shortcut's hint as this renderer writes it (MUI-061 IA-17, MUI-068
/// MK-19), with the key names of `labels` joined by `+`, the modifiers in
/// the order Ctrl, Alt, Shift: with [`Labels::english`], `Ctrl+R`,
/// `Shift+F2`, `Del`, `Ctrl+Ins`, and a letter alone as typed, `r`; with
/// French names, `Maj+F2` and `Suppr`. A host on macOS gives its own key
/// names in its labels. `None` for a key this renderer cannot name.
///
/// The same text is a menu item's [`crate::AccessNode::keyboard_shortcut`].
pub fn shortcut_hint(shortcut: &Shortcut, labels: &Labels<'_>) -> Option<String> {
    let modified = shortcut.primary || shortcut.alt || shortcut.shift;
    let key = match shortcut.key {
        ShortcutKey::Letter(letter) if letter.is_ascii_alphabetic() => {
            if modified {
                letter.to_ascii_uppercase().to_string()
            } else {
                letter.to_string()
            }
        }
        ShortcutKey::Digit(digit) if digit <= 9 => digit.to_string(),
        ShortcutKey::F(number) if (1..=12).contains(&number) => {
            format!("{}{number}", labels.key_function)
        }
        ShortcutKey::Delete => labels.key_delete.to_owned(),
        ShortcutKey::Insert => labels.key_insert.to_owned(),
        _ => return None,
    };
    let mut hint = String::new();
    for (on, name) in [
        (shortcut.primary, labels.key_ctrl),
        (shortcut.alt, labels.key_alt),
        (shortcut.shift, labels.key_shift),
    ] {
        if on {
            hint.push_str(name);
            hint.push('+');
        }
    }
    hint.push_str(&key);
    Some(hint)
}

/// Whether any command or menu may act on `document` (MUI-068 MK-06):
/// never on a screen holding a secret entry, nor on a private view's,
/// which holds a slot, whatever it declares. The core already refuses
/// commands on both (MK-04, MK-05a); this is defence in depth.
pub(crate) fn keys_allowed(document: &Document) -> bool {
    !document.has_secret_entry() && !crate::has_slot(document)
}

/// Whether a widget of `document` has a row menu (MUI-068 CM-01, CM-06,
/// CM-20): it declares item commands, or Copy, Cut or Paste, on a screen
/// where commands act. Only then do the menu key and a secondary click
/// do anything.
pub(crate) fn has_menus(document: &Document) -> bool {
    let commands = document
        .item_command_marks()
        .iter()
        .any(|(_, commands)| !commands.is_empty());
    let standard = document
        .standard_command_marks()
        .iter()
        .flat_map(|(_, declarations)| declarations)
        .any(|declared| in_menu(declared.command));
    keys_allowed(document) && (commands || standard)
}

/// Whether the row menu lists the standard command `command`: Copy, Cut
/// and Paste (MUI-068 SC-11).
fn in_menu(command: StandardCommand) -> bool {
    matches!(
        command,
        StandardCommand::Copy | StandardCommand::Cut | StandardCommand::Paste
    )
}

/// Where an entry stands in the menu: Copy, Cut and Paste first (SC-11),
/// then the host's commands, then its destructive ones (IA-24).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Section {
    Standard,
    Host,
    Destructive,
}

/// One entry of a row menu: what choosing it gives, and what it shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Entry {
    pub command: CommandName,
    pub target: CommandTarget,
    /// The host's label; empty for a standard command, which is labelled
    /// from [`Labels::standard`] when drawn.
    pub label: String,
    /// A disabled entry is drawn and never chosen (CM-07).
    pub enabled: bool,
    pub section: Section,
    /// The host's key for it; a standard command also has the platform's
    /// ([`standard_key`]).
    pub shortcut: Option<Shortcut>,
}

/// The entries of the menu of the row or tile `item` of `widget`: none on
/// a screen where no command acts (MK-05a, MK-06), and none for a row
/// without an applicable command, which opens no menu (CM-06).
pub(crate) fn entries(document: &Document, widget: &str, item: &str) -> Vec<Entry> {
    if !keys_allowed(document) {
        return Vec::new();
    }
    let mut entries = Vec::new();
    for declared in document.standard_commands(widget) {
        // Select all, Undo, Back and Forward are not row entries (SC-11).
        let target = match declared.command {
            StandardCommand::Copy | StandardCommand::Cut => CommandTarget::Item(item.to_owned()),
            StandardCommand::Paste => CommandTarget::Widget,
            _ => continue,
        };
        entries.push(Entry {
            command: CommandName::Standard(declared.command),
            target,
            label: String::new(),
            enabled: declared.enabled,
            section: Section::Standard,
            shortcut: declared.shortcut,
        });
    }
    for command in document.applicable_commands(widget, item) {
        let section = if command.destructive {
            Section::Destructive
        } else {
            Section::Host
        };
        entries.push(Entry {
            command: CommandName::Host(command.id.clone()),
            target: CommandTarget::Item(item.to_owned()),
            label: command.label.clone(),
            enabled: command.enabled,
            section,
            shortcut: command.shortcut,
        });
    }
    // A stable sort: each section keeps the host's order.
    entries.sort_by_key(|entry| entry.section);
    entries
}

/// An open row menu.
#[derive(Clone, Debug)]
pub(crate) struct Menu {
    /// Its target, the row or tile it was opened on (CM-04).
    pub widget: String,
    pub item: String,
    pub entries: Vec<Entry>,
    /// The focused entry, always an enabled one; `None` when none is.
    pub focused: Option<usize>,
    /// The focused entry of the last frame laid out showing the menu, on
    /// the revision followed: once that frame is presented, only it may be
    /// chosen (CM-10, CM-13a).
    pub drawn: Option<usize>,
    /// The first entry drawn, when the menu is paged (CM-16).
    pub first: usize,
}

impl Menu {
    /// A menu on `item` of `widget`, its first enabled entry focused.
    pub(crate) fn new(widget: String, item: String, entries: Vec<Entry>) -> Self {
        let focused = entries.iter().position(|entry| entry.enabled);
        Self {
            widget,
            item,
            entries,
            focused,
            drawn: None,
            first: 0,
        }
    }

    /// Up or Down: the previous or next enabled entry, without wrapping
    /// (CM-07, CM-09).
    pub(crate) fn step(&mut self, forward: bool) {
        let Some(current) = self.focused else {
            return;
        };
        let enabled = |index: &usize| self.entries[*index].enabled;
        let next = if forward {
            (current + 1..self.entries.len()).find(enabled)
        } else {
            (0..current).rev().find(enabled)
        };
        if next.is_some() {
            self.focused = next;
        }
    }

    /// Home or End: the first or last enabled entry (CM-09).
    pub(crate) fn edge(&mut self, last: bool) {
        let enabled = |entry: &Entry| entry.enabled;
        self.focused = if last {
            self.entries.iter().rposition(enabled)
        } else {
            self.entries.iter().position(enabled)
        };
    }

    /// A press on entry `index`: focus it when it is enabled; a disabled
    /// one changes nothing (CM-07).
    pub(crate) fn point(&mut self, index: usize) {
        if self.entries.get(index).is_some_and(|entry| entry.enabled) {
            self.focused = Some(index);
        }
    }

    /// The entry Enter chooses: the focused one, enabled, once a frame of
    /// the revision followed has shown it focused (CM-07, CM-10, CM-13a).
    pub(crate) fn chosen(&self) -> Option<&Entry> {
        let index = self.focused?;
        if self.drawn != Some(index) {
            return None;
        }
        self.entries.get(index).filter(|entry| entry.enabled)
    }
}

/// Whether `shortcut` is a letter or digit alone, or with Shift (MUI-061
/// IA-13), which never acts on a screen holding text marked literal
/// (UT-13) or untrusted (MUI-043), where what a person types may be read
/// off the screen: its hint is not shown there (IA-16).
fn bare_refused(document: &Document, shortcut: &Shortcut) -> bool {
    let bare = !shortcut.primary
        && !shortcut.alt
        && matches!(shortcut.key, ShortcutKey::Letter(_) | ShortcutKey::Digit(_));
    if !bare {
        return false;
    }
    let mut pending: Vec<&Widget> = vec![document.root()];
    pending.extend(document.footer());
    let mut untrusted = false;
    while let Some(widget) = pending.pop() {
        match widget {
            Widget::Untrusted { .. } => untrusted = true,
            Widget::Group { children, .. } => pending.extend(children),
            _ => {}
        }
    }
    untrusted
        || !document.literals().is_empty()
        || !document.literal_columns().is_empty()
        || !document.untrusted_columns().is_empty()
}

/// The hint of `entry` (MK-19): its host's key, else the platform's key of
/// its standard command, the first that acts on this screen.
fn entry_hint(
    document: &Document,
    platform: KeyPlatform,
    labels: &Labels<'_>,
    entry: &Entry,
) -> Option<String> {
    let standard = match &entry.command {
        CommandName::Standard(command) => standard_key(platform, *command),
        _ => None,
    };
    entry
        .shortcut
        .into_iter()
        .chain(standard)
        .filter(|shortcut| !bare_refused(document, shortcut))
        .find_map(|shortcut| shortcut_hint(&shortcut, labels))
}

/// The target of a menu in words (CM-04), as the document holds it, and
/// whether it is drawn literal: the row's first cell, literal when its
/// column is marked literal or untrusted (UT-13, MUI-043), or the tile's
/// label, literal when the widget is marked so; a tile without a label is
/// named by its ID, literal.
fn target_text(document: &Document, widget: &str, item: &str) -> (String, bool) {
    let first = |cells: &[String]| cells.first().cloned().unwrap_or_default();
    let column = document.is_untrusted_column(widget, 0) || document.is_literal_column(widget, 0);
    document
        .entries()
        .into_iter()
        .find_map(|entry| match entry.widget {
            Widget::Tree { id, rows, .. } if id == widget => {
                let row = rows.iter().find(|row| row.id == item)?;
                Some((first(&row.cells), column))
            }
            Widget::Table { id, rows, .. } if id == widget => {
                let row = rows.iter().find(|row| row.id == item)?;
                Some((first(&row.cells), column))
            }
            Widget::Tiles { id, tiles, .. } if id == widget => {
                let tile = tiles.iter().find(|tile| tile.id == item)?;
                Some(match &tile.label {
                    Some(label) => (label.clone(), document.is_literal(widget)),
                    None => (tile.id.clone(), true),
                })
            }
            _ => None,
        })
        .unwrap_or_default()
}

/// The key of a menu item's accessibility node: stable across frames for
/// the same command of the same widget.
fn item_key(widget: &str, command: &CommandName) -> String {
    match command {
        CommandName::Host(id) => format!("menuitem:{widget}/{id}"),
        CommandName::Standard(command) => {
            let name = match command {
                StandardCommand::Copy => "copy",
                StandardCommand::Cut => "cut",
                StandardCommand::Paste => "paste",
                StandardCommand::SelectAll => "select-all",
                StandardCommand::Undo => "undo",
                StandardCommand::Back => "back",
                StandardCommand::Forward => "forward",
                _ => "standard",
            };
            format!("menuitem:{widget}/manyui.{name}")
        }
    }
}

/// One entry as a frame laid it out, for the pointer and assistive
/// technology.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct MenuItemPlan {
    /// The accessibility node's key.
    pub key: String,
    /// Its label as the document or the labels hold it, without the
    /// unavailable mark, which the node's `disabled` says.
    pub name: String,
    /// The hint drawn, if any: its keyboard shortcut.
    pub hint: Option<String>,
    pub enabled: bool,
    /// Where it is drawn on the canvas; `None` when the page shown leaves
    /// it out (CM-16).
    pub rect: Option<(i32, i32, i32, i32)>,
}

/// A menu as a frame laid it out, on the canvas.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct MenuPlan {
    /// The box.
    pub rect: (i32, i32, i32, i32),
    /// Its target in words, as the document holds it (CM-04).
    pub title: String,
    pub items: Vec<MenuItemPlan>,
    pub focused: Option<usize>,
}

/// Where a menu goes: the focused row's top and bottom on the canvas when
/// it is drawn in the content area, the content column, and the canvas
/// size.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Place {
    pub anchor: Option<(i32, i32)>,
    pub column: (i32, i32),
    pub canvas: (u32, u32),
}

/// One entry's texts and lines, as drawn.
struct Laid {
    lines: Vec<Line>,
    hint: Vec<Line>,
    /// The hint goes on lines of its own, under the label.
    hint_below: bool,
    height: i32,
}

/// Push `lines` as text from `top` down at `x`; returns the height used.
fn emit(
    ops: &mut Vec<Op>,
    lines: Vec<Line>,
    (x, top): (i32, i32),
    (weight, size, metrics): (Weight, u16, LineMetrics),
    colour: crate::Rgb,
) -> i32 {
    let mut y = top;
    for line in lines {
        ops.push(Op::Text {
            x,
            baseline: y + metrics.ascent,
            line,
            weight,
            size,
            colour,
        });
        y += metrics.height;
    }
    y - top
}

/// `text` prepared as one field of host text drawn on its own lines (see
/// [`field`]): `literal` escapes its formatting characters (UT-13), and a
/// line feed is escaped, as in a cell.
fn prepared(
    engine: &TextEngine,
    document: &Document,
    text: &str,
    literal: bool,
) -> Result<String, DrawError> {
    field(engine, document.base_direction(), text, (literal, false))
        .map(Cow::into_owned)
}

/// Lay `menu` out over the frame, on the canvas (MUI-068 CM-18): the
/// operations to paint after everything else, and the plan the pointer
/// and the accessibility tree take. Records the first entry of the page
/// shown in `menu`. Refused with [`DrawError::TooSmall`] when the canvas
/// cannot show the title, one whole entry and the hints: an entry is never
/// cut.
pub(crate) fn lay_out(
    engine: &mut TextEngine,
    look: &Look,
    labels: &Labels<'_>,
    document: &Document,
    menu: &mut Menu,
    platform: KeyPlatform,
    place: Place,
) -> Result<(Vec<Op>, MenuPlan), DrawError> {
    let (m, s) = (look.metrics, look.scheme);
    let count = menu.entries.len();
    let (canvas_w, canvas_h) = (place.canvas.0 as i32, place.canvas.1 as i32);
    let margin = m.unit;
    // The border and the padding, on each side.
    let frame = m.border + m.unit;
    let max_w = (canvas_w - 2 * margin).min(i32::from(m.body) * 32);
    let min_w = i32::from(m.body) * 8;
    if count == 0 || max_w < min_w {
        return Err(DrawError::TooSmall);
    }
    let line = m.body_line;
    let dot = line.height * 3 / 4;
    let lead = dot + m.unit;
    let body = (Weight::Regular, m.body, line);

    // The texts, each a field of its own (MUI-057).
    let (title_raw, title_literal) = target_text(document, &menu.widget, &menu.item);
    let title = prepared(engine, document, &title_raw, title_literal)?;
    let unavailable = prepared(engine, document, labels.unavailable, false)?;
    let menu_hints = prepared(engine, document, labels.menu_hints, false)?;
    let width = |engine: &mut TextEngine, text: &str| -> Result<i32, DrawError> {
        Ok(engine
            .width(Weight::Regular, m.body, text)
            .map_err(text_error)?
            .ceil() as i32)
    };
    let mut items = Vec::with_capacity(count);
    let mut texts = Vec::with_capacity(count);
    for entry in &menu.entries {
        let name = match &entry.command {
            CommandName::Standard(command) => labels.standard(*command).unwrap_or_default(),
            _ => entry.label.as_str(),
        };
        let mut label = prepared(engine, document, name, false)?;
        if !entry.enabled {
            label = format!("{label} [{unavailable}]");
        }
        let hint_raw = entry_hint(document, platform, labels, entry);
        let hint = match &hint_raw {
            Some(hint) => Some(prepared(engine, document, hint, false)?),
            None => None,
        };
        let label_w = width(engine, &label)?;
        let hint_w = match &hint {
            Some(hint) => width(engine, hint)?,
            None => 0,
        };
        texts.push((label, hint, label_w, hint_w));
        items.push(MenuItemPlan {
            key: item_key(&menu.widget, &entry.command),
            name: name.to_owned(),
            hint: hint_raw,
            enabled: entry.enabled,
            rect: None,
        });
    }

    // As wide as its widest line, within the canvas.
    let title_w = engine
        .width(Weight::Bold, m.body, &title)
        .map_err(text_error)?
        .ceil() as i32;
    let hints_w = engine
        .width(Weight::Regular, m.small, &menu_hints)
        .map_err(text_error)?
        .ceil() as i32;
    let widest = texts
        .iter()
        .map(|(_, hint, label_w, hint_w)| {
            let hint = hint.as_ref().map_or(0, |_| 2 * m.unit + hint_w);
            2 * m.unit + lead + label_w + hint
        })
        .max()
        .unwrap_or(0);
    let natural = widest.max(title_w).max(hints_w) + 2 * frame;
    let box_w = natural.clamp(min_w, max_w);
    let inner_w = box_w - 2 * frame;

    // Each entry's lines: the label beside its hint, or the hint under the
    // label when both do not fit; wrapped, never cut.
    let room = inner_w - 2 * m.unit - lead;
    let mut laid = Vec::with_capacity(count);
    for (label, hint, _, hint_w) in texts {
        let beside = room - hint_w - 2 * m.unit;
        let (label_room, hint_below) = match hint {
            Some(_) if beside >= i32::from(m.body) * 4 => (beside, false),
            Some(_) => (room, true),
            None => (room, false),
        };
        let lines = engine
            .lines(Weight::Regular, m.body, &label, label_room.max(1) as f32)
            .map_err(text_error)?;
        let hint = match hint {
            Some(hint) => {
                let width = if hint_below {
                    room.max(1) as f32
                } else {
                    f32::INFINITY
                };
                engine
                    .lines(Weight::Regular, m.body, &hint, width)
                    .map_err(text_error)?
            }
            None => Vec::new(),
        };
        let shown = lines.len() + if hint_below { hint.len() } else { 0 };
        laid.push(Laid {
            lines,
            hint,
            hint_below,
            height: shown as i32 * line.height + m.unit,
        });
    }
    let title_lines = engine
        .lines(Weight::Bold, m.body, &title, inner_w.max(1) as f32)
        .map_err(text_error)?;
    let hint_lines = engine
        .lines(Weight::Regular, m.small, &menu_hints, inner_w.max(1) as f32)
        .map_err(text_error)?;

    // The parts: the title and its rule above the entries, the rule and
    // the hints below them, a rule between sections.
    let head = frame + title_lines.len() as i32 * line.height + m.unit + m.border;
    let foot = m.unit + m.border + hint_lines.len() as i32 * m.small_line.height + frame;
    let rule = m.unit;
    let kinds: Vec<Section> = menu.entries.iter().map(|entry| entry.section).collect();
    let enabled: Vec<bool> = menu.entries.iter().map(|entry| entry.enabled).collect();
    let sections = |index: usize, first: usize| index > first && kinds[index] != kinds[index - 1];
    let span = |first: usize, last: usize| -> i32 {
        (first..=last)
            .map(|index| laid[index].height + if sections(index, first) { rule } else { 0 })
            .sum()
    };
    let whole = head + span(0, count - 1) + foot;

    // Below the focused row, else above it, else from the canvas's top;
    // paged when taller than the canvas (CM-16).
    let (top_limit, bottom_limit) = (margin, canvas_h - margin);
    let room_h = bottom_limit - top_limit;
    let gap = m.unit / 2 + 2 * m.ring;
    let (y, height, paged) = if whole <= room_h {
        match place.anchor {
            Some((_, bottom)) if bottom + gap + whole <= bottom_limit => {
                (bottom + gap, whole, false)
            }
            Some((top, _)) if top - gap - whole >= top_limit => (top - gap - whole, whole, false),
            _ => (top_limit, whole, false),
        }
    } else {
        (top_limit, room_h, true)
    };
    // In a page, a strip above and below the entries holds the triangle
    // that marks entries left out on that side.
    let strip = dot + m.unit / 2;
    let (first, last) = if paged {
        let entries_h = height - head - foot - 2 * strip;
        let focus = menu.focused.unwrap_or(0).min(count - 1);
        let mut first = menu.first.min(focus);
        while first < focus && span(first, focus) > entries_h {
            first += 1;
        }
        if span(first, focus) > entries_h {
            return Err(DrawError::TooSmall);
        }
        let mut last = focus;
        while last + 1 < count && span(first, last + 1) <= entries_h {
            last += 1;
        }
        while first > 0 && span(first - 1, last) <= entries_h {
            first -= 1;
        }
        (first, last)
    } else {
        (0, count - 1)
    };
    menu.first = first;

    // At the column's start, its end in a right-to-left document (UT-20),
    // within the canvas.
    let rtl = document.base_direction() == manyui_core::Direction::Rtl;
    let x = if rtl {
        place.column.0 + place.column.1 - box_w
    } else {
        place.column.0
    };
    let x = x.min(canvas_w - margin - box_w).max(margin);
    let ix = x + frame;

    // Laid out from the left, then mirrored in a right-to-left document.
    let mut ops = vec![
        Op::RoundRect {
            x,
            y,
            w: box_w,
            h: height,
            radius: m.radius,
            colour: s.muted,
        },
        Op::RoundRect {
            x: x + m.border,
            y: y + m.border,
            w: box_w - 2 * m.border,
            h: height - 2 * m.border,
            radius: (m.radius - m.border as f32).max(0.0),
            colour: s.surface,
        },
    ];
    let mut cy = y + frame;
    cy += emit(
        &mut ops,
        title_lines,
        (ix, cy),
        (Weight::Bold, m.body, line),
        s.text,
    );
    cy += m.unit / 2;
    ops.push(Op::Rect {
        x: ix,
        y: cy,
        w: inner_w,
        h: m.border,
        colour: s.muted,
    });
    cy += m.border + m.unit - m.unit / 2;
    let triangle = |ops: &mut Vec<Op>, direction, top: i32| {
        ops.push(Op::Mark {
            kind: MarkKind::Triangle(direction),
            x: ix + (inner_w - dot) / 2,
            y: top + (strip - dot) / 2,
            size: dot,
            colour: s.text,
            inner: s.text,
        });
    };
    if paged {
        if first > 0 {
            triangle(&mut ops, Direction::Up, cy);
        }
        cy += strip;
    }
    for (index, entry) in laid.into_iter().enumerate() {
        if index < first || index > last {
            continue;
        }
        if sections(index, first) {
            ops.push(Op::Rect {
                x: ix,
                y: cy + (rule - m.border) / 2,
                w: inner_w,
                h: m.border,
                colour: s.muted,
            });
            cy += rule;
        }
        let focused = menu.focused == Some(index);
        let colour = match (focused, enabled[index]) {
            (true, _) => s.on_accent,
            (false, true) => s.text,
            (false, false) => s.muted,
        };
        if focused {
            ops.push(Op::RoundRect {
                x: ix,
                y: cy,
                w: inner_w,
                h: entry.height,
                radius: m.radius,
                colour: s.accent,
            });
            ops.push(Op::Mark {
                kind: MarkKind::Triangle(Direction::Right),
                x: ix + m.unit,
                y: cy + (m.unit + line.height - dot) / 2,
                size: dot,
                colour: s.on_accent,
                inner: s.on_accent,
            });
        }
        let top = cy + m.unit / 2;
        let label_x = ix + m.unit + lead;
        let label_h = emit(&mut ops, entry.lines, (label_x, top), body, colour);
        let end = ix + inner_w - m.unit;
        let mut hint_top = if entry.hint_below { top + label_h } else { top };
        for hint in entry.hint {
            let hint_x = end - hint.width.ceil() as i32;
            hint_top += emit(&mut ops, vec![hint], (hint_x, hint_top), body, colour);
        }
        items[index].rect = Some((ix, cy, inner_w, entry.height));
        cy += entry.height;
    }
    let bottom = y + height - foot;
    if paged && last + 1 < count {
        triangle(&mut ops, Direction::Down, bottom - strip);
    }
    ops.push(Op::Rect {
        x: ix,
        y: bottom + m.unit / 2,
        w: inner_w,
        h: m.border,
        colour: s.muted,
    });
    emit(
        &mut ops,
        hint_lines,
        (ix, bottom + m.unit + m.border),
        (Weight::Regular, m.small, m.small_line),
        s.text,
    );
    if rtl {
        let axis = 2 * x + box_w;
        for op in &mut ops {
            op.mirror(axis);
        }
    }
    Ok((
        ops,
        MenuPlan {
            rect: (x, y, box_w, height),
            title: title_raw,
            items,
            focused: menu.focused,
        },
    ))
}

/// Why a menu closed by itself, as a frame drew it (CM-13).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Notice {
    /// The box on the canvas.
    pub rect: (i32, i32, i32, i32),
    /// `Labels::menu_closed`, as the labels hold it.
    pub text: String,
}

/// Say once why the menu closed by itself (MUI-068 CM-13):
/// `Labels::menu_closed` in a box across the column at the bottom of the
/// content area `area`, over the content, with a border and no effect.
pub(crate) fn notice(
    engine: &mut TextEngine,
    look: &Look,
    labels: &Labels<'_>,
    document: &Document,
    area: (i32, i32),
    (column_x, column_w): (i32, i32),
) -> Result<(Vec<Op>, Notice), DrawError> {
    let (m, s) = (look.metrics, look.scheme);
    let frame = m.border + m.unit;
    let text = field(
        engine,
        document.base_direction(),
        labels.menu_closed,
        (false, true),
    )?;
    let inner_w = (column_w - 2 * frame).max(1);
    let lines = engine
        .lines(Weight::Regular, m.body, &text, inner_w as f32)
        .map_err(text_error)?;
    let height = lines.len() as i32 * m.body_line.height + 2 * frame;
    let y = (area.1 - m.unit - height).max(area.0);
    let mut ops = vec![
        Op::RoundRect {
            x: column_x,
            y,
            w: column_w,
            h: height,
            radius: m.radius,
            colour: s.muted,
        },
        Op::RoundRect {
            x: column_x + m.border,
            y: y + m.border,
            w: column_w - 2 * m.border,
            h: height - 2 * m.border,
            radius: (m.radius - m.border as f32).max(0.0),
            colour: s.surface,
        },
    ];
    emit(
        &mut ops,
        lines,
        (column_x + frame, y + frame),
        (Weight::Regular, m.body, m.body_line),
        s.text,
    );
    if document.base_direction() == manyui_core::Direction::Rtl {
        let axis = 2 * column_x + column_w;
        for op in &mut ops {
            op.mirror(axis);
        }
    }
    Ok((
        ops,
        Notice {
            rect: (column_x, y, column_w, height),
            text: labels.menu_closed.to_owned(),
        },
    ))
}

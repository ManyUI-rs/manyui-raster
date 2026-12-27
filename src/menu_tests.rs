// SPDX-FileCopyrightText: 2026 ManyUI-rs contributors
// SPDX-License-Identifier: MIT

//! The row menu (MUI-068 §7, CM-18): what it holds, how it opens, what its
//! keys and the pointer do, the guards of the presented frame and of a
//! held Enter, what a revision does to it, where it is drawn, and its
//! accessibility nodes.

use super::*;
use manyui_core::{
    has_menus, menu_entries, Align, Choice, Column, CommandIntent, CommandName, CommandTarget,
    ItemAction, ItemCommand, MenuSection, Shortcut, ShortcutKey, StandardCommand, StandardDecl,
    TableRow,
};
use manyui_gate::{Controller, KeyKind};

const WIDTH: u32 = 1024;
const HEIGHT: u32 = 768;

const DELETE: Shortcut = Shortcut::new(ShortcutKey::Delete);
const INSERT: Shortcut = Shortcut::new(ShortcutKey::Insert);
const F2: Shortcut = Shortcut::new(ShortcutKey::F(2));

const COPY: CommandName = CommandName::Standard(StandardCommand::Copy);
const PASTE: CommandName = CommandName::Standard(StandardCommand::Paste);

/// The entries of the menu on `a`, by name, in order.
const ON_A: [&str; 6] = ["Copy", "Paste", "RENAME", "OPEN", "SHARE", "TRASH"];

fn table(rows: &[&str]) -> Widget {
    Widget::Table {
        id: "files".into(),
        columns: vec![Column {
            header: "Name".into(),
            align: Align::Start,
        }],
        sort: None,
        rows: rows
            .iter()
            .map(|row| TableRow {
                id: (*row).into(),
                cells: vec![(*row).into()],
            })
            .collect(),
        window: None,
        focused: None,
    }
}

/// A file list, then a choice; no command.
fn plain(rows: &[&str]) -> Document {
    let close = Widget::Choice(Choice {
        id: "close".into(),
        label: "Close".into(),
        enabled: true,
    });
    let root = Widget::Group {
        id: "root".into(),
        label: String::new(),
        children: vec![table(rows), close],
    };
    Document::new("files".into(), "Files".into(), root).unwrap()
}

/// A command labelled as its ID in capitals, on `shortcut` if given.
fn command(id: &str, shortcut: Option<Shortcut>) -> ItemCommand {
    ItemCommand {
        shortcut,
        ..ItemCommand::new(id, id.to_uppercase())
    }
}

fn standard(command: StandardCommand, shortcut: Option<Shortcut>) -> StandardDecl {
    StandardDecl {
        command,
        enabled: true,
        shortcut,
    }
}

/// [`plain`] with commands: TRASH on Delete, destructive and declared
/// first; RENAME on F2; OPEN; SHARE, disabled; Copy on Ctrl+Insert, Paste,
/// and Back, which is no entry (SC-11). The row `..` takes no host command
/// and `b` only RENAME (IA-02).
fn files_of(rows: &[&str]) -> Document {
    let commands = vec![
        ItemCommand {
            destructive: true,
            ..command("trash", Some(DELETE))
        },
        command("rename", Some(F2)),
        command("open", None),
        ItemCommand {
            enabled: false,
            ..command("share", None)
        },
    ];
    let standards = vec![
        standard(StandardCommand::Back, None),
        standard(StandardCommand::Copy, Some(INSERT.with_primary())),
        standard(StandardCommand::Paste, None),
    ];
    let mut document = plain(rows).with_item_commands("files", commands).unwrap();
    let sets: [(&str, &[&str]); 2] = [("..", &[]), ("b", &["rename"])];
    for (item, set) in sets {
        if rows.contains(&item) {
            document = document.with_item_command_set("files", item, set).unwrap();
        }
    }
    document.with_standard_commands("files", standards).unwrap()
}

fn files() -> Document {
    files_of(&["a", "b", ".."])
}

fn renderer_at(width: u32, height: u32) -> GraphicalRenderer {
    GraphicalRenderer::new(
        Fonts::noto_sans().unwrap(),
        Style::light(),
        MissingGlyphs::Replace,
        width,
        height,
        None,
    )
    .unwrap()
}

fn renderer() -> GraphicalRenderer {
    renderer_at(WIDTH, HEIGHT)
}

/// Lay `doc` out with `c`, as the frame the gate commits once it is
/// presented.
fn drawn(r: &mut GraphicalRenderer, c: &mut RasterController, doc: &Document) -> layout::Plan {
    r.lay_out(c, &Labels::english(), doc, &[]).unwrap().0
}

fn key(c: &mut RasterController, doc: &Document, k: RasterKey) -> RasterOutcome {
    c.handle(doc, k).unwrap()
}

/// A controller on `doc` drawn once, then the menu of its focused row
/// opened and drawn.
fn opened(r: &mut GraphicalRenderer, doc: &Document) -> RasterController {
    let mut c = RasterController::new(doc);
    drawn(r, &mut c, doc);
    key(&mut c, doc, RasterKey::Menu);
    assert!(c.menu_target().is_some());
    drawn(r, &mut c, doc);
    c
}

fn present(r: &mut GraphicalRenderer, gate: &mut ControllerGate) {
    let token = r.draw(gate, &Labels::english()).unwrap();
    gate.presented(token).unwrap();
}

fn shown(r: &mut GraphicalRenderer, document: Document) -> ControllerGate {
    let mut gate = ControllerGate::new(document).unwrap();
    present(r, &mut gate);
    gate
}

/// The command intent of `command` on the row `item` of the file list.
fn on(item: &str, command: CommandName, revision: Option<u64>) -> RasterOutcome {
    let target = match command {
        CommandName::Standard(StandardCommand::Paste) => CommandTarget::Widget,
        _ => CommandTarget::Item(item.into()),
    };
    RasterOutcome::Command(CommandIntent {
        screen_id: "files".into(),
        revision,
        widget: "files".into(),
        target,
        command,
    })
}

fn host(id: &str) -> CommandName {
    CommandName::Host(id.into())
}

fn row(index: usize) -> Target {
    Target::Item {
        collection: 0,
        index,
    }
}

fn centre(rect: PixelRect) -> (u32, u32) {
    (rect.x + rect.width / 2, rect.y + rect.height / 2)
}

/// The focused row on the canvas, as `plan` drew it with `c`.
fn row_on_canvas(plan: &layout::Plan, c: &RasterController) -> (i32, i32) {
    let (top, bottom) = plan.item_focus.unwrap();
    let dy = plan.area.0 - c.offset() as i32;
    (top + dy, bottom + dy)
}

/// Whether `rect` lies whole on a canvas of `width` by `height`.
fn inside(rect: (i32, i32, i32, i32), (width, height): (u32, u32)) -> bool {
    let (x, y, w, h) = rect;
    let (width, height) = (width as i32, height as i32);
    x >= 0 && y >= 0 && w > 0 && h > 0 && x + w <= width && y + h <= height
}

/// The triangles `plan` draws in the box `rect`: where each points, and
/// its left edge.
fn triangles(plan: &layout::Plan, rect: (i32, i32, i32, i32)) -> Vec<(Direction, i32)> {
    let (x0, y0, w, h) = rect;
    plan.fixed
        .iter()
        .filter_map(|op| match op {
            Op::Mark {
                kind: MarkKind::Triangle(direction),
                x,
                y,
                ..
            } => Some((*direction, *x, *y)),
            _ => None,
        })
        .filter(|(_, x, y)| (x0..x0 + w).contains(x) && (y0..y0 + h).contains(y))
        .map(|(direction, x, _)| (direction, x))
        .collect()
}

/// MUI-068 CM-01, SC-11, IA-02, IA-24: Copy and Paste first, then the
/// host's commands in its order, then its destructive one; a disabled
/// command is listed; Back is no entry; a row takes only its set.
#[test]
fn the_entries_are_the_standard_then_the_hosts_then_the_destructive() {
    let document = files();
    let names = |item: &str| -> Vec<CommandName> {
        menu_entries(&document, "files", item)
            .into_iter()
            .map(|entry| entry.command)
            .collect()
    };
    let on_a = [
        COPY,
        PASTE,
        host("rename"),
        host("open"),
        host("share"),
        host("trash"),
    ];
    assert_eq!(names("a"), on_a);
    assert_eq!(names("b"), [COPY, PASTE, host("rename")]);
    assert_eq!(names(".."), [COPY, PASTE]);
    let entries = menu_entries(&document, "files", "a");
    assert!(!entries[4].enabled);
    assert_eq!(entries[5].section, MenuSection::Destructive);
    assert_eq!(entries[0].target, CommandTarget::Item("a".into()));
    assert_eq!(entries[1].target, CommandTarget::Widget);
    assert!(has_menus(&document));
    assert!(!has_menus(&plain(&["a"])));
}

/// MUI-068 CM-05, CM-06, CM-20: the menu key opens the menu of a row a
/// frame drew whole in view, and only on a screen with commands; there,
/// neither the key nor a secondary click does anything at all.
#[test]
fn the_menu_opens_on_a_drawn_row_of_a_screen_with_commands() {
    let mut r = renderer();
    let document = files();
    let mut c = RasterController::new(&document);
    // No frame yet: nothing to open on.
    key(&mut c, &document, RasterKey::Menu);
    assert_eq!(c.menu_target(), None);
    drawn(&mut r, &mut c, &document);
    key(&mut c, &document, RasterKey::Menu);
    assert_eq!(c.menu_target(), Some(("files", "a")));
    key(&mut c, &document, RasterKey::Cancel);
    // A focus no frame drew yet: shown first, then opened.
    key(&mut c, &document, RasterKey::Next);
    key(&mut c, &document, RasterKey::Menu);
    assert_eq!(c.menu_target(), None);
    drawn(&mut r, &mut c, &document);
    key(&mut c, &document, RasterKey::Menu);
    assert_eq!(c.menu_target(), Some(("files", "b")));
    key(&mut c, &document, RasterKey::Cancel);
    // Nothing from the choices.
    key(&mut c, &document, RasterKey::NextZone);
    key(&mut c, &document, RasterKey::Menu);
    assert_eq!(c.menu_target(), None);

    // Without commands, neither the menu key nor a secondary click does
    // anything, not even focus the row (CM-20).
    let bare = plain(&["a", "b"]);
    let mut c = RasterController::new(&bare);
    drawn(&mut r, &mut c, &bare);
    key(&mut c, &bare, RasterKey::Menu);
    let outcome = key(&mut c, &bare, RasterKey::MenuAt(row(1)));
    assert_eq!(outcome, RasterOutcome::Continue);
    assert_eq!(c.menu_target(), None);
    assert_eq!(c.focus(), Some(row(0)));
}

/// MUI-068 MK-06: a screen holding a secret entry has no menu.
#[test]
fn a_screen_with_a_secret_entry_has_no_menu() {
    let secret = Widget::SecretEntry {
        id: "pass".into(),
        label: "Passphrase".into(),
        repeat: None,
        length: 3,
        cursor: true,
    };
    let root = Widget::Group {
        id: "root".into(),
        label: String::new(),
        children: vec![table(&["a"]), secret],
    };
    let document = Document::new("files".into(), "Files".into(), root).unwrap();
    assert!(!has_menus(&document));
    assert!(menu_entries(&document, "files", "a").is_empty());
    let mut r = renderer();
    let mut c = RasterController::new(&document);
    drawn(&mut r, &mut c, &document);
    key(&mut c, &document, RasterKey::Menu);
    key(&mut c, &document, RasterKey::MenuAt(row(0)));
    assert_eq!(c.menu_target(), None);
}

/// MUI-068 CM-07, CM-09: Up and Down move between enabled entries
/// without wrapping, Home and End go to the first and the last, and a
/// press on a disabled entry focuses nothing.
#[test]
fn keys_move_between_enabled_entries_without_wrapping() {
    let mut r = renderer();
    let document = files();
    let mut c = opened(&mut r, &document);
    let mut focused = |c: &mut RasterController, k: RasterKey| {
        key(c, &document, k);
        drawn(&mut r, c, &document).menu.unwrap().focused
    };
    assert_eq!(focused(&mut c, RasterKey::Previous), Some(0));
    assert_eq!(focused(&mut c, RasterKey::Next), Some(1));
    assert_eq!(focused(&mut c, RasterKey::Next), Some(2));
    assert_eq!(focused(&mut c, RasterKey::Next), Some(3));
    // SHARE is disabled: skipped.
    assert_eq!(focused(&mut c, RasterKey::Next), Some(5));
    assert_eq!(focused(&mut c, RasterKey::Next), Some(5));
    assert_eq!(focused(&mut c, RasterKey::Top), Some(0));
    assert_eq!(focused(&mut c, RasterKey::Bottom), Some(5));
    let press = RasterKey::Point(Target::MenuItem(4));
    assert_eq!(focused(&mut c, press), Some(5));
    assert_eq!(c.menu_target(), Some(("files", "a")));
}

/// MUI-068 CM-02, CM-10, CM-12: Enter chooses only the entry a frame
/// showed focused, gives its checked command, and closes the menu with
/// the focus on its row; through the gate, once that frame is presented.
#[test]
fn enter_chooses_only_an_entry_a_frame_showed_focused() {
    let mut r = renderer();
    let document = files();
    let mut c = RasterController::new(&document);
    drawn(&mut r, &mut c, &document);
    key(&mut c, &document, RasterKey::Menu);
    // No frame has shown the menu yet.
    let outcome = key(&mut c, &document, RasterKey::Activate);
    assert_eq!(outcome, RasterOutcome::Continue);
    drawn(&mut r, &mut c, &document);
    // Down, then Enter before a frame shows Paste focused: nothing.
    key(&mut c, &document, RasterKey::Next);
    let outcome = key(&mut c, &document, RasterKey::Activate);
    assert_eq!(outcome, RasterOutcome::Continue);
    assert_eq!(c.menu_target(), Some(("files", "a")));
    drawn(&mut r, &mut c, &document);
    let outcome = key(&mut c, &document, RasterKey::Activate);
    assert_eq!(outcome, on("a", PASTE, None));
    assert_eq!(c.menu_target(), None);
    assert_eq!(c.focus(), Some(row(0)));

    // Through the gate: the frame showing the menu must be presented.
    let mut gate = shown(&mut r, files());
    let opening = gate.handle(RasterKey::Menu);
    assert_eq!(opening, Ok(RasterOutcome::Continue));
    let early = gate.handle(RasterKey::Activate);
    assert_eq!(early, Ok(RasterOutcome::Continue));
    present(&mut r, &mut gate);
    let outcome = gate.handle(RasterKey::Activate).unwrap();
    assert_eq!(outcome, on("a", COPY, None));
    assert_eq!(RasterController::kind(&outcome), KeyKind::Action);
}

/// MUI-068 CM-10: once an entry was chosen, a held Enter's repeats do not
/// activate the row under the menu until a new revision, or, without
/// revisions, another document drawn.
#[test]
fn a_held_enter_after_a_choice_activates_nothing_until_a_new_revision() {
    let mut r = renderer();
    let one = files().with_revision(1);
    let mut c = opened(&mut r, &one);
    let chosen = key(&mut c, &one, RasterKey::Activate);
    assert_eq!(chosen, on("a", COPY, Some(1)));
    drawn(&mut r, &mut c, &one);
    let repeat = key(&mut c, &one, RasterKey::Activate);
    assert_eq!(repeat, RasterOutcome::Continue);
    let two = files().with_revision(2);
    drawn(&mut r, &mut c, &two);
    let RasterOutcome::Intent(intent) = key(&mut c, &two, RasterKey::Activate) else {
        panic!("no row activated");
    };
    assert_eq!(intent.action, ItemAction::Activate("a".into()));

    // Without revisions: the same document drawn again lifts nothing,
    // another one does.
    let same = files();
    let mut c = opened(&mut r, &same);
    let chosen = key(&mut c, &same, RasterKey::Activate);
    assert_eq!(chosen, on("a", COPY, None));
    drawn(&mut r, &mut c, &same);
    let repeat = key(&mut c, &same, RasterKey::Activate);
    assert_eq!(repeat, RasterOutcome::Continue);
    let other = files_of(&["a", "b", "..", "c"]);
    drawn(&mut r, &mut c, &other);
    let outcome = key(&mut c, &other, RasterKey::Activate);
    assert!(matches!(outcome, RasterOutcome::Intent(_)), "{outcome:?}");
}

/// MUI-068 CM-09, CM-11, CM-17: keys under the menu, a printable one
/// included, do nothing; Escape, Tab and Shift+Tab close it and give
/// nothing, one level at a time; Ctrl+C is still Interrupt.
#[test]
fn escape_closes_the_menu_and_keys_under_it_do_nothing() {
    let mut r = renderer();
    let document = files();
    let mut c = opened(&mut r, &document);
    let typed = RasterKey::Edit(manyui_core::TextEdit::Insert("r".into()));
    for k in [
        RasterKey::Left,
        RasterKey::Right,
        RasterKey::LineDown,
        RasterKey::PageDown,
        RasterKey::SortNext,
        RasterKey::ZoomOut,
        RasterKey::ShowCursor,
        RasterKey::Menu,
        RasterKey::Point(Target::Menu),
        RasterKey::Press(Target::Menu),
        typed,
    ] {
        let outcome = key(&mut c, &document, k.clone());
        assert_eq!(outcome, RasterOutcome::Continue, "{k:?}");
        assert_eq!(c.menu_target(), Some(("files", "a")), "{k:?}");
        assert_eq!(c.focus(), Some(row(0)), "{k:?}");
        assert_eq!(c.offset(), 0, "{k:?}");
    }
    let plan = drawn(&mut r, &mut c, &document);
    assert_eq!(plan.menu.unwrap().focused, Some(0));
    let outcome = key(&mut c, &document, RasterKey::Cancel);
    assert_eq!(outcome, RasterOutcome::Continue);
    assert_eq!(c.menu_target(), None);
    assert_eq!(c.focus(), Some(row(0)));
    // One Escape leaves one level: the next one leaves the screen.
    let outcome = key(&mut c, &document, RasterKey::Cancel);
    assert_eq!(outcome, RasterOutcome::Cancel);
    for k in [RasterKey::NextZone, RasterKey::PreviousZone] {
        key(&mut c, &document, RasterKey::Menu);
        assert_eq!(c.menu_target(), Some(("files", "a")));
        let outcome = key(&mut c, &document, k);
        assert_eq!(outcome, RasterOutcome::Continue);
        assert_eq!(c.menu_target(), None);
        assert_eq!(c.focus(), Some(row(0)));
    }
    key(&mut c, &document, RasterKey::Menu);
    let outcome = key(&mut c, &document, RasterKey::Interrupt);
    assert_eq!(outcome, RasterOutcome::Interrupt);
    assert_eq!(c.menu_target(), None);
}

/// MUI-068 CM-07, CM-11, CM-17: while the menu is open, what is outside
/// it, its box and its entries are the only targets; a press on a
/// disabled entry leaves it open; a click on an entry chooses it; a press
/// outside closes it and does nothing else.
#[test]
fn the_pointer_reaches_only_the_menu_while_it_is_open() {
    let mut r = renderer();
    let mut gate = shown(&mut r, files());
    assert!(r.targets().iter().any(|(target, _)| target == row(0)));
    gate.handle(RasterKey::Menu).unwrap();
    present(&mut r, &mut gate);
    let targets = r.targets().clone();
    let kinds: Vec<Target> = targets.iter().map(|(target, _)| target).collect();
    let mut expected = vec![Target::OutsideMenu, Target::Menu];
    expected.extend((0..ON_A.len()).map(Target::MenuItem));
    assert_eq!(kinds, expected);
    assert_eq!(targets.hit(1, 1), Some(Target::OutsideMenu));
    let (x, y) = centre(targets.rect(Target::MenuItem(4)).unwrap());
    assert_eq!(targets.hit(x, y), Some(Target::MenuItem(4)));

    // A click on the disabled entry: nothing, and the menu stays open.
    let mut clicks = Clicks::new();
    let down = clicks.press(Some(Target::MenuItem(4)), 0).unwrap();
    assert_eq!(gate.handle(down), Ok(RasterOutcome::Continue));
    present(&mut r, &mut gate);
    let up = clicks.release(Some(Target::MenuItem(4)), 50).unwrap();
    assert_eq!(gate.handle(up), Ok(RasterOutcome::Continue));
    present(&mut r, &mut gate);
    assert!(r.accessibility().get("menu").is_some());

    // A click on RENAME focuses it, then chooses it.
    let down = clicks.press(Some(Target::MenuItem(2)), 1000).unwrap();
    assert_eq!(gate.handle(down), Ok(RasterOutcome::Continue));
    present(&mut r, &mut gate);
    let up = clicks.release(Some(Target::MenuItem(2)), 1050).unwrap();
    assert_eq!(gate.handle(up), Ok(on("a", host("rename"), None)));
    present(&mut r, &mut gate);
    assert!(r.accessibility().get("menu").is_none());

    // A press outside closes it, and does nothing else.
    gate.handle(RasterKey::Menu).unwrap();
    present(&mut r, &mut gate);
    let down = clicks.press(Some(Target::OutsideMenu), 2000).unwrap();
    assert_eq!(gate.handle(down), Ok(RasterOutcome::Continue));
    assert_eq!(clicks.release(Some(Target::OutsideMenu), 2050), None);
    present(&mut r, &mut gate);
    assert!(r.accessibility().get("menu").is_none());
    assert_eq!(gate.focused_item(), Some(("files", "a")));
    assert!(r.targets().iter().any(|(target, _)| target == row(1)));
}

/// MUI-068 CM-10: a fast click on an entry, its press and release both
/// before the frame that shows the entry focused, only focuses it, and the
/// menu stays open on it; a second click, after that frame, chooses it.
#[test]
fn a_fast_click_focuses_an_entry_and_a_second_click_chooses_it() {
    let mut r = renderer();
    let mut gate = shown(&mut r, files());
    gate.handle(RasterKey::Menu).unwrap();
    present(&mut r, &mut gate);
    let mut clicks = Clicks::new();
    let rename = Some(Target::MenuItem(2));
    let down = clicks.press(rename, 0).unwrap();
    assert_eq!(gate.handle(down), Ok(RasterOutcome::Continue));
    let up = clicks.release(rename, 40).unwrap();
    assert_eq!(gate.handle(up), Ok(RasterOutcome::Continue));
    present(&mut r, &mut gate);
    let tree = r.accessibility();
    assert!(tree.get("menu").is_some());
    assert_eq!(tree.focus().unwrap().key, "menuitem:files/rename");
    // The second click, after that frame.
    let down = clicks.press(rename, 400).unwrap();
    assert_eq!(gate.handle(down), Ok(RasterOutcome::Continue));
    present(&mut r, &mut gate);
    let up = clicks.release(rename, 440).unwrap();
    assert_eq!(gate.handle(up), Ok(on("a", host("rename"), None)));

    // The controller alone: the release once a frame has shown the entry
    // focused chooses it.
    let document = files();
    let mut c = opened(&mut r, &document);
    key(&mut c, &document, RasterKey::Point(Target::MenuItem(2)));
    let early = key(&mut c, &document, RasterKey::Press(Target::MenuItem(2)));
    assert_eq!(early, RasterOutcome::Continue);
    assert_eq!(c.menu_target(), Some(("files", "a")));
    drawn(&mut r, &mut c, &document);
    key(&mut c, &document, RasterKey::Point(Target::MenuItem(2)));
    let chosen = key(&mut c, &document, RasterKey::Press(Target::MenuItem(2)));
    assert_eq!(chosen, on("a", host("rename"), None));
}

/// MUI-068 CM-03, CM-04: a secondary click on a row focuses it and opens
/// its menu, named by that row; one outside closes it.
#[test]
fn a_secondary_click_opens_the_menu_of_the_row_under_it() {
    let mut r = renderer();
    let mut gate = shown(&mut r, files());
    let (x, y) = centre(r.targets().rect(row(1)).unwrap());
    let mut clicks = Clicks::new();
    let open = clicks.secondary(r.targets().hit(x, y)).unwrap();
    assert_eq!(open, RasterKey::MenuAt(row(1)));
    assert!(gate.handle(open).is_ok());
    present(&mut r, &mut gate);
    assert_eq!(gate.focused_item(), Some(("files", "b")));
    let tree = r.accessibility();
    let menu = tree.get("menu").unwrap();
    assert_eq!(menu.name, "b");
    // `b` takes only RENAME of the host's commands (IA-02).
    assert_eq!(menu.children.len(), 3);
    let close = clicks.secondary(Some(Target::OutsideMenu)).unwrap();
    assert!(gate.handle(close).is_ok());
    present(&mut r, &mut gate);
    assert!(r.accessibility().get("menu").is_none());
    assert_eq!(clicks.secondary(None), None);
}

/// MUI-068 CM-13, CM-13a: a revision with the same entries keeps the
/// menu, whose entry acts only once a frame of that revision has shown it;
/// any other revision closes it, a key that comes with it gives nothing,
/// and the next frame says why, once, to assistive technology too.
#[test]
fn a_revision_keeps_the_menu_only_with_the_same_entries() {
    let mut r = renderer();
    let one = files().with_revision(1);
    let mut c = opened(&mut r, &one);
    let two = files().with_revision(2);
    let early = key(&mut c, &two, RasterKey::Activate);
    assert_eq!(early, RasterOutcome::Continue);
    assert_eq!(c.menu_target(), Some(("files", "a")));
    drawn(&mut r, &mut c, &two);
    let chosen = key(&mut c, &two, RasterKey::Activate);
    assert_eq!(chosen, on("a", COPY, Some(2)));

    // Other commands: the menu closes, and the Escape meant for it gives
    // nothing.
    let disabled = ItemCommand {
        enabled: false,
        ..command("rename", Some(F2))
    };
    let three = plain(&["a", "b", ".."])
        .with_item_commands("files", vec![disabled])
        .unwrap()
        .with_revision(3);
    let mut c = opened(&mut r, &files().with_revision(2));
    let outcome = key(&mut c, &three, RasterKey::Cancel);
    assert_eq!(outcome, RasterOutcome::Continue);
    assert_eq!(c.menu_target(), None);
    assert_eq!(c.focus(), Some(row(0)));
    let notice = drawn(&mut r, &mut c, &three).notice.unwrap();
    assert_eq!(notice.text, Labels::english().menu_closed);
    assert!(drawn(&mut r, &mut c, &three).notice.is_none());
    let outcome = key(&mut c, &three, RasterKey::Cancel);
    assert_eq!(outcome, RasterOutcome::Cancel);

    // Its row gone: closed.
    let mut c = opened(&mut r, &files().with_revision(4));
    let gone = files_of(&["b", ".."]).with_revision(5);
    drawn(&mut r, &mut c, &gone);
    assert_eq!(c.menu_target(), None);

    // Through the gate, assistive technology hears it once too.
    let mut gate = shown(&mut r, files().with_revision(1));
    gate.handle(RasterKey::Menu).unwrap();
    present(&mut r, &mut gate);
    gate.replace_document(three);
    present(&mut r, &mut gate);
    let tree = r.accessibility();
    let notice = tree.get("menu.closed").unwrap();
    assert_eq!(notice.role, Role::Status);
    assert_eq!(notice.name, Labels::english().menu_closed);
    assert_eq!(tree.focus().unwrap().key, "item:files/a");
    present(&mut r, &mut gate);
    assert!(r.accessibility().get("menu.closed").is_none());
}

/// MUI-068 CM-16, CM-18: the box stays within the canvas, below the
/// focused row when it fits, else above it; taller than the canvas, it is
/// paged around its focused entry, whole entries only, a triangle on the
/// side where more are.
#[test]
fn the_menu_stands_below_the_row_else_above_it_else_paged() {
    // Below the row.
    let mut r = renderer();
    let document = files();
    let mut c = opened(&mut r, &document);
    let plan = drawn(&mut r, &mut c, &document);
    let menu = plan.menu.clone().unwrap();
    assert!(inside(menu.rect, (WIDTH, HEIGHT)), "{menu:?}");
    assert!(menu.rect.1 >= row_on_canvas(&plan, &c).1, "{menu:?}");
    assert_eq!(menu.rect.0, plan.column.0);
    let (x, y, w, h) = menu.rect;
    for item in &menu.items {
        let (ix, iy, iw, ih) = item.rect.unwrap();
        assert!(ix >= x && ix + iw <= x + w && iy >= y && iy + ih <= y + h);
    }
    // The focused entry's mark alone.
    let marks = triangles(&plan, menu.rect);
    assert_eq!(marks.len(), 1, "{marks:?}");

    // Above it: the last of many rows, at the bottom of the page.
    let names: Vec<String> = (0..40).map(|n| format!("file-{n:02}")).collect();
    let rows: Vec<&str> = names.iter().map(String::as_str).collect();
    let many = files_of(&rows);
    let mut c = RasterController::new(&many);
    drawn(&mut r, &mut c, &many);
    key(&mut c, &many, RasterKey::Bottom);
    drawn(&mut r, &mut c, &many);
    key(&mut c, &many, RasterKey::Menu);
    assert_eq!(c.menu_target(), Some(("files", "file-39")));
    let plan = drawn(&mut r, &mut c, &many);
    let menu = plan.menu.clone().unwrap();
    assert!(inside(menu.rect, (WIDTH, HEIGHT)), "{menu:?}");
    let (top, _) = row_on_canvas(&plan, &c);
    assert!(menu.rect.1 + menu.rect.3 <= top, "{menu:?}");

    // Paged: a canvas lower than the menu.
    let mut r = renderer_at(480, 300);
    let mut c = opened(&mut r, &document);
    let plan = drawn(&mut r, &mut c, &document);
    let menu = plan.menu.clone().unwrap();
    assert!(inside(menu.rect, (480, 300)), "{menu:?}");
    assert!(menu.items[0].rect.is_some(), "{menu:?}");
    assert!(menu.items[5].rect.is_none(), "{menu:?}");
    let marks = triangles(&plan, menu.rect);
    let points: Vec<Direction> = marks.iter().map(|mark| mark.0).collect();
    assert!(points.contains(&Direction::Down), "{points:?}");
    assert!(!points.contains(&Direction::Up), "{points:?}");
    // The page follows the focused entry.
    key(&mut c, &document, RasterKey::Bottom);
    let plan = drawn(&mut r, &mut c, &document);
    let menu = plan.menu.clone().unwrap();
    assert_eq!(menu.focused, Some(5));
    assert!(menu.items[0].rect.is_none(), "{menu:?}");
    let (_, y, _, h) = menu.items[5].rect.unwrap();
    assert!(y >= menu.rect.1 && y + h <= menu.rect.1 + menu.rect.3);
    let marks = triangles(&plan, menu.rect);
    let points: Vec<Direction> = marks.iter().map(|mark| mark.0).collect();
    assert!(points.contains(&Direction::Up), "{points:?}");
    assert!(!points.contains(&Direction::Down), "{points:?}");
}

/// MUI-068 CM-16, MUI-012: a canvas that cannot show one whole entry
/// refuses the frame rather than cut it, and a zero-sized one is safe.
#[test]
fn a_canvas_too_small_for_one_entry_refuses_the_menu() {
    let mut r = renderer();
    let document = files();
    let entries = menu_entries(&document, "files", "a");
    let sizes: [(u32, u32); 4] = [(0, 0), (1, 1), (40, 40), (1024, 60)];
    for canvas in sizes {
        let mut open = menu::Menu::new("files".into(), "a".into(), entries.clone());
        let place = menu::Place {
            anchor: Some((10, 20)),
            column: (0, canvas.0 as i32),
            canvas,
        };
        let laid = menu::lay_out(
            &mut r.engine,
            &r.look,
            &Labels::english(),
            &document,
            &mut open,
            KeyPlatform::Kms,
            place,
        );
        assert_eq!(laid.err(), Some(DrawError::TooSmall), "{canvas:?}");
    }
}

/// MUI-057 UT-20: in a right-to-left document the box stands at the
/// column's end, its focused entry marked on the right, pointing left.
#[test]
fn a_right_to_left_menu_is_mirrored() {
    let mut r = renderer();
    let document = files().with_dir(manyui_core::Direction::Rtl);
    let mut c = opened(&mut r, &document);
    let plan = drawn(&mut r, &mut c, &document);
    let rect = plan.menu.as_ref().unwrap().rect;
    assert_eq!(rect.0 + rect.2, plan.column.0 + plan.column.1);
    let marks = triangles(&plan, rect);
    assert_eq!(marks.len(), 1, "{marks:?}");
    assert_eq!(marks[0].0, Direction::Left);
    assert!(marks[0].1 > rect.0 + rect.2 / 2);

    // Left to right: at the column's start, pointing right.
    let document = files();
    let mut c = opened(&mut r, &document);
    let plan = drawn(&mut r, &mut c, &document);
    let rect = plan.menu.as_ref().unwrap().rect;
    assert_eq!(rect.0, plan.column.0);
    let marks = triangles(&plan, rect);
    assert_eq!(marks.len(), 1, "{marks:?}");
    assert_eq!(marks[0].0, Direction::Right);
    assert!(marks[0].1 < rect.0 + rect.2 / 2);
}

/// MUI-068 CM-12, CM-17, CM-18, MK-21: a `Menu` named by its target, its
/// entries as `MenuItem`s with their disabled state and shortcut, the
/// focus in it while it is open and back on the row after; the nodes
/// under it have no action.
#[test]
fn the_accessibility_tree_holds_the_menu_and_its_items() {
    let mut r = renderer();
    let mut gate = shown(&mut r, files());
    gate.handle(RasterKey::Menu).unwrap();
    present(&mut r, &mut gate);
    let tree = r.accessibility();
    let menu = tree.get("menu").unwrap();
    assert_eq!(menu.role, Role::Menu);
    assert_eq!(menu.name, "a");
    assert!(menu.bounds.is_some());
    let items: Vec<&AccessNode> = menu.children.iter().map(|&n| &tree.nodes()[n]).collect();
    let names: Vec<&str> = items.iter().map(|item| item.name.as_str()).collect();
    assert_eq!(names, ON_A);
    let shortcuts: Vec<Option<&str>> = items
        .iter()
        .map(|item| item.keyboard_shortcut.as_deref())
        .collect();
    let expected = [
        Some("Ctrl+Ins"),
        Some("Ctrl+V"),
        Some("F2"),
        None,
        None,
        Some("Del"),
    ];
    assert_eq!(shortcuts, expected);
    for (n, item) in items.iter().enumerate() {
        assert_eq!(item.role, Role::MenuItem);
        assert_eq!(item.disabled, n == 4);
        assert_eq!(item.position, Some((n + 1, ON_A.len())));
        assert_eq!(item.target, Some(Target::MenuItem(n)));
        assert_eq!(item.actions.click, n != 4);
    }
    assert_eq!(items[0].key, "menuitem:files/manyui.copy");
    assert_eq!(items[2].key, "menuitem:files/rename");
    let focus = tree.focus().unwrap();
    assert_eq!(focus.key, "menuitem:files/manyui.copy");
    assert!(focus.focused);
    let under = tree.get("item:files/a").unwrap();
    assert!(!under.actions.click && !under.actions.focus && !under.focused);

    // Closed: the focus is the row's again (CM-12).
    gate.handle(RasterKey::Cancel).unwrap();
    present(&mut r, &mut gate);
    let tree = r.accessibility();
    assert!(tree.get("menu").is_none());
    assert_eq!(tree.focus().unwrap().key, "item:files/a");
    assert!(tree.get("item:files/a").unwrap().actions.click);
}

/// MUI-068 MK-19, SC-05, SC-07, IA-13: the platform's keys of the
/// standard commands, without Ctrl+C on KMS, in the hints and the
/// accessibility tree; no hint for a letter alone on a screen holding
/// literal text. How a hint is written is the core's
/// (`manyui_core::shortcut_hint`), tested there.
#[test]
fn hints_name_the_keys_that_arrive() {
    let letter = |letter| Shortcut::new(ShortcutKey::Letter(letter));
    let ctrl = |c| Some(letter(c).with_primary());
    assert_eq!(standard_key(KeyPlatform::Kms, StandardCommand::Copy), None);
    let copy = standard_key(KeyPlatform::Desktop, StandardCommand::Copy);
    assert_eq!(copy, ctrl('c'));
    for platform in [KeyPlatform::Kms, KeyPlatform::Desktop] {
        assert_eq!(standard_key(platform, StandardCommand::Cut), ctrl('x'));
        assert_eq!(standard_key(platform, StandardCommand::Paste), ctrl('v'));
        assert_eq!(standard_key(platform, StandardCommand::Back), None);
    }

    // Copy on the desktop, without a host key: Ctrl+C.
    let mut r = renderer();
    r.set_key_platform(KeyPlatform::Desktop);
    let copy = standard(StandardCommand::Copy, None);
    let document = plain(&["a"])
        .with_standard_commands("files", vec![copy])
        .unwrap();
    let mut gate = shown(&mut r, document);
    gate.handle(RasterKey::Menu).unwrap();
    present(&mut r, &mut gate);
    let tree = r.accessibility();
    let item = tree.get("menuitem:files/manyui.copy").unwrap();
    assert_eq!(item.keyboard_shortcut.as_deref(), Some("Ctrl+C"));

    // A letter alone: its hint hidden where literal text is shown.
    let open = |document: Document| {
        let open = command("open", Some(letter('o')));
        document.with_item_commands("files", vec![open]).unwrap()
    };
    let literal = plain(&["a"]).with_literal("files").unwrap();
    for (document, hint) in [(open(plain(&["a"])), Some("o")), (open(literal), None)] {
        let mut r = renderer();
        let mut gate = shown(&mut r, document);
        gate.handle(RasterKey::Menu).unwrap();
        present(&mut r, &mut gate);
        let tree = r.accessibility();
        let item = tree.get("menuitem:files/open").unwrap();
        assert_eq!(item.keyboard_shortcut.as_deref(), hint);
    }
}

/// MUI-068 CM-20: on a screen without commands the menu key changes
/// nothing: no menu, the same targets.
#[test]
fn a_screen_without_commands_is_as_before() {
    let mut r = renderer();
    let mut gate = shown(&mut r, plain(&["a", "b"]));
    let before = r.targets().log_line();
    let outcome = gate.handle(RasterKey::Menu);
    assert_eq!(outcome, Ok(RasterOutcome::Continue));
    present(&mut r, &mut gate);
    assert_eq!(r.targets().log_line(), before);
    assert!(r.accessibility().get("menu").is_none());
}

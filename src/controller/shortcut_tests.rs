// SPDX-FileCopyrightText: 2026 ManyUI-rs contributors
// SPDX-License-Identifier: MIT

//! Shortcuts (MUI-068, MUI-061 IA-10 to IA-15): what the core's routing
//! gives through this controller, and the renderer's guards around it,
//! as `manyui-tui`'s shortcut tests check them: the frame presented, the
//! row drawn focused, one outcome per revision, holding while edits are
//! in flight, a stale focus, text entries, secret screens, the keys each
//! platform receives, and Ctrl+C on KMS (SC-07, SC-08).

use super::*;
use crate::{ControllerGate, Fonts, GateError, GraphicalRenderer, MissingGlyphs, Style};
use manyui_core::{
    commands_act, Align, Choice, Column, CommandName, CommandTarget, DocumentError, ItemCommand,
    Labels, ShortcutKey, StandardDecl, TableRow,
};

const DELETE: Shortcut = Shortcut::new(ShortcutKey::Delete);
const INSERT: Shortcut = Shortcut::new(ShortcutKey::Insert);

const COPY: CommandName = CommandName::Standard(StandardCommand::Copy);

fn letter(letter: char) -> Shortcut {
    Shortcut::new(ShortcutKey::Letter(letter))
}

fn ctrl(letter: char) -> Shortcut {
    self::letter(letter).with_primary()
}

fn f(number: u8) -> Shortcut {
    Shortcut::new(ShortcutKey::F(number))
}

fn choice(id: &str) -> Widget {
    Widget::Choice(Choice {
        id: id.into(),
        label: id.into(),
        enabled: true,
    })
}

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

fn entry(id: &str) -> Widget {
    Widget::TextEntry {
        id: id.into(),
        label: "Name".into(),
        value: String::new(),
        caret: 0,
        max_length: 63,
        enabled: true,
        error: None,
    }
}

fn screen(children: Vec<Widget>) -> Document {
    let root = Widget::Group {
        id: "root".into(),
        label: String::new(),
        children,
    };
    Document::new("files".into(), "Files".into(), root).unwrap()
}

/// An item command labelled as its ID in capitals, bound to `shortcut`.
fn bound(id: &str, shortcut: Shortcut) -> ItemCommand {
    ItemCommand {
        shortcut: Some(shortcut),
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

/// A file list with the rows `rows`, then the action `reload` on Ctrl+R
/// and the choice `close`; F2 renames, Delete moves to the trash, F4
/// shares, disabled, and `o` opens; `..` takes no command and `b` only
/// rename (IA-02); Copy on Ctrl+Insert, Paste on the platform's Ctrl+V,
/// Back on Ctrl+B.
fn files_of(rows: &[&str]) -> Document {
    let share = ItemCommand {
        enabled: false,
        ..bound("share", f(4))
    };
    let commands = vec![
        bound("rename", f(2)),
        bound("trash", DELETE),
        share,
        bound("open", letter('o')),
    ];
    let standards = vec![
        standard(StandardCommand::Copy, Some(INSERT.with_primary())),
        standard(StandardCommand::Paste, None),
        standard(StandardCommand::Back, Some(ctrl('b'))),
    ];
    let mut document = screen(vec![table(rows), choice("reload"), choice("close")])
        .with_action("reload")
        .unwrap()
        .with_shortcut("reload", ctrl('r'))
        .unwrap()
        .with_item_commands("files", commands)
        .unwrap();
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

fn renderer() -> GraphicalRenderer {
    GraphicalRenderer::new(
        Fonts::noto_sans().unwrap(),
        Style::light(),
        MissingGlyphs::Replace,
        1024,
        768,
        None,
    )
    .unwrap()
}

/// Lay `doc` out with `c`, as the frame the gate commits once it is
/// presented.
fn drawn(r: &mut GraphicalRenderer, c: &mut RasterController, doc: &Document) {
    r.lay_out(c, &Labels::english(), doc, &[]).unwrap();
}

fn key(c: &mut RasterController, doc: &Document, k: RasterKey) -> RasterOutcome {
    c.handle(doc, k).unwrap()
}

/// A key of its own: the guard against a second shortcut outcome on one
/// revision (MK-12a) is lifted first, as a new revision would lift it, so
/// that the tests of routing see each press alone. The guard's own tests
/// use [`key`].
fn fresh(c: &mut RasterController, doc: &Document, k: RasterKey) -> RasterOutcome {
    c.given = None;
    key(c, doc, k)
}

/// [`fresh`] with the shortcut `shortcut`.
fn press(c: &mut RasterController, doc: &Document, shortcut: Shortcut) -> RasterOutcome {
    fresh(c, doc, RasterKey::Shortcut(shortcut))
}

/// The shortcut `shortcut` as a held key's repeats arrive: the guard
/// against a second outcome on one revision stays.
fn repeat(c: &mut RasterController, doc: &Document, shortcut: Shortcut) -> RasterOutcome {
    key(c, doc, RasterKey::Shortcut(shortcut))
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

fn select(choice: &str) -> RasterOutcome {
    RasterOutcome::Select(Select {
        screen_id: "files".into(),
        choice_id: choice.into(),
    })
}

fn command(revision: Option<u64>, target: CommandTarget, name: CommandName) -> RasterOutcome {
    RasterOutcome::Command(CommandIntent {
        screen_id: "files".into(),
        revision,
        widget: "files".into(),
        target,
        command: name,
    })
}

/// The command `name` on the row `item`, without revisions.
fn on(item: &str, name: CommandName) -> RasterOutcome {
    command(None, CommandTarget::Item(item.into()), name)
}

fn host(id: &str) -> CommandName {
    CommandName::Host(id.into())
}

/// The item action `action` on the file list, on `revision`.
fn intent(revision: Option<u64>, action: ItemAction) -> RasterOutcome {
    RasterOutcome::Intent(ItemIntent {
        screen_id: "files".into(),
        revision,
        widget: "files".into(),
        action,
    })
}

/// MUI-068 MK-02, SC-03, SC-05: an action's shortcut selects its choice,
/// an item command's and a standard command's give their checked intents
/// on the focused row or the widget; on the choices only the action's
/// acts, and with the row menu open none does (CM-17). Every outcome is an
/// action.
#[test]
fn a_shortcut_gives_what_the_screen_binds_to_it() {
    let mut r = renderer();
    let doc = files();
    let mut c = RasterController::new(&doc);
    assert_eq!(c.focused_item(), Some(("files", "a")));
    drawn(&mut r, &mut c, &doc);
    assert_eq!(press(&mut c, &doc, ctrl('r')), select("reload"));
    assert_eq!(press(&mut c, &doc, f(2)), on("a", host("rename")));
    assert_eq!(press(&mut c, &doc, DELETE), on("a", host("trash")));
    assert_eq!(press(&mut c, &doc, INSERT.with_primary()), on("a", COPY));
    let paste = CommandName::Standard(StandardCommand::Paste);
    let pasted = command(None, CommandTarget::Widget, paste);
    assert_eq!(press(&mut c, &doc, ctrl('v')), pasted);
    let back = intent(None, ItemAction::Back);
    assert_eq!(press(&mut c, &doc, ctrl('b')), back);
    // A letter alone acts on a row, beside its hint in the row menu (IA-13,
    // condition 4).
    assert_eq!(press(&mut c, &doc, letter('o')), on("a", host("open")));
    for outcome in [select("reload"), on("a", COPY), pasted, back] {
        assert_eq!(RasterController::kind(&outcome), KeyKind::Action);
    }
    // Cut and Undo are not declared, Ctrl+T and F3 are bound to nothing,
    // and SHARE is disabled.
    for shortcut in [ctrl('x'), ctrl('z'), ctrl('t'), f(3), f(4)] {
        let outcome = press(&mut c, &doc, shortcut);
        assert_eq!(outcome, RasterOutcome::Continue, "{shortcut:?}");
    }
    // With the row menu open, every key is the menu's.
    key(&mut c, &doc, RasterKey::Menu);
    assert_eq!(c.menu_target(), Some(("files", "a")));
    assert_eq!(press(&mut c, &doc, f(2)), RasterOutcome::Continue);
    assert_eq!(press(&mut c, &doc, ctrl('r')), RasterOutcome::Continue);
    assert_eq!(c.menu_target(), Some(("files", "a")));
    key(&mut c, &doc, RasterKey::Cancel);
    // On the choices, item and standard commands give nothing; the
    // action's shortcut still does.
    key(&mut c, &doc, RasterKey::NextZone);
    assert_eq!(c.focused_choice(), Some("reload"));
    for shortcut in [f(2), DELETE, INSERT.with_primary(), ctrl('v'), ctrl('b')] {
        let outcome = press(&mut c, &doc, shortcut);
        assert_eq!(outcome, RasterOutcome::Continue, "{shortcut:?}");
    }
    assert_eq!(press(&mut c, &doc, ctrl('r')), select("reload"));
}

/// MUI-061 IA-15: no shortcut acts before a frame of the revision followed
/// is presented, an action's included, which has no row to guard; nor,
/// through the gate, after a key moved the state since that frame.
#[test]
fn nothing_acts_before_a_frame_is_presented() {
    let mut r = renderer();
    let doc = files().with_revision(1);
    let mut c = RasterController::new(&doc);
    assert_eq!(press(&mut c, &doc, ctrl('r')), RasterOutcome::Continue);
    assert_eq!(press(&mut c, &doc, f(2)), RasterOutcome::Continue);
    drawn(&mut r, &mut c, &doc);
    assert_eq!(press(&mut c, &doc, ctrl('r')), select("reload"));
    // A new revision, not drawn yet.
    let next = files().with_revision(2);
    assert_eq!(press(&mut c, &next, ctrl('r')), RasterOutcome::Continue);
    drawn(&mut r, &mut c, &next);
    assert_eq!(press(&mut c, &next, ctrl('r')), select("reload"));

    // Through the gate: a frame drawn is not yet presented.
    let mut gate = ControllerGate::new(files()).unwrap();
    let token = r.draw(&mut gate, &Labels::english()).unwrap();
    let early = gate.handle(RasterKey::Shortcut(ctrl('r')));
    assert_eq!(early, Err(GateError::NotOnScreen));
    gate.presented(token).unwrap();
    // A key since the frame: the action's shortcut waits for the next one.
    gate.handle(RasterKey::NextZone).unwrap();
    let moved = gate.handle(RasterKey::Shortcut(ctrl('r')));
    assert_eq!(moved, Err(GateError::UnseenFocus));
    present(&mut r, &mut gate);
    let acted = gate.handle(RasterKey::Shortcut(ctrl('r')));
    assert_eq!(acted, Ok(select("reload")));
}

/// MUI-029, CM-05, SC-10: a command on a row no frame drew focused gives
/// nothing and scrolls that row into view; the next press, once a frame
/// shows it, acts. An action's shortcut has no row to wait for.
#[test]
fn a_row_not_drawn_focused_is_shown_first() {
    let mut r = renderer();
    let doc = files();
    let mut c = RasterController::new(&doc);
    drawn(&mut r, &mut c, &doc);
    key(&mut c, &doc, RasterKey::Next);
    assert_eq!(c.focused_item(), Some(("files", "b")));
    assert_eq!(press(&mut c, &doc, f(2)), RasterOutcome::Continue);
    assert_eq!(press(&mut c, &doc, ctrl('r')), select("reload"));
    drawn(&mut r, &mut c, &doc);
    assert_eq!(press(&mut c, &doc, f(2)), on("b", host("rename")));
    // `b` takes only rename (IA-02).
    assert_eq!(press(&mut c, &doc, DELETE), RasterOutcome::Continue);

    // A focused row scrolled out of view: the press scrolls back to it.
    let names: Vec<String> = (0..80).map(|n| format!("r{n}")).collect();
    let rows: Vec<&str> = names.iter().map(String::as_str).collect();
    let long = files_of(&rows);
    let mut c = RasterController::new(&long);
    drawn(&mut r, &mut c, &long);
    assert_eq!(press(&mut c, &long, f(2)), on("r0", host("rename")));
    for _ in 0..40 {
        key(&mut c, &long, RasterKey::LineDown);
    }
    drawn(&mut r, &mut c, &long);
    assert!(c.offset() > 0 && !c.reveal());
    assert_eq!(press(&mut c, &long, f(2)), RasterOutcome::Continue);
    assert!(c.reveal());
    drawn(&mut r, &mut c, &long);
    assert_eq!(press(&mut c, &long, f(2)), on("r0", host("rename")));

    // Through the gate: the press that shows the row is a navigation.
    let mut gate = shown(&mut r, files());
    gate.handle(RasterKey::Next).unwrap();
    let showing = gate.handle(RasterKey::Shortcut(f(2)));
    assert_eq!(showing, Ok(RasterOutcome::Continue));
    present(&mut r, &mut gate);
    let renamed = gate.handle(RasterKey::Shortcut(f(2)));
    assert_eq!(renamed, Ok(on("b", host("rename"))));
}

/// MUI-068 MK-12a, MUI-061 IA-15: a held key's repeats are presses, so a
/// shortcut gives one outcome per revision, a menu entry chosen counts as
/// one, and a new revision, once drawn, gives one again. Other keys, Enter
/// included, are not affected. Without revisions, another document drawn
/// lifts the guard; the same one drawn again does not.
#[test]
fn a_held_shortcut_gives_one_outcome_per_revision() {
    let mut r = renderer();
    let one = files().with_revision(1);
    let mut c = RasterController::new(&one);
    drawn(&mut r, &mut c, &one);
    let trash = |revision| command(revision, CommandTarget::Item("a".into()), host("trash"));
    assert_eq!(repeat(&mut c, &one, DELETE), trash(Some(1)));
    for shortcut in [DELETE, f(2), ctrl('r'), ctrl('b')] {
        let outcome = repeat(&mut c, &one, shortcut);
        assert_eq!(outcome, RasterOutcome::Continue, "{shortcut:?}");
    }
    let back = RasterKey::StandardButton(StandardCommand::Back);
    assert_eq!(key(&mut c, &one, back.clone()), RasterOutcome::Continue);
    // Enter is no shortcut: it activates the row.
    let activated = key(&mut c, &one, RasterKey::Activate);
    assert_eq!(activated, intent(Some(1), ItemAction::Activate("a".into())));
    drawn(&mut r, &mut c, &one);
    assert_eq!(repeat(&mut c, &one, DELETE), RasterOutcome::Continue);
    // The next revision: nothing before it is drawn, then one outcome.
    let two = files().with_revision(2);
    assert_eq!(repeat(&mut c, &two, DELETE), RasterOutcome::Continue);
    drawn(&mut r, &mut c, &two);
    assert_eq!(repeat(&mut c, &two, DELETE), trash(Some(2)));
    assert_eq!(key(&mut c, &two, back), RasterOutcome::Continue);
    // A menu entry chosen is the revision's outcome too.
    let three = files().with_revision(3);
    drawn(&mut r, &mut c, &three);
    key(&mut c, &three, RasterKey::Menu);
    drawn(&mut r, &mut c, &three);
    let copied = key(&mut c, &three, RasterKey::Activate);
    let copy = command(Some(3), CommandTarget::Item("a".into()), COPY);
    assert_eq!(copied, copy);
    assert_eq!(repeat(&mut c, &three, f(2)), RasterOutcome::Continue);

    // Without revisions.
    let same = files();
    let mut c = RasterController::new(&same);
    drawn(&mut r, &mut c, &same);
    assert_eq!(repeat(&mut c, &same, DELETE), trash(None));
    assert_eq!(repeat(&mut c, &same, DELETE), RasterOutcome::Continue);
    drawn(&mut r, &mut c, &same);
    assert_eq!(repeat(&mut c, &same, DELETE), RasterOutcome::Continue);
    // The host's answer: a file `c` appeared; acted on once drawn.
    let after = files_of(&["a", "b", "..", "c"]);
    assert_eq!(repeat(&mut c, &after, DELETE), RasterOutcome::Continue);
    drawn(&mut r, &mut c, &after);
    assert_eq!(repeat(&mut c, &after, DELETE), trash(None));
    assert_eq!(repeat(&mut c, &after, DELETE), RasterOutcome::Continue);
}

/// MUI-068 MK-03, MUI-048: a shortcut is held while an edit is in flight,
/// and given once the answer has been drawn; Interrupt is never held.
#[test]
fn a_shortcut_is_held_while_an_edit_is_in_flight() {
    let mut r = renderer();
    let form = |revision| {
        screen(vec![entry("name"), choice("go")])
            .with_action("go")
            .unwrap()
            .with_shortcut("go", ctrl('g'))
            .unwrap()
            .with_revision(revision)
    };
    let first = form(1);
    let mut c = RasterController::new(&first);
    assert_eq!(c.focused_entry(), Some("name"));
    drawn(&mut r, &mut c, &first);
    let typed = key(
        &mut c,
        &first,
        RasterKey::Edit(TextEdit::Insert("x".into())),
    );
    assert!(matches!(typed, RasterOutcome::Entry(_)), "{typed:?}");
    assert_eq!(press(&mut c, &first, ctrl('g')), RasterOutcome::Continue);
    let held = RasterKey::Shortcut(ctrl('g'));
    assert_eq!(c.held_key(), Some(&held));
    let interrupt = key(&mut c, &first, RasterKey::Interrupt);
    assert_eq!(interrupt, RasterOutcome::Interrupt);
    let second = form(2);
    drawn(&mut r, &mut c, &second);
    assert_eq!(c.release(&second), Ok(select("go")));
    assert_eq!(c.held_key(), None);
}

/// MUI-061 IA-02: a focus on a row the document shown no longer holds,
/// which nothing rebased, gives no command; an action's shortcut still
/// acts.
#[test]
fn a_stale_focus_gives_nothing() {
    let mut r = renderer();
    let doc = files();
    let mut c = RasterController::new(&doc);
    drawn(&mut r, &mut c, &doc);
    key(&mut c, &doc, RasterKey::Next);
    drawn(&mut r, &mut c, &doc);
    assert_eq!(press(&mut c, &doc, f(2)), on("b", host("rename")));
    // The same screen without `b`, and without revisions, drawn: nothing
    // rebases the focus, and the core refuses the row.
    let gone = files_of(&["a", ".."]);
    drawn(&mut r, &mut c, &gone);
    assert_eq!(c.focused_item(), Some(("files", "b")));
    for shortcut in [f(2), INSERT.with_primary(), letter('o')] {
        let outcome = press(&mut c, &gone, shortcut);
        assert_eq!(outcome, RasterOutcome::Continue, "{shortcut:?}");
    }
    assert_eq!(press(&mut c, &gone, ctrl('r')), select("reload"));
}

/// MUI-061 IA-15 without revisions: another document of the screen, with
/// other content, acts on nothing until a frame of it is laid out, even on
/// a controller driven without the gate; a document with the same content
/// is the one drawn.
#[test]
fn another_document_without_revisions_acts_once_drawn() {
    let mut r = renderer();
    let first = files();
    let mut c = RasterController::new(&first);
    drawn(&mut r, &mut c, &first);
    assert_eq!(press(&mut c, &first, f(2)), on("a", host("rename")));
    // The same content: still the document drawn.
    let same = files();
    assert_eq!(press(&mut c, &same, f(2)), on("a", host("rename")));
    // Other content: nothing, an action's included, until it is drawn.
    let other = files_of(&["a", "b", "..", "c"]);
    for shortcut in [f(2), ctrl('r')] {
        let outcome = press(&mut c, &other, shortcut);
        assert_eq!(outcome, RasterOutcome::Continue, "{shortcut:?}");
    }
    // Followed again, the first document waits for a frame too.
    assert_eq!(press(&mut c, &first, f(2)), RasterOutcome::Continue);
    drawn(&mut r, &mut c, &other);
    assert_eq!(press(&mut c, &other, f(2)), on("a", host("rename")));
    assert_eq!(press(&mut c, &other, ctrl('r')), select("reload"));
}

/// MUI-061 IA-14, MUI-068 MK-17, SC-09: while a text entry has the focus,
/// only an action's shortcut with Primary or Alt, or on a function key
/// alone, acts; Back's own key is the entry's, the mouse's button is not.
#[test]
fn in_a_text_entry_only_primary_alt_and_function_keys_act() {
    let mut r = renderer();
    let commands = vec![bound("trash", DELETE), bound("rename", f(2))];
    let children = vec![
        table(&["a"]),
        entry("name"),
        choice("go"),
        choice("next"),
        choice("help"),
        choice("find"),
    ];
    let mut doc = screen(children)
        .with_item_commands("files", commands)
        .unwrap()
        .with_standard_commands("files", vec![standard(StandardCommand::Back, None)])
        .unwrap();
    let actions = [
        ("go", ctrl('g')),
        ("next", letter('n')),
        ("help", f(1)),
        ("find", letter('f').with_alt()),
    ];
    for (action, shortcut) in actions {
        doc = doc.with_action(action).unwrap();
        doc = doc.with_shortcut(action, shortcut).unwrap();
    }
    let mut c = RasterController::new(&doc);
    key(&mut c, &doc, RasterKey::NextZone);
    assert_eq!(c.focused_entry(), Some("name"));
    drawn(&mut r, &mut c, &doc);
    assert_eq!(press(&mut c, &doc, ctrl('g')), select("go"));
    assert_eq!(press(&mut c, &doc, f(1)), select("help"));
    assert_eq!(press(&mut c, &doc, letter('f').with_alt()), select("find"));
    // A letter alone and Delete are the entry's; item commands need the
    // focus on their table.
    for shortcut in [letter('n'), DELETE, f(2)] {
        let outcome = press(&mut c, &doc, shortcut);
        assert_eq!(outcome, RasterOutcome::Continue, "{shortcut:?}");
    }
    let own = fresh(&mut c, &doc, RasterKey::Standard(StandardCommand::Back));
    assert_eq!(own, RasterOutcome::Continue);
    let button = fresh(
        &mut c,
        &doc,
        RasterKey::StandardButton(StandardCommand::Back),
    );
    assert_eq!(button, intent(None, ItemAction::Back));
    // Off the entry, the letter acts (IA-13).
    key(&mut c, &doc, RasterKey::NextZone);
    assert_eq!(c.focused_choice(), Some("go"));
    assert_eq!(press(&mut c, &doc, letter('n')), select("next"));
}

/// MUI-068 MK-04 to MK-06: the core refuses shortcuts and commands on a
/// screen holding a secret entry, and the controller routes none there,
/// whatever key it is handed, on any platform.
#[test]
fn a_secret_entry_gives_nothing() {
    let secret = Widget::SecretEntry {
        id: "passphrase".into(),
        label: "Passphrase".into(),
        repeat: None,
        length: 0,
        cursor: true,
    };
    let doc = screen(vec![table(&["a"]), secret, choice("ok")])
        .with_action("ok")
        .unwrap();
    assert_eq!(
        doc.clone().with_shortcut("ok", f(5)),
        Err(DocumentError::ShortcutWithSecretEntry)
    );
    assert_eq!(
        doc.clone()
            .with_item_commands("files", vec![bound("rename", f(2))]),
        Err(DocumentError::CommandWithSecretEntry)
    );
    assert!(!commands_act(&doc));
    for platform in [KeyPlatform::Kms, KeyPlatform::Desktop, KeyPlatform::MacOs] {
        let mut r = renderer();
        r.set_key_platform(platform);
        let mut c = RasterController::new(&doc);
        drawn(&mut r, &mut c, &doc);
        for shortcut in [
            f(2),
            f(5),
            DELETE,
            ctrl('r'),
            ctrl('v'),
            ctrl('c'),
            letter('n'),
        ] {
            let outcome = press(&mut c, &doc, shortcut);
            assert_eq!(
                outcome,
                RasterOutcome::Continue,
                "{platform:?} {shortcut:?}"
            );
        }
        for command in [StandardCommand::Back, StandardCommand::Forward] {
            let own = fresh(&mut c, &doc, RasterKey::Standard(command));
            assert_eq!(own, RasterOutcome::Continue);
            let button = fresh(&mut c, &doc, RasterKey::StandardButton(command));
            assert_eq!(button, RasterOutcome::Continue);
        }
    }
}

/// MUI-068 SC-07, SC-08 (Installer's condition for the KMS gui): on KMS,
/// Ctrl+C is never Copy, on a screen that declares Copy with its row
/// focused and drawn: the platform gives it as Interrupt before any
/// shortcut, and a Ctrl+C handed as a shortcut gives nothing, since KMS
/// gives Copy no key of its own and no document may bind Ctrl+C (IA-11).
/// The host's key for Copy, Ctrl+Insert, gives Copy. On the desktop,
/// Ctrl+C gives Copy there, and nothing off the widget (SC-06).
#[test]
fn ctrl_c_is_never_copy_on_kms() {
    assert_eq!(standard_key(KeyPlatform::Kms, StandardCommand::Copy), None);
    assert!(!receivable(KeyPlatform::Kms, &ctrl('c')));
    assert!(!receivable(KeyPlatform::Kms, &ctrl('c').with_shift()));
    assert!(receivable(KeyPlatform::Kms, &INSERT.with_primary()));
    assert!(receivable(KeyPlatform::Desktop, &ctrl('c')));
    let closable = files().with_action("close").unwrap();
    assert!(closable.clone().with_shortcut("close", ctrl('k')).is_ok());
    assert!(closable.with_shortcut("close", ctrl('c')).is_err());

    let mut r = renderer();
    assert_eq!(r.key_platform(), KeyPlatform::Kms);
    let doc = files();
    let mut c = RasterController::new(&doc);
    drawn(&mut r, &mut c, &doc);
    assert_eq!(c.key_platform(), KeyPlatform::Kms);
    assert_eq!(c.focused_item(), Some(("files", "a")));
    for shortcut in [ctrl('c'), ctrl('c').with_shift()] {
        let outcome = press(&mut c, &doc, shortcut);
        assert_eq!(outcome, RasterOutcome::Continue, "{shortcut:?}");
    }
    assert_eq!(press(&mut c, &doc, INSERT.with_primary()), on("a", COPY));
    let interrupt = key(&mut c, &doc, RasterKey::Interrupt);
    assert_eq!(interrupt, RasterOutcome::Interrupt);

    // Through the gate, on the presented frame.
    let mut gate = shown(&mut r, files());
    let ctrl_c = gate.handle(RasterKey::Shortcut(ctrl('c')));
    assert_eq!(ctrl_c, Ok(RasterOutcome::Continue));
    present(&mut r, &mut gate);
    let ctrl_insert = gate.handle(RasterKey::Shortcut(INSERT.with_primary()));
    assert_eq!(ctrl_insert, Ok(on("a", COPY)));
    assert_eq!(
        gate.handle(RasterKey::Interrupt),
        Ok(RasterOutcome::Interrupt)
    );

    // With edits in flight: Interrupt is never held, and a Ctrl+C handed
    // as a shortcut is held, then gives nothing.
    let form = |revision| {
        let copy = standard(StandardCommand::Copy, Some(INSERT.with_primary()));
        screen(vec![table(&["a"]), entry("name"), choice("ok")])
            .with_standard_commands("files", vec![copy])
            .unwrap()
            .with_revision(revision)
    };
    let first = form(1);
    let mut c = RasterController::new(&first);
    key(&mut c, &first, RasterKey::NextZone);
    drawn(&mut r, &mut c, &first);
    let typed = key(
        &mut c,
        &first,
        RasterKey::Edit(TextEdit::Insert("x".into())),
    );
    assert!(matches!(typed, RasterOutcome::Entry(_)), "{typed:?}");
    assert_eq!(press(&mut c, &first, ctrl('c')), RasterOutcome::Continue);
    assert_eq!(c.held_key(), Some(&RasterKey::Shortcut(ctrl('c'))));
    let interrupt = key(&mut c, &first, RasterKey::Interrupt);
    assert_eq!(interrupt, RasterOutcome::Interrupt);
    let second = form(2);
    drawn(&mut r, &mut c, &second);
    assert_eq!(c.release(&second), Ok(RasterOutcome::Continue));

    // The desktop: Ctrl+C is Copy on the widget that declares it.
    r.set_key_platform(KeyPlatform::Desktop);
    let mut c = RasterController::new(&doc);
    drawn(&mut r, &mut c, &doc);
    assert_eq!(c.key_platform(), KeyPlatform::Desktop);
    assert_eq!(press(&mut c, &doc, ctrl('c')), on("a", COPY));
    key(&mut c, &doc, RasterKey::NextZone);
    assert_eq!(press(&mut c, &doc, ctrl('c')), RasterOutcome::Continue);
}

/// MUI-068 MK-11, MK-12, IA-16: on macOS, Cmd+H and Cmd+M stay the
/// system's and Option with a letter types text: never routed, and their
/// hints never drawn nor given to assistive technology; the desktop on
/// Linux and Windows receives them.
#[test]
fn macos_never_routes_or_hints_cmd_h_and_cmd_m() {
    let commands = vec![bound("move", ctrl('m')), bound("rename", f(2))];
    let doc = screen(vec![table(&["a"]), choice("hide")])
        .with_action("hide")
        .unwrap()
        .with_shortcut("hide", ctrl('h'))
        .unwrap()
        .with_item_commands("files", commands)
        .unwrap();
    let mac = KeyPlatform::MacOs;
    assert_eq!(standard_key(mac, StandardCommand::Copy), Some(ctrl('c')));
    assert!(!receivable(mac, &ctrl('h')));
    assert!(!receivable(mac, &ctrl('m')));
    assert!(!receivable(mac, &letter('r').with_alt()));
    assert!(!receivable(
        mac,
        &Shortcut::new(ShortcutKey::Digit(1)).with_alt()
    ));
    assert!(receivable(mac, &ctrl('h').with_shift()));
    assert!(receivable(mac, &f(2).with_alt()));
    assert!(receivable(KeyPlatform::Desktop, &letter('r').with_alt()));
    assert!(receivable(KeyPlatform::Kms, &ctrl('h')));

    let hint = |platform, id: &str| {
        let mut r = renderer();
        r.set_key_platform(platform);
        let mut gate = shown(&mut r, doc.clone());
        gate.handle(RasterKey::Menu).unwrap();
        present(&mut r, &mut gate);
        let node = format!("menuitem:files/{id}");
        let item = r.accessibility().get(&node).unwrap();
        item.keyboard_shortcut.clone()
    };
    assert_eq!(hint(mac, "move"), None);
    assert_eq!(hint(mac, "rename").as_deref(), Some("F2"));
    assert!(hint(KeyPlatform::Desktop, "move").is_some());

    let mut r = renderer();
    r.set_key_platform(mac);
    let mut c = RasterController::new(&doc);
    drawn(&mut r, &mut c, &doc);
    assert_eq!(press(&mut c, &doc, ctrl('h')), RasterOutcome::Continue);
    assert_eq!(press(&mut c, &doc, ctrl('m')), RasterOutcome::Continue);
    assert_eq!(press(&mut c, &doc, f(2)), on("a", host("rename")));
    r.set_key_platform(KeyPlatform::Desktop);
    drawn(&mut r, &mut c, &doc);
    assert_eq!(press(&mut c, &doc, ctrl('h')), select("hide"));
    assert_eq!(press(&mut c, &doc, ctrl('m')), on("a", host("move")));
}

/// MUI-068 SC-05, SC-09: Back's and Forward's own keys give their intents
/// on the focused widget that declares them; the mouse's buttons, on the
/// one widget that does, whatever has the focus. An undeclared command,
/// and any other command, give nothing.
#[test]
fn back_and_forward_keys_and_buttons() {
    let mut r = renderer();
    let back = vec![standard(StandardCommand::Back, None)];
    let doc = screen(vec![table(&["a"]), choice("ok")])
        .with_standard_commands("files", back)
        .unwrap();
    let own = RasterKey::Standard;
    let button = RasterKey::StandardButton;
    let mut c = RasterController::new(&doc);
    let early = fresh(&mut c, &doc, own(StandardCommand::Back));
    assert_eq!(early, RasterOutcome::Continue);
    drawn(&mut r, &mut c, &doc);
    let back = intent(None, ItemAction::Back);
    assert_eq!(fresh(&mut c, &doc, own(StandardCommand::Back)), back);
    assert_eq!(fresh(&mut c, &doc, button(StandardCommand::Back)), back);
    for command in [StandardCommand::Forward, StandardCommand::Copy] {
        let outcome = fresh(&mut c, &doc, own(command));
        assert_eq!(outcome, RasterOutcome::Continue, "{command:?}");
        let outcome = fresh(&mut c, &doc, button(command));
        assert_eq!(outcome, RasterOutcome::Continue, "{command:?}");
    }
    assert_eq!(RasterController::kind(&back), KeyKind::Action);
    // On the choices: the own key needs the widget's focus, the button
    // does not.
    key(&mut c, &doc, RasterKey::NextZone);
    assert_eq!(c.focused_choice(), Some("ok"));
    let outcome = fresh(&mut c, &doc, own(StandardCommand::Back));
    assert_eq!(outcome, RasterOutcome::Continue);
    assert_eq!(fresh(&mut c, &doc, button(StandardCommand::Back)), back);
    // One outcome per revision.
    let outcome = key(&mut c, &doc, button(StandardCommand::Back));
    assert_eq!(outcome, RasterOutcome::Continue);
}

/// MUI-068 MK-16, MK-16a: the controller says which keys the screen
/// binds, with its focus and on its platform, as the core's
/// `ShortcutBindings`: a key another widget binds is bound whatever has
/// the focus, and gives nothing there; in a text entry, only an action's
/// key that acts there, every other key being the entry's.
#[test]
fn a_key_bound_elsewhere_on_the_screen_is_bound() {
    let mut r = renderer();
    r.set_key_platform(KeyPlatform::Desktop);
    let commands = vec![bound("rename", f(2)), bound("tag", ctrl('d'))];
    let doc = screen(vec![table(&["a"]), entry("name"), choice("reload")])
        .with_action("reload")
        .unwrap()
        .with_shortcut("reload", ctrl('r'))
        .unwrap()
        .with_item_commands("files", commands)
        .unwrap()
        .with_standard_commands("files", vec![standard(StandardCommand::Paste, None)])
        .unwrap();
    let mut c = RasterController::new(&doc);
    drawn(&mut r, &mut c, &doc);
    assert_eq!(c.key_platform(), KeyPlatform::Desktop);
    // On the table: its commands' keys, the action's and the platform's
    // Paste; not Cut, which it does not declare, nor a letter alone.
    assert_eq!(c.focused_item(), Some(("files", "a")));
    for shortcut in [f(2), ctrl('d'), ctrl('r'), ctrl('v')] {
        assert!(c.binds(&doc, &shortcut), "{shortcut:?}");
    }
    for shortcut in [f(3), ctrl('x'), letter('r')] {
        assert!(!c.binds(&doc, &shortcut), "{shortcut:?}");
    }
    // In the text entry: only the action's key, which acts there.
    key(&mut c, &doc, RasterKey::NextZone);
    assert_eq!(c.focused_entry(), Some("name"));
    assert!(c.binds(&doc, &ctrl('r')));
    for shortcut in [f(2), ctrl('d'), ctrl('v')] {
        assert!(!c.binds(&doc, &shortcut), "{shortcut:?}");
    }
    // On the choices: the table's keys are still the screen's, and give
    // nothing there.
    key(&mut c, &doc, RasterKey::NextZone);
    assert_eq!(c.focused_choice(), Some("reload"));
    drawn(&mut r, &mut c, &doc);
    for shortcut in [f(2), ctrl('d'), ctrl('v')] {
        assert!(c.binds(&doc, &shortcut), "{shortcut:?}");
        let outcome = press(&mut c, &doc, shortcut);
        assert_eq!(outcome, RasterOutcome::Continue, "{shortcut:?}");
    }
    assert_eq!(press(&mut c, &doc, ctrl('r')), select("reload"));
}

/// MUI-068 SC-05, SC-09, MK-16a: the platform's own key of Back is bound
/// for the whole screen once a widget of the body declares Back, on a
/// tree that does not declare it and on the choices too, where it gives
/// nothing; it acts on the widget that declares it, and is never bound in
/// a text entry, whose key it is.
#[test]
fn alt_left_is_bound_for_the_whole_screen() {
    let mut r = renderer();
    r.set_key_platform(KeyPlatform::Desktop);
    let mut other = table(&["x"]);
    if let Widget::Table { id, .. } = &mut other {
        *id = "other".into();
    }
    let back = vec![standard(StandardCommand::Back, None)];
    let doc = screen(vec![other, table(&["a"]), entry("name"), choice("ok")])
        .with_standard_commands("files", back)
        .unwrap();
    let own = RasterKey::Standard(StandardCommand::Back);
    let mut c = RasterController::new(&doc);
    drawn(&mut r, &mut c, &doc);
    // On the table that does not declare Back: bound, and nothing.
    assert_eq!(c.focused_item(), Some(("other", "x")));
    assert!(c.binds_standard(&doc, StandardCommand::Back));
    assert!(!c.binds_standard(&doc, StandardCommand::Forward));
    assert!(!c.binds_standard(&doc, StandardCommand::Copy));
    assert_eq!(fresh(&mut c, &doc, own.clone()), RasterOutcome::Continue);
    // On the one that declares it: Back.
    key(&mut c, &doc, RasterKey::NextZone);
    assert_eq!(c.focused_item(), Some(("files", "a")));
    drawn(&mut r, &mut c, &doc);
    assert!(c.binds_standard(&doc, StandardCommand::Back));
    let back = intent(None, ItemAction::Back);
    assert_eq!(fresh(&mut c, &doc, own.clone()), back);
    // In the text entry: the entry's key (SC-09).
    key(&mut c, &doc, RasterKey::NextZone);
    assert_eq!(c.focused_entry(), Some("name"));
    assert!(!c.binds_standard(&doc, StandardCommand::Back));
    // On the choices: bound again, and nothing.
    key(&mut c, &doc, RasterKey::NextZone);
    assert_eq!(c.focused_choice(), Some("ok"));
    drawn(&mut r, &mut c, &doc);
    assert!(c.binds_standard(&doc, StandardCommand::Back));
    assert_eq!(fresh(&mut c, &doc, own), RasterOutcome::Continue);
    // A screen that declares no Back binds no key of it.
    let plain = screen(vec![table(&["a"]), choice("ok")]);
    let c = RasterController::new(&plain);
    assert!(!c.binds_standard(&plain, StandardCommand::Back));
}

/// MUI-068 MK-06: nothing is bound on a screen holding a secret entry or
/// a slot, whatever it declares, on any platform: every key keeps its
/// own meaning there. The same declarations without the slot bind their
/// keys.
#[test]
fn nothing_is_bound_on_a_secret_or_slot_screen() {
    let declared = |extra: Vec<Widget>| {
        let mut children = vec![table(&["a"]), choice("reload")];
        children.extend(extra);
        let standards = vec![
            standard(StandardCommand::Paste, None),
            standard(StandardCommand::Back, None),
        ];
        screen(children)
            .with_action("reload")
            .unwrap()
            .with_shortcut("reload", ctrl('r'))
            .unwrap()
            .with_item_commands("files", vec![bound("rename", f(2))])
            .unwrap()
            .with_standard_commands("files", standards)
            .unwrap()
    };
    let public = declared(Vec::new());
    let private = declared(vec![Widget::Slot { id: "key".into() }]);
    let secret = Widget::SecretEntry {
        id: "passphrase".into(),
        label: "Passphrase".into(),
        repeat: None,
        length: 0,
        cursor: true,
    };
    let secret = screen(vec![table(&["a"]), secret, choice("ok")])
        .with_action("ok")
        .unwrap();
    assert!(!commands_act(&private));
    assert!(!commands_act(&secret));
    let keys = [ctrl('r'), f(2), ctrl('v'), letter('o')];
    for platform in [KeyPlatform::Kms, KeyPlatform::Desktop, KeyPlatform::MacOs] {
        let mut c = RasterController::new(&public);
        c.set_key_platform(platform);
        assert!(c.binds(&public, &f(2)), "{platform:?}");
        let back = c.binds_standard(&public, StandardCommand::Back);
        assert!(back, "{platform:?}");
        for doc in [&private, &secret] {
            assert!(shortcut_bindings(doc, platform).is_empty(), "{platform:?}");
            let mut c = RasterController::new(doc);
            c.set_key_platform(platform);
            for shortcut in keys {
                assert!(!c.binds(doc, &shortcut), "{platform:?} {shortcut:?}");
            }
            for command in [StandardCommand::Back, StandardCommand::Forward] {
                assert!(!c.binds_standard(doc, command), "{platform:?} {command:?}");
            }
        }
    }
}

/// A form with the text entry `name`, enabled or not, held or removed,
/// and the actions `go` on Ctrl+G, `next` on N and `help` on F1.
fn form(revision: u64, name: Option<bool>) -> Document {
    let mut children: Vec<Widget> = Vec::new();
    if let Some(enabled) = name {
        let Widget::TextEntry {
            id,
            label,
            value,
            caret,
            max_length,
            error,
            ..
        } = entry("name")
        else {
            unreachable!()
        };
        children.push(Widget::TextEntry {
            id,
            label,
            value,
            caret,
            max_length,
            enabled,
            error,
        });
    }
    children.extend([choice("go"), choice("next"), choice("help")]);
    let mut doc = screen(children);
    for (action, shortcut) in [("go", ctrl('g')), ("next", letter('n')), ("help", f(1))] {
        doc = doc.with_action(action).unwrap();
        doc = doc.with_shortcut(action, shortcut).unwrap();
    }
    doc.with_revision(revision)
}

/// MUI-027, IA-13, IA-14, as in the text console: a revision that disables
/// or removes the focused text entry moves the focus to the choices
/// (KG-08d), but the shortcuts are still routed as in an entry until the
/// person or the host moves the focus: a letter alone gives nothing, a
/// function key or Ctrl with a letter still acts. A later revision that
/// holds the entry enabled again gives it the focus back.
#[test]
fn a_lost_entry_keeps_a_letter_alone_from_acting() {
    let mut r = renderer();
    for lost in [Some(false), None] {
        let first = form(1, Some(true));
        let mut c = RasterController::new(&first);
        assert_eq!(c.focused_entry(), Some("name"));
        drawn(&mut r, &mut c, &first);
        assert_eq!(press(&mut c, &first, letter('n')), RasterOutcome::Continue);
        let doc = form(2, lost);
        drawn(&mut r, &mut c, &doc);
        assert_eq!(c.focused_entry(), None, "{lost:?}");
        assert_eq!(c.zone, Zone::Choices);
        assert_eq!(
            press(&mut c, &doc, letter('n')),
            RasterOutcome::Continue,
            "{lost:?}"
        );
        assert!(!c.binds(&doc, &letter('n')));
        assert!(c.binds(&doc, &ctrl('g')));
        assert_eq!(press(&mut c, &doc, ctrl('g')), select("go"));
        assert_eq!(press(&mut c, &doc, f(1)), select("help"));
        // Still kept on a revision that changes nothing else.
        let again = form(3, lost);
        drawn(&mut r, &mut c, &again);
        assert_eq!(press(&mut c, &again, letter('n')), RasterOutcome::Continue);
        // Given back, enabled again: the person is where they left off.
        let back = form(4, Some(true));
        let mut restored = c.clone();
        drawn(&mut r, &mut restored, &back);
        assert_eq!(restored.focused_entry(), Some("name"));
        assert_eq!(
            press(&mut restored, &back, letter('n')),
            RasterOutcome::Continue
        );
        // The person's own move replaces it: the letter is the action's.
        let mut moved = c.clone();
        key(&mut moved, &again, RasterKey::Next);
        assert_eq!(moved.focused_choice(), Some("next"));
        assert_eq!(press(&mut moved, &again, letter('n')), select("next"));
        drawn(&mut r, &mut moved, &back);
        assert_eq!(moved.focused_entry(), None);
        // So does the host's focus, given for the person's key or on
        // another choice.
        for (choice, cause) in [("go", FocusCause::Person), ("help", FocusCause::Revision)] {
            let mut hosted = c.clone();
            hosted
                .set_focused_choice_by(&again, Some(choice), cause)
                .unwrap();
            assert_eq!(press(&mut hosted, &again, letter('n')), select("next"));
            drawn(&mut r, &mut hosted, &back);
            assert_eq!(hosted.focused_entry(), None);
        }
    }
}

/// A host that gives its focus with each revision, unchanged and not for
/// the person's key, ends nothing (Installer's review): the letter stays
/// the entry's, and the entry gets the focus back once enabled again.
#[test]
fn a_host_repeating_its_focus_keeps_a_lost_entry() {
    let mut r = renderer();
    let mut gate = shown(&mut r, form(1, Some(true)));
    for revision in 2..5 {
        let doc = form(revision, Some(false));
        gate.replace_document_focused_by(doc, Some("go"), FocusCause::Revision)
            .unwrap();
        present(&mut r, &mut gate);
        let outcome = gate.handle(RasterKey::Shortcut(letter('n')));
        assert_eq!(outcome, Ok(RasterOutcome::Continue), "{revision}");
        present(&mut r, &mut gate);
    }
    let doc = form(5, Some(true));
    gate.replace_document_focused_by(doc, Some("go"), FocusCause::Revision)
        .unwrap();
    present(&mut r, &mut gate);
    let typed = gate.handle(RasterKey::Edit(TextEdit::Insert("x".into())));
    assert!(matches!(typed, Ok(RasterOutcome::Entry(_))), "{typed:?}");
}

/// A screen with the text entry `name`, enabled or not, held or removed,
/// and the choices `go` then `next`: actions, `go` on M, or options.
fn pair(revision: u64, name: Option<bool>, actions: bool) -> Document {
    let mut children: Vec<Widget> = Vec::new();
    if let Some(enabled) = name {
        let mut widget = entry("name");
        if let Widget::TextEntry { enabled: on, .. } = &mut widget {
            *on = enabled;
        }
        children.push(widget);
    }
    children.extend([choice("go"), choice("next")]);
    let mut doc = screen(children);
    if actions {
        doc = doc.with_action("go").unwrap().with_action("next").unwrap();
        doc = doc.with_shortcut("go", letter('m')).unwrap();
    }
    doc.with_revision(revision)
}

/// KG-08d after a lost entry (Installer's review): the cursor is one the
/// person did not choose from there, so the first Enter only confirms it,
/// an action's or an option's, and the next one, once a frame shows it,
/// acts. In the entry, Enter on an action gave nothing.
#[test]
fn enter_after_a_lost_entry_first_confirms_the_cursor() {
    let mut r = renderer();
    // Marked OK, so that Enter in the entry answers the screen (MUI-052).
    let pair = |revision, name, actions| pair(revision, name, actions).with_ok();
    for actions in [true, false] {
        let mut gate = shown(&mut r, pair(1, Some(true), actions));
        let expected = if actions {
            RasterOutcome::Continue
        } else {
            select("go")
        };
        assert_eq!(gate.handle(RasterKey::Activate), Ok(expected));
        let mut gate = shown(&mut r, pair(1, Some(true), actions));
        gate.replace_document(pair(2, Some(false), actions));
        present(&mut r, &mut gate);
        let first = gate.handle(RasterKey::Activate);
        assert_eq!(first, Ok(RasterOutcome::Continue), "{actions}");
        present(&mut r, &mut gate);
        assert_eq!(gate.handle(RasterKey::Activate), Ok(select("go")));
    }
}

/// The same for an Enter held behind an edit, given by `ReleaseHeld` on
/// the answer that disables the entry: it only confirms.
#[test]
fn a_held_enter_after_a_lost_entry_only_confirms() {
    let mut r = renderer();
    for actions in [true, false] {
        let mut gate = shown(&mut r, pair(1, Some(true), actions));
        let typed = gate.handle(RasterKey::Edit(TextEdit::Insert("x".into())));
        assert!(matches!(typed, Ok(RasterOutcome::Entry(_))));
        assert_eq!(
            gate.handle(RasterKey::Activate),
            Ok(RasterOutcome::Continue)
        );
        gate.replace_document(pair(2, Some(false), actions));
        present(&mut r, &mut gate);
        let released = gate.handle(RasterKey::ReleaseHeld);
        assert_eq!(released, Ok(RasterOutcome::Continue), "{actions}");
        present(&mut r, &mut gate);
        assert_eq!(gate.handle(RasterKey::Activate), Ok(select("go")));
    }
}

/// The person's navigation ends a lost entry's memory even where it moves
/// nothing (Installer's review): one action, no OK and no Back, the entry
/// removed; the arrows, Tab, Home, a click on the row and the confirming
/// Enter each give the letter back to the action. The wheel and the page
/// keys only scroll, and end nothing.
#[test]
fn the_persons_navigation_ends_a_lost_entry() {
    let mut r = renderer();
    fn lone(revision: u64, name: bool) -> Document {
        let mut children: Vec<Widget> = Vec::new();
        if name {
            children.push(entry("name"));
        }
        children.push(choice("go"));
        screen(children)
            .with_action("go")
            .unwrap()
            .with_shortcut("go", letter('m'))
            .unwrap()
            .with_revision(revision)
    }
    fn lost(r: &mut GraphicalRenderer) -> ControllerGate {
        let mut gate = shown(r, lone(1, true));
        gate.replace_document(lone(2, false));
        present(r, &mut gate);
        gate
    }
    let mut keep = Vec::new();
    for key in [
        RasterKey::LineDown,
        RasterKey::LineUp,
        RasterKey::PageDown,
        RasterKey::PageUp,
    ] {
        let mut gate = lost(&mut r);
        gate.handle(key.clone()).unwrap();
        present(&mut r, &mut gate);
        keep.push((key, gate.handle(RasterKey::Shortcut(letter('m')))));
    }
    for (key, outcome) in keep {
        assert_eq!(outcome, Ok(RasterOutcome::Continue), "{key:?}");
    }
    for key in [
        RasterKey::Next,
        RasterKey::Previous,
        RasterKey::NextZone,
        RasterKey::PreviousZone,
        RasterKey::Top,
        RasterKey::Bottom,
        RasterKey::Point(Target::Row(0)),
        RasterKey::Activate,
    ] {
        let mut gate = lost(&mut r);
        let outcome = gate.handle(key.clone());
        assert_eq!(outcome, Ok(RasterOutcome::Continue), "{key:?}");
        present(&mut r, &mut gate);
        let letter = gate.handle(RasterKey::Shortcut(letter('m')));
        assert_eq!(letter, Ok(select("go")), "{key:?}");
    }
}

/// The same through the gate: once a frame of the revision that took the
/// entry away is presented, a letter alone still gives nothing.
#[test]
fn through_the_gate_a_lost_entry_keeps_a_letter_alone_from_acting() {
    let mut r = renderer();
    let mut gate = shown(&mut r, form(1, Some(true)));
    gate.replace_document(form(2, Some(false)));
    present(&mut r, &mut gate);
    let outcome = gate.handle(RasterKey::Shortcut(letter('n')));
    assert_eq!(outcome, Ok(RasterOutcome::Continue));
    present(&mut r, &mut gate);
    let outcome = gate.handle(RasterKey::Shortcut(f(1)));
    assert_eq!(outcome, Ok(select("help")));
}

/// A form marked OK with the text entry `name`, enabled or not, and the
/// options `b`, its first choice, and `a`, enabled or not.
fn options(revision: u64, name: bool, a: bool) -> Document {
    let mut widget = entry("name");
    if let Widget::TextEntry { enabled, .. } = &mut widget {
        *enabled = name;
    }
    let mut first = choice("a");
    if let Widget::Choice(choice) = &mut first {
        choice.enabled = a;
    }
    screen(vec![widget, choice("b"), first])
        .with_revision(revision)
        .with_ok()
}

/// KG-08d across a lost entry (Installer's review): a revision that moves
/// the cursor while the entry is lost is remembered when the entry is
/// given back, so that Enter there first confirms the cursor, as it does
/// when the entry was never lost. The host's focus puts the cursor on `a`;
/// the revision moves it to `b`, the first choice, which Enter in the
/// entry answers with (MUI-052).
#[test]
fn a_cursor_moved_while_the_entry_is_lost_stays_moved() {
    let mut r = renderer();
    let cases: [&[(bool, bool)]; 3] = [
        // Never lost: `a` disabled.
        &[(true, false)],
        // The entry disabled, then `a`, then the entry enabled again.
        &[(false, true), (false, false), (true, false)],
        // The entry and `a` disabled together, then the entry enabled.
        &[(false, false), (true, false)],
    ];
    for steps in cases {
        let mut gate = ControllerGate::new_focused(options(1, true, true), Some("a")).unwrap();
        present(&mut r, &mut gate);
        assert_eq!(gate.focused_choice(), Some("a"));
        for (revision, (name, a)) in (2..).zip(steps.iter().copied()) {
            gate.replace_document(options(revision, name, a));
            present(&mut r, &mut gate);
        }
        assert_eq!(gate.focused_choice(), Some("b"), "{steps:?}");
        let first = gate.handle(RasterKey::Activate);
        assert_eq!(first, Ok(RasterOutcome::Continue), "{steps:?}");
        present(&mut r, &mut gate);
        assert_eq!(gate.handle(RasterKey::Activate), Ok(select("b")));
    }
}

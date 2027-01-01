// SPDX-FileCopyrightText: 2026 ManyUI-rs contributors
// SPDX-License-Identifier: MIT

//! Primary+Enter in a text entry and a text area (MUI-059 TA-23, TA-23a):
//! the act of Enter in a text entry, with its guards, never a line break,
//! nothing outside a field, on a screen not marked OK, with a secret entry
//! or under the row menu; held behind edits. And the caret bar each frame
//! gives for the input method (TA-53).

use super::*;
use manyui_core::{Align, Choice, Column, CommandIntent, ItemCommand, Select, TableRow, TextEdit};
use manyui_gate::{Controller, FocusCause};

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

fn present(renderer: &mut GraphicalRenderer, gate: &mut ControllerGate) {
    let token = renderer.draw(gate, &Labels::english()).unwrap();
    gate.presented(token).unwrap();
}

fn shown(renderer: &mut GraphicalRenderer, document: Document) -> ControllerGate {
    let mut gate = ControllerGate::new(document).unwrap();
    present(renderer, &mut gate);
    gate
}

/// A text entry, or a text area, `host`, holding `value` with the caret at
/// `caret`.
fn field(area: bool, value: &str, caret: u32) -> Widget {
    if area {
        Widget::TextArea {
            id: "host".into(),
            label: "Message".into(),
            value: value.into(),
            caret,
            anchor: caret,
            max_length: 100_000,
            max_lines: 10,
            enabled: true,
            error: None,
            marks: Vec::new(),
        }
    } else {
        Widget::TextEntry {
            id: "host".into(),
            label: "Name".into(),
            value: value.into(),
            caret,
            max_length: 63,
            enabled: true,
            error: None,
        }
    }
}

fn choice(id: &str, enabled: bool) -> Widget {
    Widget::Choice(Choice {
        id: id.into(),
        label: id.into(),
        enabled,
    })
}

fn document(children: Vec<Widget>, ok: bool) -> Document {
    let root = Widget::Group {
        id: "root".into(),
        label: String::new(),
        children,
    };
    let document = Document::new("form".into(), "Form".into(), root).unwrap();
    if ok {
        document.with_ok()
    } else {
        document
    }
}

/// The field `host`, holding "ab", then `choices`, marked OK when `ok`.
fn form(area: bool, ok: bool, choices: Vec<Widget>) -> Document {
    let mut children = vec![field(area, "ab", 2)];
    children.extend(choices);
    document(children, ok)
}

fn selects(id: &str) -> Result<RasterOutcome, GateError> {
    Ok(RasterOutcome::Select(Select {
        screen_id: "form".into(),
        choice_id: id.into(),
    }))
}

fn nothing() -> Result<RasterOutcome, GateError> {
    Ok(RasterOutcome::Continue)
}

fn insert(text: &str) -> RasterKey {
    RasterKey::Edit(TextEdit::Insert(text.into()))
}

const KINDS: [bool; 2] = [false, true];

#[test]
fn primary_enter_takes_the_first_choice_from_an_entry_and_an_area() {
    for area in KINDS {
        let mut renderer = renderer();
        let doc = form(area, true, vec![choice("send", true), choice("back", true)]);
        let mut gate = shown(&mut renderer, doc);
        assert_eq!(
            gate.handle(RasterKey::PrimaryEnter),
            selects("send"),
            "{area}"
        );
        // Enter in the area is still a line break; in the entry, the same
        // act as Primary+Enter.
        present(&mut renderer, &mut gate);
        let expected = gate.handle(RasterKey::Activate);
        if area {
            assert!(matches!(expected, Ok(RasterOutcome::Entry(_))));
        } else {
            assert_eq!(expected, selects("send"));
        }
    }
}

#[test]
fn without_a_cursor_the_first_press_shows_the_first_choice_and_the_next_acts() {
    for area in KINDS {
        let mut renderer = renderer();
        let doc = form(area, true, vec![choice("send", true), choice("back", true)]);
        let mut gate = ControllerGate::new_focused(doc, None).unwrap();
        present(&mut renderer, &mut gate);
        assert_eq!(gate.focused_choice(), None);
        assert_eq!(gate.handle(RasterKey::PrimaryEnter), nothing(), "{area}");
        assert_eq!(gate.focused_choice(), Some("send"));
        // An action: nothing before a frame showing it is presented.
        assert_eq!(
            gate.handle(RasterKey::PrimaryEnter),
            Err(GateError::UnseenFocus)
        );
        present(&mut renderer, &mut gate);
        assert_eq!(gate.handle(RasterKey::PrimaryEnter), selects("send"));
    }
}

#[test]
fn a_cursor_the_person_moved_is_taken() {
    for area in KINDS {
        let mut renderer = renderer();
        let doc = form(
            area,
            true,
            vec![choice("send", true), choice("later", true)],
        );
        let mut gate = shown(&mut renderer, doc);
        gate.handle(RasterKey::NextZone).unwrap();
        gate.handle(RasterKey::Next).unwrap();
        gate.handle(RasterKey::PreviousZone).unwrap();
        present(&mut renderer, &mut gate);
        assert_eq!(gate.focused_choice(), Some("later"));
        assert_eq!(
            gate.handle(RasterKey::PrimaryEnter),
            selects("later"),
            "{area}"
        );
    }
}

#[test]
fn a_cursor_a_revision_moved_is_shown_before_it_acts() {
    for area in KINDS {
        let mut renderer = renderer();
        let at = |revision: u64| {
            form(
                area,
                true,
                vec![choice("send", true), choice("later", true)],
            )
            .with_revision(revision)
        };
        let mut gate = ControllerGate::new_focused(at(1), Some("send")).unwrap();
        present(&mut renderer, &mut gate);
        gate.replace_document_focused_by(at(2), Some("later"), FocusCause::Revision)
            .unwrap();
        present(&mut renderer, &mut gate);
        assert_eq!(gate.handle(RasterKey::PrimaryEnter), nothing(), "{area}");
        present(&mut renderer, &mut gate);
        assert_eq!(gate.handle(RasterKey::PrimaryEnter), selects("later"));
    }
}

#[test]
fn a_first_choice_disabled_or_an_action_gives_nothing() {
    for area in KINDS {
        let mut renderer = renderer();
        let disabled = form(
            area,
            true,
            vec![choice("send", false), choice("back", true)],
        );
        let action = form(area, true, vec![choice("send", true), choice("back", true)])
            .with_action("send")
            .unwrap();
        for doc in [disabled, action] {
            let mut gate = shown(&mut renderer, doc);
            for _ in 0..2 {
                assert_eq!(gate.handle(RasterKey::PrimaryEnter), nothing(), "{area}");
                present(&mut renderer, &mut gate);
            }
        }
    }
}

#[test]
fn without_choices_it_confirms() {
    for area in KINDS {
        let mut renderer = renderer();
        let mut gate = shown(&mut renderer, form(area, true, vec![]));
        assert_eq!(
            gate.handle(RasterKey::PrimaryEnter),
            Ok(RasterOutcome::Confirm),
            "{area}"
        );
    }
}

#[test]
fn nothing_on_a_screen_not_marked_ok() {
    for area in KINDS {
        let mut renderer = renderer();
        for choices in [vec![choice("send", true)], vec![]] {
            let mut gate = shown(&mut renderer, form(area, false, choices));
            for _ in 0..2 {
                assert_eq!(gate.handle(RasterKey::PrimaryEnter), nothing(), "{area}");
                present(&mut renderer, &mut gate);
            }
        }
    }
}

#[test]
fn nothing_in_a_document_holding_a_secret_entry() {
    let secret = Widget::SecretEntry {
        id: "passphrase".into(),
        label: "Passphrase".into(),
        repeat: None,
        length: 3,
        cursor: true,
    };
    for area in KINDS {
        for choices in [vec![choice("send", true)], vec![]] {
            let mut renderer = renderer();
            let mut children = vec![field(area, "ab", 2), secret.clone()];
            children.extend(choices);
            let mut gate = shown(&mut renderer, document(children, true));
            for _ in 0..2 {
                assert_eq!(gate.handle(RasterKey::PrimaryEnter), nothing(), "{area}");
                present(&mut renderer, &mut gate);
            }
        }
    }
    // Enter in the entry still answers there (MUI-052): only the modified
    // key is refused (MK-06).
    let mut renderer = renderer();
    let children = vec![field(false, "ab", 2), secret, choice("send", true)];
    let mut gate = shown(&mut renderer, document(children, true));
    assert_eq!(gate.handle(RasterKey::Activate), selects("send"));
}

#[test]
fn nothing_outside_a_field() {
    for area in KINDS {
        let mut renderer = renderer();
        let doc = form(area, true, vec![choice("send", true)]);
        let mut gate = shown(&mut renderer, doc);
        // In the list, then on Back and OK: Enter acts there, Primary+Enter
        // does not.
        gate.handle(RasterKey::NextZone).unwrap();
        present(&mut renderer, &mut gate);
        assert_eq!(gate.handle(RasterKey::PrimaryEnter), nothing(), "{area}");
        present(&mut renderer, &mut gate);
        assert_eq!(gate.handle(RasterKey::Activate), selects("send"));
        gate.handle(RasterKey::NextZone).unwrap();
        present(&mut renderer, &mut gate);
        assert_eq!(gate.handle(RasterKey::PrimaryEnter), nothing(), "{area}");
        present(&mut renderer, &mut gate);
        assert_eq!(gate.handle(RasterKey::Activate), selects("send"));
    }
}

#[test]
fn nothing_while_the_row_menu_is_open() {
    let table = Widget::Table {
        id: "files".into(),
        columns: vec![Column {
            header: "Name".into(),
            align: Align::Start,
        }],
        sort: None,
        rows: vec![TableRow {
            id: "a".into(),
            cells: vec!["a".into()],
        }],
        window: None,
        focused: None,
    };
    let doc = document(
        vec![table, field(false, "ab", 2), choice("send", true)],
        true,
    )
    .with_item_commands("files", vec![ItemCommand::new("open", "Open")])
    .unwrap();
    let mut renderer = renderer();
    let mut gate = shown(&mut renderer, doc);
    gate.handle(RasterKey::Point(Target::Item {
        collection: 0,
        index: 0,
    }))
    .unwrap();
    present(&mut renderer, &mut gate);
    assert_eq!(gate.handle(RasterKey::Menu), nothing());
    present(&mut renderer, &mut gate);
    assert_eq!(gate.handle(RasterKey::PrimaryEnter), nothing());
    present(&mut renderer, &mut gate);
    // The menu is still open on its entry: Enter chooses it.
    assert!(matches!(
        gate.handle(RasterKey::Activate),
        Ok(RasterOutcome::Command(CommandIntent { .. }))
    ));
}

#[test]
fn it_never_inserts_a_line_break() {
    for ok in [true, false] {
        let mut renderer = renderer();
        let doc = form(true, ok, vec![choice("send", true)]).with_revision(1);
        let mut gate = shown(&mut renderer, doc);
        let outcome = gate.handle(RasterKey::PrimaryEnter);
        assert!(!matches!(outcome, Ok(RasterOutcome::Entry(_))), "{ok}");
        // With an edit in flight, held, or nothing: never an edit.
        assert!(matches!(
            gate.handle(insert("x")),
            Ok(RasterOutcome::Entry(_))
        ));
        assert_eq!(gate.handle(RasterKey::PrimaryEnter), nothing(), "{ok}");
    }
    // Directly on the controller, with and without revisions.
    for revision in [None, Some(1)] {
        let mut doc = form(true, true, vec![choice("send", true)]);
        if let Some(revision) = revision {
            doc = doc.with_revision(revision);
        }
        let mut c = RasterController::new(&doc);
        let outcome = Controller::handle(&mut c, &doc, RasterKey::PrimaryEnter);
        assert!(!matches!(outcome, Ok(RasterOutcome::Entry(_))));
    }
}

#[test]
fn it_is_held_behind_an_edit_and_released_once_answered() {
    for area in KINDS {
        let mut renderer = renderer();
        let at =
            |revision: u64| form(area, true, vec![choice("send", true)]).with_revision(revision);
        let mut gate = shown(&mut renderer, at(1));
        assert!(matches!(
            gate.handle(insert("c")),
            Ok(RasterOutcome::Entry(_))
        ));
        assert_eq!(gate.handle(RasterKey::PrimaryEnter), nothing(), "{area}");
        gate.replace_document(at(2));
        present(&mut renderer, &mut gate);
        assert_eq!(
            gate.handle(RasterKey::ReleaseHeld),
            selects("send"),
            "{area}"
        );
    }
}

#[test]
fn a_held_press_is_dropped_by_tab_and_by_an_edit() {
    for area in KINDS {
        let at =
            |revision: u64| form(area, true, vec![choice("send", true)]).with_revision(revision);
        let doc = at(1);
        // On the controller: what is held is seen.
        let mut c = RasterController::new(&doc);
        let handle = |c: &mut RasterController, key| Controller::handle(c, &doc, key).unwrap();
        assert!(matches!(
            handle(&mut c, insert("c")),
            RasterOutcome::Entry(_)
        ));
        assert_eq!(
            handle(&mut c, RasterKey::PrimaryEnter),
            RasterOutcome::Continue
        );
        assert_eq!(c.held_key(), Some(&RasterKey::PrimaryEnter), "{area}");
        handle(&mut c, RasterKey::NextZone);
        assert_eq!(c.held_key(), None, "{area}");
        let mut c = RasterController::new(&doc);
        assert!(matches!(
            handle(&mut c, insert("c")),
            RasterOutcome::Entry(_)
        ));
        assert_eq!(
            handle(&mut c, RasterKey::PrimaryEnter),
            RasterOutcome::Continue
        );
        assert_eq!(c.held_key(), Some(&RasterKey::PrimaryEnter));
        assert!(matches!(
            handle(&mut c, insert("d")),
            RasterOutcome::Entry(_)
        ));
        assert_eq!(c.held_key(), None, "{area}");
        // Through the gate: Tab drops it, the answers release nothing.
        let mut renderer = renderer();
        let mut gate = shown(&mut renderer, at(1));
        assert!(matches!(
            gate.handle(insert("c")),
            Ok(RasterOutcome::Entry(_))
        ));
        assert_eq!(gate.handle(RasterKey::PrimaryEnter), nothing());
        gate.handle(RasterKey::NextZone).unwrap();
        gate.replace_document(at(2));
        present(&mut renderer, &mut gate);
        assert_eq!(gate.handle(RasterKey::ReleaseHeld), nothing(), "{area}");
    }
}

/// The caret bar of the frame on screen.
fn caret(gate: &ControllerGate) -> Option<PixelRect> {
    gate.page().and_then(|page| page.caret)
}

/// The box of the field `host`, the only entry of these documents.
fn field_box(renderer: &GraphicalRenderer) -> PixelRect {
    renderer
        .targets()
        .rect(Target::Entry { entry: 0, caret: 0 })
        .unwrap()
}

fn inside(bar: PixelRect, area: PixelRect) -> bool {
    bar.x >= area.x
        && bar.y >= area.y
        && bar.x + bar.width <= area.x + area.width
        && bar.y + bar.height <= area.y + area.height
}

#[test]
fn the_caret_is_given_for_a_focused_entry_and_area_and_moves_with_it() {
    for area in KINDS {
        let mut renderer = renderer();
        let at = |caret: u32| {
            document(vec![field(area, "ab", caret), choice("send", true)], true)
                .with_revision(u64::from(caret))
        };
        let mut gate = shown(&mut renderer, at(0));
        let start = caret(&gate).unwrap();
        assert!(inside(start, field_box(&renderer)), "{area} {start:?}");
        assert!(start.width > 0 && start.height > 0);
        gate.replace_document(at(2));
        present(&mut renderer, &mut gate);
        let end = caret(&gate).unwrap();
        assert!(end.x > start.x, "{area} {start:?} {end:?}");
        assert_eq!(end.y, start.y);
        // No field with the focus: none.
        gate.handle(RasterKey::NextZone).unwrap();
        present(&mut renderer, &mut gate);
        assert_eq!(caret(&gate), None, "{area}");
    }
    // In an area, down the rows.
    let mut renderer = renderer();
    let at = |caret: u32| document(vec![field(true, "ab\ncd\nef", caret)], true);
    let first = caret(&shown(&mut renderer, at(1))).unwrap();
    let third = caret(&shown(&mut renderer, at(7))).unwrap();
    assert!(third.y > first.y, "{first:?} {third:?}");
    assert_eq!(third.x, first.x);
}

#[test]
fn the_caret_is_the_bar_drawn_on_a_right_to_left_and_mixed_row() {
    let mut renderer = renderer();
    let bar_centre = |bar: PixelRect| (bar.x + bar.width / 2) as i32;
    // A right-to-left entry in a right-to-left document: the start on the
    // right, the end on the left.
    let entry = |caret: u32| {
        document(vec![field(false, "אבג דהו", caret)], true).with_dir(manyui_core::Direction::Rtl)
    };
    let start = caret(&shown(&mut renderer, entry(0))).unwrap();
    let end = caret(&shown(&mut renderer, entry(7))).unwrap();
    assert!(start.x > end.x, "{start:?} {end:?}");
    // A row mixing directions, in an area: each caret is where the frame
    // puts that caret stop, as the pointer finds it.
    let text = "אבג abc דהו";
    for stop in [0, 2, 4, 5, 6, 8, 11] {
        let doc = document(vec![field(true, text, stop)], true);
        let gate = shown(&mut renderer, doc);
        let bar = caret(&gate).unwrap();
        let row = &renderer.targets().area_rows(0)[0];
        let x = row
            .carets
            .iter()
            .find(|(at, _)| *at == stop)
            .map(|(_, x)| *x)
            .unwrap();
        assert!((bar_centre(bar) - x).abs() <= 1, "{stop}: {bar:?} at {x}");
        assert!(inside(bar, field_box(&renderer)));
    }
}

#[test]
fn a_caret_scrolled_out_of_view_is_none() {
    let mut renderer = renderer();
    let mut children = vec![field(true, "ab\ncd", 1)];
    children.extend((0..80).map(|index| Widget::Text {
        id: format!("line-{index}"),
        text: format!("Line {index}"),
    }));
    let mut gate = shown(&mut renderer, document(children, true));
    assert!(caret(&gate).is_some());
    // The wheel scrolls the page; the area keeps the focus, out of view.
    for _ in 0..20 {
        gate.handle(RasterKey::LineDown).unwrap();
    }
    present(&mut renderer, &mut gate);
    assert_eq!(renderer.accessibility().focus().unwrap().key, "widget:host");
    assert_eq!(caret(&gate), None);
    // Back up: given again.
    for _ in 0..20 {
        gate.handle(RasterKey::LineUp).unwrap();
    }
    present(&mut renderer, &mut gate);
    assert!(caret(&gate).is_some());
}

/// A first choice a revision enables, with a cursor nobody chose: the first
/// press gives it, in an entry and in an area, Enter in the entry too
/// (MUI-052, the owner, 2027-01-01).
#[test]
fn a_first_choice_a_revision_enables_is_given_by_the_first_press() {
    for area in KINDS {
        let keys = if area {
            vec![RasterKey::PrimaryEnter]
        } else {
            vec![RasterKey::Activate, RasterKey::PrimaryEnter]
        };
        for key in keys {
            let at = |revision: u64, send: bool| {
                form(
                    area,
                    true,
                    vec![choice("send", send), choice("discard", true)],
                )
                .with_action("discard")
                .unwrap()
                .with_revision(revision)
            };
            let mut renderer = renderer();
            let mut gate = shown(&mut renderer, at(1, false));
            assert_eq!(gate.focused_choice(), Some("discard"));
            assert_eq!(gate.handle(key.clone()), nothing(), "{area} {key:?}");
            gate.replace_document(at(2, true));
            present(&mut renderer, &mut gate);
            assert_eq!(gate.handle(key.clone()), selects("send"), "{area} {key:?}");
        }
    }
}

/// KG-08e, back from the list: a revision that enables Send while the list
/// has the focus places nothing, so the cursor stays on Discard, where
/// nobody chose it; back in the field, the first press only puts the cursor
/// on Send and shows it, and the next sends.
#[test]
fn back_from_the_list_the_first_press_shows_the_first_choice() {
    for area in KINDS {
        let keys = if area {
            vec![RasterKey::PrimaryEnter]
        } else {
            vec![RasterKey::Activate, RasterKey::PrimaryEnter]
        };
        for key in keys {
            let at = |revision: u64, send: bool| {
                form(
                    area,
                    true,
                    vec![choice("send", send), choice("discard", true)],
                )
                .with_action("discard")
                .unwrap()
                .with_revision(revision)
            };
            let mut renderer = renderer();
            let mut gate = shown(&mut renderer, at(1, false));
            gate.handle(RasterKey::NextZone).unwrap();
            present(&mut renderer, &mut gate);
            assert_eq!(gate.focused_choice(), Some("discard"));
            gate.replace_document(at(2, true));
            present(&mut renderer, &mut gate);
            // Kept by ID while the list has the focus.
            assert_eq!(gate.focused_choice(), Some("discard"), "{area} {key:?}");
            gate.handle(RasterKey::PreviousZone).unwrap();
            present(&mut renderer, &mut gate);
            assert_eq!(renderer.accessibility().focus().unwrap().key, "widget:host");
            assert_eq!(gate.handle(key.clone()), nothing(), "{area} {key:?}");
            assert_eq!(gate.focused_choice(), Some("send"));
            present(&mut renderer, &mut gate);
            assert_eq!(gate.handle(key.clone()), selects("send"), "{area} {key:?}");
        }
    }
}

/// The choices of each revision, and the one that is an action.
type Revisions = dyn Fn(u64) -> (Vec<Widget>, Option<&'static str>);

/// KG-08e decides whether a choice answered on the document that was on
/// screen, not on the revision (Installer's review of fd20cec). M: `a`
/// answered, the revision puts `new` first and makes `a` an action: a
/// KG-08d move, shown first. V: the cursor on Discard, an action and the
/// only choice, replaced by Send: nothing answered, Send taken at once.
#[test]
fn whether_a_choice_answered_is_read_on_the_document_on_screen() {
    let m = |revision: u64| {
        let doc = if revision == 1 {
            vec![choice("a", true), choice("b", true)]
        } else {
            vec![choice("new", true), choice("a", true), choice("b", true)]
        };
        (doc, (revision == 2).then_some("a"))
    };
    let v = |revision: u64| {
        if revision == 1 {
            (vec![choice("discard", true)], Some("discard"))
        } else {
            (vec![choice("send", true)], None)
        }
    };
    let cases: [(&str, &Revisions, &str, bool); 2] =
        [("M", &m, "new", false), ("V", &v, "send", true)];
    for (name, case, first, at_once) in cases {
        // In an entry, in an area, and on OK: `a` made an action is drawn
        // as a row, so OK stays.
        for (place, area) in [("entry", false), ("area", true), ("OK", false)] {
            let on_ok = place == "OK";
            if on_ok && name == "V" {
                // Discard alone is drawn as a button, and then no OK is.
                continue;
            }
            let keys = match place {
                "area" => vec![RasterKey::PrimaryEnter],
                "OK" => vec![RasterKey::Activate],
                _ => vec![RasterKey::Activate, RasterKey::PrimaryEnter],
            };
            for key in keys {
                let at = |revision: u64| {
                    let (choices, action) = case(revision);
                    let mut doc = form(area, true, choices);
                    if let Some(action) = action {
                        doc = doc.with_action(action).unwrap();
                    }
                    doc.with_revision(revision)
                };
                let mut renderer = renderer();
                let mut gate = shown(&mut renderer, at(1));
                if on_ok {
                    gate.handle(RasterKey::Point(Target::Ok)).unwrap();
                    present(&mut renderer, &mut gate);
                    assert_eq!(renderer.accessibility().focus().unwrap().key, "manyui.ok");
                }
                gate.replace_document(at(2));
                present(&mut renderer, &mut gate);
                let id = format!("{name} {place} {key:?}");
                assert_eq!(gate.focused_choice(), Some(first), "{id}");
                if at_once {
                    assert_eq!(gate.handle(key.clone()), selects(first), "{id}");
                } else {
                    assert_eq!(gate.handle(key.clone()), nothing(), "{id}");
                    present(&mut renderer, &mut gate);
                    assert_eq!(gate.handle(key.clone()), selects(first), "{id}");
                }
            }
        }
    }
}

//! Enter in a text entry and OK (MUI-052, amended by the owner on
//! 2026-12-31): they answer only a screen marked OK, with its first choice
//! only when it is enabled and not an action, else nothing, never a later
//! choice; a cursor the person put on a choice on purpose answers instead
//! (the owner, 2026-12-31), and the radio dot marks
//! exactly what they would take (KG-07).

use super::*;
use manyui_core::{Choice, Select};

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

fn entry(id: &str) -> Widget {
    Widget::TextEntry {
        id: id.into(),
        label: "Name".into(),
        value: "ab".into(),
        caret: 2,
        max_length: 63,
        enabled: true,
        error: None,
    }
}

fn choice(id: &str, enabled: bool) -> Widget {
    Widget::Choice(Choice {
        id: id.into(),
        label: id.into(),
        enabled,
    })
}

/// The entry `host`, then `choices`, marked OK when `ok`. When `marked`, a
/// table comes first and the host's initial focus (MUI-075) puts the focus
/// on `host`, which leaves the cursor on the first enabled choice on a
/// screen marked OK, as the person did not choose it.
fn form(ok: bool, marked: bool, choices: Vec<Widget>) -> Document {
    let mut children = vec![entry("host")];
    if marked {
        children.insert(
            0,
            Widget::Table {
                id: "files".into(),
                columns: vec![manyui_core::Column {
                    header: "Name".into(),
                    align: manyui_core::Align::Start,
                }],
                sort: None,
                rows: vec![manyui_core::TableRow {
                    id: "a".into(),
                    cells: vec!["a".into()],
                }],
                window: None,
                focused: None,
            },
        );
    }
    children.extend(choices);
    let root = Widget::Group {
        id: "root".into(),
        label: String::new(),
        children,
    };
    let mut document = Document::new("form".into(), "Form".into(), root).unwrap();
    if marked {
        document = document.with_initial_focus("host").unwrap();
    }
    if ok {
        document = document.with_ok();
    }
    document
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

/// Whether the accessibility tree selects the choice `id`: exactly when
/// its radio dot is drawn (KG-07).
fn marked(renderer: &GraphicalRenderer, id: &str) -> bool {
    let key = format!("choice:{id}");
    renderer.accessibility().get(&key).unwrap().selected == Some(true)
}

fn focus_on(renderer: &GraphicalRenderer, key: &str) {
    assert_eq!(renderer.accessibility().focus().unwrap().key, key);
}

/// OK through the pointer: a press focuses it, the next one acts.
fn press_ok(
    renderer: &mut GraphicalRenderer,
    gate: &mut ControllerGate,
) -> Result<RasterOutcome, GateError> {
    gate.handle(RasterKey::Point(Target::Ok)).unwrap();
    present(renderer, gate);
    gate.handle(RasterKey::Press(Target::Ok))
}

#[test]
fn enter_in_a_field_answers_only_a_screen_marked_ok() {
    for initial in [false, true] {
        let mut renderer = renderer();
        let doc = form(
            false,
            initial,
            vec![choice("erase", true), choice("keep", true)],
        );
        let mut gate = shown(&mut renderer, doc);
        focus_on(&renderer, "widget:host");
        assert!(!marked(&renderer, "erase"), "marked {initial}");
        assert_eq!(
            gate.handle(RasterKey::Activate),
            nothing(),
            "marked {initial}"
        );
        present(&mut renderer, &mut gate);
        assert_eq!(
            gate.handle(RasterKey::Activate),
            nothing(),
            "marked {initial}"
        );
    }
}

#[test]
fn enter_in_a_field_and_ok_take_the_first_choice() {
    for initial in [false, true] {
        let mut renderer = renderer();
        let doc = form(
            true,
            initial,
            vec![choice("next", true), choice("back", true)],
        );
        let mut gate = shown(&mut renderer, doc.clone());
        focus_on(&renderer, "widget:host");
        assert!(marked(&renderer, "next"), "marked {initial}");
        assert!(!marked(&renderer, "back"), "marked {initial}");
        assert_eq!(gate.handle(RasterKey::Activate), selects("next"));
        let mut gate = shown(&mut renderer, doc);
        assert_eq!(press_ok(&mut renderer, &mut gate), selects("next"));
        assert!(marked(&renderer, "next"), "marked {initial}");
    }
}

#[test]
fn a_disabled_first_choice_gives_nothing_never_a_later_one() {
    for initial in [false, true] {
        for choices in [
            vec![choice("next", false), choice("back", true)],
            vec![
                choice("connect", false),
                choice("save", true),
                choice("cancel", true),
            ],
        ] {
            let second = match &choices[1] {
                Widget::Choice(choice) => choice.id.clone(),
                _ => unreachable!(),
            };
            let mut renderer = renderer();
            let doc = form(true, initial, choices);
            let mut gate = shown(&mut renderer, doc.clone());
            focus_on(&renderer, "widget:host");
            // The cursor starts on the first enabled choice, which the
            // person did not choose: not marked, not taken.
            assert_eq!(gate.focused_choice(), Some(second.as_str()));
            assert!(!marked(&renderer, &second), "marked {initial}");
            for _ in 0..2 {
                assert_eq!(gate.handle(RasterKey::Activate), nothing());
                present(&mut renderer, &mut gate);
                assert!(!marked(&renderer, &second));
            }
            let mut gate = shown(&mut renderer, doc);
            assert_eq!(press_ok(&mut renderer, &mut gate), nothing());
            assert!(!marked(&renderer, &second));
            present(&mut renderer, &mut gate);
            assert_eq!(gate.handle(RasterKey::Press(Target::Ok)), nothing());
        }
    }
}

#[test]
fn an_action_is_never_taken_from_a_field_or_ok() {
    let mut renderer = renderer();
    let doc = form(
        true,
        false,
        vec![choice("next", true), choice("other", true)],
    )
    .with_action("next")
    .unwrap();
    let mut gate = shown(&mut renderer, doc);
    assert!(!marked(&renderer, "next"));
    assert_eq!(gate.handle(RasterKey::Activate), nothing());
    present(&mut renderer, &mut gate);
    assert_eq!(gate.handle(RasterKey::Activate), nothing());
}

#[test]
fn a_screen_marked_ok_without_choices_confirms() {
    for initial in [false, true] {
        let mut renderer = renderer();
        let doc = form(true, initial, vec![]);
        let mut gate = shown(&mut renderer, doc.clone());
        focus_on(&renderer, "widget:host");
        assert_eq!(gate.handle(RasterKey::Activate), Ok(RasterOutcome::Confirm));
        let mut gate = shown(&mut renderer, doc);
        assert_eq!(
            press_ok(&mut renderer, &mut gate),
            Ok(RasterOutcome::Confirm)
        );
        // Not marked OK: nothing.
        let mut gate = shown(&mut renderer, form(false, initial, vec![]));
        assert_eq!(gate.handle(RasterKey::Activate), nothing());
    }
}

#[test]
fn a_cursor_the_person_moved_answers_one_put_there_by_itself_does_not() {
    let mut renderer = renderer();
    let doc = form(
        true,
        false,
        vec![
            choice("connect", false),
            choice("save", true),
            choice("cancel", true),
        ],
    );
    // Tab into the list puts the cursor on its first enabled choice by
    // itself: back in the entry, Enter takes nothing.
    let mut gate = shown(&mut renderer, doc.clone());
    gate.handle(RasterKey::NextZone).unwrap();
    present(&mut renderer, &mut gate);
    assert_eq!(gate.focused_choice(), Some("save"));
    gate.handle(RasterKey::PreviousZone).unwrap();
    present(&mut renderer, &mut gate);
    focus_on(&renderer, "widget:host");
    assert!(!marked(&renderer, "save"));
    assert_eq!(gate.handle(RasterKey::Activate), nothing());
    // Down to Cancel, on purpose: marked from the entry and from OK, and
    // taken by both.
    gate.handle(RasterKey::NextZone).unwrap();
    gate.handle(RasterKey::Next).unwrap();
    assert_eq!(gate.focused_choice(), Some("cancel"));
    gate.handle(RasterKey::PreviousZone).unwrap();
    present(&mut renderer, &mut gate);
    focus_on(&renderer, "widget:host");
    assert!(marked(&renderer, "cancel"));
    assert_eq!(gate.handle(RasterKey::Activate), selects("cancel"));
    assert_eq!(press_ok(&mut renderer, &mut gate), selects("cancel"));
    // A press on a row is on purpose too.
    let mut gate = shown(&mut renderer, doc);
    gate.handle(RasterKey::Point(Target::Row(1))).unwrap();
    present(&mut renderer, &mut gate);
    assert_eq!(press_ok(&mut renderer, &mut gate), selects("save"));
}

#[test]
fn without_a_cursor_the_first_enter_shows_the_first_choice_and_the_next_acts() {
    let mut renderer = renderer();
    let doc = form(
        true,
        false,
        vec![choice("next", true), choice("back", true)],
    );
    let mut gate = ControllerGate::new_focused(doc, None).unwrap();
    present(&mut renderer, &mut gate);
    assert_eq!(gate.focused_choice(), None);
    assert!(!marked(&renderer, "next"));
    assert_eq!(gate.handle(RasterKey::Activate), nothing());
    assert_eq!(gate.focused_choice(), Some("next"));
    // Not presented yet: nothing acts.
    assert_eq!(
        gate.handle(RasterKey::Activate),
        Err(GateError::UnseenFocus)
    );
    present(&mut renderer, &mut gate);
    assert!(marked(&renderer, "next"));
    assert_eq!(gate.handle(RasterKey::Activate), selects("next"));
    // The first choice disabled: nothing, and no cursor put anywhere.
    let doc = form(
        true,
        false,
        vec![choice("next", false), choice("back", true)],
    );
    let mut gate = ControllerGate::new_focused(doc, None).unwrap();
    present(&mut renderer, &mut gate);
    assert_eq!(gate.handle(RasterKey::Activate), nothing());
    assert_eq!(gate.focused_choice(), None);
}

#[test]
fn a_cursor_a_revision_moved_is_shown_before_enter_in_a_field_acts() {
    let mut renderer = renderer();
    let at = |revision: u64, back: bool| {
        form(
            true,
            false,
            vec![choice("next", true), choice("back", back)],
        )
        .with_revision(revision)
    };
    let mut gate = shown(&mut renderer, at(1, true));
    // The person chooses Back, then goes back into the entry.
    gate.handle(RasterKey::NextZone).unwrap();
    gate.handle(RasterKey::Next).unwrap();
    gate.handle(RasterKey::PreviousZone).unwrap();
    present(&mut renderer, &mut gate);
    assert!(marked(&renderer, "back"));
    // A revision disables Back: the cursor falls back to Next by itself.
    gate.replace_document(at(2, false));
    present(&mut renderer, &mut gate);
    assert_eq!(gate.focused_choice(), Some("next"));
    assert!(!marked(&renderer, "next"));
    assert_eq!(gate.handle(RasterKey::Activate), nothing());
    present(&mut renderer, &mut gate);
    assert!(marked(&renderer, "next"));
    assert_eq!(gate.handle(RasterKey::Activate), selects("next"));
}

#[test]
fn a_first_choice_below_the_fold_is_revealed_before_enter_in_a_field_acts() {
    let mut renderer = renderer();
    let mut children: Vec<Widget> = (0..60)
        .map(|index| Widget::Text {
            id: format!("line-{index}"),
            text: format!("Line {index}"),
        })
        .collect();
    children.insert(0, entry("host"));
    children.push(choice("next", true));
    let root = Widget::Group {
        id: "root".into(),
        label: String::new(),
        children,
    };
    let doc = Document::new("form".into(), "Form".into(), root)
        .unwrap()
        .with_ok();
    let mut gate = shown(&mut renderer, doc);
    focus_on(&renderer, "widget:host");
    assert!(renderer.targets().rect(Target::Row(0)).is_none());
    assert_eq!(gate.handle(RasterKey::Activate), nothing());
    present(&mut renderer, &mut gate);
    assert!(renderer.targets().rect(Target::Row(0)).is_some());
    assert_eq!(gate.handle(RasterKey::Activate), selects("next"));
}

#[test]
fn enter_in_a_field_is_held_behind_an_edit_and_then_answers() {
    let mut renderer = renderer();
    let at = |revision: u64| form(true, false, vec![choice("next", true)]).with_revision(revision);
    let mut gate = shown(&mut renderer, at(1));
    assert!(matches!(
        gate.handle(RasterKey::Edit(manyui_core::TextEdit::Insert("c".into()))),
        Ok(RasterOutcome::Entry(_))
    ));
    assert_eq!(gate.handle(RasterKey::Activate), nothing());
    gate.replace_document(at(2));
    present(&mut renderer, &mut gate);
    assert_eq!(gate.handle(RasterKey::ReleaseHeld), selects("next"));
}

#[test]
fn ok_on_a_secret_question_confirms() {
    // A secret entry is not a zone here (MUI-073 is not implemented): the
    // host reads its keys and its Enter, and OK still confirms.
    let mut renderer = renderer();
    let root = Widget::Group {
        id: "root".into(),
        label: String::new(),
        children: vec![Widget::SecretEntry {
            id: "passphrase".into(),
            label: "Passphrase".into(),
            repeat: None,
            length: 3,
            cursor: true,
        }],
    };
    let doc = Document::new("form".into(), "Form".into(), root)
        .unwrap()
        .with_ok();
    let mut gate = shown(&mut renderer, doc);
    assert_eq!(
        press_ok(&mut renderer, &mut gate),
        Ok(RasterOutcome::Confirm)
    );
}

/// MUI-048 §4: a pointer press that focuses another target drops the key
/// held behind an edit; a key that moves nothing, Down in the entry, keeps
/// it.
#[test]
fn a_press_elsewhere_drops_a_held_enter_and_a_key_that_moves_nothing_keeps_it() {
    let at = |revision: u64| {
        form(
            true,
            false,
            vec![choice("next", true), choice("erase", true)],
        )
        .with_revision(revision)
    };
    for (key, expected) in [
        (RasterKey::Point(Target::Row(1)), nothing()),
        (RasterKey::Next, selects("next")),
    ] {
        let mut renderer = renderer();
        let mut gate = shown(&mut renderer, at(1));
        let edit = RasterKey::Edit(manyui_core::TextEdit::Insert("x".into()));
        assert!(matches!(gate.handle(edit), Ok(RasterOutcome::Entry(_))));
        assert_eq!(gate.handle(RasterKey::Activate), nothing());
        present(&mut renderer, &mut gate);
        assert_eq!(gate.handle(key.clone()), nothing(), "{key:?}");
        gate.replace_document(at(2));
        present(&mut renderer, &mut gate);
        assert_eq!(gate.handle(RasterKey::ReleaseHeld), expected, "{key:?}");
    }
}

/// MUI-052, KG-08d: a cursor the host moves with a revision is the host's
/// answer, not one this controller put there by itself. OK first confirms
/// it, then takes it, and never jumps back to the first choice (Installer's
/// review: a disk list whose selection the host moves).
#[test]
fn a_cursor_the_host_moved_with_a_revision_answers_once_confirmed() {
    use manyui_gate::FocusCause;
    let disks = |revision: u64| {
        form(true, false, vec![choice("sda", true), choice("sdb", true)]).with_revision(revision)
    };
    let mut renderer = renderer();
    let mut gate = ControllerGate::new_focused(disks(1), Some("sda")).unwrap();
    present(&mut renderer, &mut gate);
    gate.replace_document_focused_by(disks(2), Some("sdb"), FocusCause::Revision)
        .unwrap();
    present(&mut renderer, &mut gate);
    assert_eq!(press_ok(&mut renderer, &mut gate), nothing());
    assert_eq!(gate.focused_choice(), Some("sdb"));
    present(&mut renderer, &mut gate);
    assert!(marked(&renderer, "sdb"));
    assert_eq!(gate.handle(RasterKey::Press(Target::Ok)), selects("sdb"));
}

/// The host repeating a cursor this controller put there by itself does not
/// make it the answer.
#[test]
fn a_cursor_the_host_only_repeats_does_not_answer() {
    use manyui_gate::FocusCause;
    let form = |revision: u64| {
        form(
            true,
            false,
            vec![choice("connect", false), choice("save", true)],
        )
        .with_revision(revision)
    };
    let mut renderer = renderer();
    let mut gate = shown(&mut renderer, form(1));
    assert_eq!(gate.focused_choice(), Some("save"));
    gate.replace_document_focused_by(form(2), Some("save"), FocusCause::Revision)
        .unwrap();
    present(&mut renderer, &mut gate);
    assert_eq!(press_ok(&mut renderer, &mut gate), nothing());
    present(&mut renderer, &mut gate);
    assert_eq!(gate.handle(RasterKey::Press(Target::Ok)), nothing());
}

/// MUI-052 as amended: a revision that enables a disabled first choice
/// makes it the answer again, at once, while the cursor is one nobody
/// chose (the owner, 2027-01-01); a
/// cursor the person moved is kept, an action among them, which OK never
/// takes. Enter in the field and Primary+Enter alike.
#[test]
fn a_first_choice_enabled_by_a_revision_answers_unless_the_person_chose_another() {
    let at = |revision: u64, send: bool| {
        form(
            true,
            false,
            vec![
                choice("send", send),
                choice("discard", true),
                choice("later", true),
            ],
        )
        .with_action("discard")
        .unwrap()
        .with_revision(revision)
    };
    for key in [RasterKey::Activate, RasterKey::PrimaryEnter] {
        // 1. No key: the cursor was put on Discard by default; the revision
        // that enables Send puts it there, no move of KG-08d since nobody
        // chose it (the owner, 2027-01-01), and the first press gives Send.
        let mut renderer = renderer();
        let mut gate = shown(&mut renderer, at(1, false));
        assert_eq!(gate.focused_choice(), Some("discard"));
        assert_eq!(gate.handle(key.clone()), nothing(), "{key:?}");
        gate.replace_document(at(2, true));
        present(&mut renderer, &mut gate);
        assert_eq!(gate.focused_choice(), Some("send"));
        assert!(marked(&renderer, "send"));
        assert_eq!(gate.handle(key.clone()), selects("send"), "{key:?}");
        // 2. The person moved to Discard on purpose: kept, and an action,
        // so nothing, before and after a confirming press.
        for (steps, expected) in [(0, None), (1, Some("later"))] {
            let mut gate = shown(&mut renderer, at(1, false));
            gate.handle(RasterKey::NextZone).unwrap();
            gate.handle(RasterKey::Point(Target::Button(1))).unwrap();
            for _ in 0..steps {
                gate.handle(RasterKey::Next).unwrap();
            }
            gate.handle(RasterKey::Point(Target::Entry { entry: 0, caret: 2 }))
                .unwrap();
            present(&mut renderer, &mut gate);
            focus_on(&renderer, "widget:host");
            gate.replace_document(at(2, true));
            present(&mut renderer, &mut gate);
            let kept = expected.unwrap_or("discard");
            assert_eq!(gate.focused_choice(), Some(kept), "{key:?}");
            assert!(!marked(&renderer, "send"));
            match expected {
                // 3. Another option the person moved to: taken.
                Some(id) => {
                    assert!(marked(&renderer, id));
                    assert_eq!(gate.handle(key.clone()), selects(id), "{key:?}");
                }
                None => {
                    for _ in 0..2 {
                        assert_eq!(gate.handle(key.clone()), nothing(), "{key:?}");
                        present(&mut renderer, &mut gate);
                        assert!(!marked(&renderer, "send"));
                    }
                }
            }
        }
        // The first choice stays disabled: nothing, the cursor left.
        let mut gate = shown(&mut renderer, at(1, false));
        gate.replace_document(at(2, false));
        present(&mut renderer, &mut gate);
        assert_eq!(gate.focused_choice(), Some("discard"));
        for _ in 0..2 {
            assert_eq!(gate.handle(key.clone()), nothing(), "{key:?}");
            present(&mut renderer, &mut gate);
        }
    }
}

/// A cursor the person chose, which a revision moves to the first choice of
/// a screen marked OK by disabling it, is still a move of KG-08d: shown by
/// the first press, taken by the next.
#[test]
fn a_chosen_cursor_a_revision_moves_is_still_shown_first() {
    let at = |revision: u64, later: bool| {
        form(
            true,
            false,
            vec![choice("send", true), choice("later", later)],
        )
        .with_revision(revision)
    };
    for key in [RasterKey::Activate, RasterKey::PrimaryEnter] {
        let mut renderer = renderer();
        let mut gate = shown(&mut renderer, at(1, true));
        gate.handle(RasterKey::NextZone).unwrap();
        gate.handle(RasterKey::Next).unwrap();
        gate.handle(RasterKey::PreviousZone).unwrap();
        present(&mut renderer, &mut gate);
        assert!(marked(&renderer, "later"));
        gate.replace_document(at(2, false));
        present(&mut renderer, &mut gate);
        assert_eq!(gate.focused_choice(), Some("send"));
        assert!(!marked(&renderer, "send"));
        assert_eq!(gate.handle(key.clone()), nothing(), "{key:?}");
        present(&mut renderer, &mut gate);
        assert!(marked(&renderer, "send"));
        assert_eq!(gate.handle(key.clone()), selects("send"), "{key:?}");
    }
}

/// A first choice a revision enables, below the fold: the cursor nobody
/// chose goes there without a KG-08d move, but the first press still
/// shows it (KG-08a), and the next takes it.
#[test]
fn a_first_choice_enabled_below_the_fold_is_still_revealed_first() {
    let at = |revision: u64, send: bool| {
        let mut children: Vec<Widget> = (0..60)
            .map(|index| Widget::Text {
                id: format!("line-{index}"),
                text: format!("Line {index}"),
            })
            .collect();
        children.insert(0, entry("host"));
        children.push(choice("send", send));
        children.push(choice("later", true));
        let root = Widget::Group {
            id: "root".into(),
            label: String::new(),
            children,
        };
        Document::new("form".into(), "Form".into(), root)
            .unwrap()
            .with_ok()
            .with_revision(revision)
    };
    for key in [RasterKey::Activate, RasterKey::PrimaryEnter] {
        let mut renderer = renderer();
        let mut gate = shown(&mut renderer, at(1, false));
        assert_eq!(gate.focused_choice(), Some("later"));
        gate.replace_document(at(2, true));
        present(&mut renderer, &mut gate);
        assert_eq!(gate.focused_choice(), Some("send"));
        assert!(renderer.targets().rect(Target::Row(0)).is_none());
        assert_eq!(gate.handle(key.clone()), nothing(), "{key:?}");
        present(&mut renderer, &mut gate);
        assert!(renderer.targets().rect(Target::Row(0)).is_some());
        assert_eq!(gate.handle(key.clone()), selects("send"), "{key:?}");
    }
}

/// Installer's review of the exemption: while the list has the focus, a
/// revision's move of a cursor nobody chose is still confirmed first
/// (KG-08d), and a cursor whose choice stays enabled is kept by ID, on a
/// screen marked OK as on any other. `entry`: the person came into the list
/// by Tab from an entry.
fn list_at(entry: bool, choices: Vec<Widget>, action: Option<&str>) -> Document {
    let mut children = Vec::new();
    if entry {
        children.push(self::entry("host"));
    }
    children.extend(choices);
    let root = Widget::Group {
        id: "root".into(),
        label: String::new(),
        children,
    };
    let mut document = Document::new("form".into(), "Form".into(), root)
        .unwrap()
        .with_ok();
    if let Some(action) = action {
        document = document.with_action(action).unwrap();
    }
    document
}

fn into_list(renderer: &mut GraphicalRenderer, document: Document, entry: bool) -> ControllerGate {
    let mut gate = shown(renderer, document);
    if entry {
        gate.handle(RasterKey::NextZone).unwrap();
        present(renderer, &mut gate);
    }
    assert!(renderer
        .accessibility()
        .focus()
        .unwrap()
        .key
        .starts_with("choice:"));
    gate
}

/// A case: its name, the choices before and after the revision, the
/// action among them, and the choice the cursor falls to.
type Case = (
    &'static str,
    Vec<Widget>,
    Vec<Widget>,
    Option<&'static str>,
    &'static str,
);

#[test]
fn in_the_list_a_revision_moving_a_cursor_nobody_chose_is_confirmed_first() {
    // A and E: Clear disabled, the cursor falls to Abort, an action; B: a
    // disabled; D: a removed, the cursor falls to b.
    let a_b = |a: Option<bool>| {
        let mut choices = Vec::new();
        if let Some(enabled) = a {
            choices.push(choice("a", enabled));
        }
        choices.push(choice("b", true));
        choices
    };
    let cases: Vec<Case> = vec![
        (
            "A",
            vec![choice("clear", true), choice("abort", true)],
            vec![choice("clear", false), choice("abort", true)],
            Some("abort"),
            "abort",
        ),
        ("B", a_b(Some(true)), a_b(Some(false)), None, "b"),
        ("D", a_b(Some(true)), a_b(None), None, "b"),
    ];
    for (name, first, second, action, fallback) in cases {
        for entry in [false, true] {
            let mut renderer = renderer();
            let doc = list_at(entry, first.clone(), action).with_revision(1);
            let mut gate = into_list(&mut renderer, doc, entry);
            gate.replace_document(list_at(entry, second.clone(), action).with_revision(2));
            present(&mut renderer, &mut gate);
            assert_eq!(gate.focused_choice(), Some(fallback), "{name} {entry}");
            assert!(!marked(&renderer, fallback), "{name} {entry}");
            assert_eq!(
                gate.handle(RasterKey::Activate),
                nothing(),
                "{name} {entry}"
            );
            present(&mut renderer, &mut gate);
            // An action is a button, which has no dot.
            assert_eq!(
                marked(&renderer, fallback),
                action.is_none(),
                "{name} {entry}"
            );
            assert_eq!(
                gate.handle(RasterKey::Activate),
                selects(fallback),
                "{name} {entry}"
            );
        }
    }
}

#[test]
fn in_the_list_a_cursor_nobody_chose_is_kept_by_id_when_a_choice_comes_first() {
    // C, and F after Tab from an entry: a new choice above a, still
    // enabled: the cursor stays on a, and Enter takes a at once.
    for entry in [false, true] {
        let mut renderer = renderer();
        let first = vec![choice("a", true), choice("b", true)];
        let second = vec![choice("new", true), choice("a", true), choice("b", true)];
        let mut gate = into_list(
            &mut renderer,
            list_at(entry, first, None).with_revision(1),
            entry,
        );
        gate.replace_document(list_at(entry, second, None).with_revision(2));
        present(&mut renderer, &mut gate);
        assert_eq!(gate.focused_choice(), Some("a"), "{entry}");
        assert!(marked(&renderer, "a"), "{entry}");
        assert_eq!(gate.handle(RasterKey::Activate), selects("a"), "{entry}");
    }
    // From the entry instead: the cursor nobody chose follows the first
    // choice, but `a` answered before, its dot shown, so the move is one of
    // KG-08d (the owner, 2027-01-01): the first press shows `new`, the next
    // takes it.
    for key in [RasterKey::Activate, RasterKey::PrimaryEnter] {
        let mut renderer = renderer();
        let first = vec![choice("a", true), choice("b", true)];
        let second = vec![choice("new", true), choice("a", true), choice("b", true)];
        let mut gate = shown(&mut renderer, list_at(true, first, None).with_revision(1));
        focus_on(&renderer, "widget:host");
        assert!(marked(&renderer, "a"));
        gate.replace_document(list_at(true, second, None).with_revision(2));
        present(&mut renderer, &mut gate);
        assert_eq!(gate.focused_choice(), Some("new"));
        assert!(!marked(&renderer, "new"));
        assert_eq!(gate.handle(key.clone()), nothing(), "{key:?}");
        present(&mut renderer, &mut gate);
        assert!(marked(&renderer, "new"));
        assert_eq!(gate.handle(key.clone()), selects("new"), "{key:?}");
    }
}

/// The narrowed exemption (the owner, 2027-01-01): no choice answered
/// before the revision when the cursor was on a choice the same revision
/// disables, one OK would not take, or on none; the cursor nobody chose
/// then goes to the first choice the revision enables, taken at once.
#[test]
fn with_no_answer_before_the_revision_the_first_press_takes_the_first_choice() {
    let at = |revision: u64, send: bool, later: bool| {
        form(
            true,
            false,
            vec![choice("send", send), choice("later", later)],
        )
        .with_revision(revision)
    };
    for key in [RasterKey::Activate, RasterKey::PrimaryEnter] {
        // On Later, which the revision disables as it enables Send.
        let mut renderer = renderer();
        let mut gate = shown(&mut renderer, at(1, false, true));
        assert_eq!(gate.focused_choice(), Some("later"));
        assert!(!marked(&renderer, "later"));
        gate.replace_document(at(2, true, false));
        present(&mut renderer, &mut gate);
        assert_eq!(gate.focused_choice(), Some("send"));
        assert!(marked(&renderer, "send"));
        assert_eq!(gate.handle(key.clone()), selects("send"), "{key:?}");
        // On no choice at all.
        let mut gate = ControllerGate::new_focused(at(1, false, true), None).unwrap();
        present(&mut renderer, &mut gate);
        assert_eq!(gate.focused_choice(), None);
        gate.replace_document(at(2, true, true));
        present(&mut renderer, &mut gate);
        assert_eq!(gate.focused_choice(), Some("send"));
        assert!(marked(&renderer, "send"));
        assert_eq!(gate.handle(key.clone()), selects("send"), "{key:?}");
    }
}

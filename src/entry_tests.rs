//! Text entries (MUI-048): edits, the holding of Enter while edits are in
//! flight, zones, the pointer, the caret's contrast, the footer and the
//! accessibility node.

use super::*;
use manyui_core::{CaretMove, Choice, EntryIntent, Select, TextEdit};
use manyui_gate::{Controller, KeyKind, StaleScreen};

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

/// A text entry with its caret at the end.
fn entry(id: &str, value: &str, enabled: bool) -> Widget {
    Widget::TextEntry {
        id: id.into(),
        label: "Name".into(),
        value: value.into(),
        caret: value.chars().count() as u32,
        max_length: 63,
        enabled,
        error: None,
    }
}

fn choice(id: &str) -> Widget {
    Widget::Choice(Choice {
        id: id.into(),
        label: id.into(),
        enabled: true,
    })
}

fn text(id: &str, text: &str) -> Widget {
    Widget::Text {
        id: id.into(),
        text: text.into(),
    }
}

fn group(id: &str, children: Vec<Widget>) -> Document {
    let root = Widget::Group {
        id: "root".into(),
        label: String::new(),
        children,
    };
    Document::new(id.into(), "Form".into(), root).unwrap()
}

/// A form at this revision, marked OK: a text entry, then OK.
fn form(revision: u64, value: &str) -> Document {
    let children = vec![entry("host", value, true), choice("ok")];
    group("form", children).with_revision(revision).with_ok()
}

fn insert(text: &str) -> RasterKey {
    RasterKey::Edit(TextEdit::Insert(text.into()))
}

fn edited(revision: Option<u64>, edit: TextEdit) -> Result<RasterOutcome, StaleScreen> {
    Ok(RasterOutcome::Entry(EntryIntent {
        screen_id: "form".into(),
        revision,
        widget: "host".into(),
        edit,
    }))
}

fn is_edit(outcome: Result<RasterOutcome, StaleScreen>) -> bool {
    matches!(outcome, Ok(RasterOutcome::Entry(_)))
}

fn selected() -> RasterOutcome {
    RasterOutcome::Select(Select {
        screen_id: "form".into(),
        choice_id: "ok".into(),
    })
}

fn ok() -> Result<RasterOutcome, StaleScreen> {
    Ok(selected())
}

#[test]
fn typing_in_a_text_entry_gives_entry_intents() {
    let doc = form(3, "ab");
    let mut c = RasterController::new(&doc);
    // Without a tree, table or tiles, focus starts in the first entry.
    assert_eq!(c.focused_entry(), Some("host"));
    assert_eq!(c.focused_item(), None);
    for (key, edit) in [
        (insert("c"), TextEdit::Insert("c".into())),
        (RasterKey::Edit(TextEdit::Backspace), TextEdit::Backspace),
        (RasterKey::Edit(TextEdit::Delete), TextEdit::Delete),
        (RasterKey::ZoomOut, TextEdit::Backspace),
        (RasterKey::Left, TextEdit::Caret(CaretMove::Left)),
        (RasterKey::Right, TextEdit::Caret(CaretMove::Right)),
        (RasterKey::Top, TextEdit::Caret(CaretMove::Home)),
        (RasterKey::Bottom, TextEdit::Caret(CaretMove::End)),
        (
            RasterKey::Edit(TextEdit::Caret(CaretMove::To(1))),
            TextEdit::Caret(CaretMove::To(1)),
        ),
        // A pasted line break becomes a space; other controls go.
        (insert("a\r\nb\u{7}"), TextEdit::Insert("a b".into())),
        // A pasted TAB becomes one space (the owner, 2026-12-31).
        (insert("name\tsize"), TextEdit::Insert("name size".into())),
        // Right-to-left text is typed since MUI-057 (UT-06).
        (insert("\u{5D0}"), TextEdit::Insert("\u{5D0}".into())),
    ] {
        assert_eq!(c.handle(&doc, key), edited(Some(3), edit));
    }
    // What the document refuses is not sent, and Up, Down and sorting
    // do nothing in an entry.
    for key in [
        insert(""),
        insert("\u{7}"),
        RasterKey::Edit(TextEdit::Caret(CaretMove::To(9))),
        RasterKey::Previous,
        RasterKey::Next,
        RasterKey::SortNext,
    ] {
        assert_eq!(c.handle(&doc, key), Ok(RasterOutcome::Continue));
    }
    assert_eq!(c.focused_entry(), Some("host"));
    // An edit is made on the revision shown.
    let next = form(4, "abc");
    assert_eq!(
        c.handle(&next, insert("d")),
        edited(Some(4), TextEdit::Insert("d".into()))
    );
    // An edit is navigation for the gate.
    let outcome = c.handle(&next, insert("e")).unwrap();
    assert_eq!(RasterController::kind(&outcome), KeyKind::Navigation);
}

#[test]
fn enter_is_held_while_an_edit_is_in_flight() {
    let first = form(1, "ab");
    let mut c = RasterController::new(&first);
    // Nothing in flight: Enter is the screen's Enter at once.
    assert_eq!(c.handle(&first, RasterKey::Activate), ok());
    assert!(is_edit(c.handle(&first, insert("c"))));
    // Held, and only the latest held key is kept.
    assert_eq!(
        c.handle(&first, RasterKey::Activate),
        Ok(RasterOutcome::Continue)
    );
    assert_eq!(c.held_key(), Some(&RasterKey::Activate));
    // A focus move is not held, nor does it drop the held key.
    c.handle(&first, RasterKey::NextZone).unwrap();
    assert_eq!(c.focus(), Some(Target::Row(0)));
    let row = RasterKey::Press(Target::Row(0));
    assert_eq!(c.handle(&first, row.clone()), Ok(RasterOutcome::Continue));
    assert_eq!(c.held_key(), Some(&row));
    // Cancel and Interrupt are never held.
    assert_eq!(
        c.handle(&first, RasterKey::Cancel),
        Ok(RasterOutcome::Cancel)
    );
    assert_eq!(
        c.handle(&first, RasterKey::Interrupt),
        Ok(RasterOutcome::Interrupt)
    );
    // Edits compose and are never held, and one typed while a key is
    // held drops it, in key order.
    c.handle(&first, RasterKey::PreviousZone).unwrap();
    assert_eq!(c.focused_entry(), Some("host"));
    assert!(is_edit(c.handle(&first, insert("d"))));
    assert_eq!(c.held_key(), None);
    assert_eq!(
        c.handle(&first, RasterKey::Activate),
        Ok(RasterOutcome::Continue)
    );
    assert_eq!(c.held_key(), Some(&RasterKey::Activate));
    // Still the revision of the edits: nothing is released.
    assert_eq!(c.release(&first), Ok(RasterOutcome::Continue));
    assert_eq!(c.held_key(), Some(&RasterKey::Activate));
    // Two edits in flight: the answer to the first releases nothing.
    let second = form(2, "abc");
    assert_eq!(c.release(&second), Ok(RasterOutcome::Continue));
    assert_eq!(c.held_key(), Some(&RasterKey::Activate));
    // The answer to the last: Enter goes on that revision, once.
    let third = form(3, "abcd");
    assert_eq!(c.release(&third), ok());
    assert_eq!(c.held_key(), None);
    assert_eq!(c.release(&third), Ok(RasterOutcome::Continue));
    assert_eq!(c.handle(&third, RasterKey::Activate), ok());
}

#[test]
fn cancel_and_interrupt_are_never_held() {
    let doc = form(1, "ab");
    for (key, outcome) in [
        (RasterKey::Cancel, RasterOutcome::Cancel),
        (RasterKey::Interrupt, RasterOutcome::Interrupt),
    ] {
        let mut c = RasterController::new(&doc);
        assert!(is_edit(c.handle(&doc, insert("c"))));
        c.handle(&doc, RasterKey::Activate).unwrap();
        assert_eq!(c.handle(&doc, key), Ok(outcome));
        // The held Enter stays held, and the edit in flight.
        assert_eq!(c.held_key(), Some(&RasterKey::Activate));
        assert_eq!(c.release(&doc), Ok(RasterOutcome::Continue));
    }
}

#[test]
fn a_held_key_is_dropped_when_not_released_or_on_another_screen() {
    let first = form(1, "ab");
    let mut c = RasterController::new(&first);
    assert!(is_edit(c.handle(&first, insert("c"))));
    c.handle(&first, RasterKey::Activate).unwrap();
    // The answer arrives, but a key comes before any release.
    let second = form(2, "abc");
    assert!(is_edit(c.handle(&second, RasterKey::Left)));
    assert_eq!(c.held_key(), None);
    assert_eq!(c.release(&second), Ok(RasterOutcome::Continue));
    // Another screen: refused, and a new controller holds nothing.
    c.handle(&second, RasterKey::Activate).unwrap();
    assert_eq!(c.held_key(), Some(&RasterKey::Activate));
    let children = vec![entry("host", "abc", true), choice("ok")];
    let other = group("other", children).with_revision(3);
    assert_eq!(c.release(&other), Err(StaleScreen));
    assert_eq!(c.handle(&other, RasterKey::Activate), Err(StaleScreen));
    let mut fresh = RasterController::new(&other);
    assert_eq!(fresh.held_key(), None);
    assert_eq!(fresh.release(&other), Ok(RasterOutcome::Continue));
}

#[test]
fn without_revisions_nothing_is_held() {
    let children = vec![entry("host", "ab", true), choice("ok")];
    let doc = group("form", children).with_ok();
    let mut c = RasterController::new(&doc);
    assert_eq!(
        c.handle(&doc, insert("c")),
        edited(None, TextEdit::Insert("c".into()))
    );
    assert_eq!(c.handle(&doc, RasterKey::Activate), ok());
    assert_eq!(c.held_key(), None);
}

#[test]
fn through_the_gate_typing_is_taken_and_enter_waits_for_the_answers() {
    let mut renderer = renderer();
    let mut gate = shown(&mut renderer, form(1, "ab"));
    // Two edits before the next frame: both taken, as navigation, and
    // Enter is held rather than refused as an unseen focus.
    assert!(matches!(
        gate.handle(insert("c")),
        Ok(RasterOutcome::Entry(_))
    ));
    assert!(matches!(
        gate.handle(insert("d")),
        Ok(RasterOutcome::Entry(_))
    ));
    assert_eq!(
        gate.handle(RasterKey::Activate),
        Ok(RasterOutcome::Continue)
    );
    // The host answers each edit with one revision; the held Enter goes
    // once the last answer is presented.
    gate.replace_document(form(2, "abc"));
    present(&mut renderer, &mut gate);
    assert_eq!(
        gate.handle(RasterKey::ReleaseHeld),
        Ok(RasterOutcome::Continue)
    );
    gate.replace_document(form(3, "abcd"));
    present(&mut renderer, &mut gate);
    assert_eq!(gate.handle(RasterKey::ReleaseHeld), Ok(selected()));
}

#[test]
fn tab_goes_through_the_enabled_entries_then_the_list_back_and_ok() {
    let children = vec![entry("a", "", true), entry("b", "", false), choice("x")];
    let doc = group("form", children)
        .with_footer(vec![entry("c", "", true)])
        .unwrap()
        .with_ok()
        .with_back();
    let mut c = RasterController::new(&doc);
    let at = |entry| Some(Target::Entry { entry, caret: 0 });
    assert_eq!(c.focused_entry(), Some("a"));
    assert_eq!(c.focus(), at(0));
    // The disabled entry is skipped; the footer's comes after the body's.
    let mut order = Vec::new();
    for _ in 0..5 {
        c.handle(&doc, RasterKey::NextZone).unwrap();
        order.push(c.focus());
    }
    let forward = [at(2), Some(Target::Row(0)), Some(Target::Back)];
    assert_eq!(order[..3], forward);
    assert_eq!(order[3..], [Some(Target::Ok); 2]);
    for expected in [Target::Back, Target::Row(0)] {
        c.handle(&doc, RasterKey::PreviousZone).unwrap();
        assert_eq!(c.focus(), Some(expected));
    }
    c.handle(&doc, RasterKey::PreviousZone).unwrap();
    assert_eq!(c.focused_entry(), Some("c"));
    // A disabled entry takes no focus from a press either.
    let disabled = Target::Entry { entry: 1, caret: 0 };
    c.handle(&doc, RasterKey::Point(disabled)).unwrap();
    assert_eq!(c.focused_entry(), Some("c"));
    // An entry the next revision disables loses the focus.
    let children = vec![entry("a", "", true), entry("b", "", false), choice("x")];
    let revised = group("form", children)
        .with_footer(vec![entry("c", "", false)])
        .unwrap()
        .with_ok()
        .with_back()
        .with_revision(2);
    c.handle(&revised, RasterKey::Top).unwrap();
    assert_eq!(c.focused_entry(), None);
}

#[test]
fn a_press_in_the_box_focuses_and_places_the_caret() {
    let mut renderer = renderer();
    let children = vec![
        entry("user", "root", true),
        entry("host", "kmsconsole-01", true),
    ];
    let doc = group("form", children).with_revision(1);
    let mut gate = shown(&mut renderer, doc);
    let targets = renderer.targets().clone();
    let host = targets.rect(Target::Entry { entry: 1, caret: 0 }).unwrap();
    let y = host.y + host.height / 2;
    // At the box's left edge, the start; at its right edge, the end of
    // a value that fits; between, a boundary between them.
    let at = |entry, caret| Some(Target::Entry { entry, caret });
    let start = targets.hit(host.x + 1, y);
    assert_eq!(start, at(1, 0));
    let end = targets.hit(host.x + host.width - 2, y);
    assert_eq!(end, at(1, 13));
    let Some(Target::Entry { caret: middle, .. }) = targets.hit(host.x + 60, y) else {
        panic!("no entry under the pointer");
    };
    assert!((1..13).contains(&middle), "{middle}");
    // A press focuses the entry and moves its caret there; the release
    // gives nothing more.
    let mut clicks = Clicks::new();
    let key = clicks.press(start, 0).unwrap();
    let Ok(RasterOutcome::Entry(intent)) = gate.handle(key) else {
        panic!("no entry intent");
    };
    assert_eq!(intent.widget, "host");
    assert_eq!(intent.revision, Some(1));
    assert_eq!(intent.edit, TextEdit::Caret(CaretMove::To(0)));
    assert_eq!(clicks.release(start, 50), None);
    // A press at the caret only focuses.
    present(&mut renderer, &mut gate);
    let user = targets.rect(Target::Entry { entry: 0, caret: 0 }).unwrap();
    let at_end = targets.hit(user.x + user.width - 2, user.y + 1);
    let key = clicks.press(at_end, 100).unwrap();
    assert_eq!(gate.handle(key), Ok(RasterOutcome::Continue));
}

#[test]
fn the_caret_keeps_three_to_one_against_the_box_in_both_schemes() {
    // The caret is drawn in the text colour on the box's fill, the
    // background, in the body and in the footer.
    for scheme in [Scheme::light(), Scheme::dark()] {
        assert!(scheme.text.contrast(scheme.background) >= MARK_CONTRAST);
        let checked = scheme.accessible();
        assert!(checked.text.contrast(checked.background) >= MARK_CONTRAST);
    }
}

#[test]
fn a_footer_entry_takes_its_lines_and_the_body_makes_room() {
    let mut faulty = entry("host", "kmsconsole", true);
    if let Widget::TextEntry { error, .. } = &mut faulty {
        *error = Some("Letters, digits and hyphens only".into());
    }
    let hints = || text("hints", "Enter: confirm");
    let body = || vec![text("intro", "Name this machine.")];
    let with_entry = group("name", body())
        .with_footer(vec![faulty, hints()])
        .unwrap()
        .with_ok()
        .with_back();
    let without = group("name", body())
        .with_footer(vec![hints()])
        .unwrap()
        .with_ok()
        .with_back();
    let mut engine = TextEngine::new(Fonts::noto_sans().unwrap());
    let look = Look {
        metrics: Metrics::new(&engine, Scale::ONE),
        scheme: Scheme::light(),
        product: None,
        logo: None,
    };
    let labels = Labels::english();
    let mut area = |document: &Document| {
        let plan = layout::plan(
            &mut engine,
            &look,
            &labels,
            (document, &[]),
            None,
            (1024, 768),
        )
        .unwrap();
        plan.area
    };
    // The footer grows by the label, the box and the error.
    let (top, bottom) = area(&with_entry);
    assert_eq!(top, area(&without).0);
    let box_h = look.metrics.body_line.height + look.metrics.unit;
    assert!(area(&without).1 - bottom >= box_h);
    // Nothing overlaps: the buttons above the box, the hints under it.
    let mut renderer = renderer();
    let _gate = shown(&mut renderer, with_entry);
    let targets = renderer.targets();
    let host = targets.rect(Target::Entry { entry: 0, caret: 0 }).unwrap();
    let ok = targets.rect(Target::Ok).unwrap();
    assert!(ok.y + ok.height <= host.y);
    let hints = renderer.accessibility().get("widget:hints").unwrap();
    assert!((host.y + host.height) as i32 <= hints.bounds.unwrap().y);
}

#[test]
fn the_accessibility_node_gives_the_label_value_error_and_caret() {
    let mut faulty = entry("host", "kmsconsole 01", true);
    if let Widget::TextEntry { error, caret, .. } = &mut faulty {
        *error = Some("Letters, digits and hyphens only".into());
        *caret = 4;
    }
    let doc = group("form", vec![faulty, entry("user", "root", false)]);
    let mut renderer = renderer();
    let _gate = shown(&mut renderer, doc);
    let tree = renderer.accessibility();
    let node = tree.get("widget:host").unwrap();
    assert_eq!(node.role, Role::TextInput);
    assert_eq!(node.name, "Name");
    assert_eq!(node.value.as_deref(), Some("kmsconsole 01"));
    assert_eq!(
        node.description.as_deref(),
        Some("Letters, digits and hyphens only")
    );
    assert_eq!(node.caret, Some(4));
    assert!(!node.disabled && node.focused);
    assert!(node.actions.focus && node.actions.click);
    assert_eq!(node.target, Some(Target::Entry { entry: 0, caret: 4 }));
    assert!(node.bounds.is_some() && !node.offscreen);
    assert_eq!(tree.focus().unwrap().key, "widget:host");
    // A disabled entry: no focus, no action, no target.
    let off = tree.get("widget:user").unwrap();
    assert!(off.disabled && !off.focused);
    assert!(!off.actions.focus && !off.actions.click);
    assert!(off.target.is_none());
}

/// A form whose text entry sits below the fold, after long paragraphs,
/// then a choice under it, at this revision.
fn long_form(revision: u64, value: &str) -> Document {
    let mut children: Vec<Widget> = (0..40)
        .map(|n| text(&format!("p{n}"), "A paragraph that pushes the entry down."))
        .collect();
    children.push(entry("host", value, true));
    children.push(choice("ok"));
    group("form", children).with_revision(revision)
}

/// Whether the entry `host` was drawn scrolled away in the frame on
/// screen.
fn entry_offscreen(renderer: &GraphicalRenderer) -> bool {
    renderer
        .accessibility()
        .get("widget:host")
        .unwrap()
        .offscreen
}

#[test]
fn a_new_screen_opens_at_the_top_and_the_first_edit_reveals_its_entry() {
    // The focus starts in the entry, but the screen is not scrolled to it:
    // the heading and the state are seen first.
    assert!(!RasterController::new(&long_form(1, "ab")).reveal());
    let mut renderer = renderer();
    let mut gate = shown(&mut renderer, long_form(1, "ab"));
    let first = gate.page().unwrap();
    assert!(first.max_offset > 0);
    assert_eq!(first.offset, 0);
    assert!(entry_offscreen(&renderer));
    assert_eq!(renderer.accessibility().focus().unwrap().key, "widget:host");
    // The first character typed scrolls the entry into view, with the
    // host's answer.
    assert!(matches!(
        gate.handle(insert("c")),
        Ok(RasterOutcome::Entry(_))
    ));
    gate.replace_document(long_form(2, "abc"));
    present(&mut renderer, &mut gate);
    assert!(gate.page().unwrap().offset > 0);
    assert!(!entry_offscreen(&renderer));
    // A caret move reveals it too, once scrolled away.
    gate.handle(RasterKey::Top).unwrap();
    gate.replace_document(long_form(3, "abc"));
    present(&mut renderer, &mut gate);
    for _ in 0..80 {
        gate.handle(RasterKey::LineUp).unwrap();
    }
    present(&mut renderer, &mut gate);
    assert_eq!(gate.page().unwrap().offset, 0);
    gate.handle(RasterKey::Bottom).unwrap();
    gate.replace_document(long_form(4, "abc"));
    present(&mut renderer, &mut gate);
    assert!(!entry_offscreen(&renderer));
}

#[test]
fn tab_reveals_the_zone_it_moves_to() {
    let mut renderer = renderer();
    let mut gate = shown(&mut renderer, long_form(1, "ab"));
    assert_eq!(gate.page().unwrap().offset, 0);
    gate.handle(RasterKey::NextZone).unwrap();
    present(&mut renderer, &mut gate);
    assert_eq!(gate.focused_choice(), Some("ok"));
    assert!(gate.page().unwrap().offset > 0);
    let row = renderer.accessibility().get("choice:ok").unwrap();
    assert!(row.focused && !row.offscreen);
}

#[test]
fn a_new_revision_keeps_the_scroll() {
    let mut renderer = renderer();
    let mut gate = shown(&mut renderer, long_form(1, "ab"));
    for _ in 0..3 {
        gate.handle(RasterKey::LineDown).unwrap();
    }
    present(&mut renderer, &mut gate);
    let scrolled = gate.page().unwrap().offset;
    assert!(scrolled > 0);
    // A revision that moves no focus neither jumps to the top nor to the
    // focused entry.
    gate.replace_document(long_form(2, "ab"));
    present(&mut renderer, &mut gate);
    assert_eq!(gate.page().unwrap().offset, scrolled);
    assert!(entry_offscreen(&renderer));
}

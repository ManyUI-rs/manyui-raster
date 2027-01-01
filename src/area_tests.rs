//! Text areas (MUI-059, stage 1): edits, Enter and Tab, wrapping, the
//! caret moves computed from the frame drawn, the pointer, scrolling, the
//! height share, full view, the refusals of stage 1, holding, and the
//! accessibility node.

use super::*;
use manyui_core::{CaretMove, Choice, EntryIntent, Shortcut, ShortcutKey, TextEdit};
use manyui_gate::Controller;

use crate::controller::HitRow;
use crate::layout::Metrics;
use crate::text::TextEngine;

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

/// The height of a row of text at scale 1, and the spacing unit.
fn line_and_unit() -> (i32, i32) {
    let engine = TextEngine::new(Fonts::noto_sans().unwrap());
    let m = Metrics::new(&engine, Scale::ONE);
    (m.body_line.height, m.unit)
}

fn present(renderer: &mut GraphicalRenderer, gate: &mut ControllerGate) {
    let token = renderer.draw(gate, &Labels::english()).unwrap();
    gate.presented(token).unwrap();
}

/// Lay `document` out with `controller`, as a frame drawn and presented
/// through the gate would leave it.
fn drawn(renderer: &mut GraphicalRenderer, controller: &mut RasterController, document: &Document) {
    renderer
        .lay_out(controller, &Labels::english(), document, &[])
        .unwrap();
}

fn area(id: &str, value: &str, caret: u32, max_lines: u32) -> Widget {
    Widget::TextArea {
        id: id.into(),
        label: "Message".into(),
        value: value.into(),
        caret,
        anchor: caret,
        max_length: 100_000,
        max_lines,
        enabled: true,
        error: None,
        marks: Vec::new(),
    }
}

fn choice(id: &str) -> Widget {
    Widget::Choice(Choice {
        id: id.into(),
        label: id.into(),
        enabled: true,
    })
}

fn group(children: Vec<Widget>) -> Document {
    let root = Widget::Group {
        id: "root".into(),
        label: String::new(),
        children,
    };
    Document::new("reply".into(), "Reply".into(), root).unwrap()
}

/// A reply at this revision: a text area holding `value`, its caret at
/// `caret`, then Send.
fn reply(revision: u64, value: &str, caret: u32) -> Document {
    group(vec![area("body", value, caret, 1000), choice("send")])
        .with_revision(revision)
        .with_ok()
}

/// A paragraph long enough to wrap several times in the column.
const LONG: &str = "Thanks for the logs you sent this morning. The second \
    machine stopped after the update of its kernel, and the first one kept \
    running until the power went off in the building at noon, so we could \
    not tell which of the two changes caused it. Could you send the logs of \
    the third machine too, once it has been restarted?";

fn insert(text: &str) -> RasterKey {
    RasterKey::Edit(TextEdit::Insert(text.into()))
}

fn edit<E>(outcome: Result<RasterOutcome, E>) -> Option<(Option<u64>, TextEdit)> {
    match outcome {
        Ok(RasterOutcome::Entry(EntryIntent {
            widget,
            revision,
            edit,
            ..
        })) if widget == "body" => Some((revision, edit)),
        _ => None,
    }
}

fn to(revision: u64, caret: u32) -> Option<(Option<u64>, TextEdit)> {
    Some((Some(revision), TextEdit::Caret(CaretMove::To(caret))))
}

/// The rows of the area drawn, from the targets of the last frame.
fn rows(renderer: &GraphicalRenderer) -> Vec<HitRow> {
    renderer.targets().area_rows(0).to_vec()
}

/// Where row `row` starts in the value, as the last frame drew it.
fn row_start(renderer: &GraphicalRenderer, row: usize) -> u32 {
    rows(renderer)[row].carets[0].0
}

#[test]
fn typing_gives_edits_enter_a_line_break_and_tab_leaves() {
    let doc = reply(1, "ab", 2);
    let mut c = RasterController::new(&doc);
    assert_eq!(c.focused_area(), Some("body"));
    assert_eq!(c.focused_entry(), Some("body"));
    assert_eq!(
        edit(c.handle(&doc, insert("c"))),
        Some((Some(1), TextEdit::Insert("c".into())))
    );
    // Enter inserts a line break, an edit: never held, even with an edit
    // in flight, and never the screen's Enter (TA-22).
    assert_eq!(
        edit(c.handle(&doc, RasterKey::Activate)),
        Some((Some(1), TextEdit::Insert("\n".into())))
    );
    assert_eq!(c.held_key(), None);
    // A paste's line breaks are LF, a TAB one space, its other controls
    // removed (TA-11).
    assert_eq!(
        edit(c.handle(&doc, insert("x\r\ny\rz\u{2029}\u{7}w\t"))),
        Some((Some(1), TextEdit::Insert("x\ny\nz\nw ".into())))
    );
    for (key, expected) in [
        (RasterKey::Left, TextEdit::Caret(CaretMove::Left)),
        (RasterKey::Right, TextEdit::Caret(CaretMove::Right)),
        (RasterKey::ZoomOut, TextEdit::Backspace),
        (RasterKey::Edit(TextEdit::Delete), TextEdit::Delete),
        // Primary+Home and Primary+End: the value's start and end.
        (
            RasterKey::Edit(TextEdit::Caret(CaretMove::Home)),
            TextEdit::Caret(CaretMove::Home),
        ),
    ] {
        assert_eq!(edit(c.handle(&doc, key)), Some((Some(1), expected)));
    }
    // The keys of stage 2 give nothing (TA-60): Shift with a caret key,
    // select all, undo and redo, and Primary with A, Z, Y and X.
    for key in [
        RasterKey::Edit(TextEdit::Undo),
        RasterKey::Edit(TextEdit::Redo),
        RasterKey::Edit(TextEdit::Caret(CaretMove::ExtendLeft)),
        RasterKey::Edit(TextEdit::Caret(CaretMove::ExtendTo(0))),
        RasterKey::Edit(TextEdit::Caret(CaretMove::SelectAll)),
        RasterKey::Shortcut(Shortcut::new(ShortcutKey::Letter('a')).with_primary()),
        RasterKey::Shortcut(Shortcut::new(ShortcutKey::Letter('z')).with_primary()),
        RasterKey::Shortcut(Shortcut::new(ShortcutKey::Letter('y')).with_primary()),
        RasterKey::Shortcut(Shortcut::new(ShortcutKey::Letter('x')).with_primary()),
    ] {
        assert_eq!(c.handle(&doc, key), Ok(RasterOutcome::Continue));
    }
    // Tab leaves the area, so that the keyboard is never trapped; Enter is
    // then the screen's again; Shift+Tab comes back.
    assert_eq!(
        c.handle(&doc, RasterKey::NextZone),
        Ok(RasterOutcome::Continue)
    );
    assert_eq!(c.focused_area(), None);
    assert_eq!(c.focus(), Some(Target::Row(0)));
    c.handle(&doc, RasterKey::PreviousZone).unwrap();
    assert_eq!(c.focused_area(), Some("body"));
    assert_eq!(c.handle(&doc, RasterKey::Cancel), Ok(RasterOutcome::Cancel));
    assert_eq!(
        c.handle(&doc, RasterKey::Interrupt),
        Ok(RasterOutcome::Interrupt)
    );
}

#[test]
fn a_paste_is_normalised_and_split_at_clusters() {
    let keys = paste_keys("a\r\nb\u{85}c\u{7}");
    assert_eq!(keys, vec![insert("a\nb\nc")]);
    assert!(paste_keys("\u{7}").is_empty());
    // A TAB becomes one space (the owner, 2026-12-31), in the paste and in
    // the area's insert alike.
    assert_eq!(paste_keys("name\tsize"), vec![insert("name size")]);
    let doc = reply(1, "", 0);
    let mut c = RasterController::new(&doc);
    assert_eq!(
        edit(c.handle(&doc, insert("name\tsize"))),
        Some((Some(1), TextEdit::Insert("name size".into())))
    );
    let long = format!(
        "{}e\u{301}",
        "x".repeat(manyui_core::MAX_AREA_INSERT_BYTES - 1)
    );
    let keys = paste_keys(&long);
    // "e" and its accent stay together, in the second insert.
    assert_eq!(keys.len(), 2);
    assert_eq!(keys[1], insert("e\u{301}"));
    // Into the area, each is one insert, in order.
    let doc = reply(1, "", 0);
    let mut c = RasterController::new(&doc);
    for key in keys {
        assert!(edit(c.handle(&doc, key)).is_some());
    }
}

#[test]
fn values_wrap_at_the_box_width_and_the_caret_moves_by_rows_drawn() {
    let mut renderer = renderer();
    let value = format!("{LONG}\nshort");
    let doc = reply(1, &value, 0);
    let mut c = RasterController::new(&doc);
    drawn(&mut renderer, &mut c, &doc);
    let mut gate = ControllerGate::new(doc).unwrap();
    present(&mut renderer, &mut gate);
    let drawn_rows = rows(&renderer);
    // The paragraph wraps, at spaces: each row after the first starts a
    // word, and the second line starts a row of its own.
    assert!(drawn_rows.len() >= 4, "{}", drawn_rows.len());
    let starts: Vec<u32> = drawn_rows.iter().map(|row| row.carets[0].0).collect();
    let chars: Vec<char> = value.chars().collect();
    for &start in &starts[1..] {
        assert!(
            chars[start as usize - 1] == ' ' || chars[start as usize - 1] == '\n',
            "{start}"
        );
    }
    let line_two = LONG.chars().count() as u32 + 1;
    assert!(starts.contains(&line_two));
    // Rows lie under each other, a row of text apart.
    let (line, _) = line_and_unit();
    assert_eq!(drawn_rows[1].top - drawn_rows[0].top, line);
    // Each key from a frame of its own revision, nothing in flight.
    let mut renderer_two = renderer;
    let mut key = |caret: u32, key: RasterKey| {
        let doc = reply(1, &value, caret);
        let mut c = RasterController::new(&doc);
        drawn(&mut renderer_two, &mut c, &doc);
        edit(c.handle(&doc, key))
    };
    // From the start: Down to the second row's start, bound to the
    // revision drawn; End to the end of the row, before its last space;
    // Home and Up move nothing.
    assert_eq!(key(0, RasterKey::Next), to(1, starts[1]));
    assert_eq!(key(0, RasterKey::Bottom), to(1, starts[1] - 1));
    assert_eq!(key(0, RasterKey::Top), None);
    assert_eq!(key(0, RasterKey::Previous), None);
    // On the second row: Up to the first, Down to the third, Home to its
    // start; Page Down by the area's height, to the last row; on the last
    // row, Down to the value's end.
    assert_eq!(key(starts[1], RasterKey::Previous), to(1, 0));
    assert_eq!(key(starts[1], RasterKey::Next), to(1, starts[2]));
    assert_eq!(key(starts[1] + 2, RasterKey::Top), to(1, starts[1]));
    let last = *starts.last().unwrap();
    assert_eq!(key(starts[1], RasterKey::PageDown), to(1, last));
    assert_eq!(key(last, RasterKey::PageUp), to(1, 0));
    let total = value.chars().count() as u32;
    assert_eq!(key(last, RasterKey::Next), to(1, total));
    // Through the gate, on the frame presented.
    assert_eq!(edit(gate.handle(RasterKey::Next)), to(1, starts[1]));
}

#[test]
fn up_and_down_keep_their_column_one_after_the_other() {
    let mut renderer = renderer();
    let value = "abcdefghijkl\nab\nabcdefghijkl";
    let doc = reply(1, value, 10);
    let mut c = RasterController::new(&doc);
    drawn(&mut renderer, &mut c, &doc);
    // Down from column 10 to a shorter line: its end.
    assert_eq!(edit(c.handle(&doc, RasterKey::Next)), to(1, 15));
    // The answer, drawn: Down again comes back to column 10.
    let second = reply(2, value, 15);
    drawn(&mut renderer, &mut c, &second);
    assert_eq!(c.release(&second), Ok(RasterOutcome::Continue));
    assert_eq!(edit(c.handle(&second, RasterKey::Next)), to(2, 26));
    // Another key between them forgets the column.
    let mut c = RasterController::new(&doc);
    drawn(&mut renderer, &mut c, &doc);
    assert!(edit(c.handle(&doc, RasterKey::Next)).is_some());
    drawn(&mut renderer, &mut c, &second);
    assert!(edit(c.handle(&second, RasterKey::Left)).is_some());
    let third = reply(3, value, 14);
    drawn(&mut renderer, &mut c, &third);
    assert_eq!(edit(c.handle(&third, RasterKey::Next)), to(3, 17));
}

#[test]
fn a_press_puts_the_caret_on_the_row_under_the_pointer() {
    let mut renderer = renderer();
    let mut gate = ControllerGate::new(reply(1, LONG, 0)).unwrap();
    present(&mut renderer, &mut gate);
    let drawn_rows = rows(&renderer);
    let targets = renderer.targets().clone();
    let second = &drawn_rows[1];
    let (start, x) = second.carets[0];
    let y = (second.top + second.bottom) as u32 / 2;
    let hit = targets.hit(x as u32 + 1, y);
    assert_eq!(
        hit,
        Some(Target::Entry {
            entry: 0,
            caret: start
        })
    );
    // The end of the third row, past its text.
    let third = &drawn_rows[2];
    let (end, end_x) = *third.carets.last().unwrap();
    let hit = targets.hit(end_x as u32 + 1, (third.top + 2) as u32);
    assert_eq!(
        hit,
        Some(Target::Entry {
            entry: 0,
            caret: end
        })
    );
    // A press sets the caret only (TA-60), bound to the revision drawn.
    let mut clicks = Clicks::new();
    let key = clicks
        .press(
            Some(Target::Entry {
                entry: 0,
                caret: start,
            }),
            0,
        )
        .unwrap();
    assert_eq!(edit(gate.handle(key)), to(1, start));
}

#[test]
fn the_area_scrolls_to_keep_the_caret_in_view() {
    let mut renderer = renderer();
    let value: String = (0..60)
        .map(|line| format!("line {line}"))
        .collect::<Vec<_>>()
        .join("\n");
    let end = value.chars().count() as u32;
    let mut gate = ControllerGate::new(reply(1, &value, end)).unwrap();
    present(&mut renderer, &mut gate);
    let shown = rows(&renderer);
    // Fewer rows than the value's: the last ones, the caret's in view.
    assert!(shown.len() < 60);
    assert!(shown.len() > 3);
    assert_eq!(shown.last().unwrap().carets.last().unwrap().0, end);
    let first = shown[0].carets[0].0;
    assert!(first > 0);
    // The caret moved up within the view: the scroll is kept (TA-62).
    let middle = shown[shown.len() / 2].carets[0].0;
    gate.replace_document(reply(2, &value, middle));
    present(&mut renderer, &mut gate);
    assert_eq!(rows(&renderer)[0].carets[0].0, first);
    // To the start: scrolled back to the top.
    gate.replace_document(reply(3, &value, 0));
    present(&mut renderer, &mut gate);
    assert_eq!(rows(&renderer)[0].carets[0].0, 0);
    // One row of margin past the caret's on the way down.
    let row_two = rows(&renderer)[shown.len() - 2].carets[0].0;
    gate.replace_document(reply(4, &value, row_two));
    present(&mut renderer, &mut gate);
    assert_eq!(rows(&renderer)[0].carets[0].0, 0);
    let row_last = rows(&renderer)[shown.len() - 1].carets[0].0;
    gate.replace_document(reply(5, &value, row_last));
    present(&mut renderer, &mut gate);
    assert_eq!(row_start(&renderer, 0), "line 0\n".len() as u32);
}

#[test]
fn two_areas_share_the_height_left_in_whole_rows() {
    let (line, unit) = line_and_unit();
    let mut renderer = renderer();
    let two = group(vec![area("to", "", 0, 1000), area("body", "", 0, 1000)]);
    let gate_doc = two.clone();
    let mut gate = ControllerGate::new(gate_doc).unwrap();
    present(&mut renderer, &mut gate);
    let targets = renderer.targets().clone();
    let first = targets.rect(Target::Entry { entry: 0, caret: 0 }).unwrap();
    let second = targets.rect(Target::Entry { entry: 1, caret: 0 }).unwrap();
    let rows_of = |height: u32| (height as i32 - unit) / line;
    let (a, b) = (rows_of(first.height), rows_of(second.height));
    // Equal shares, the odd row to the first, far more than the minimum.
    assert!(a == b || a == b + 1, "{a} {b}");
    assert!(b > 10);
    // The page is filled to less than one row (and its spacing).
    let bottom = (second.y + second.height) as i32;
    assert!(768 - bottom < line + 4 * unit, "{bottom}");
    // An area capped by `max_lines` keeps its cap, the other takes the
    // rest.
    let capped = group(vec![area("to", "", 0, 4), area("body", "", 0, 1000)]);
    let mut gate = ControllerGate::new(capped).unwrap();
    present(&mut renderer, &mut gate);
    let targets = renderer.targets().clone();
    let first = targets.rect(Target::Entry { entry: 0, caret: 0 }).unwrap();
    let second = targets.rect(Target::Entry { entry: 1, caret: 0 }).unwrap();
    assert_eq!(rows_of(first.height), 4);
    assert_eq!(rows_of(second.height), a + b - 4);
    // Under `max_lines` of 2, two rows; with more content than the page
    // holds, three rows and the page scrolls.
    let small = group(vec![area("to", "", 0, 2)]);
    let mut gate = ControllerGate::new(small).unwrap();
    present(&mut renderer, &mut gate);
    let rect = renderer
        .targets()
        .rect(Target::Entry { entry: 0, caret: 0 })
        .unwrap();
    assert_eq!(rows_of(rect.height), 2);
    let mut crowded: Vec<Widget> = (0..40)
        .map(|index| Widget::Text {
            id: format!("t{index}"),
            text: "A paragraph before the area.".into(),
        })
        .collect();
    crowded.push(area("body", "", 0, 1000));
    let crowded = group(crowded);
    let mut c = RasterController::new(&crowded);
    let (plan, page) = renderer
        .lay_out(&mut c, &Labels::english(), &crowded, &[])
        .unwrap();
    assert!(page.max_offset > 0);
    assert_eq!(plan.areas[0].height, 3);
}

#[test]
fn a_full_view_document_draws_every_row_or_is_refused() {
    let (line, unit) = line_and_unit();
    let mut renderer = renderer();
    // Twelve lines, `max_lines` 12: whole, never scrolled, more than the
    // three rows of the minimum; the caret at the end shows the start.
    let value: String = (0..12)
        .map(|line| format!("line {line}"))
        .collect::<Vec<_>>()
        .join("\n");
    let end = value.chars().count() as u32;
    let marked = |value: &str, caret: u32, lines: u32| {
        group(vec![area("body", value, caret, lines), choice("send")])
            .with_ok()
            .with_requires_full_view()
            .unwrap()
    };
    let mut gate = ControllerGate::new(marked(&value, end, 12)).unwrap();
    present(&mut renderer, &mut gate);
    let shown = rows(&renderer);
    assert_eq!(shown.len(), 12);
    assert_eq!(shown[0].carets[0].0, 0);
    let rect = renderer
        .targets()
        .rect(Target::Entry { entry: 0, caret: 0 })
        .unwrap();
    assert!((rect.height as i32 - unit) / line >= 12);
    // Two hundred lines cannot be seen whole: refused before any pixel
    // changes.
    let long: String = (0..200)
        .map(|line| format!("line {line}"))
        .collect::<Vec<_>>()
        .join("\n");
    let before = renderer.pixels().to_vec();
    let mut gate = ControllerGate::new(marked(&long, 0, 200)).unwrap();
    assert_eq!(
        renderer.draw(&mut gate, &Labels::english()),
        Err(DrawError::TooSmall)
    );
    assert_eq!(renderer.pixels(), &before[..]);
    // The same without the mark scrolls inside the area.
    let plain = group(vec![area("body", &long, 0, 200), choice("send")]).with_ok();
    let mut gate = ControllerGate::new(plain).unwrap();
    present(&mut renderer, &mut gate);
    assert!(rows(&renderer).len() < 200);
}

#[test]
fn marks_are_refused_and_a_selection_is_refused_by_the_core() {
    let mut renderer = renderer();
    let mut marked = area("body", "Helo", 0, 10);
    if let Widget::TextArea { marks, .. } = &mut marked {
        marks.push(manyui_core::TextMark {
            start: 0,
            end: 4,
            kind: manyui_core::MarkKind::Spelling,
            note: None,
        });
    }
    let before = renderer.pixels().to_vec();
    let mut gate = ControllerGate::new(group(vec![marked])).unwrap();
    assert_eq!(
        renderer.draw(&mut gate, &Labels::english()),
        Err(DrawError::Unsupported)
    );
    assert_eq!(renderer.pixels(), &before[..]);
    // An anchor other than the caret never reaches this renderer in stage
    // 1: the core refuses it (TA-59); the layout's own guard is tested
    // with the layout.
    let mut selected = area("body", "Hello", 0, 10);
    if let Widget::TextArea { anchor, .. } = &mut selected {
        *anchor = 3;
    }
    let root = Widget::Group {
        id: "root".into(),
        label: String::new(),
        children: vec![selected],
    };
    assert!(matches!(
        Document::new("reply".into(), "Reply".into(), root),
        Err(manyui_core::DocumentError::InvalidArea {
            problem: manyui_core::AreaProblem::Selection,
            ..
        })
    ));
}

#[test]
fn a_computed_move_is_held_behind_edits_and_dropped_by_a_focus_move() {
    let mut renderer = renderer();
    let first = reply(1, LONG, 0);
    let mut c = RasterController::new(&first);
    drawn(&mut renderer, &mut c, &first);
    assert!(edit(c.handle(&first, insert("x"))).is_some());
    // Down waits for the answer: it is computed from the frame that shows
    // it (TA-21).
    assert_eq!(
        c.handle(&first, RasterKey::Next),
        Ok(RasterOutcome::Continue)
    );
    assert_eq!(c.held_key(), Some(&RasterKey::Next));
    // Enter is a line break: an edit, never held, and it drops the key
    // held before it, in key order.
    assert_eq!(
        edit(c.handle(&first, RasterKey::Activate)),
        Some((Some(1), TextEdit::Insert("\n".into())))
    );
    assert_eq!(c.held_key(), None);
    assert_eq!(
        c.handle(&first, RasterKey::Bottom),
        Ok(RasterOutcome::Continue)
    );
    assert_eq!(
        c.handle(&first, RasterKey::Next),
        Ok(RasterOutcome::Continue)
    );
    // The first answer: one edit still in flight, nothing released.
    let value = format!("x\n{LONG}");
    let second = reply(2, &format!("x{LONG}"), 1);
    drawn(&mut renderer, &mut c, &second);
    assert_eq!(c.release(&second), Ok(RasterOutcome::Continue));
    assert_eq!(c.held_key(), Some(&RasterKey::Next));
    // The last answer, drawn: Down from its own frame and revision.
    let third = reply(3, &value, 2);
    drawn(&mut renderer, &mut c, &third);
    let Some((Some(3), TextEdit::Caret(CaretMove::To(down)))) = edit(c.release(&third)) else {
        panic!("no caret move on the last answer");
    };
    assert!(down > 2);
    assert_eq!(c.held_key(), None);
    // A key held, then Tab: the focus moved, so it is dropped (MUI-048
    // §4), and the answer releases nothing.
    let mut c = RasterController::new(&first);
    drawn(&mut renderer, &mut c, &first);
    assert!(edit(c.handle(&first, insert("x"))).is_some());
    assert_eq!(
        c.handle(&first, RasterKey::Next),
        Ok(RasterOutcome::Continue)
    );
    assert_eq!(c.held_key(), Some(&RasterKey::Next));
    c.handle(&first, RasterKey::NextZone).unwrap();
    assert_eq!(c.held_key(), None);
    let second = reply(2, &format!("x{LONG}"), 1);
    drawn(&mut renderer, &mut c, &second);
    assert_eq!(c.release(&second), Ok(RasterOutcome::Continue));
    // Through the gate: Down held behind an edit, released on the answer.
    let mut gate = ControllerGate::new(reply(1, LONG, 0)).unwrap();
    present(&mut renderer, &mut gate);
    assert!(edit(gate.handle(insert("x"))).is_some());
    assert_eq!(gate.handle(RasterKey::Next), Ok(RasterOutcome::Continue));
    gate.replace_document(reply(2, &format!("x{LONG}"), 1));
    present(&mut renderer, &mut gate);
    assert!(matches!(
        edit(gate.handle(RasterKey::ReleaseHeld)),
        Some((Some(2), TextEdit::Caret(CaretMove::To(_))))
    ));
}

#[test]
fn a_computed_move_is_bound_to_the_revision_drawn() {
    let mut renderer = renderer();
    let first = reply(1, LONG, 0);
    let mut c = RasterController::new(&first);
    // Nothing drawn yet: Down, Home and End give nothing.
    for key in [RasterKey::Next, RasterKey::Top, RasterKey::Bottom] {
        assert_eq!(c.handle(&first, key), Ok(RasterOutcome::Continue));
    }
    drawn(&mut renderer, &mut c, &first);
    // A new revision not drawn yet: its layout is not known, so Down
    // gives nothing until a frame shows it; relative edits need none.
    let second = reply(2, LONG, 3);
    assert_eq!(
        c.handle(&second, RasterKey::Next),
        Ok(RasterOutcome::Continue)
    );
    assert_eq!(
        edit(c.handle(&second, RasterKey::Right)),
        Some((Some(2), TextEdit::Caret(CaretMove::Right)))
    );
    let third = reply(3, LONG, 3);
    drawn(&mut renderer, &mut c, &third);
    assert!(matches!(
        edit(c.handle(&third, RasterKey::Next)),
        Some((Some(3), TextEdit::Caret(CaretMove::To(_))))
    ));
    // Drawn at another width, the move is the new layout's.
    let mut wide = GraphicalRenderer::new(
        Fonts::noto_sans().unwrap(),
        Style::light(),
        MissingGlyphs::Replace,
        800,
        600,
        None,
    )
    .unwrap();
    let (mut a, mut b) = (RasterController::new(&first), RasterController::new(&first));
    drawn(&mut renderer, &mut a, &first);
    drawn(&mut wide, &mut b, &first);
    let down = |c: &mut RasterController| edit(c.handle(&first, RasterKey::Next));
    assert_ne!(down(&mut a), down(&mut b));
}

#[test]
fn a_right_to_left_line_keeps_its_direction_on_every_row() {
    let mut engine = TextEngine::new(Fonts::noto_sans().unwrap());
    // Hebrew first, so the line is right to left; wrapped after its second
    // word, its second row starts with Latin letters, which must not make
    // that row left to right.
    let text = "אבג דהו abc זחט";
    let first_words = engine
        .wrap(Weight::Regular, 18, "אבג דהו", false, f32::INFINITY)
        .unwrap()
        .rows[0]
        .line
        .width;
    let last_words = engine
        .wrap(Weight::Regular, 18, "abc זחט", false, f32::INFINITY)
        .unwrap()
        .rows[0]
        .line
        .width;
    let wrapped = engine
        .wrap(
            Weight::Regular,
            18,
            text,
            false,
            first_words.max(last_words) + 1.0,
        )
        .unwrap();
    assert!(wrapped.rtl);
    assert_eq!(wrapped.rows.len(), 2);
    let second = &wrapped.rows[1];
    assert_eq!((second.start, second.end), (8, 15));
    let x = |at: u32| {
        second
            .carets
            .iter()
            .find(|(stop, _)| *stop == at)
            .map(|(_, x)| *x)
            .unwrap()
    };
    // "abc" stands right of "זחט", as in the line unwrapped: the row's
    // start is on its right.
    assert!(x(8) > x(12), "{second:?}");
    assert!(x(8) > x(15), "{second:?}");
    let whole = engine
        .wrap(Weight::Regular, 18, text, false, f32::INFINITY)
        .unwrap();
    let at =
        |row: &crate::text::Row, stop: u32| row.carets.iter().find(|(s, _)| *s == stop).unwrap().1;
    assert!(at(&whole.rows[0], 8) > at(&whole.rows[0], 12));
    // Drawn in a right-to-left document, the row ends at the box's right
    // edge; the line's own direction decides, the row's first letter not.
    let doc = group(vec![area("body", text, 0, 10)]).with_dir(manyui_core::Direction::Rtl);
    let mut renderer = renderer();
    let mut gate = ControllerGate::new(doc).unwrap();
    present(&mut renderer, &mut gate);
    let rect = renderer
        .targets()
        .rect(Target::Entry { entry: 0, caret: 0 })
        .unwrap();
    let start = rows(&renderer)[0].carets[0].1;
    let right = (rect.x + rect.width) as i32;
    assert!(right - start < 40, "{start} {right}");
}

#[test]
fn only_the_lines_that_changed_are_shaped_again() {
    use std::sync::Arc;
    let mut engine = TextEngine::new(Fonts::noto_sans().unwrap());
    let lines: Vec<String> = (0..50).map(|line| format!("line {line} {LONG}")).collect();
    let before: Arc<str> = Arc::from(lines.join("\n"));
    let first = engine
        .area("body", (Weight::Regular, 18), &before, false, 400.0)
        .unwrap();
    // One character typed in line 20: every other line is the one kept.
    let mut edited = lines.clone();
    edited[20].insert(3, 'x');
    let after: Arc<str> = Arc::from(edited.join("\n"));
    let second = engine
        .area("body", (Weight::Regular, 18), &after, false, 400.0)
        .unwrap();
    assert_eq!(second.lines.len(), 50);
    for (index, (old, new)) in first.lines.iter().zip(&second.lines).enumerate() {
        assert_eq!(Arc::ptr_eq(&old.1, &new.1), index != 20, "{index}");
    }
    // A line break typed in line 10: the lines after it are kept, moved.
    let mut split = edited.clone();
    split.insert(11, "tail".into());
    split[10].truncate(4);
    let third: Arc<str> = Arc::from(split.join("\n"));
    let laid = engine
        .area("body", (Weight::Regular, 18), &third, false, 400.0)
        .unwrap();
    assert_eq!(laid.lines.len(), 51);
    assert!(Arc::ptr_eq(&laid.lines[30].1, &second.lines[29].1));
    assert!(Arc::ptr_eq(&laid.lines[9].1, &second.lines[9].1));
    // The scalar starts follow the value.
    let start = third
        .split('\n')
        .take(30)
        .map(|line| line.chars().count() as u32 + 1)
        .sum::<u32>();
    assert_eq!(laid.lines[30].0, start);
}

#[test]
fn the_accessibility_node_is_a_multiline_text_input() {
    let mut renderer = renderer();
    let mut body = area("body", "Hello,\nthanks.", 7, 100);
    if let Widget::TextArea { error, .. } = &mut body {
        *error = Some("Too long".into());
    }
    let doc = group(vec![body, choice("send")]).with_revision(1);
    let mut gate = ControllerGate::new(doc).unwrap();
    present(&mut renderer, &mut gate);
    let tree = renderer.accessibility();
    let node = tree.get("widget:body").unwrap();
    assert_eq!(node.role, Role::MultilineTextInput);
    assert_eq!(node.name, "Message");
    assert_eq!(node.value.as_deref(), Some("Hello,\nthanks."));
    assert_eq!(node.description.as_deref(), Some("Too long"));
    assert_eq!(node.caret, Some(7));
    assert!(node.focused);
    assert!(node.actions.focus && node.actions.click);
    assert_eq!(node.target, Some(Target::Entry { entry: 0, caret: 7 }));
    assert_eq!(
        tree.focus().map(|node| node.key.as_str()),
        Some("widget:body")
    );
}

#[test]
fn a_long_logical_line_is_wrapped_in_far_less_than_quadratic_steps() {
    // One logical line of 8,000 and of 32,000 characters: the search for
    // each group's next cluster counts its comparisons. Linear is a ratio
    // of 4, n log n about 4.6, quadratic 16; steps are counted, not
    // timed, so the test does not depend on the machine's load.
    let mut engine = TextEngine::new(Fonts::noto_sans().unwrap());
    let mut steps = |length: usize| {
        let text: String = "abcd ".chars().cycle().take(length).collect();
        let before = crate::text::search_steps();
        let wrapped = engine
            .wrap(Weight::Regular, 18, &text, false, 600.0)
            .unwrap();
        assert!(wrapped.rows.len() > 1);
        crate::text::search_steps() - before
    };
    let short = steps(8_000);
    let long = steps(32_000);
    assert!(short > 0);
    // At most two comparisons per bit of the index, for each group.
    assert!(long <= 32_000 * 2 * 16, "{long}");
    assert!(long < 8 * short, "{short} {long}");
}

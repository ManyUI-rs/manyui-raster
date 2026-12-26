// SPDX-FileCopyrightText: 2026 ManyUI-rs contributors
// SPDX-License-Identifier: MIT

//! A right-to-left document laid out mirrored (MUI-057, UT-20): text
//! blocks, choice rows, fields, trees, tables, the buttons and the scroll
//! bar, with the pointer's targets and the accessibility bounds where they
//! are drawn; instruments physical, a text entry's value on the side of
//! its own direction, and the full stop of an Arabic sentence on its left.

use super::*;
use manyui_core::{Align, Choice, Column, FieldValue, ItemAction, TableRow, TreeRow};

const WIDTH: u32 = 1024;
const HEIGHT: u32 = 768;

fn renderer() -> GraphicalRenderer {
    GraphicalRenderer::new(
        Fonts::noto_sans().unwrap(),
        Style::light(),
        MissingGlyphs::Replace,
        WIDTH,
        HEIGHT,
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

/// The plan a draw of `document` lays out.
fn plan_of(renderer: &mut GraphicalRenderer, document: Document) -> layout::Plan {
    let mut gate = ControllerGate::new(document).unwrap();
    let mut plan = None;
    let _ = gate
        .draw(|draft| -> Result<(RasterPage, ()), DrawError> {
            let document = draft.document();
            let (laid, page) =
                renderer.lay_out(draft.controller(), &Labels::english(), document, &[])?;
            plan = Some(laid);
            Ok((page, ()))
        })
        .unwrap();
    plan.unwrap()
}

/// `document` right to left when `rtl`.
fn directed(document: Document, rtl: bool) -> Document {
    if rtl {
        document.with_dir(manyui_core::Direction::Rtl)
    } else {
        document
    }
}

fn choice(id: &str, label: &str) -> Widget {
    Widget::Choice(Choice {
        id: id.into(),
        label: label.into(),
        enabled: true,
    })
}

fn page(title: &str, children: Vec<Widget>) -> Document {
    Document::new(
        "page".into(),
        title.into(),
        Widget::Group {
            id: "main".into(),
            label: String::new(),
            children,
        },
    )
    .unwrap()
}

/// The playground's right-to-left example (`gallery/right-to-left.toml`):
/// an Arabic settings screen, two choices, and two fields whose values are
/// left to right, with OK and Back; right to left when `rtl`.
fn settings(rtl: bool) -> Document {
    let field = |id: &str, label: &str, value: &str| Widget::Field {
        id: id.into(),
        label: label.into(),
        value: FieldValue::Known(value.into()),
    };
    let document = Document::new(
        "language".into(),
        "الإعدادات".into(),
        Widget::Group {
            id: "main".into(),
            label: String::new(),
            children: vec![
                Widget::Text {
                    id: "intro".into(),
                    text: "اختر لغة الواجهة.".into(),
                },
                choice("arabic", "العربية"),
                choice("english", "English"),
                field("version", "الإصدار", "1.2.0"),
                field("device", "اسم الجهاز", "node-a"),
            ],
        },
    )
    .unwrap()
    .with_lang("ar")
    .unwrap()
    .with_ok()
    .with_back();
    directed(document, rtl)
}

/// Each text of `ops`, in order: its left x, its baseline and its width,
/// rounded up as the layout rounds it.
fn texts(ops: &[Op]) -> Vec<(i32, i32, i32)> {
    ops.iter()
        .filter_map(|op| match op {
            Op::Text {
                x, baseline, line, ..
            } => Some((*x, *baseline, line.width.ceil() as i32)),
            _ => None,
        })
        .collect()
}

/// Each rectangle, rounded rectangle, mark and strokes' area of `ops`, in
/// order: x, y, width and height.
fn shapes(ops: &[Op]) -> Vec<(i32, i32, i32, i32)> {
    ops.iter()
        .filter_map(|op| match op {
            Op::Rect { x, y, w, h, .. }
            | Op::RoundRect { x, y, w, h, .. }
            | Op::Strokes { x, y, w, h, .. } => Some((*x, *y, *w, *h)),
            Op::Mark { x, y, size, .. } => Some((*x, *y, *size, *size)),
            _ => None,
        })
        .collect()
}

fn round_rects(ops: &[Op]) -> Vec<(i32, i32, i32, i32)> {
    ops.iter()
        .filter_map(|op| match op {
            Op::RoundRect { x, y, w, h, .. } => Some((*x, *y, *w, *h)),
            _ => None,
        })
        .collect()
}

/// The radio marks of `ops`, in order: x and size.
fn radios(ops: &[Op]) -> Vec<(i32, i32)> {
    ops.iter()
        .filter_map(|op| match op {
            Op::Mark {
                kind: MarkKind::Ring | MarkKind::RingDot,
                x,
                size,
                ..
            } => Some((*x, *size)),
            _ => None,
        })
        .collect()
}

fn target_rect(plan: &layout::Plan, target: Target) -> (i32, i32, i32, i32) {
    plan.targets
        .iter()
        .find(|placed| placed.target == target)
        .map(|placed| placed.rect)
        .unwrap_or_else(|| panic!("no target {target:?}"))
}

fn centre(rect: PixelRect) -> (u32, u32) {
    (rect.x + rect.width / 2, rect.y + rect.height / 2)
}

#[test]
fn a_left_to_right_document_is_not_mirrored() {
    let mut renderer = renderer();
    assert!(!plan_of(&mut renderer, settings(false)).mirrored);
    assert!(plan_of(&mut renderer, settings(true)).mirrored);
}

#[test]
fn right_to_left_text_blocks_and_hints_end_at_the_column_right_edge() {
    let mut renderer = renderer();
    let hints = Widget::Text {
        id: "hints".into(),
        text: "Enter : تأكيد  Esc : رجوع".into(),
    };
    let with_hints = |rtl| settings(rtl).with_footer(vec![hints.clone()]).unwrap();
    let rtl = plan_of(&mut renderer, with_hints(true));
    let (column_x, column_w) = rtl.column;
    let right = column_x + column_w;
    // The title and the introduction.
    for (x, _, width) in &texts(&rtl.content)[..2] {
        assert_eq!(x + width, right);
    }
    // The hints: the lowest text of the fixed parts, under the buttons.
    let lowest = |plan: &layout::Plan| {
        texts(&plan.fixed)
            .into_iter()
            .max_by_key(|(_, baseline, _)| *baseline)
            .unwrap()
    };
    let (x, _, width) = lowest(&rtl);
    assert_eq!(x + width, right);
    // Left to right, they start at the column's left edge, as before.
    let ltr = plan_of(&mut renderer, with_hints(false));
    for (x, _, _) in &texts(&ltr.content)[..2] {
        assert_eq!(*x, column_x);
    }
    assert_eq!(lowest(&ltr).0, column_x);
}

#[test]
fn a_right_to_left_field_has_its_label_right_of_its_value() {
    let mut renderer = renderer();
    let unit = renderer.look.metrics.unit;
    let rtl = plan_of(&mut renderer, settings(true));
    let (column_x, column_w) = rtl.column;
    let right = column_x + column_w;
    let label_column = column_w * 2 / 5;
    // The last four texts: each field's label, then its value.
    let drawn = texts(&rtl.content);
    let fields = &drawn[drawn.len() - 4..];
    for pair in fields.chunks(2) {
        let (label, value) = (pair[0], pair[1]);
        assert_eq!(label.1, value.1);
        assert!(label.0 > value.0, "{pair:?}");
        // The label ends at the column's right edge; the value, left to
        // right inside, ends at the start of its column: its right edge.
        assert_eq!(label.0 + label.2, right);
        assert_eq!(value.0 + value.2, right - label_column - unit);
    }
    // Left to right, as before.
    let ltr = plan_of(&mut renderer, settings(false));
    let drawn = texts(&ltr.content);
    for pair in drawn[drawn.len() - 4..].chunks(2) {
        assert_eq!(pair[0].0, column_x);
        assert_eq!(pair[1].0, column_x + label_column + unit);
    }
}

#[test]
fn a_right_to_left_choice_row_has_its_radio_mark_on_the_right() {
    let mut renderer = renderer();
    let unit = renderer.look.metrics.unit;
    let rtl = plan_of(&mut renderer, settings(true));
    let right = rtl.column.0 + rtl.column.1;
    let marks = radios(&rtl.content);
    assert_eq!(marks.len(), 2);
    // The rows' labels come after the title and the introduction.
    let drawn = texts(&rtl.content);
    for ((mark_x, size), (text_x, _, text_w)) in marks.iter().zip(&drawn[2..4]) {
        assert_eq!(mark_x + size, right - unit);
        assert_eq!(text_x + text_w, mark_x - unit);
    }
    // Left to right, the mark is on the left, as before.
    let ltr = plan_of(&mut renderer, settings(false));
    for (mark_x, _) in radios(&ltr.content) {
        assert_eq!(mark_x, ltr.column.0 + unit);
    }
    // The highlight and the focus ring are the same boxes.
    assert_eq!(round_rects(&rtl.content), round_rects(&ltr.content));
    assert_eq!(
        target_rect(&rtl, Target::Row(1)),
        target_rect(&ltr, Target::Row(1))
    );
}

#[test]
fn right_to_left_buttons_put_ok_first_on_the_left() {
    let mut renderer = renderer();
    let ltr = plan_of(&mut renderer, settings(false));
    let rtl = plan_of(&mut renderer, settings(true));
    let axis = 2 * rtl.column.0 + rtl.column.1;
    let ok = target_rect(&rtl, Target::Ok);
    let back = target_rect(&rtl, Target::Back);
    // OK, the primary action, on the left; Back on its right.
    assert!(ok.0 + ok.2 <= back.0 && ok.1 == back.1);
    // Each the mirror of its place left to right.
    for target in [Target::Ok, Target::Back] {
        let (x, y, w, h) = target_rect(&ltr, target);
        assert_eq!(target_rect(&rtl, target), (axis - x - w, y, w, h));
    }
    // Drawn targets in the same order: the rows, Back, OK.
    let order = |plan: &layout::Plan| -> Vec<Target> {
        plan.targets.iter().map(|placed| placed.target).collect()
    };
    assert_eq!(order(&rtl), order(&ltr));
    // The pointer finds them where they are drawn, and the accessibility
    // bounds say the same.
    shown(&mut renderer, settings(true));
    let targets = renderer.targets().clone();
    let ok_rect = targets.rect(Target::Ok).unwrap();
    let (x, y) = centre(ok_rect);
    assert_eq!(targets.hit(x, y), Some(Target::Ok));
    let (lx, ly, lw, lh) = target_rect(&ltr, Target::Ok);
    assert_eq!(
        targets.hit((lx + lw / 2) as u32, (ly + lh / 2) as u32),
        None
    );
    let tree = renderer.accessibility();
    let bounds = |key: &str| tree.get(key).and_then(|node| node.bounds).unwrap();
    let (ok, back) = (bounds("manyui.ok"), bounds("manyui.back"));
    assert!(ok.x + ok.width <= back.x);
    assert_eq!(ok.x, ok_rect.x as i32);
}

#[test]
fn a_click_on_ok_at_its_mirrored_place_acts() {
    let mut renderer = renderer();
    let mut gate = shown(&mut renderer, settings(true));
    let targets = renderer.targets().clone();
    let mut clicks = Clicks::new();
    let (x, y) = centre(targets.rect(Target::Ok).unwrap());
    let key = clicks.press(targets.hit(x, y), 0).unwrap();
    assert_eq!(gate.handle(key), Ok(RasterOutcome::Continue));
    present(&mut renderer, &mut gate);
    let release = clicks.release(targets.hit(x, y), 80).unwrap();
    assert!(matches!(
        gate.handle(release),
        Ok(RasterOutcome::Select(select)) if select.choice_id == "arabic"
    ));
}

#[test]
fn the_scroll_bar_is_on_the_left_in_a_right_to_left_document() {
    let long = |rtl| {
        let rows = (0..40)
            .map(|n| choice(&format!("c{n}"), &format!("خيار {n}")))
            .collect();
        directed(page("قائمة طويلة", rows), rtl)
    };
    let background = Scheme::light().background.value();
    for rtl in [true, false] {
        let mut renderer = renderer();
        let unit = renderer.look.metrics.unit;
        let plan = plan_of(&mut renderer, long(rtl));
        shown(&mut renderer, long(rtl));
        let (column_x, column_w) = plan.column;
        let left = (column_x - unit - unit / 2).max(unit - unit / 2);
        let right = (column_x + column_w + unit).min(WIDTH as i32 - unit);
        // In the thumb, at the top: the content opens at offset 0.
        let y = plan.area.0 + unit + unit / 2;
        let pixel = |x: i32| renderer.pixels()[(y * WIDTH as i32 + x + unit / 4) as usize];
        assert_eq!(pixel(left) != background, rtl);
        assert_eq!(pixel(right) != background, !rtl);
    }
}

fn tree_row(id: &str, depth: usize, expandable: bool, expanded: bool) -> TreeRow {
    TreeRow {
        id: id.into(),
        depth,
        expandable,
        expanded,
        cells: vec![
            id.rsplit('/').next().unwrap_or(id).to_owned(),
            "4 KB".into(),
        ],
    }
}

/// A tree whose `/home/pics` row (index 3) is collapsed.
fn tree(rtl: bool) -> Document {
    let tree = Widget::Tree {
        id: "tree".into(),
        columns: vec![
            Column {
                header: "الاسم".into(),
                align: Align::Start,
            },
            Column {
                header: "الحجم".into(),
                align: Align::End,
            },
        ],
        rows: vec![
            tree_row("/home", 0, true, true),
            tree_row("/home/docs", 1, true, true),
            tree_row("/home/docs/a.txt", 2, false, false),
            tree_row("/home/pics", 1, true, false),
            tree_row("/home/notes.txt", 1, false, false),
        ],
        window: None,
        ancestors: Vec::new(),
        focused: None,
    };
    directed(page("شجرة الملفات", vec![tree]), rtl)
}

#[test]
fn a_right_to_left_tree_indents_leftwards_and_points_collapsed_rows_left() {
    let mut renderer = renderer();
    let rtl = plan_of(&mut renderer, tree(true));
    let ltr = plan_of(&mut renderer, tree(false));
    let triangles = |plan: &layout::Plan, direction: Direction| {
        let wanted = MarkKind::Triangle(direction);
        plan.content
            .iter()
            .filter(|op| matches!(op, Op::Mark { kind, .. } if *kind == wanted))
            .count()
    };
    assert_eq!(triangles(&ltr, Direction::Right), 1);
    assert_eq!(triangles(&rtl, Direction::Right), 0);
    assert_eq!(triangles(&rtl, Direction::Left), 1);
    assert_eq!(triangles(&rtl, Direction::Down), 2);
    // Each row's name ends further left the deeper it is: the names are
    // the texts after the two headers, one row's name then its size.
    let right = rtl.column.0 + rtl.column.1;
    let drawn = texts(&rtl.content);
    let ends: Vec<i32> = drawn[3..]
        .chunks(2)
        .map(|row| row[0].0 + row[0].2)
        .collect();
    assert_eq!(ends.len(), 5);
    assert!(ends[0] > ends[1] && ends[1] > ends[2] && ends[3] == ends[1]);
    assert!(ends[0] < right);
}

#[test]
fn a_click_on_a_mirrored_expander_toggles_its_row() {
    let mut renderer = renderer();
    let mut gate = shown(&mut renderer, tree(true));
    let targets = renderer.targets().clone();
    let expander = Target::Expander {
        collection: 0,
        index: 3,
    };
    let pics = Target::Item {
        collection: 0,
        index: 3,
    };
    let row = targets.rect(pics).unwrap();
    let button = targets.rect(expander).unwrap();
    // On the right half of its row.
    assert!(button.x > row.x + row.width / 2);
    let (x, y) = centre(button);
    assert_eq!(targets.hit(x, y), Some(expander));
    // Where the expander stands left to right is the row.
    let ltr = plan_of(&mut renderer, tree(false));
    let (lx, _, lw, _) = target_rect(&ltr, expander);
    assert_eq!(targets.hit((lx + lw / 2) as u32, y), Some(pics));
    let mut clicks = Clicks::new();
    let action = |outcome: Result<RasterOutcome, GateError>| match outcome {
        Ok(RasterOutcome::Intent(intent)) => Some(intent.action),
        _ => None,
    };
    let key = clicks.press(targets.hit(x, y), 0).unwrap();
    assert_eq!(
        action(gate.handle(key)),
        Some(ItemAction::Select("/home/pics".into()))
    );
    present(&mut renderer, &mut gate);
    let release = clicks.release(targets.hit(x, y), 80).unwrap();
    assert_eq!(
        action(gate.handle(release)),
        Some(ItemAction::Toggle("/home/pics".into()))
    );
}

#[test]
fn a_right_to_left_table_runs_its_columns_from_the_right() {
    let table = Widget::Table {
        id: "files".into(),
        columns: vec![
            Column {
                header: "الاسم".into(),
                align: Align::Start,
            },
            Column {
                header: "الحجم".into(),
                align: Align::End,
            },
        ],
        sort: None,
        rows: vec![TableRow {
            id: "a".into(),
            cells: vec!["تقرير.pdf".into(), "12 MB".into()],
        }],
        window: None,
        focused: None,
    };
    let mut renderer = renderer();
    let unit = renderer.look.metrics.unit;
    let rtl = plan_of(&mut renderer, directed(page("ملفات", vec![table]), true));
    let (column_x, column_w) = rtl.column;
    // The title, the two headers, then the row's two cells.
    let drawn = texts(&rtl.content);
    assert_eq!(drawn.len(), 5);
    for (start, end) in [(drawn[1], drawn[2]), (drawn[3], drawn[4])] {
        // The `start` column first, on the right, aligned right; the `end`
        // column on the left, aligned left.
        assert_eq!(start.0 + start.2, column_x + column_w - unit);
        assert_eq!(end.0, column_x + unit);
        assert!(start.0 > end.0);
    }
}

#[test]
fn instruments_stay_physical_and_their_name_follows_the_direction() {
    let slide = Widget::Instrument {
        id: "level".into(),
        kind: manyui_core::InstrumentKind::Fillslide,
        name: "مستوى الخزان".into(),
        text: "40 %".into(),
        display: None,
        ranges: Vec::new(),
        traits: vec![
            ("value".to_owned(), TraitValue::Number(40.0)),
            ("max".to_owned(), TraitValue::Number(100.0)),
        ],
    };
    let document = |rtl| directed(page("الخزان", vec![slide.clone()]), rtl);
    let mut renderer = renderer();
    let rtl = plan_of(&mut renderer, document(true));
    let ltr = plan_of(&mut renderer, document(false));
    assert!(rtl.fallbacks.is_empty());
    // The bar is drawn as left to right: it fills from the left.
    assert_eq!(shapes(&rtl.content), shapes(&ltr.content));
    // Its name, after the title, ends at the column's right edge.
    let (x, _, width) = texts(&rtl.content)[1];
    assert_eq!(x + width, rtl.column.0 + rtl.column.1);
}

fn entry_page(value: &str, rtl: bool) -> Document {
    let entry = Widget::TextEntry {
        id: "device".into(),
        label: "اسم الجهاز".into(),
        value: value.into(),
        caret: value.chars().count() as u32,
        max_length: 64,
        enabled: true,
        error: None,
    };
    directed(page("الجهاز", vec![entry]), rtl)
}

/// The box's padded room, `x0..x1`, and the left x and width of the value
/// drawn in it.
fn entry_value(plan: &layout::Plan) -> ((i32, i32), (i32, i32)) {
    plan.content
        .iter()
        .find_map(|op| match op {
            Op::ClipX { x0, x1, op } => match &**op {
                Op::Text { x, line, .. } => Some(((*x0, *x1), (*x, line.width.ceil() as i32))),
                _ => None,
            },
            _ => None,
        })
        .unwrap()
}

#[test]
fn a_text_entry_value_starts_on_the_side_of_its_own_direction() {
    let mut renderer = renderer();
    // Right to left in a right-to-left document: from the box's right.
    let ((_, x1), (x, width)) = entry_value(&plan_of(&mut renderer, entry_page("خادم", true)));
    assert_eq!(x + width, x1);
    // Left to right in a right-to-left document: from its left.
    let ((x0, _), (x, _)) = entry_value(&plan_of(&mut renderer, entry_page("node-a", true)));
    assert_eq!(x, x0);
    // In a left-to-right document, from the left, as before.
    let ((x0, _), (x, _)) = entry_value(&plan_of(&mut renderer, entry_page("خادم", false)));
    assert_eq!(x, x0);
    // A press at the box's right end puts the caret at the value's start,
    // at its left end at the value's end.
    let plan = plan_of(&mut renderer, entry_page("خادم", true));
    let ((_, x1), (left, _)) = entry_value(&plan);
    shown(&mut renderer, entry_page("خادم", true));
    let targets = renderer.targets().clone();
    let entry = targets
        .iter()
        .find(|(target, _)| matches!(target, Target::Entry { .. }))
        .map(|(_, rect)| rect)
        .unwrap();
    let y = entry.y + entry.height / 2;
    let at = |caret| Some(Target::Entry { entry: 0, caret });
    assert_eq!(targets.hit((x1 - 1) as u32, y), at(0));
    assert_eq!(targets.hit(left as u32, y), at(4));
}

#[test]
fn the_full_stop_of_an_arabic_sentence_is_drawn_on_its_left() {
    let mut engine = TextEngine::new(Fonts::noto_sans().unwrap());
    engine.set_base(manyui_core::Direction::Rtl);
    let mut drawn = |text: &str| -> Vec<u16> {
        let lines = engine
            .lines(Weight::Regular, 18, text, f32::INFINITY)
            .unwrap();
        let mut glyphs = lines[0].glyphs.clone();
        glyphs.sort_by(|a, b| a.x.total_cmp(&b.x));
        glyphs.iter().map(|glyph| glyph.id).collect()
    };
    let with = drawn("اختر لغة الواجهة.");
    let without = drawn("اختر لغة الواجهة");
    // The words as without it, the full stop first from the left.
    assert_eq!(with.len(), without.len() + 1);
    assert_eq!(&with[1..], &without[..]);
}

//! Trees, tables and tiles (MUI-024 to MUI-031, MUI-053): drawn whole or
//! refused, keys through the core's `ListFocus` and `TileFocus`, pointer
//! targets of the frame on screen, and activation only on a focus drawn
//! and in view.

use super::*;
use manyui_core::{
    Align, Choice, Column, ItemAction, ItemIntent, Shading, Sort, SortDirection, TableRow, Tile,
    Tone, TreeRow, Window,
};

const WIDTH: u32 = 1280;
const HEIGHT: u32 = 800;

fn column(header: &str, align: Align) -> Column {
    Column {
        header: header.into(),
        align,
    }
}

fn group(children: Vec<Widget>) -> Widget {
    Widget::Group {
        id: "root".into(),
        label: String::new(),
        children,
    }
}

fn done() -> Widget {
    Widget::Choice(Choice {
        id: "done".into(),
        label: "Terminé".into(),
        enabled: true,
    })
}

/// A table of `count` files held at `offset` of `total` (a window when
/// they differ), with a choice after it.
fn files(count: u64, offset: u64, total: u64, revision: u64, focused: Option<&str>) -> Document {
    let rows = (offset..offset + count)
        .map(|n| TableRow {
            id: format!("r{n}"),
            cells: vec![format!("fichier-{n}.txt"), format!("{} Ko", n * 3 + 1)],
        })
        .collect();
    let window = (count != total || offset != 0).then_some(Window { offset, total });
    Document::new(
        "files".into(),
        "Fichiers".into(),
        group(vec![
            Widget::Table {
                id: "t".into(),
                columns: vec![column("Nom", Align::Start), column("Taille", Align::End)],
                sort: Some(Sort {
                    column: 1,
                    direction: SortDirection::Descending,
                }),
                rows,
                window,
                focused: focused.map(Into::into),
            },
            done(),
        ]),
    )
    .unwrap()
    .with_revision(revision)
}

fn tree_row(id: &str, depth: usize, expandable: bool, expanded: bool) -> TreeRow {
    TreeRow {
        id: id.into(),
        depth,
        expandable,
        expanded,
        cells: vec![
            id.rsplit('/').next().unwrap_or(id).to_owned(),
            "4 Ko".into(),
        ],
    }
}

fn tree_rows() -> Vec<TreeRow> {
    vec![
        tree_row("/home", 0, true, true),
        tree_row("/home/docs", 1, true, true),
        tree_row("/home/docs/a.txt", 2, false, false),
        tree_row("/home/pics", 1, true, false),
        tree_row("/home/notes.txt", 1, false, false),
    ]
}

fn tree_widget(rows: Vec<TreeRow>, focused: Option<&str>) -> Widget {
    Widget::Tree {
        id: "tree".into(),
        columns: vec![column("Nom", Align::Start), column("Taille", Align::End)],
        rows,
        window: None,
        ancestors: Vec::new(),
        focused: focused.map(Into::into),
    }
}

fn tree(revision: u64, focused: Option<&str>) -> Document {
    Document::new(
        "tree".into(),
        "Arborescence".into(),
        group(vec![tree_widget(tree_rows(), focused)]),
    )
    .unwrap()
    .with_revision(revision)
}

fn tile(id: &str, depth: usize, frame: bool, (x, y, w, h): (u16, u16, u16, u16)) -> Tile {
    Tile {
        id: id.into(),
        x,
        y,
        w,
        h,
        tone: if frame {
            Tone::Neutral
        } else {
            Tone::Category(depth as u8 + 1)
        },
        depth,
        frame,
        label: Some(id.rsplit('/').next().unwrap_or(id).to_owned()),
        detail: Some("12 Mo".into()),
    }
}

/// `/home` holds `docs` on the left half, `pics` top right and `a`, `b`
/// bottom right, below a band for the frame's label; then the
/// equivalent tree.
fn treemap(selected: Option<&str>, revision: u64) -> Document {
    Document::new(
        "map".into(),
        "Occupation du disque".into(),
        group(vec![
            Widget::Tiles {
                id: "tiles".into(),
                equivalent: "tree".into(),
                tiles: vec![
                    tile("/home", 0, true, (0, 0, 10_000, 10_000)),
                    tile("/home/docs", 1, false, (0, 1_000, 5_000, 9_000)),
                    tile("/home/pics", 1, false, (5_000, 1_000, 5_000, 4_000)),
                    tile("/home/a", 1, false, (5_000, 5_000, 2_000, 5_000)),
                    tile("/home/b", 1, false, (7_000, 5_000, 3_000, 5_000)),
                ],
                selected: selected.map(Into::into),
                shading: Shading::Flat,
                fallback: "Carte des fichiers".into(),
            },
            tree_widget(
                vec![
                    tree_row("/home", 0, true, true),
                    tree_row("/home/docs", 1, false, false),
                    tree_row("/home/pics", 1, false, false),
                    tree_row("/home/a", 1, false, false),
                    tree_row("/home/b", 1, false, false),
                ],
                None,
            ),
        ]),
    )
    .unwrap()
    .with_revision(revision)
}

fn renderer(style: Style) -> GraphicalRenderer {
    GraphicalRenderer::new(
        Fonts::noto_sans().unwrap(),
        style,
        crate::MissingGlyphs::Replace,
        WIDTH,
        HEIGHT,
        None,
    )
    .unwrap()
}

fn renderer_at(style: Style, width: u32, height: u32) -> GraphicalRenderer {
    GraphicalRenderer::new(
        Fonts::noto_sans().unwrap(),
        style,
        crate::MissingGlyphs::Replace,
        width,
        height,
        None,
    )
    .unwrap()
}

/// The plan a draw of the gate's document lays out.
fn plan_of(renderer: &mut GraphicalRenderer, gate: &mut ControllerGate) -> layout::Plan {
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

fn present(renderer: &mut GraphicalRenderer, gate: &mut ControllerGate) {
    let token = renderer.draw(gate, &Labels::english()).unwrap();
    gate.presented(token).unwrap();
}

fn shown(renderer: &mut GraphicalRenderer, document: Document) -> ControllerGate {
    let mut gate = ControllerGate::new(document).unwrap();
    present(renderer, &mut gate);
    gate
}

fn action(outcome: Result<RasterOutcome, GateError>) -> Option<ItemAction> {
    match outcome {
        Ok(RasterOutcome::Intent(intent)) => Some(intent.action),
        _ => None,
    }
}

fn centre(rect: PixelRect) -> (u32, u32) {
    (rect.x + rect.width / 2, rect.y + rect.height / 2)
}

#[test]
fn trees_tables_and_tiles_are_drawn_whole() {
    for document in [files(6, 0, 6, 1, None), tree(1, None), treemap(None, 1)] {
        for style in [Style::light(), Style::dark()] {
            let background = style.scheme.background.value();
            let mut renderer = renderer(style);
            let gate = shown(&mut renderer, document.clone());
            assert!(gate.can_act());
            assert!(renderer.pixels().iter().any(|p| *p != background));
        }
    }
}

#[test]
fn text_that_cannot_be_drawn_refuses_the_whole_frame() {
    let mut renderer = renderer(Style::light());
    renderer.set_missing_glyphs(crate::MissingGlyphs::Refuse);
    let mut gate = shown(&mut renderer, files(3, 0, 3, 1, None));
    let before = renderer.pixels().to_vec();
    let mut bad = files(3, 0, 3, 2, None);
    if let Widget::Group { children, .. } = bad.root() {
        let mut children = children.clone();
        if let Widget::Table { rows, .. } = &mut children[0] {
            rows[2].cells[0] = "✓ SECRET-MARKER".into();
        }
        bad = Document::new("files".into(), "Fichiers".into(), group(children))
            .unwrap()
            .with_revision(2);
    }
    gate.replace_document(bad);
    let error = renderer.draw(&mut gate, &Labels::english()).unwrap_err();
    assert_eq!(
        error,
        DrawError::MissingGlyph {
            script: "Common",
            offset: 0
        }
    );
    assert!(!format!("{error:?}").contains("SECRET-MARKER"));
    assert!(renderer.pixels() == before.as_slice());
    // A line feed in a cell is drawn as its escape (MUI-057, UT-02):
    // rows are one line.
    let table = |cell: &str| {
        Document::new(
            "lf".into(),
            "T".into(),
            Widget::Table {
                id: "t".into(),
                columns: vec![column("Nom", Align::Start)],
                sort: None,
                rows: vec![TableRow {
                    id: "a".into(),
                    cells: vec![cell.into()],
                }],
                window: None,
                focused: None,
            },
        )
        .unwrap()
    };
    let pixels = |document: Document| {
        let mut renderer = renderer_at(Style::light(), WIDTH, HEIGHT);
        let mut gate = ControllerGate::new(document).unwrap();
        let token = renderer.draw(&mut gate, &Labels::english()).unwrap();
        gate.presented(token).unwrap();
        renderer.pixels().to_vec()
    };
    assert!(pixels(table("deux\nlignes")) == pixels(table("deux<LF>lignes")));
}

#[test]
fn table_keys_give_the_cores_intents_and_activate_only_once_drawn() {
    let mut renderer = renderer(Style::light());
    let mut gate = shown(&mut renderer, files(10, 0, 100, 1, None));
    assert_eq!(gate.focused_item(), Some(("t", "r0")));
    // The first row was drawn focused, in view: Enter acts on it.
    assert_eq!(
        action(gate.handle(RasterKey::Activate)),
        Some(ItemAction::Activate("r0".into()))
    );
    assert_eq!(
        action(gate.handle(RasterKey::Next)),
        Some(ItemAction::Select("r1".into()))
    );
    // Not drawn yet: nothing is activated.
    assert_eq!(
        gate.handle(RasterKey::Activate),
        Ok(RasterOutcome::Continue)
    );
    present(&mut renderer, &mut gate);
    assert_eq!(
        action(gate.handle(RasterKey::Activate)),
        Some(ItemAction::Activate("r1".into()))
    );
    // Sorting: the next column after the sorted one, or reversed. Each is
    // an action, on the frame on screen.
    present(&mut renderer, &mut gate);
    assert_eq!(
        action(gate.handle(RasterKey::SortNext)),
        Some(ItemAction::Sort {
            column: 0,
            direction: SortDirection::Ascending
        })
    );
    present(&mut renderer, &mut gate);
    assert_eq!(
        action(gate.handle(RasterKey::SortReverse)),
        Some(ItemAction::Sort {
            column: 1,
            direction: SortDirection::Ascending
        })
    );
    // Past the rows held: a need, and the focus stays.
    assert!(matches!(
        action(gate.handle(RasterKey::Bottom)),
        Some(ItemAction::Need { .. })
    ));
    assert_eq!(gate.focused_item(), Some(("t", "r1")));
}

#[test]
fn tree_keys_walk_toggle_and_ask_for_the_parent() {
    let mut renderer = renderer(Style::light());
    let mut gate = shown(&mut renderer, tree(1, Some("/home/docs")));
    assert_eq!(gate.focused_item(), Some(("tree", "/home/docs")));
    assert_eq!(
        action(gate.handle(RasterKey::Right)),
        Some(ItemAction::Select("/home/docs/a.txt".into()))
    );
    assert_eq!(
        action(gate.handle(RasterKey::Left)),
        Some(ItemAction::Select("/home/docs".into()))
    );
    present(&mut renderer, &mut gate);
    assert_eq!(
        action(gate.handle(RasterKey::Left)),
        Some(ItemAction::Toggle("/home/docs".into()))
    );
    // Trees do not sort.
    assert_eq!(
        gate.handle(RasterKey::SortNext),
        Ok(RasterOutcome::Continue)
    );
}

#[test]
fn tab_goes_from_each_collection_to_the_choices_then_back_and_ok() {
    let mut renderer = renderer(Style::light());
    let document = treemap(Some("/home/docs"), 1).with_ok().with_back();
    let mut gate = shown(&mut renderer, document);
    assert_eq!(gate.focused_item(), Some(("tiles", "/home/docs")));
    gate.handle(RasterKey::NextZone).unwrap();
    assert_eq!(gate.focused_item(), Some(("tree", "/home")));
    gate.handle(RasterKey::NextZone).unwrap();
    // No choice: Back, then OK.
    assert_eq!(gate.focused_item(), None);
    present(&mut renderer, &mut gate);
    assert_eq!(gate.handle(RasterKey::Activate), Ok(RasterOutcome::Cancel));
    gate.handle(RasterKey::PreviousZone).unwrap();
    gate.handle(RasterKey::PreviousZone).unwrap();
    assert_eq!(gate.focused_item(), Some(("tiles", "/home/docs")));
    // A table and a choice: Tab reaches the choice, keys go to it.
    let mut gate = shown(&mut renderer, files(3, 0, 3, 1, None));
    gate.handle(RasterKey::NextZone).unwrap();
    assert_eq!(gate.focused_item(), None);
    assert_eq!(gate.focused_choice(), Some("done"));
    present(&mut renderer, &mut gate);
    assert!(matches!(
        gate.handle(RasterKey::Activate),
        Ok(RasterOutcome::Select(_))
    ));
}

#[test]
fn tile_arrows_move_to_the_neighbour_and_activation_waits_for_the_frame() {
    let mut renderer = renderer(Style::light());
    let mut gate = shown(&mut renderer, treemap(Some("/home/docs"), 1));
    assert_eq!(
        action(gate.handle(RasterKey::Right)),
        Some(ItemAction::Select("/home/a".into()))
    );
    assert_eq!(
        action(gate.handle(RasterKey::Previous)),
        Some(ItemAction::Select("/home/pics".into()))
    );
    assert_eq!(
        gate.handle(RasterKey::Previous),
        Ok(RasterOutcome::Continue)
    );
    assert_eq!(
        gate.handle(RasterKey::Activate),
        Ok(RasterOutcome::Continue)
    );
    present(&mut renderer, &mut gate);
    assert_eq!(
        action(gate.handle(RasterKey::Activate)),
        Some(ItemAction::Activate("/home/pics".into()))
    );
    // Zooming out is an action too: on the frame on screen.
    assert_eq!(gate.handle(RasterKey::ZoomOut), Err(GateError::UnseenFocus));
    present(&mut renderer, &mut gate);
    assert_eq!(
        action(gate.handle(RasterKey::ZoomOut)),
        Some(ItemAction::Back)
    );
}

#[test]
fn a_revision_moving_the_focus_is_not_activated_before_it_is_drawn() {
    let mut renderer = renderer(Style::light());
    let mut gate = shown(&mut renderer, files(10, 0, 10, 1, None));
    gate.replace_document(files(10, 0, 10, 2, Some("r5")));
    assert_eq!(
        gate.handle(RasterKey::Activate),
        Err(GateError::NotOnScreen)
    );
    let token = renderer.draw(&mut gate, &Labels::english()).unwrap();
    assert_eq!(gate.focused_item(), Some(("t", "r0")));
    gate.presented(token).unwrap();
    assert_eq!(gate.focused_item(), Some(("t", "r5")));
    assert_eq!(
        action(gate.handle(RasterKey::Activate)),
        Some(ItemAction::Activate("r5".into()))
    );
    // Directly on a controller: a rebase is never activated by itself.
    let first = files(10, 0, 10, 1, None);
    let mut controller = <RasterController as manyui_gate::Controller>::new(&first);
    let moved = files(10, 0, 10, 2, Some("r3"));
    assert_eq!(
        manyui_gate::Controller::handle(&mut controller, &moved, RasterKey::Activate),
        Ok(RasterOutcome::Continue)
    );
}

#[test]
fn a_focus_scrolled_out_of_view_is_not_activated_and_comes_back() {
    let mut renderer = renderer(Style::light());
    let mut gate = shown(&mut renderer, files(60, 0, 60, 1, None));
    for _ in 0..40 {
        gate.handle(RasterKey::LineDown).unwrap();
    }
    present(&mut renderer, &mut gate);
    let scrolled = gate.page().unwrap().offset;
    assert!(scrolled > 0);
    // The focused first row is above the view: nothing is activated, and
    // the next frame shows it again.
    assert_eq!(
        gate.handle(RasterKey::Activate),
        Ok(RasterOutcome::Continue)
    );
    present(&mut renderer, &mut gate);
    assert!(gate.page().unwrap().offset < scrolled);
    assert_eq!(
        action(gate.handle(RasterKey::Activate)),
        Some(ItemAction::Activate("r0".into()))
    );
}

#[test]
fn rows_tiles_and_expanders_are_targets_named_as_drawn() {
    let mut renderer = renderer(Style::light());
    shown(&mut renderer, tree(1, None));
    let targets = renderer.targets().clone();
    let items: Vec<Target> = targets.iter().map(|(target, _)| target).collect();
    assert!(items.contains(&Target::Item {
        collection: 0,
        index: 4
    }));
    // Expanders only on expandable rows.
    let expanders: Vec<usize> = items
        .iter()
        .filter_map(|target| match target {
            Target::Expander { index, .. } => Some(*index),
            _ => None,
        })
        .collect();
    assert_eq!(expanders, vec![0, 1, 3]);
    let pics = Target::Item {
        collection: 0,
        index: 3,
    };
    assert_eq!(targets.item(pics), Some(("tree", "/home/pics")));
    let expander = targets
        .rect(Target::Expander {
            collection: 0,
            index: 3,
        })
        .unwrap();
    let (x, y) = centre(expander);
    assert_eq!(
        targets.hit(x, y),
        Some(Target::Expander {
            collection: 0,
            index: 3
        })
    );
    let row = targets.rect(pics).unwrap();
    assert_eq!(targets.hit(row.x + row.width - 4, y), Some(pics));
    let line = targets.log_line();
    assert!(line.contains(" tree/%2Fhome%2Fpics@"), "{line}");
    assert!(line.contains(" tree/%2Fhome%2Fpics/+@"), "{line}");
    assert!(!line.contains("Taille"), "{line}");
}

#[test]
fn a_click_selects_what_was_drawn_and_a_double_click_activates() {
    let mut renderer = renderer(Style::light());
    let mut gate = shown(&mut renderer, files(5, 0, 5, 1, None));
    let targets = renderer.targets().clone();
    let mut clicks = Clicks::new();
    let third = Target::Item {
        collection: 0,
        index: 2,
    };
    let (x, y) = centre(targets.rect(third).unwrap());
    let key = clicks.press(targets.hit(x, y), 0).unwrap();
    assert_eq!(
        action(gate.handle(key)),
        Some(ItemAction::Select("r2".into()))
    );
    assert_eq!(clicks.release(targets.hit(x, y), 60), None);
    present(&mut renderer, &mut gate);
    let key = clicks.press(targets.hit(x, y), 200).unwrap();
    assert_eq!(gate.handle(key), Ok(RasterOutcome::Continue));
    let release = clicks.release(targets.hit(x, y), 260).unwrap();
    // The press moved nothing, but was a key since the frame on screen.
    assert_eq!(gate.handle(release.clone()), Err(GateError::UnseenFocus));
    present(&mut renderer, &mut gate);
    assert_eq!(
        action(gate.handle(release)),
        Some(ItemAction::Activate("r2".into()))
    );
    // A tile, under the pointer.
    let mut gate = shown(&mut renderer, treemap(None, 1));
    let targets = renderer.targets().clone();
    let b = Target::Item {
        collection: 0,
        index: 4,
    };
    assert_eq!(targets.item(b), Some(("tiles", "/home/b")));
    let (x, y) = centre(targets.rect(b).unwrap());
    assert_eq!(targets.hit(x, y), Some(b));
    assert_eq!(
        action(gate.handle(RasterKey::Point(b))),
        Some(ItemAction::Select("/home/b".into()))
    );
}

#[test]
fn an_expander_click_selects_its_row_then_toggles_it() {
    let mut renderer = renderer(Style::light());
    let mut gate = shown(&mut renderer, tree(1, None));
    let targets = renderer.targets().clone();
    let expander = Target::Expander {
        collection: 0,
        index: 3,
    };
    assert!(expander.is_button());
    let (x, y) = centre(targets.rect(expander).unwrap());
    let mut clicks = Clicks::new();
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
    // A row that is not expandable has no expander to press.
    assert_eq!(
        gate.handle(RasterKey::Press(Target::Expander {
            collection: 0,
            index: 4
        })),
        Ok(RasterOutcome::Continue)
    );
}

#[test]
fn a_cut_focused_row_and_the_selected_tile_are_named_whole() {
    let long = "un nom de fichier vraiment très long qui ne tient pas dans sa colonne.txt";
    let table = Document::new(
        "long".into(),
        "Fichiers".into(),
        Widget::Table {
            id: "t".into(),
            columns: vec![column("Nom", Align::Start), column("Taille", Align::End)],
            sort: None,
            rows: vec![TableRow {
                id: "a".into(),
                cells: vec![long.into(), "3 Ko".into()],
            }],
            window: None,
            focused: None,
        },
    )
    .unwrap();
    let mut renderer = renderer_at(Style::light(), 480, 600);
    let mut gate = ControllerGate::new(table).unwrap();
    let plan = plan_of(&mut renderer, &mut gate);
    assert_eq!(plan.named, vec![format!("{long}, Taille: 3 Ko")]);
    let mut renderer = renderer_at(Style::light(), WIDTH, HEIGHT);
    let mut gate = ControllerGate::new(treemap(Some("/home/pics"), 1)).unwrap();
    let plan = plan_of(&mut renderer, &mut gate);
    assert_eq!(plan.named, vec!["pics  12 Mo".to_owned()]);
}

#[test]
fn columns_that_do_not_fit_are_dropped_from_the_right_and_counted() {
    let columns: Vec<Column> = std::iter::once(column("Nom", Align::Start))
        .chain((0..8).map(|n| column(&format!("Colonne {n}"), Align::End)))
        .collect();
    let table = Document::new(
        "wide".into(),
        "Large".into(),
        Widget::Table {
            id: "t".into(),
            columns,
            sort: None,
            rows: vec![TableRow {
                id: "a".into(),
                cells: std::iter::once("a".to_owned())
                    .chain((0..8).map(|n| format!("valeur {n}")))
                    .collect(),
            }],
            window: None,
            focused: None,
        },
    )
    .unwrap();
    let mut renderer = renderer_at(Style::light(), 640, 480);
    let mut gate = ControllerGate::new(table).unwrap();
    let plan = plan_of(&mut renderer, &mut gate);
    let hidden = plan.hidden.clone();
    assert_eq!(hidden.len(), 1);
    assert!(hidden[0] > 0 && hidden[0] < 8, "{hidden:?}");
    // The dropped columns make the focused row cut: it is named whole.
    assert_eq!(plan.named.len(), 1);
    assert!(plan.named[0].contains("Colonne 7: valeur 7"));
}

#[test]
fn the_tiles_area_is_the_column_by_half_the_display() {
    let renderer = renderer(Style::light());
    let (width, height) = renderer.tiles_size();
    let (_, column) = layout::column(&renderer.look.metrics, WIDTH).unwrap();
    assert_eq!(width, column as u32);
    assert_eq!(height, HEIGHT / 2);
}

#[test]
fn a_tiny_selected_tile_is_still_drawn_and_marked() {
    let tiny = |selected: Option<&str>| {
        Document::new(
            "tiny".into(),
            "T".into(),
            group(vec![
                Widget::Tiles {
                    id: "tiles".into(),
                    equivalent: "tree".into(),
                    tiles: vec![
                        tile("/big", 0, false, (0, 0, 9_990, 10_000)),
                        tile("/dot", 0, false, (9_995, 5_000, 5, 5)),
                    ],
                    selected: selected.map(Into::into),
                    shading: Shading::Flat,
                    fallback: String::new(),
                },
                tree_widget(vec![tree_row("/big", 0, false, false)], None),
            ]),
        )
        .unwrap()
    };
    let mut a = renderer(Style::light());
    shown(&mut a, tiny(None));
    let mut b = renderer(Style::light());
    shown(&mut b, tiny(Some("/dot")));
    let differ = a
        .pixels()
        .iter()
        .zip(b.pixels())
        .filter(|(x, y)| x != y)
        .count();
    // A ring of a few pixels around a tile smaller than one.
    assert!(differ > 20, "{differ}");
}

/// Each text of `ops` in order: its x and width.
fn text_spans(ops: &[layout::Op]) -> Vec<(i32, i32)> {
    ops.iter()
        .filter_map(|op| match op {
            layout::Op::Text { x, line, .. } => Some((*x, line.width.ceil() as i32)),
            _ => None,
        })
        .collect()
}

#[test]
fn centred_number_and_decimal_columns_are_placed() {
    // GV-31: a centred column is centred and, without a start-aligned
    // column, takes the room left; GV-32, GV-40: a number or decimal
    // column is drawn as an end-aligned one until this renderer aligns
    // marks.
    let table = |columns: Vec<Column>, cells: Vec<&str>| {
        let document = Document::new(
            "files".into(),
            "Fichiers".into(),
            group(vec![Widget::Table {
                id: "t".into(),
                columns,
                sort: None,
                rows: vec![TableRow {
                    id: "a".into(),
                    cells: cells.into_iter().map(Into::into).collect(),
                }],
                window: None,
                focused: None,
            }]),
        )
        .unwrap();
        let mut renderer = renderer(Style::light());
        let unit = renderer.look.metrics.unit;
        let mut gate = ControllerGate::new(document).unwrap();
        let plan = plan_of(&mut renderer, &mut gate);
        (plan.column, unit, text_spans(&plan.content))
    };
    let (_, _, drawn) = table(
        vec![
            column("Nom", Align::Start),
            column("Emplacement centré", Align::Center),
            column("Taille en octets", Align::Number),
            column("Prix en euros", Align::Decimal(',')),
        ],
        vec!["a.txt", "x", "12", "3,50"],
    );
    // The title, the four headers, then the row's four cells.
    assert_eq!(drawn.len(), 9, "{drawn:?}");
    let (header, cell) = (drawn[2], drawn[6]);
    let middle = |(x, w): (i32, i32)| 2 * x + w;
    assert!(
        (middle(header) - middle(cell)).abs() <= 2,
        "{header:?} {cell:?}"
    );
    for (header, cell) in [(drawn[3], drawn[7]), (drawn[4], drawn[8])] {
        assert_eq!(header.0 + header.1, cell.0 + cell.1);
        assert!(cell.0 > header.0);
    }
    let ((column_x, column_w), unit, drawn) = table(
        vec![column("Nom", Align::Center), column("Taille", Align::End)],
        vec!["a.txt", "4 Ko"],
    );
    assert_eq!(drawn.len(), 5, "{drawn:?}");
    let right = column_x + column_w - unit;
    assert_eq!(drawn[2].0 + drawn[2].1, right);
    assert_eq!(drawn[4].0 + drawn[4].1, right);
}

/// The item intent of `outcome`, in full.
fn item_intent(outcome: Result<RasterOutcome, GateError>) -> Option<ItemIntent> {
    match outcome {
        Ok(RasterOutcome::Intent(intent)) => Some(intent),
        _ => None,
    }
}

/// MUI-026, MUI-027: when the revision answering a person's `need` holds
/// the row it asked for, the focus goes there, and the host is told with a
/// select on that row: once, after a frame of that revision is presented,
/// with the next `ReleaseHeld`, which a host sends after each revision.
#[test]
fn a_need_answered_selects_the_row_it_asked_for_once_shown() {
    let mut renderer = renderer(Style::light());
    let mut gate = shown(&mut renderer, files(256, 0, 2000, 1, None));
    assert!(matches!(
        action(gate.handle(RasterKey::Bottom)),
        Some(ItemAction::Need { .. })
    ));
    assert_eq!(gate.focused_item(), Some(("t", "r0")));
    present(&mut renderer, &mut gate);
    // A revision that does not hold it yet: still waiting, nothing said.
    gate.replace_document(files(256, 0, 2000, 2, None));
    present(&mut renderer, &mut gate);
    assert_eq!(gate.focused_item(), Some(("t", "r0")));
    assert_eq!(
        gate.handle(RasterKey::ReleaseHeld),
        Ok(RasterOutcome::Continue)
    );
    // The answer: not before a frame of it is presented.
    gate.replace_document(files(256, 1744, 2000, 3, None));
    assert_eq!(
        gate.handle(RasterKey::ReleaseHeld),
        Err(GateError::NotOnScreen)
    );
    present(&mut renderer, &mut gate);
    assert_eq!(gate.focused_item(), Some(("t", "r1999")));
    let select = item_intent(gate.handle(RasterKey::ReleaseHeld)).unwrap();
    assert_eq!(select.action, ItemAction::Select("r1999".into()));
    assert_eq!((select.widget.as_str(), select.revision), ("t", Some(3)));
    // Once.
    present(&mut renderer, &mut gate);
    assert_eq!(
        gate.handle(RasterKey::ReleaseHeld),
        Ok(RasterOutcome::Continue)
    );
    // Page Down past the rows held works alike.
    let mut gate = shown(&mut renderer, files(256, 0, 2000, 1, Some("r250")));
    assert!(matches!(
        action(gate.handle(RasterKey::PageDown)),
        Some(ItemAction::Need { .. })
    ));
    gate.replace_document(files(256, 128, 2000, 2, None));
    present(&mut renderer, &mut gate);
    let (_, item) = gate.focused_item().unwrap();
    let item = item.to_owned();
    assert_ne!(item, "r250");
    assert_eq!(
        action(gate.handle(RasterKey::ReleaseHeld)),
        Some(ItemAction::Select(item))
    );
}

/// No select when the host moved the focus in its answer, nor once the
/// person has moved it again.
#[test]
fn a_need_answered_otherwise_selects_nothing() {
    let mut renderer = renderer(Style::light());
    let mut gate = shown(&mut renderer, files(256, 0, 2000, 1, None));
    gate.handle(RasterKey::Bottom).unwrap();
    gate.replace_document(files(256, 1744, 2000, 2, Some("r1800")));
    present(&mut renderer, &mut gate);
    assert_eq!(gate.focused_item(), Some(("t", "r1800")));
    assert_eq!(
        gate.handle(RasterKey::ReleaseHeld),
        Ok(RasterOutcome::Continue)
    );
    let mut gate = shown(&mut renderer, files(256, 0, 2000, 1, None));
    gate.handle(RasterKey::Bottom).unwrap();
    gate.replace_document(files(256, 1744, 2000, 2, None));
    present(&mut renderer, &mut gate);
    assert_eq!(
        action(gate.handle(RasterKey::Previous)),
        Some(ItemAction::Select("r1998".into()))
    );
    present(&mut renderer, &mut gate);
    assert_eq!(
        gate.handle(RasterKey::ReleaseHeld),
        Ok(RasterOutcome::Continue)
    );
}

/// The top on the canvas of the table's row `index` in the window, when
/// the frame on screen draws it whole.
fn row_top(renderer: &GraphicalRenderer, index: usize) -> Option<u32> {
    let rows: Vec<(usize, PixelRect)> = renderer
        .targets()
        .iter()
        .filter_map(|(target, rect)| match target {
            Target::Item { index, .. } => Some((index, rect)),
            _ => None,
        })
        .collect();
    let whole = rows.iter().map(|(_, rect)| rect.height).max()?;
    rows.into_iter()
        .find(|(row, rect)| *row == index && rect.height == whole)
        .map(|(_, rect)| rect.y)
}

/// `batches` of a hundred wheel steps down, a frame presented after each:
/// the item actions they gave.
fn wheel_down(
    renderer: &mut GraphicalRenderer,
    gate: &mut ControllerGate,
    batches: usize,
) -> Vec<ItemAction> {
    let mut actions = Vec::new();
    for _ in 0..batches {
        for key in wheel_keys(-100) {
            if let Some(intent) = item_intent(gate.handle(key)) {
                actions.push(intent.action);
            }
        }
        present(renderer, gate);
    }
    actions
}

/// MUI-026: the wheel reaches every row of a windowed table. At the end of
/// what is drawn, its last held row in view, a wheel step asks for the next
/// rows with a `need`, once until a revision comes, moving and activating
/// nothing; the frame of the answer draws that last row where it was, the
/// new rows under it, so that the scroll goes on where it was, even when a
/// revision that does not hold them yet (a clock, a progress line) came
/// first (Installer's review).
#[test]
fn the_wheel_asks_for_rows_past_the_window() {
    let mut renderer = renderer(Style::light());
    for between in [false, true] {
        let mut gate = shown(&mut renderer, files(256, 0, 2000, 1, None));
        let needs = wheel_down(&mut renderer, &mut gate, 20);
        assert_eq!(
            needs,
            vec![ItemAction::Need {
                first: 128,
                count: 256
            }]
        );
        assert_eq!(gate.focused_item(), Some(("t", "r0")));
        // The last held row is in view.
        let last = row_top(&renderer, 255).unwrap();
        if between {
            gate.replace_document(files(256, 0, 2000, 2, None));
            present(&mut renderer, &mut gate);
            assert_eq!(row_top(&renderer, 255), Some(last));
        }
        gate.replace_document(files(256, 128, 2000, 3, None));
        present(&mut renderer, &mut gate);
        // Row 255 is now index 127, where it was; row 256 under it.
        assert_eq!(row_top(&renderer, 127), Some(last), "{between}");
        assert!(row_top(&renderer, 128).is_some_and(|top| top > last));
    }
    let mut gate = shown(&mut renderer, files(256, 0, 2000, 1, None));
    wheel_down(&mut renderer, &mut gate, 20);
    gate.replace_document(files(256, 128, 2000, 2, None));
    present(&mut renderer, &mut gate);
    // The window no longer holds `r0`: the table has no focus now, by the
    // core's rule for a focused row gone (MUI-027), not by the wheel's.
    assert_eq!(gate.focused_item(), None);
    // On: the next block.
    let needs = wheel_down(&mut renderer, &mut gate, 20);
    assert_eq!(
        needs,
        vec![ItemAction::Need {
            first: 256,
            count: 256
        }]
    );
    // Up from the top of a window asks for the rows before it.
    let mut gate = shown(&mut renderer, files(256, 1000, 2000, 1, None));
    let up: Vec<ItemAction> = wheel_keys(1)
        .filter_map(|key| item_intent(gate.handle(key)).map(|intent| intent.action))
        .collect();
    assert_eq!(
        up,
        vec![ItemAction::Need {
            first: 871,
            count: 256
        }]
    );
    assert_eq!(gate.focused_item(), Some(("t", "r1000")));
}

/// A table held whole keeps its plain scrolling: the wheel never asks.
#[test]
fn the_wheel_never_asks_for_a_table_held_whole() {
    let mut renderer = renderer(Style::light());
    let mut gate = shown(&mut renderer, files(256, 0, 256, 1, None));
    for _ in 0..10 {
        for key in wheel_keys(-100).chain(wheel_keys(100)) {
            assert_eq!(gate.handle(key), Ok(RasterOutcome::Continue));
        }
        present(&mut renderer, &mut gate);
    }
}

/// No redundant select (Installer's review): not after the person's own
/// moves away and back, whose selects told the host, nor once a later
/// revision's `focused` is that row already.
#[test]
fn a_need_answered_is_not_told_twice() {
    let mut renderer = renderer(Style::light());
    let mut gate = shown(&mut renderer, files(256, 0, 2000, 1, None));
    gate.handle(RasterKey::Bottom).unwrap();
    gate.replace_document(files(256, 1744, 2000, 2, None));
    present(&mut renderer, &mut gate);
    assert_eq!(
        action(gate.handle(RasterKey::Previous)),
        Some(ItemAction::Select("r1998".into()))
    );
    assert_eq!(
        action(gate.handle(RasterKey::Next)),
        Some(ItemAction::Select("r1999".into()))
    );
    present(&mut renderer, &mut gate);
    assert_eq!(
        gate.handle(RasterKey::ReleaseHeld),
        Ok(RasterOutcome::Continue)
    );
    let mut gate = shown(&mut renderer, files(256, 0, 2000, 1, None));
    gate.handle(RasterKey::Bottom).unwrap();
    gate.replace_document(files(256, 1744, 2000, 2, None));
    present(&mut renderer, &mut gate);
    gate.replace_document(files(256, 1744, 2000, 3, Some("r1999")));
    present(&mut renderer, &mut gate);
    assert_eq!(gate.focused_item(), Some(("t", "r1999")));
    assert_eq!(
        gate.handle(RasterKey::ReleaseHeld),
        Ok(RasterOutcome::Continue)
    );
}

/// A windowed table with the focus, followed by more content than the
/// view holds: at the end of the page, the table's last row is far out of
/// view, so the wheel asks for nothing, and the view stays at the end of
/// the page rather than going back up to the table (Installer's review).
#[test]
fn the_wheel_keeps_scrolling_content_below_a_window() {
    let mut renderer = renderer(Style::light());
    let rows = (0..40)
        .map(|n| TableRow {
            id: format!("r{n}"),
            cells: vec![format!("fichier-{n}.txt"), format!("{n} Ko")],
        })
        .collect();
    let mut children = vec![Widget::Table {
        id: "t".into(),
        columns: vec![column("Nom", Align::Start), column("Taille", Align::End)],
        sort: None,
        rows,
        window: Some(Window {
            offset: 0,
            total: 2000,
        }),
        focused: None,
    }];
    children.extend((0..80).map(|n| Widget::Text {
        id: format!("note{n}"),
        text: format!("Note {n}"),
    }));
    children.push(done());
    let document = |revision| {
        Document::new("files".into(), "Fichiers".into(), group(children.clone()))
            .unwrap()
            .with_revision(revision)
    };
    let mut gate = shown(&mut renderer, document(1));
    assert_eq!(gate.focused_item(), Some(("t", "r0")));
    let needs = wheel_down(&mut renderer, &mut gate, 20);
    assert_eq!(needs, Vec::new());
    let page = gate.page().unwrap();
    assert!(page.max_offset > 0);
    assert_eq!(page.offset, page.max_offset);
    // A revision keeps the view where the person scrolled it.
    gate.replace_document(document(2));
    present(&mut renderer, &mut gate);
    let page = gate.page().unwrap();
    assert_eq!(page.offset, page.max_offset);
}

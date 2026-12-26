//! The accessibility tree of a drawn frame: roles, names, values, bounds,
//! states and relations, from public documents only.

use super::*;
use manyui_core::{
    Align, Choice, Column, FieldValue, SecretRepeat, Shading, Sort, SortDirection, TableRow, Tile,
    Tone, TreeRow, Window,
};

const WIDTH: u32 = 1280;
const HEIGHT: u32 = 800;

fn renderer(style: Style) -> GraphicalRenderer {
    GraphicalRenderer::new(
        Fonts::noto_sans().unwrap(),
        style,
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

fn group(id: &str, label: &str, children: Vec<Widget>) -> Widget {
    Widget::Group {
        id: id.into(),
        label: label.into(),
        children,
    }
}

fn choice(id: &str, enabled: bool) -> Widget {
    Widget::Choice(Choice {
        id: id.into(),
        label: format!("Choice {id}"),
        enabled,
    })
}

fn column(header: &str) -> Column {
    Column {
        header: header.into(),
        align: Align::Start,
    }
}

fn node<'t>(tree: &'t AccessTree, key: &str) -> &'t AccessNode {
    tree.get(key)
        .unwrap_or_else(|| panic!("no node {key}: {:#?}", tree.nodes()))
}

fn children<'t>(tree: &'t AccessTree, key: &str) -> Vec<&'t AccessNode> {
    node(tree, key)
        .children
        .iter()
        .map(|&i| &tree.nodes()[i])
        .collect()
}

fn inside(outer: AccessRect, inner: AccessRect) -> bool {
    inner.x >= outer.x
        && inner.y >= outer.y
        && inner.x + inner.width <= outer.x + outer.width
        && inner.y + inner.height <= outer.y + outer.height
}

fn form() -> Document {
    Document::new(
        "form".into(),
        "Install".into(),
        group(
            "root",
            "",
            vec![
                Widget::Text {
                    id: "intro".into(),
                    text: "Choose a disk.".into(),
                },
                group(
                    "facts",
                    "Facts",
                    vec![Widget::Field {
                        id: "size".into(),
                        label: "Size".into(),
                        value: FieldValue::Known("1 TB".into()),
                    }],
                ),
                Widget::Progress {
                    id: "copy".into(),
                    label: "Copying".into(),
                    done: 3,
                    total: Some(10),
                    unit: Some("GB".into()),
                },
                Widget::SecretEntry {
                    id: "pass".into(),
                    label: "Passphrase".into(),
                    repeat: Some(SecretRepeat::Second),
                    length: 7,
                    cursor: true,
                },
                choice("a", true),
                choice("off", false),
                choice("b", true),
            ],
        ),
    )
    .unwrap()
    .with_back()
}

#[test]
fn a_frame_names_its_window_title_texts_and_groups_in_reading_order() {
    let mut renderer = renderer(Style::light());
    let _gate = shown(&mut renderer, form());
    let tree = renderer.accessibility();
    assert_eq!(tree.screen(), "form");
    let root = tree.root().unwrap();
    assert_eq!((root.role, root.name.as_str()), (Role::Window, "Install"));
    let top: Vec<(Role, &str)> = children(tree, "window")
        .iter()
        .map(|n| (n.role, n.name.as_str()))
        .collect();
    assert_eq!(
        top,
        [
            (Role::Heading, "Install"),
            (Role::Text, "Choose a disk."),
            (Role::Group, "Facts"),
            (Role::Progress, "Copying"),
            (Role::MaskedField, "Passphrase, confirmation"),
            (Role::ListItem, "Choice a"),
            (Role::ListItem, "Choice off"),
            (Role::ListItem, "Choice b"),
            (Role::Button, "Back"),
        ]
    );
    let field = &children(tree, "widget:facts")[0];
    assert_eq!(field.name, "Size: 1 TB");
    assert_eq!(field.value.as_deref(), Some("1 TB"));
    let progress = node(tree, "widget:copy");
    assert_eq!(progress.value.as_deref(), Some("3/10 GB"));
    assert_eq!(progress.numeric, Some((3, Some(10))));
    // Bounds on the canvas, inside the window.
    let window = root.bounds.unwrap();
    for key in [
        "title",
        "widget:intro",
        "widget:copy",
        "choice:a",
        "manyui.back",
    ] {
        let bounds = node(tree, key).bounds.unwrap();
        assert!(inside(window, bounds), "{key}: {bounds:?}");
        assert!(bounds.height > 0, "{key}");
    }
    let (intro, copy) = (node(tree, "widget:intro"), node(tree, "widget:copy"));
    assert!(intro.bounds.unwrap().y < copy.bounds.unwrap().y);
}

#[test]
fn a_masked_field_says_its_count_never_its_content() {
    let mut renderer = renderer(Style::light());
    let _gate = shown(&mut renderer, form());
    let field = node(renderer.accessibility(), "widget:pass");
    assert_eq!(field.value.as_deref(), Some("masked field, 7 characters"));
    assert!(field.children.is_empty());
}

#[test]
fn choices_are_selectable_items_and_the_focus_follows_the_controller() {
    let mut renderer = renderer(Style::light());
    let mut gate = shown(&mut renderer, form());
    let tree = renderer.accessibility();
    let a = node(tree, "choice:a");
    assert_eq!(a.selected, Some(true));
    assert!(a.focused);
    assert_eq!(a.position, Some((1, 3)));
    assert_eq!(a.target, Some(Target::Row(0)));
    assert!(a.actions.click && a.actions.focus);
    let off = node(tree, "choice:off");
    assert!(off.disabled);
    assert_eq!(off.target, None);
    assert_eq!(tree.focus().unwrap().key, "choice:a");
    // The tree of the next frame follows the key.
    gate.handle(RasterKey::Next).unwrap();
    // Not drawn yet: the renderer still holds the presented frame's tree.
    assert_eq!(renderer.accessibility().focus().unwrap().key, "choice:a");
    present(&mut renderer, &mut gate);
    let tree = renderer.accessibility();
    assert_eq!(tree.focus().unwrap().key, "choice:b");
    assert_eq!(node(tree, "choice:a").selected, Some(false));
    gate.handle(RasterKey::NextZone).unwrap();
    present(&mut renderer, &mut gate);
    let back = renderer.accessibility().focus().unwrap();
    assert_eq!(
        (back.key.as_str(), back.role),
        ("manyui.back", Role::Button)
    );
    assert_eq!(back.target, Some(Target::Back));
}

#[test]
fn the_cursor_is_selected_only_where_enter_or_ok_acts_on_it() {
    let mut renderer = renderer(Style::light());
    let mut gate = shown(&mut renderer, form().with_ok());
    assert_eq!(
        node(renderer.accessibility(), "choice:a").selected,
        Some(true)
    );
    // Back has the focus: nothing acts on the list's cursor, so no row is
    // selected, as its ring is drawn empty.
    gate.handle(RasterKey::NextZone).unwrap();
    present(&mut renderer, &mut gate);
    let tree = renderer.accessibility();
    assert_eq!(tree.focus().unwrap().key, "manyui.back");
    for key in ["choice:a", "choice:off", "choice:b"] {
        assert_eq!(node(tree, key).selected, Some(false), "{key}");
    }
    // OK has the focus: it confirms the cursor, which is selected again.
    gate.handle(RasterKey::NextZone).unwrap();
    present(&mut renderer, &mut gate);
    let tree = renderer.accessibility();
    assert_eq!(tree.focus().unwrap().key, "manyui.ok");
    assert_eq!(node(tree, "choice:a").selected, Some(true));
    assert_eq!(node(tree, "choice:b").selected, Some(false));
}

#[test]
fn action_rows_are_selected_only_while_their_list_has_the_focus() {
    // Four trailing actions: radio rows, never buttons (MUI-051).
    let ids = ["a", "b", "c", "d"];
    let children = ids.iter().map(|id| choice(id, true)).collect();
    let root = group("root", "", children);
    let mut document = Document::new("commands".into(), "Line".into(), root)
        .unwrap()
        .with_ok();
    for id in ids {
        document = document.with_action(id).unwrap();
    }
    let mut renderer = renderer(Style::light());
    let mut gate = shown(&mut renderer, document);
    assert_eq!(
        node(renderer.accessibility(), "choice:a").role,
        Role::ListItem
    );
    assert_eq!(
        node(renderer.accessibility(), "choice:a").selected,
        Some(true)
    );
    // OK never acts on an action: no row is selected while it has the focus.
    gate.handle(RasterKey::NextZone).unwrap();
    present(&mut renderer, &mut gate);
    let tree = renderer.accessibility();
    assert_eq!(tree.focus().unwrap().key, "manyui.ok");
    assert_eq!(node(tree, "choice:a").selected, Some(false));
}

fn tree_doc(revision: u64) -> Document {
    let row = |id: &str, depth: usize, expandable: bool, expanded: bool, size: &str| TreeRow {
        id: id.into(),
        depth,
        expandable,
        expanded,
        cells: vec![id.rsplit('/').next().unwrap().into(), size.into()],
    };
    Document::new(
        "tree".into(),
        "Disk".into(),
        group(
            "root",
            "",
            vec![Widget::Tree {
                id: "tree".into(),
                columns: vec![column("Name"), column("Size")],
                rows: vec![
                    row("/home", 0, true, true, "9 GB"),
                    row("/home/docs", 1, true, false, "4 GB"),
                    row("/home/notes.txt", 1, false, false, "3 KB"),
                ],
                window: Some(Window {
                    offset: 10,
                    total: 40,
                }),
                ancestors: Vec::new(),
                focused: None,
            }],
        ),
    )
    .unwrap()
    .with_revision(revision)
}

#[test]
fn a_tree_has_items_with_level_position_expansion_and_selection() {
    let mut renderer = renderer(Style::light());
    let mut gate = shown(&mut renderer, tree_doc(1));
    let tree = renderer.accessibility();
    assert_eq!(tree.revision(), Some(1));
    let list = node(tree, "widget:tree");
    assert_eq!(list.role, Role::Tree);
    assert_eq!((list.rows, list.columns), (Some(40), Some(2)));
    let kids = children(tree, "widget:tree");
    assert_eq!(kids[0].role, Role::Row);
    assert_eq!(kids[0].name, "Name, Size");
    let headers: Vec<&str> = children(tree, "header:tree")
        .iter()
        .map(|n| {
            assert_eq!(n.role, Role::ColumnHeader);
            n.name.as_str()
        })
        .collect();
    assert_eq!(headers, ["Name", "Size"]);
    let home = node(tree, "item:tree//home");
    assert_eq!(home.role, Role::TreeItem);
    assert_eq!(home.name, "home, Size: 9 GB");
    assert_eq!(home.level, Some(1));
    assert_eq!(home.position, Some((11, 40)));
    assert_eq!(home.expanded, Some(true));
    assert_eq!(home.selected, Some(true));
    assert!(home.focused);
    let docs = node(tree, "item:tree//home/docs");
    assert_eq!((docs.level, docs.expanded), (Some(2), Some(false)));
    assert!(docs.actions.toggle);
    let notes = node(tree, "item:tree//home/notes.txt");
    assert_eq!((notes.expanded, notes.actions.toggle), (None, false));
    assert_eq!(
        notes.target,
        Some(Target::Item {
            collection: 0,
            index: 2
        })
    );
    assert!(inside(list.bounds.unwrap(), notes.bounds.unwrap()));
    // Down: the next frame's tree selects and focuses the next row.
    gate.handle(RasterKey::Next).unwrap();
    present(&mut renderer, &mut gate);
    let tree = renderer.accessibility();
    assert_eq!(tree.focus().unwrap().key, "item:tree//home/docs");
    assert_eq!(node(tree, "item:tree//home").selected, Some(false));
}

#[test]
fn a_table_has_rows_of_cells_and_says_its_sort() {
    let document = Document::new(
        "files".into(),
        "Files".into(),
        group(
            "root",
            "",
            vec![Widget::Table {
                id: "t".into(),
                columns: vec![column("Name"), column("Size")],
                sort: Some(Sort {
                    column: 1,
                    direction: SortDirection::Descending,
                }),
                rows: (0..3)
                    .map(|n| TableRow {
                        id: format!("r{n}"),
                        cells: vec![format!("file-{n}.txt"), format!("{n} kB")],
                    })
                    .collect(),
                window: None,
                focused: None,
            }],
        ),
    )
    .unwrap();
    let mut renderer = renderer(Style::light());
    let _gate = shown(&mut renderer, document);
    let tree = renderer.accessibility();
    assert_eq!(node(tree, "widget:t").role, Role::Table);
    assert_eq!(node(tree, "widget:t").rows, Some(3));
    let size = node(tree, "header:t/1");
    assert_eq!(size.description.as_deref(), Some("descending"));
    let row = node(tree, "item:t/r1");
    assert_eq!(
        (row.role, row.name.as_str()),
        (Role::Row, "file-1.txt, Size: 1 kB")
    );
    assert_eq!(row.position, Some((2, 3)));
    let cells: Vec<(Role, &str, Option<usize>)> = children(tree, "item:t/r1")
        .iter()
        .map(|n| (n.role, n.name.as_str(), n.column))
        .collect();
    assert_eq!(
        cells,
        [
            (Role::Cell, "file-1.txt", Some(0)),
            (Role::Cell, "1 kB", Some(1))
        ]
    );
}

fn tile(id: &str, frame: bool, (x, y, w, h): (u16, u16, u16, u16), detail: &str) -> Tile {
    Tile {
        id: id.into(),
        x,
        y,
        w,
        h,
        tone: if frame {
            Tone::Neutral
        } else {
            Tone::Category(1)
        },
        depth: usize::from(!frame),
        frame,
        label: Some(id.rsplit('/').next().unwrap().into()),
        detail: Some(detail.into()),
    }
}

#[test]
fn tiles_name_their_selected_tile_with_its_detail() {
    let document = Document::new(
        "map".into(),
        "Disk usage".into(),
        group(
            "root",
            "",
            vec![
                Widget::Tiles {
                    id: "tiles".into(),
                    equivalent: "tree".into(),
                    tiles: vec![
                        tile("/home", true, (0, 0, 10_000, 10_000), "9 GB, 100 %"),
                        tile("/home/docs", false, (0, 1_000, 5_000, 9_000), "4 GB, 44 %"),
                        tile(
                            "/home/pics",
                            false,
                            (5_000, 1_000, 5_000, 9_000),
                            "5 GB, 56 %",
                        ),
                    ],
                    selected: Some("/home/docs".into()),
                    shading: Shading::Flat,
                    fallback: "Map of the files".into(),
                },
                Widget::Tree {
                    id: "tree".into(),
                    columns: vec![column("Name")],
                    rows: ["/home", "/home/docs", "/home/pics"]
                        .iter()
                        .map(|id| TreeRow {
                            id: (*id).into(),
                            depth: usize::from(*id != "/home"),
                            expandable: *id == "/home",
                            expanded: *id == "/home",
                            cells: vec![(*id).into()],
                        })
                        .collect(),
                    window: None,
                    ancestors: Vec::new(),
                    focused: None,
                },
            ],
        ),
    )
    .unwrap();
    let mut renderer = renderer(Style::light());
    let _gate = shown(&mut renderer, document);
    let tree = renderer.accessibility();
    let tiles = node(tree, "widget:tiles");
    assert_eq!(
        (tiles.role, tiles.name.as_str(), tiles.rows),
        (Role::Tiles, "Map of the files", Some(3))
    );
    let kids = children(tree, "widget:tiles");
    assert_eq!(kids.len(), 1);
    let docs = kids[0];
    assert_eq!(docs.role, Role::Tile);
    assert_eq!(docs.name, "docs, 4 GB, 44 %");
    assert_eq!(docs.description.as_deref(), Some("4 GB, 44 %"));
    assert_eq!((docs.selected, docs.position), (Some(true), Some((2, 3))));
    assert!(docs.focused);
    assert!(inside(tiles.bounds.unwrap(), docs.bounds.unwrap()));
}

#[test]
fn a_private_frame_leaves_no_tree_and_a_refused_frame_keeps_the_last() {
    let mut renderer = renderer(Style::light());
    let mut gate = shown(&mut renderer, form());
    let before = renderer.accessibility().clone();
    // A refused frame changes nothing, the tree included.
    let bad = Document::new(
        "form".into(),
        "Install".into(),
        Widget::Text {
            id: "t".into(),
            text: "bad \u{1F600}".into(),
        },
    )
    .unwrap();
    gate.replace_document(bad);
    renderer.set_missing_glyphs(crate::MissingGlyphs::Refuse);
    assert!(renderer.draw(&mut gate, &Labels::english()).is_err());
    assert_eq!(*renderer.accessibility(), before);
}

#[test]
fn the_product_name_is_text_and_footer_widgets_come_after_the_body() {
    let mut style = Style::light();
    style.product = Some("DiskMap".into());
    let mut renderer = renderer(style);
    let document = form()
        .with_footer(vec![Widget::Text {
            id: "keys".into(),
            text: "Esc: quit".into(),
        }])
        .unwrap();
    let _gate = shown(&mut renderer, document);
    let tree = renderer.accessibility();
    let top = children(tree, "window");
    assert_eq!((top[0].role, top[0].name.as_str()), (Role::Text, "DiskMap"));
    let keys = node(tree, "widget:keys");
    let footer_y = keys.bounds.unwrap().y;
    assert!(footer_y > node(tree, "choice:b").bounds.unwrap().y);
    assert!(!keys.offscreen);
}

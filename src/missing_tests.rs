//! Characters the embedded font cannot draw: the whole frame is refused
//! by default; a host that opts in gets one replacement character per
//! missing character, U+FFFD, everywhere but in a masked field's label and
//! a private draw.

use super::*;
use manyui_core::{Align, Column, SecretRepeat, Shading, TableRow, Tile, Tone, TreeRow};

const WIDTH: u32 = 1280;
const HEIGHT: u32 = 800;
const R: &str = "\u{FFFD}";

fn renderer(missing: MissingGlyphs) -> GraphicalRenderer {
    let mut renderer = GraphicalRenderer::new(
        Fonts::noto_sans().unwrap(),
        Style::light(),
        WIDTH,
        HEIGHT,
        None,
    )
    .unwrap();
    renderer.set_missing_glyphs(missing);
    renderer
}

fn screen(children: Vec<Widget>) -> Document {
    Document::new(
        "s".into(),
        "Fichiers".into(),
        Widget::Group {
            id: "root".into(),
            label: String::new(),
            children,
        },
    )
    .unwrap()
}

fn text(text: &str) -> Document {
    screen(vec![Widget::Text {
        id: "t".into(),
        text: text.into(),
    }])
}

fn table(name: &str) -> Document {
    screen(vec![Widget::Table {
        id: "t".into(),
        columns: vec![
            Column {
                header: "Nom".into(),
                align: Align::Start,
            },
            Column {
                header: "Taille".into(),
                align: Align::End,
            },
        ],
        sort: None,
        rows: vec![
            TableRow {
                id: "a".into(),
                cells: vec![name.into(), "3 Ko".into()],
            },
            TableRow {
                id: "b".into(),
                cells: vec!["autre.txt".into(), "1 Ko".into()],
            },
        ],
        window: None,
        focused: None,
    }])
}

fn tree_widget(name: &str) -> Widget {
    Widget::Tree {
        id: "tree".into(),
        columns: vec![Column {
            header: "Nom".into(),
            align: Align::Start,
        }],
        rows: vec![
            TreeRow {
                id: "/".into(),
                depth: 0,
                expandable: true,
                expanded: true,
                cells: vec!["racine".into()],
            },
            TreeRow {
                id: "/x".into(),
                depth: 1,
                expandable: false,
                expanded: false,
                cells: vec![name.into()],
            },
        ],
        window: None,
        ancestors: Vec::new(),
        focused: None,
    }
}

fn tiles(label: &str) -> Document {
    let tile = |id: &str, label: &str, x| Tile {
        id: id.into(),
        x,
        y: 0,
        w: 5_000,
        h: 10_000,
        tone: Tone::Category(2),
        depth: 0,
        frame: false,
        label: Some(label.into()),
        detail: Some("2 Mo".into()),
    };
    screen(vec![
        Widget::Tiles {
            id: "tiles".into(),
            equivalent: "tree".into(),
            tiles: vec![tile("/x", label, 0), tile("/y", "y", 5_000)],
            selected: Some("/x".into()),
            shading: Shading::Flat,
            fallback: String::new(),
        },
        tree_widget("x"),
    ])
}

/// The pixels of a document, drawn whole.
fn pixels(renderer: &mut GraphicalRenderer, document: Document) -> Vec<u32> {
    let mut gate = ControllerGate::new(document).unwrap();
    let token = renderer.draw(&mut gate, &Labels::english()).unwrap();
    gate.presented(token).unwrap();
    renderer.pixels().to_vec()
}

#[test]
fn by_default_a_missing_glyph_still_refuses_the_whole_frame() {
    let mut renderer = renderer(MissingGlyphs::default());
    assert_eq!(renderer.missing_glyphs(), MissingGlyphs::Refuse);
    let before = pixels(&mut renderer, text("avant"));
    for document in [
        text("Fichier 漢字.txt"),
        table("漢字.txt"),
        screen(vec![tree_widget("漢字")]),
        tiles("漢字"),
    ] {
        let mut gate = ControllerGate::new(document).unwrap();
        assert_eq!(
            renderer.draw(&mut gate, &Labels::english()),
            Err(DrawError::MissingGlyph)
        );
        assert_eq!(renderer.pixels(), before.as_slice());
    }
}

#[test]
fn opted_in_each_missing_character_is_one_replacement_character() {
    // A missing character, with its combining mark or joined emoji, is
    // one replacement character: drawn exactly as U+FFFD would be.
    let cases = [
        ("Fichier 漢字.txt", format!("Fichier {R}{R}.txt")),
        ("a漢\u{301}b", format!("a{R}b")),
        ("👩\u{200D}💻 code", format!("{R} code")),
    ];
    for (missing, replaced) in cases {
        let mut a = renderer(MissingGlyphs::Replace);
        let mut b = renderer(MissingGlyphs::Replace);
        assert_eq!(
            pixels(&mut a, text(missing)),
            pixels(&mut b, text(&replaced)),
            "{missing:?}"
        );
    }
    // Never silently dropped: the replaced text differs from the text
    // without the missing characters.
    let mut a = renderer(MissingGlyphs::Replace);
    let mut b = renderer(MissingGlyphs::Replace);
    assert_ne!(
        pixels(&mut a, text("Fichier 漢字.txt")),
        pixels(&mut b, text("Fichier .txt"))
    );
}

#[test]
fn opted_in_rows_cells_and_tile_labels_are_replaced_and_cut_alike() {
    let long = "漢字".repeat(60);
    let cases = [
        (table("漢字.txt"), table(&format!("{R}{R}.txt"))),
        // Cut with an ellipsis at the same place.
        (table(&long), table(&R.repeat(120))),
        (
            screen(vec![tree_widget("写真 2026")]),
            screen(vec![tree_widget(&format!("{R}{R} 2026"))]),
        ),
        (tiles("漢"), tiles(R)),
    ];
    for (missing, replaced) in cases {
        let mut a = renderer(MissingGlyphs::Replace);
        let mut b = renderer(MissingGlyphs::Replace);
        assert!(pixels(&mut a, missing) == pixels(&mut b, replaced));
    }
}

#[test]
fn other_refusals_are_unchanged_when_opted_in() {
    let mut renderer = renderer(MissingGlyphs::Replace);
    for (document, expected) in [
        (text("漢 שלום"), DrawError::Bidirectional),
        (text("abc \u{202E}def"), DrawError::Bidirectional),
        (text("漢\u{1B}[2J"), DrawError::ControlCharacter),
        (table("a\nb"), DrawError::ControlCharacter),
    ] {
        let mut gate = ControllerGate::new(document).unwrap();
        assert_eq!(renderer.draw(&mut gate, &Labels::english()), Err(expected));
    }
}

#[test]
fn a_masked_fields_label_is_never_replaced() {
    let mut renderer = renderer(MissingGlyphs::Replace);
    let field = |label: &str| {
        screen(vec![Widget::SecretEntry {
            id: "field".into(),
            label: label.into(),
            repeat: Some(SecretRepeat::First),
            length: 3,
            cursor: true,
        }])
    };
    let mut gate = ControllerGate::new(field("Mot de passe 漢")).unwrap();
    assert_eq!(
        renderer.draw(&mut gate, &Labels::english()),
        Err(DrawError::MissingGlyph)
    );
    // The rest of the screen is still replaced afterwards.
    pixels(&mut renderer, field("Mot de passe"));
    pixels(&mut renderer, text("漢"));
}

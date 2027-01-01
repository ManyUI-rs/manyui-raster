//! Golden images: installer-like screens at the reference display (1280 ×
//! 800, virtio-gpu's default mode under QEMU) in light and dark, and at
//! 1024 × 768 and 1920 × 1080 in light, and two screens with a narrow
//! no-break space before the colon (MUI-049), and a tree, a table and
//! tiles at 800 × 600 in light and dark (MUI-053), and a table whose
//! missing glyphs are replaced, opted in, in light, and a form of text
//! entries at 1024 × 768 in light and dark (MUI-048), and text in both
//! directions, a right-to-left screen in Arabic and a left-to-right one
//! holding Hebrew and Arabic names, at 1024 × 768 in light and dark
//! (MUI-057), and right-to-left screens laid out mirrored, the
//! playground's Arabic settings example at 1024 × 768 and a tree at 800 ×
//! 600, in light and dark (UT-20), and the row menu of a file list,
//! below its row with a disabled entry and a destructive one after a rule
//! at 800 × 600 in light and dark, above its row and paged on a lower
//! canvas in light, and right to left in light and dark (MUI-068 CM-18),
//! and FileManager's browser with layout regions (MUI-070): side by side
//! on KMS at 1280 × 800 in light and dark, with `Aside` collapsed at 1024
//! × 768, one at a time at 800 × 600 (`Main`, the places after Shift+F6,
//! the preview shown read-only after F6), side by side under the desktop
//! rule at 1024 × 768, a focused splitter moved by Right, right to left
//! in Arabic at 1280 × 800 in light and dark, and stacked at 800 × 600
//! where the preview holds a warning, and the browser marked with the
//! initial focus on its places (MUI-075): one at a time at 800 × 600, the
//! same image as Shift+F6 to them, and side by side at 1280 × 800 on
//! their `focused` row, and a reply with a subject entry and two text
//! areas sharing the height left, the message focused and wrapped, the
//! notes empty, at 1024 × 768 in light and dark, and a long text area
//! scrolled to its caret, with an error, in light (MUI-059). Pixels are
//! compared exactly.
//!
//! Every text is shaped by harfrust since MUI-057 stage 4, Latin included,
//! so every golden changed once with it (one release note for the
//! products, whose own capture goldens change with the bump).
//!
//! The schemes are the built-in light and dark ones: they are not any
//! product's look, which comes from its brand style.
//!
//! `MANYUI_RASTER_UPDATE_GOLDENS=1 cargo test -p manyui-raster --test goldens`
//! rewrites them; a dependency bump that changes them is re-goldened in a
//! reviewed commit with before and after images.

use std::path::PathBuf;

use manyui_core::{
    Align, CheckState, Choice, Column, Direction, Document, FieldValue, IconLabels, ItemCommand,
    Labels, RegionRole, SecretRepeat, Shading, Shortcut, ShortcutKey, Sort, SortDirection,
    StandardCommand, StandardDecl, StepState, TableRow, Tile, Tone, TreeRow, Widget, Window,
};
use manyui_raster::{
    ControllerGate, Fonts, GraphicalRenderer, MissingGlyphs, RasterKey, SideBySide, Style, Target,
};

const FRENCH: Labels<'static> = Labels {
    unknown: "inconnu",
    not_provided: "absent",
    passed: "réussi",
    failed: "échoué",
    skipped: "ignoré",
    pending: "en attente",
    unavailable: "indisponible",
    warning: "Attention",
    caution: "à surveiller",
    critical: "critique",
    untrusted: "non vérifié",
    masked_field: "champ masqué",
    first_of_two: "1 sur 2",
    confirmation: "confirmation",
    empty: "vide",
    character: "caractère",
    characters: "caractères",
    cleared: "tout effacé",
    // A plain colon keeps this output unchanged (MUI-049).
    separator: ": ",
    ok: "OK",
    back: "Retour",
    key_ctrl: "Ctrl",
    key_shift: "Maj",
    key_alt: "Alt",
    key_delete: "Suppr",
    key_insert: "Inser",
    key_function: "F",
    copy: "Copier",
    cut: "Couper",
    paste: "Coller",
    menu_hints: "Entrée choisir, Échap fermer",
    menu_closed: "Menu fermé : l’écran a changé",
    regions: "Régions",
    status: "État",
    icons: IconLabels {
        folder: "dossier",
        file: "fichier",
        text: "texte",
        document: "document",
        image: "image",
        audio: "audio",
        video: "vidéo",
        archive: "archive",
        code: "code",
        executable: "exécutable",
        link: "lien",
        home: "dossier personnel",
        desktop: "bureau",
        downloads: "téléchargements",
        computer: "ordinateur",
        drive: "disque",
        removable: "disque amovible",
        network: "réseau",
        trash: "corbeille",
        unknown: "inconnu",
    },
};

/// French typography: a narrow no-break space before the colon (MUI-049).
const FRENCH_NNBSP: Labels<'static> = Labels {
    separator: "\u{202F}: ",
    ..FRENCH
};

fn text(id: &str, text: &str) -> Widget {
    Widget::Text {
        id: id.into(),
        text: text.into(),
    }
}

fn choice(id: &str, label: &str, enabled: bool) -> Widget {
    Widget::Choice(Choice {
        id: id.into(),
        label: label.into(),
        enabled,
    })
}

fn hints(text: &str) -> Widget {
    Widget::Text {
        id: "hints".into(),
        text: text.into(),
    }
}

fn document(id: &str, title: &str, children: Vec<Widget>, footer: Vec<Widget>) -> Document {
    Document::new(
        id.into(),
        title.into(),
        Widget::Group {
            id: "root".into(),
            label: String::new(),
            children,
        },
    )
    .unwrap()
    .with_footer(footer)
    .unwrap()
}

fn list(items: &[(&str, bool)]) -> Widget {
    Widget::Group {
        id: "list".into(),
        label: String::new(),
        children: items
            .iter()
            .enumerate()
            .map(|(index, (label, enabled))| choice(&format!("item-{index}"), label, *enabled))
            .collect(),
    }
}

fn screens() -> Vec<(&'static str, Document)> {
    vec![
        (
            "language",
            document(
                "language",
                "Langue",
                vec![
                    text("l0", "Choisissez la langue de l’installation."),
                    list(&[
                        ("Français", true),
                        ("English", true),
                        ("Deutsch", true),
                        ("Español", true),
                        ("Italiano", true),
                        ("Português", true),
                    ]),
                ],
                vec![hints("Flèches : choisir  Entrée : valider  Échap : retour")],
            ),
        ),
        (
            // Two options are a list, as six are: never two buttons
            // (MUI-051, the owner, 2026-12-20).
            "language-two",
            document(
                "language",
                "Langue",
                vec![
                    text("l0", "Choisissez la langue de l’installation."),
                    list(&[("Français", true), ("English", true)]),
                ],
                vec![hints("Flèches : choisir  Entrée : valider  Échap : retour")],
            ),
        ),
        (
            "disk",
            document(
                "disk",
                "Disque",
                vec![
                    text("l0", "Choisissez le disque où installer le système."),
                    Widget::Warning {
                        id: "l1".into(),
                        text: "Toutes les données du disque choisi seront effacées.".into(),
                    },
                    list(&[
                        ("nvme0n1 — Samsung 980, 1 To", true),
                        ("sda — Clé USB, 32 Go - support d’installation", false),
                        ("sdb — WD Blue, 2 To", true),
                        ("sdc — Crucial MX500, 500 Go", true),
                    ]),
                ],
                vec![hints("Flèches : choisir  Entrée : valider  Échap : retour")],
            ),
        ),
        (
            "plan",
            document(
                "plan",
                "Vérifier le plan",
                vec![
                    Widget::Field {
                        id: "f0".into(),
                        label: "Disque".into(),
                        value: FieldValue::Known("nvme0n1 — Samsung 980, 1 To".into()),
                    },
                    Widget::Field {
                        id: "f1".into(),
                        label: "Chiffrement".into(),
                        value: FieldValue::Known("LUKS2, phrase de passe".into()),
                    },
                    Widget::Field {
                        id: "f2".into(),
                        label: "Nom de la machine".into(),
                        value: FieldValue::NotProvided,
                    },
                    Widget::Check {
                        id: "c0".into(),
                        label: "Démarrage sécurisé".into(),
                        state: CheckState::Passed,
                    },
                    Widget::Check {
                        id: "c1".into(),
                        label: "Alimentation secteur".into(),
                        state: CheckState::Failed,
                    },
                    Widget::Warning {
                        id: "w".into(),
                        text: "nvme0n1 sera entièrement effacé.".into(),
                    },
                    choice("back", "Retour", true),
                    choice("go", "Installer", true),
                ],
                vec![hints("Tab : changer  Entrée : valider  Échap : retour")],
            )
            .with_action("back")
            .unwrap()
            .with_action("go")
            .unwrap(),
        ),
        (
            "running",
            document(
                "running",
                "Installation en cours",
                vec![
                    Widget::Step {
                        id: "s0".into(),
                        label: "Partitionner le disque".into(),
                        state: StepState::Done,
                    },
                    Widget::Step {
                        id: "s1".into(),
                        label: "Chiffrer la partition".into(),
                        state: StepState::Done,
                    },
                    Widget::Step {
                        id: "s2".into(),
                        label: "Copier le système".into(),
                        state: StepState::Started,
                    },
                    Widget::Progress {
                        id: "p".into(),
                        label: "Copie des fichiers".into(),
                        done: 1843,
                        total: Some(4096),
                        unit: Some("Mio".into()),
                    },
                    Widget::Elapsed {
                        id: "e".into(),
                        label: "Temps écoulé".into(),
                        seconds: 154,
                        running: true,
                        frame: 1,
                    },
                ],
                vec![Widget::Warning {
                    id: "pinned".into(),
                    text: "N’éteignez pas l’ordinateur.".into(),
                }],
            ),
        ),
        (
            "passphrase",
            document(
                "passphrase",
                "Phrase de passe",
                vec![
                    text(
                        "l0",
                        "La phrase de passe déverrouille le disque à chaque démarrage. \
                         Personne ne pourra la retrouver si elle est perdue.",
                    ),
                    Widget::Muted {
                        id: "l1".into(),
                        text: "Au moins 12 caractères ; les espaces comptent.".into(),
                    },
                ],
                vec![
                    Widget::SecretEntry {
                        id: "field".into(),
                        label: "Phrase de passe".into(),
                        repeat: Some(SecretRepeat::First),
                        length: 14,
                        cursor: true,
                    },
                    hints("Entrée : valider  Échap : retour"),
                ],
            ),
        ),
    ]
}

const LOGO: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="48" height="48" viewBox="0 0 48 48">
<rect x="2" y="2" width="44" height="44" rx="10" fill="#2f5d62"/>
<circle cx="24" cy="24" r="11" fill="none" stroke="#e8f1f0" stroke-width="5"/>
</svg>"##;

fn png_bytes(renderer: &GraphicalRenderer) -> (u32, u32, Vec<u8>) {
    let (width, height) = renderer.size();
    let rgb = renderer
        .pixels()
        .iter()
        .flat_map(|p| [(p >> 16) as u8, (p >> 8) as u8, *p as u8])
        .collect();
    (width, height, rgb)
}

fn write_png(path: &PathBuf, width: u32, height: u32, rgb: &[u8]) {
    let file = std::fs::File::create(path).unwrap();
    let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), width, height);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(rgb).unwrap();
}

fn read_png(path: &PathBuf) -> Option<(u32, u32, Vec<u8>)> {
    let file = std::fs::File::open(path).ok()?;
    let mut reader = png::Decoder::new(std::io::BufReader::new(file))
        .read_info()
        .ok()?;
    let mut buffer = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut buffer).ok()?;
    if info.color_type != png::ColorType::Rgb || info.bit_depth != png::BitDepth::Eight {
        return None;
    }
    buffer.truncate(info.buffer_size());
    Some((info.width, info.height, buffer))
}

#[test]
fn screens_match_their_golden_images() {
    let update = std::env::var_os("MANYUI_RASTER_UPDATE_GOLDENS").is_some();
    let directory = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/goldens");
    if update {
        std::fs::create_dir_all(&directory).unwrap();
    }
    let mut product = Style::light();
    product.product = Some("DesktopApp".into());
    let mut dark = Style::dark();
    dark.product = Some("DesktopApp".into());
    // A neutral test logo, not any product's.
    let mut logo = product.clone();
    logo.logo_svg = Some(LOGO.as_bytes().to_vec());
    let all: &[&str] = &[];
    let cases = [
        ("light", product.clone(), 1280, 800, all, FRENCH),
        ("dark", dark, 1280, 800, all, FRENCH),
        ("light", product.clone(), 1024, 768, all, FRENCH),
        ("light", product.clone(), 1920, 1080, all, FRENCH),
        ("logo-light", logo, 1280, 800, &["plan"], FRENCH),
        // The screens with a check and an elapsed time, whose labels meet
        // their values.
        (
            "nnbsp-light",
            product,
            1280,
            800,
            &["plan", "running"],
            FRENCH_NNBSP,
        ),
    ];
    let mut failures = Vec::new();
    for (scheme, style, width, height, only, labels) in cases {
        for (name, screen) in screens() {
            if !only.is_empty() && !only.contains(&name) {
                continue;
            }
            let mut renderer = GraphicalRenderer::new(
                Fonts::noto_sans().unwrap(),
                style.clone(),
                MissingGlyphs::Replace,
                width,
                height,
                None,
            )
            .unwrap();
            let mut gate = ControllerGate::new(screen).unwrap();
            let token = renderer
                .draw(&mut gate, &labels)
                .unwrap_or_else(|error| panic!("{name} {width}x{height}: {error:?}"));
            gate.presented(token).unwrap();
            let (w, h, rgb) = png_bytes(&renderer);
            let path = directory.join(format!("{name}-{scheme}-{width}x{height}.png"));
            if update {
                write_png(&path, w, h, &rgb);
            } else if read_png(&path) != Some((w, h, rgb)) {
                failures.push(path.display().to_string());
            }
        }
    }
    assert!(
        failures.is_empty(),
        "differs from its golden: {failures:#?}"
    );
}

fn column(header: &str, align: Align) -> Column {
    Column {
        header: header.into(),
        align,
    }
}

fn tree_row(id: &str, depth: usize, expandable: bool, expanded: bool, size: &str) -> TreeRow {
    TreeRow {
        id: id.into(),
        depth,
        expandable,
        expanded,
        cells: vec![id.rsplit('/').next().unwrap_or(id).to_owned(), size.into()],
    }
}

/// A home directory: the equivalent of the tiles, and the tree screen.
fn home_tree(focused: Option<&str>) -> Widget {
    Widget::Tree {
        id: "tree".into(),
        columns: vec![column("Nom", Align::Start), column("Taille", Align::End)],
        rows: vec![
            tree_row("/home", 0, true, true, "9,4 Go"),
            tree_row("/home/Documents", 1, true, true, "3,1 Go"),
            tree_row(
                "/home/Documents/rapport-annuel-2026-version-finale-relue.odt",
                2,
                false,
                false,
                "12 Mo",
            ),
            tree_row("/home/Documents/factures", 2, true, false, "220 Mo"),
            tree_row("/home/Images", 1, true, false, "4,8 Go"),
            tree_row("/home/Musique", 1, true, false, "1,2 Go"),
            tree_row("/home/notes.txt", 1, false, false, "4 Ko"),
        ],
        window: None,
        ancestors: Vec::new(),
        focused: focused.map(Into::into),
    }
}

fn collection_screens() -> Vec<(&'static str, Document)> {
    let table = Widget::Table {
        id: "types".into(),
        columns: vec![
            column("Type", Align::Start),
            column("Fichiers", Align::End),
            column("Taille", Align::End),
        ],
        sort: Some(Sort {
            column: 2,
            direction: SortDirection::Descending,
        }),
        rows: [
            ("video", "Vidéos", "38", "4,1 Go"),
            (
                "image",
                "Images et photographies de vacances",
                "2 114",
                "3,9 Go",
            ),
            ("archive", "Archives", "57", "812 Mo"),
            ("document", "Documents", "1 203", "640 Mo"),
            ("code", "Code source", "18 922", "301 Mo"),
            ("audio", "Audio", "412", "288 Mo"),
        ]
        .into_iter()
        .map(|(id, name, count, size)| TableRow {
            id: id.into(),
            cells: vec![name.into(), count.into(), size.into()],
        })
        .collect(),
        window: Some(Window {
            offset: 0,
            total: 14,
        }),
        focused: Some("image".into()),
    };
    // Tiles of every category, in frames with a band for their label.
    let tile = |id: &str, depth, frame, tone, (x, y, w, h)| Tile {
        id: id.into(),
        x,
        y,
        w,
        h,
        tone,
        depth,
        frame,
        label: Some(id.rsplit('/').next().unwrap_or(id).to_owned()),
        detail: Some(if frame { "3,1 Go" } else { "12 Mo" }.into()),
    };
    let mut tiles = vec![
        tile("/home", 0, true, Tone::Neutral, (0, 0, 10_000, 10_000)),
        tile(
            "/home/Documents",
            1,
            true,
            Tone::Neutral,
            (0, 700, 6_000, 9_300),
        ),
    ];
    for n in 0..6u16 {
        let (col, row) = (n % 2, n / 2);
        tiles.push(tile(
            &format!("/home/Documents/f{n}"),
            2,
            false,
            Tone::Category(n as u8),
            (col * 3_000, 1_400 + row * 2_866, 3_000, 2_866),
        ));
    }
    tiles.push(tile(
        "/home/Images",
        1,
        true,
        Tone::Neutral,
        (6_000, 700, 4_000, 9_300),
    ));
    for n in 0..6u16 {
        tiles.push(tile(
            &format!("/home/Images/i{n}"),
            2,
            false,
            if n == 5 {
                Tone::Warning
            } else {
                Tone::Category(6 + n as u8)
            },
            (
                6_000 + (n % 2) * 2_000,
                1_400 + (n / 2) * 2_866,
                2_000,
                2_866,
            ),
        ));
    }
    let treemap = Widget::Tiles {
        id: "tiles".into(),
        equivalent: "tree".into(),
        tiles,
        selected: Some("/home/Documents/f3".into()),
        shading: Shading::Flat,
        fallback: "Carte des fichiers".into(),
    };
    vec![
        (
            "tree",
            document(
                "tree",
                "Arborescence",
                vec![home_tree(Some(
                    "/home/Documents/rapport-annuel-2026-version-finale-relue.odt",
                ))],
                vec![],
            ),
        ),
        (
            "table",
            document("table", "Types de fichiers", vec![table], vec![]),
        ),
        (
            "tiles",
            document(
                "tiles",
                "Occupation du disque",
                vec![treemap, home_tree(None)],
                vec![],
            ),
        ),
    ]
}

#[test]
fn collections_match_their_golden_images() {
    let update = std::env::var_os("MANYUI_RASTER_UPDATE_GOLDENS").is_some();
    let directory = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/goldens");
    let mut failures = Vec::new();
    for (scheme, style) in [("light", Style::light()), ("dark", Style::dark())] {
        for (name, screen) in collection_screens() {
            let (width, height) = (800, 600);
            let mut renderer = GraphicalRenderer::new(
                Fonts::noto_sans().unwrap(),
                style.clone(),
                MissingGlyphs::Replace,
                width,
                height,
                None,
            )
            .unwrap();
            let mut gate = ControllerGate::new(screen).unwrap();
            let token = renderer
                .draw(&mut gate, &FRENCH)
                .unwrap_or_else(|error| panic!("{name}: {error:?}"));
            gate.presented(token).unwrap();
            let (w, h, rgb) = png_bytes(&renderer);
            let path = directory.join(format!("{name}-{scheme}-{width}x{height}.png"));
            if update {
                write_png(&path, w, h, &rgb);
            } else if read_png(&path) != Some((w, h, rgb)) {
                failures.push(path.display().to_string());
            }
        }
    }
    assert!(
        failures.is_empty(),
        "differs from its golden: {failures:#?}"
    );
}

/// File names no embedded font draws show one replacement character per
/// grapheme cluster (`MissingGlyphs::Replace`, the default since MUI-057
/// stage 4), in light.
#[test]
fn replaced_glyphs_match_their_golden_image() {
    let update = std::env::var_os("MANYUI_RASTER_UPDATE_GOLDENS").is_some();
    let path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/goldens/replaced-light-800x600.png");
    let rows = [
        ("a", "写真 2026", "4,8 Go"),
        ("b", "rapport-年次.odt", "12 Mo"),
        ("c", "notes.txt", "4 Ko"),
        (
            "d",
            "日本語のとても長いファイル名がここに続きますけれども最後まで.txt",
            "1 Ko",
        ),
    ];
    let table = Widget::Table {
        id: "files".into(),
        columns: vec![column("Nom", Align::Start), column("Taille", Align::End)],
        sort: None,
        rows: rows
            .iter()
            .map(|(id, name, size)| TableRow {
                id: (*id).into(),
                cells: vec![(*name).into(), (*size).into()],
            })
            .collect(),
        window: None,
        focused: Some("b".into()),
    };
    let screen = document("replaced", "Fichiers", vec![table], vec![]);
    let mut renderer = GraphicalRenderer::new(
        Fonts::noto_sans().unwrap(),
        Style::light(),
        MissingGlyphs::Replace,
        800,
        600,
        None,
    )
    .unwrap();
    renderer.set_missing_glyphs(MissingGlyphs::Replace);
    let mut gate = ControllerGate::new(screen).unwrap();
    let token = renderer.draw(&mut gate, &FRENCH).unwrap();
    gate.presented(token).unwrap();
    let (w, h, rgb) = png_bytes(&renderer);
    if update {
        write_png(&path, w, h, &rgb);
    } else {
        assert!(
            read_png(&path) == Some((w, h, rgb)),
            "differs from its golden: {}",
            path.display()
        );
    }
}

/// A pen test screen (MUI-055): strokes of varying width, a dot and a
/// stroke running off the area's edges, clipped inside its frame.
fn drawing_screen() -> Document {
    use manyui_core::{Stroke, StrokePoint};
    let point = |x: f32, y: f32, width: f32| StrokePoint { x, y, width };
    // A wave whose pressure rises then falls.
    let wave = Stroke {
        points: (0..=60)
            .map(|step| {
                let t = step as f32 / 60.0;
                let width = 1.0 - (2.0 * t - 1.0).abs();
                point(
                    0.05 + 0.9 * t,
                    0.3 + 0.15 * (t * std::f32::consts::TAU * 2.0).sin(),
                    width,
                )
            })
            .collect(),
    };
    // A light, even stroke.
    let line = Stroke {
        points: vec![point(0.1, 0.7, 0.1), point(0.5, 0.6, 0.1)],
    };
    // A tap.
    let dot = Stroke {
        points: vec![point(0.7, 0.7, 0.6)],
    };
    // Off two edges at full width: clipped to the area.
    let corner = Stroke {
        points: vec![point(0.8, 0.85, 0.5), point(1.0, 1.0, 1.0)],
    };
    let left = Stroke {
        points: vec![point(0.0, 0.2, 1.0), point(0.0, 0.9, 1.0)],
    };
    document(
        "pen",
        "Essai du stylet",
        vec![
            text("intro", "Dessinez dans la zone ci-dessous."),
            Widget::Drawing {
                id: "pad".into(),
                name: "Zone d’essai".into(),
                text: "5 traits, pression de 0,1 à 1".into(),
                strokes: vec![wave, line, dot, corner, left],
            },
        ],
        vec![],
    )
}

#[test]
fn a_drawing_matches_its_golden_images() {
    let update = std::env::var_os("MANYUI_RASTER_UPDATE_GOLDENS").is_some();
    let directory = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/goldens");
    let mut failures = Vec::new();
    for (scheme, style) in [("light", Style::light()), ("dark", Style::dark())] {
        let (width, height) = (800, 600);
        let mut renderer = GraphicalRenderer::new(
            Fonts::noto_sans().unwrap(),
            style,
            MissingGlyphs::Replace,
            width,
            height,
            None,
        )
        .unwrap();
        let mut gate = ControllerGate::new(drawing_screen()).unwrap();
        let token = renderer.draw(&mut gate, &FRENCH).unwrap();
        gate.presented(token).unwrap();
        let (w, h, rgb) = png_bytes(&renderer);
        let path = directory.join(format!("drawing-{scheme}-{width}x{height}.png"));
        if update {
            write_png(&path, w, h, &rgb);
        } else if read_png(&path) != Some((w, h, rgb)) {
            failures.push(path.display().to_string());
        }
    }
    assert!(
        failures.is_empty(),
        "differs from its golden: {failures:#?}"
    );
}

/// Two plant screens (MUI-056) holding one instrument of most stage-1
/// kinds, with ranges of every role, limits, a setpoint, markers, and
/// lamps on, blinking and off: the scales (dials, a tank, a thermometer),
/// then lamps, bars, digits, a KPI tile and a fill. Drawn tall (1024 ×
/// 3200), so that every instrument is in view.
fn instruments_screens() -> [Document; 2] {
    use manyui_core::{InstrumentKind, Range, RangeRole, TraitValue};
    let n = TraitValue::Number;
    let t = |text: &str| TraitValue::Text(text.into());
    let instrument = |id: &str,
                      kind: InstrumentKind,
                      (name, text, display): (&str, &str, Option<&str>),
                      ranges: Vec<Range>,
                      traits: Vec<(&str, TraitValue)>| Widget::Instrument {
        id: id.into(),
        kind,
        name: name.into(),
        text: text.into(),
        display: display.map(str::to_owned),
        ranges,
        traits: traits
            .into_iter()
            .map(|(name, value)| (name.to_owned(), value))
            .collect(),
    };
    let range = |from, to, role| Range { from, to, role };
    let scale = || {
        vec![
            range(0.0, 6.0, RangeRole::Normal),
            range(6.0, 8.0, RangeRole::Warning),
            range(8.0, 10.0, RangeRole::Alarm),
        ]
    };
    let mut scales = vec![
        instrument(
            "pressure",
            InstrumentKind::Gauge,
            ("Pression d’entrée", "4,2 bar, normale", Some("4,2 bar")),
            scale(),
            vec![
                ("value", n(4.2)),
                ("max", n(10.0)),
                ("ticks", n(10.0)),
                ("lo", n(1.0)),
                ("hi", n(7.0)),
                ("hihi", n(9.0)),
                ("setpoint", n(5.0)),
            ],
        ),
        instrument(
            "flow",
            InstrumentKind::Meter,
            ("Débit", "38 m³/h", Some("38 m³/h")),
            Vec::new(),
            vec![("value", n(38.0)), ("max", n(60.0)), ("ticks", n(6.0))],
        ),
        instrument(
            "speed",
            InstrumentKind::Gauge,
            ("Vitesse", "1 450 tr/min", Some("1 450 tr/min")),
            vec![range(1600.0, 1800.0, RangeRole::Alarm)],
            vec![
                ("value", n(1450.0)),
                ("max", n(1800.0)),
                ("variant", t("semicircular")),
            ],
        ),
        instrument(
            "level",
            InstrumentKind::Tank,
            ("Niveau", "1,2 m (bas 0,5 m, haut 4,5 m)", Some("1,2 m")),
            vec![
                range(0.0, 0.5, RangeRole::Alarm),
                range(4.5, 5.0, RangeRole::Warning),
            ],
            vec![
                ("value", n(1.2)),
                ("max", n(5.0)),
                ("lo", n(0.5)),
                ("hi", n(4.5)),
                ("markers", TraitValue::Array(vec![n(2.5)])),
            ],
        ),
        instrument(
            "temperature",
            InstrumentKind::Thermometer,
            ("Température", "62 °C", None),
            vec![range(80.0, 120.0, RangeRole::Warning)],
            vec![("value", n(62.0)), ("step", n(1.0))],
        ),
        instrument(
            "tower",
            InstrumentKind::Stacklight,
            ("Colonne lumineuse", "Défaut en cours, marche", None),
            Vec::new(),
            vec![
                (
                    "value",
                    TraitValue::Array(vec![t("blink"), t("off"), t("on")]),
                ),
                (
                    "labels",
                    TraitValue::Array(vec![t("Défaut"), t("Attention"), t("Marche")]),
                ),
            ],
        ),
        instrument(
            "pump",
            InstrumentKind::Led,
            ("Pompe 1", "En marche", Some("Marche")),
            Vec::new(),
            vec![("value", TraitValue::Bool(true))],
        ),
        instrument(
            "spare",
            InstrumentKind::Led,
            ("Pompe 2", "À l’arrêt", Some("Arrêt")),
            Vec::new(),
            vec![("value", TraitValue::Bool(false)), ("shape", t("square"))],
        ),
        instrument(
            "cells",
            InstrumentKind::Bargraph,
            ("Charge des lignes", "A 40 %, B 75 %, C 90 %", None),
            vec![range(80.0, 100.0, RangeRole::Alarm)],
            vec![
                ("value", TraitValue::Array(vec![n(40.0), n(75.0), n(90.0)])),
                ("bars", TraitValue::Array(vec![t("A"), t("B"), t("C")])),
                ("unit", t("%")),
            ],
        ),
        instrument(
            "counter",
            InstrumentKind::Sevensegment,
            ("Compteur", "12 345,6 m³", Some("12 345,6")),
            Vec::new(),
            vec![("value", n(12345.6))],
        ),
        instrument(
            "yield",
            InstrumentKind::Kpitile,
            (
                "Rendement",
                "92 %, 2 points au-dessus de l’objectif",
                Some("92 %"),
            ),
            Vec::new(),
            vec![("value", n(92.0)), ("target", n(90.0))],
        ),
        instrument(
            "valve",
            InstrumentKind::Fillslide,
            ("Ouverture de vanne", "35 %", None),
            Vec::new(),
            vec![("value", n(35.0)), ("unit", t("%")), ("step", n(1.0))],
        ),
    ];
    let lamps = scales.split_off(5);
    [
        document("scales", "Station de pompage", scales, vec![]),
        document("lamps", "Station de pompage", lamps, vec![]),
    ]
}

#[test]
fn instruments_match_their_golden_images() {
    let update = std::env::var_os("MANYUI_RASTER_UPDATE_GOLDENS").is_some();
    let directory = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/goldens");
    let mut failures = Vec::new();
    for (scheme, style) in [("light", Style::light()), ("dark", Style::dark())] {
        for screen in instruments_screens() {
            let (width, height) = (1024, 3200);
            let name = screen.screen_id().to_owned();
            let mut renderer = GraphicalRenderer::new(
                Fonts::noto_sans().unwrap(),
                style.clone(),
                MissingGlyphs::Replace,
                width,
                height,
                None,
            )
            .unwrap();
            let mut gate = ControllerGate::new(screen).unwrap();
            let token = renderer.draw(&mut gate, &FRENCH_NNBSP).unwrap();
            gate.presented(token).unwrap();
            assert!(renderer.targets().instrument_fallbacks().is_empty());
            let (w, h, rgb) = png_bytes(&renderer);
            let file = format!("instruments-{name}-{scheme}-{width}x{height}.png");
            let path = directory.join(file);
            if update {
                write_png(&path, w, h, &rgb);
            } else if read_png(&path) != Some((w, h, rgb)) {
                failures.push(path.display().to_string());
            }
        }
    }
    assert!(
        failures.is_empty(),
        "differs from its golden: {failures:#?}"
    );
}

/// A form (MUI-048): two text entries in the body, the first focused with
/// its caret in the middle, the second with an error; a footer entry whose
/// value is longer than its box, scrolled to show its caret at the end;
/// OK and Back.
fn text_entry_screen() -> Document {
    let entry = |id: &str, label: &str, value: &str, caret: u32| Widget::TextEntry {
        id: id.into(),
        label: label.into(),
        value: value.into(),
        caret,
        max_length: 200,
        enabled: true,
        error: None,
    };
    let mut host = entry("host", "Nom de la machine", "kmsconsole_01", 11);
    if let Widget::TextEntry { error, .. } = &mut host {
        *error = Some("Lettres, chiffres et traits d’union seulement.".into());
    }
    let comment = "Serveur de calcul du laboratoire, salle 214, baie 3, alimenté par \
                   l’onduleur B ; à redémarrer après chaque mise à jour du noyau.";
    let end = comment.chars().count() as u32;
    document(
        "text-entry",
        "Identité de la machine",
        vec![
            text("l0", "Nommez cette machine et son administrateur."),
            entry("user", "Administrateur", "the owner", 4),
            host,
        ],
        vec![
            entry("comment", "Commentaire", comment, end),
            hints("Tab : changer  Entrée : valider  Échap : retour"),
        ],
    )
    .with_ok()
    .with_back()
}

#[test]
fn a_form_with_text_entries_matches_its_golden_images() {
    let update = std::env::var_os("MANYUI_RASTER_UPDATE_GOLDENS").is_some();
    let directory = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/goldens");
    let mut failures = Vec::new();
    for (scheme, style) in [("light", Style::light()), ("dark", Style::dark())] {
        let (width, height) = (1024, 768);
        let mut renderer = GraphicalRenderer::new(
            Fonts::noto_sans().unwrap(),
            style,
            MissingGlyphs::Replace,
            width,
            height,
            None,
        )
        .unwrap();
        let mut gate = ControllerGate::new(text_entry_screen()).unwrap();
        let token = renderer.draw(&mut gate, &FRENCH_NNBSP).unwrap();
        gate.presented(token).unwrap();
        let (w, h, rgb) = png_bytes(&renderer);
        let path = directory.join(format!("text-entry-{scheme}-{width}x{height}.png"));
        if update {
            write_png(&path, w, h, &rgb);
        } else if read_png(&path) != Some((w, h, rgb)) {
            failures.push(path.display().to_string());
        }
    }
    assert!(
        failures.is_empty(),
        "differs from its golden: {failures:#?}"
    );
}

/// A text area of the reply screens (MUI-059).
fn text_area(id: &str, label: &str, value: &str, caret: u32) -> Widget {
    Widget::TextArea {
        id: id.into(),
        label: label.into(),
        value: value.into(),
        caret,
        anchor: caret,
        max_length: 100_000,
        max_lines: 1000,
        enabled: true,
        error: None,
        marks: Vec::new(),
    }
}

/// A reply (MUI-059): a subject entry, then the message, focused, its
/// paragraphs wrapped and its caret in the second one, then empty notes;
/// the two areas share the height left (TA-61); OK and Back.
fn text_area_screen() -> Document {
    let message = "Bonjour Claire,\n\nMerci pour les journaux de ce matin. La deuxième \
                   machine s’est arrêtée après la mise à jour de son noyau, et la première \
                   a tourné jusqu’à la coupure de courant de midi.\n\nPourrais-tu envoyer \
                   ceux de la troisième ?";
    let caret = message
        .find("La deuxième")
        .map_or(0, |at| message[..at].chars().count()) as u32;
    document(
        "text-area",
        "Répondre",
        vec![
            text("to", "À : Claire Martin"),
            Widget::TextEntry {
                id: "subject".into(),
                label: "Objet".into(),
                value: "Re: journaux du serveur".into(),
                caret: 0,
                max_length: 200,
                enabled: true,
                error: None,
            },
            text_area("message", "Message", message, caret),
            text_area("notes", "Notes", "", 0),
        ],
        vec![],
    )
    .with_initial_focus("message")
    .unwrap()
    .with_ok()
    .with_back()
}

/// A long text area scrolled to its caret at the end (MUI-059 TA-62),
/// focused, with an error, under a paragraph.
fn text_area_scrolled_screen() -> Document {
    let lines: Vec<String> = (1..=40)
        .map(|line| format!("Ligne {line} du journal : démarrage du service numéro {line}."))
        .collect();
    let value = lines.join("\n");
    let mut area = text_area("log", "Journal", &value, value.chars().count() as u32);
    if let Widget::TextArea { error, .. } = &mut area {
        *error = Some("Le journal dépasse la taille conseillée.".into());
    }
    document(
        "text-area-scrolled",
        "Journal de la machine",
        vec![text("l0", "Ajoutez une ligne à la fin du journal."), area],
        vec![],
    )
    .with_ok()
}

#[test]
fn text_areas_match_their_golden_images() {
    let update = std::env::var_os("MANYUI_RASTER_UPDATE_GOLDENS").is_some();
    let directory = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/goldens");
    let mut failures = Vec::new();
    let cases = [
        ("text-area", "light", Style::light(), text_area_screen()),
        ("text-area", "dark", Style::dark(), text_area_screen()),
        (
            "text-area-scrolled",
            "light",
            Style::light(),
            text_area_scrolled_screen(),
        ),
    ];
    for (name, scheme, style, screen) in cases {
        let (width, height) = (1024, 768);
        let mut renderer = GraphicalRenderer::new(
            Fonts::noto_sans().unwrap(),
            style,
            MissingGlyphs::Replace,
            width,
            height,
            None,
        )
        .unwrap();
        let mut gate = ControllerGate::new(screen).unwrap();
        let token = renderer.draw(&mut gate, &FRENCH_NNBSP).unwrap();
        gate.presented(token).unwrap();
        let (w, h, rgb) = png_bytes(&renderer);
        let path = directory.join(format!("{name}-{scheme}-{width}x{height}.png"));
        if update {
            write_png(&path, w, h, &rgb);
        } else if read_png(&path) != Some((w, h, rgb)) {
            failures.push(path.display().to_string());
        }
    }
    assert!(
        failures.is_empty(),
        "differs from its golden: {failures:#?}"
    );
}

/// Labels in Arabic, for the right-to-left screen.
const ARABIC: Labels<'static> = Labels {
    unavailable: "غير متاح",
    warning: "تنبيه",
    separator: ": ",
    ok: "موافق",
    back: "رجوع",
    ..FRENCH
};

/// A table of file names in both directions, as a file manager shows them.
fn names_table(id: &str, headers: (&str, &str), rows: &[(&str, &str, &str)]) -> Widget {
    Widget::Table {
        id: id.into(),
        columns: vec![
            column(headers.0, Align::Start),
            column(headers.1, Align::End),
        ],
        sort: None,
        rows: rows
            .iter()
            .map(|(id, name, size)| TableRow {
                id: (*id).into(),
                cells: vec![(*name).into(), (*size).into()],
            })
            .collect(),
        window: None,
        focused: Some(rows[1].0.into()),
    }
}

/// Text in both directions (MUI-057, UT-33): a right-to-left screen in
/// Arabic (`dir` rtl, `lang` ar), with marks, Arabic-Indic digits, Hebrew
/// and Latin file names and a text entry; and a left-to-right screen in
/// French holding Hebrew and Arabic names, a mixed-direction file name, an
/// emoji drawn as one U+FFFD, and the same override applied in a public
/// text and shown escaped in a text marked literal. The right-to-left
/// screen is laid out mirrored (UT-20): its table's name column on the
/// right, its entry's value from the box's right edge, its warning's
/// stripe on the right, the hints at the right edge, and OK left of Back.
fn unicode_screens() -> [(&'static str, Document, Labels<'static>); 2] {
    let entry = Widget::TextEntry {
        id: "device".into(),
        label: "اسم الجهاز".into(),
        value: "خادم-١٢".into(),
        caret: 7,
        max_length: 64,
        enabled: true,
        error: None,
    };
    let rtl = document(
        "rtl",
        "إعدادات القرص",
        vec![
            text("intro", "اختر القرص الذي سيُثبَّت عليه النظام."),
            names_table(
                "files",
                ("الاسم", "الحجم"),
                &[
                    ("a", "صور العائلة", "4,8 GB"),
                    ("b", "تقرير ٢٠٢٦.pdf", "١٢ MB"),
                    (
                        "c",
                        "\u{5EA}\u{5DE}\u{5D5}\u{5E0}\u{5D5}\u{5EA}.zip",
                        "3 MB",
                    ),
                    ("d", "notes-ملاحظات.txt", "4 KB"),
                ],
            ),
            entry,
            Widget::Warning {
                id: "erase".into(),
                text: "سيتم مسح كل البيانات على القرص.".into(),
            },
        ],
        vec![hints("Tab : تنقل  Enter : تأكيد")],
    )
    .with_dir(manyui_core::Direction::Rtl)
    .with_lang("ar")
    .unwrap()
    .with_ok()
    .with_back();
    let ltr = document(
        "ltr",
        "Fichiers partagés",
        vec![
            text("intro", "Noms de fichiers dans les deux sens :"),
            names_table(
                "files",
                ("Nom", "Taille"),
                &[
                    (
                        "a",
                        "\u{5E9}\u{5DC}\u{5D5}\u{5DD} \u{5E2}\u{5D5}\u{5DC}\u{5DD}.txt",
                        "2 Ko",
                    ),
                    ("b", "\u{5D3}\u{5D5}\u{5D7}-2024.pdf", "48 Ko"),
                    ("c", "تقرير ٣٤٥.odt", "1,2 Mo"),
                    ("d", "photo \u{1F4F7}.jpg", "3,1 Mo"),
                ],
            ),
            text("applied", "Modèle : ABC\u{202E}123-XY"),
            text("literal", "Modèle : ABC\u{202E}123-XY"),
            text("bell", "Une cloche : \u{7}, une tabulation :\u{9}fin."),
        ],
        vec![hints("Tab : changer  Entrée : valider")],
    )
    .with_lang("fr")
    .unwrap()
    .with_literal("literal")
    .unwrap()
    .with_ok();
    [("rtl", rtl, ARABIC), ("ltr", ltr, FRENCH)]
}

#[test]
fn text_in_both_directions_matches_its_golden_images() {
    let update = std::env::var_os("MANYUI_RASTER_UPDATE_GOLDENS").is_some();
    let directory = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/goldens");
    let mut failures = Vec::new();
    for (name, document, labels) in unicode_screens() {
        for (scheme, style) in [("light", Style::light()), ("dark", Style::dark())] {
            let (width, height) = (1024, 768);
            let mut renderer = GraphicalRenderer::new(
                Fonts::noto_sans().unwrap(),
                style,
                MissingGlyphs::Replace,
                width,
                height,
                None,
            )
            .unwrap();
            let mut gate = ControllerGate::new(document.clone()).unwrap();
            let token = renderer.draw(&mut gate, &labels).unwrap();
            gate.presented(token).unwrap();
            let (w, h, rgb) = png_bytes(&renderer);
            let path = directory.join(format!("unicode-{name}-{scheme}-{width}x{height}.png"));
            if update {
                write_png(&path, w, h, &rgb);
            } else if read_png(&path) != Some((w, h, rgb)) {
                failures.push(path.display().to_string());
            }
        }
    }
    assert!(
        failures.is_empty(),
        "differs from its golden: {failures:#?}"
    );
}

/// The playground's right-to-left example (`gallery/right-to-left.toml`,
/// its parameters as the playground fills them): an Arabic settings screen
/// (`dir` rtl, `lang` ar), two choices, and two fields whose values are
/// left to right, with OK and Back in the playground's English labels.
fn right_to_left_settings() -> Document {
    let field = |id: &str, label: &str, value: &str| Widget::Field {
        id: id.into(),
        label: label.into(),
        value: FieldValue::Known(value.into()),
    };
    Document::new(
        "language".into(),
        "الإعدادات".into(),
        Widget::Group {
            id: "main".into(),
            label: String::new(),
            children: vec![
                text("intro", "اختر لغة الواجهة."),
                choice("arabic", "العربية", true),
                choice("english", "English", true),
                field("version", "الإصدار", "1.2.0"),
                field("device", "اسم الجهاز", "node-a"),
            ],
        },
    )
    .unwrap()
    .with_dir(manyui_core::Direction::Rtl)
    .with_lang("ar")
    .unwrap()
    .with_ok()
    .with_back()
}

/// The home tree in a right-to-left document: indented leftwards, its
/// collapsed rows' triangles pointing left, its focused row cut and named
/// whole under the rows.
fn right_to_left_tree() -> Document {
    let mut tree = home_tree(Some(
        "/home/Documents/rapport-annuel-2026-version-finale-relue.odt",
    ));
    if let Widget::Tree { columns, .. } = &mut tree {
        *columns = vec![column("الاسم", Align::Start), column("الحجم", Align::End)];
    }
    document("tree", "شجرة الملفات", vec![tree], vec![])
        .with_dir(manyui_core::Direction::Rtl)
        .with_lang("ar")
        .unwrap()
}

#[test]
fn right_to_left_screens_match_their_golden_images() {
    let update = std::env::var_os("MANYUI_RASTER_UPDATE_GOLDENS").is_some();
    let directory = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/goldens");
    let cases = [
        (
            "right-to-left",
            right_to_left_settings(),
            Labels::english(),
            (1024, 768),
        ),
        ("tree-rtl", right_to_left_tree(), FRENCH, (800, 600)),
    ];
    let mut failures = Vec::new();
    for (name, document, labels, (width, height)) in cases {
        for (scheme, style) in [("light", Style::light()), ("dark", Style::dark())] {
            let mut renderer = GraphicalRenderer::new(
                Fonts::noto_sans().unwrap(),
                style,
                MissingGlyphs::Replace,
                width,
                height,
                None,
            )
            .unwrap();
            let mut gate = ControllerGate::new(document.clone()).unwrap();
            let token = renderer
                .draw(&mut gate, &labels)
                .unwrap_or_else(|error| panic!("{name}: {error:?}"));
            gate.presented(token).unwrap();
            let (w, h, rgb) = png_bytes(&renderer);
            let path = directory.join(format!("{name}-{scheme}-{width}x{height}.png"));
            if update {
                write_png(&path, w, h, &rgb);
            } else if read_png(&path) != Some((w, h, rgb)) {
                failures.push(path.display().to_string());
            }
        }
    }
    assert!(
        failures.is_empty(),
        "differs from its golden: {failures:#?}"
    );
}

/// The labels of the right-to-left row menu: Arabic, with the key names a
/// host gives.
const ARABIC_MENU: Labels<'static> = Labels {
    key_shift: "Shift",
    key_delete: "Del",
    key_insert: "Ins",
    copy: "نسخ",
    cut: "قص",
    paste: "لصق",
    menu_hints: "Enter للاختيار، Esc للإغلاق",
    menu_closed: "أُغلقت القائمة: تغيّرت الشاشة",
    ..ARABIC
};

/// A table of files, named and sized, whose row IDs are their positions.
fn menu_table(headers: (&str, &str), rows: &[(&str, &str)]) -> Widget {
    Widget::Table {
        id: "files".into(),
        columns: vec![
            column(headers.0, Align::Start),
            column(headers.1, Align::End),
        ],
        sort: None,
        rows: rows
            .iter()
            .enumerate()
            .map(|(index, (name, size))| TableRow {
                id: format!("file-{index}"),
                cells: vec![(*name).into(), (*size).into()],
            })
            .collect(),
        window: None,
        focused: None,
    }
}

/// `document` with the commands of its file list (MUI-068): Copy and
/// Paste, then the host's `labels` for RENAME on F2, OPEN, SHARE,
/// disabled, and TRASH on Delete, destructive, declared first.
fn with_menu_commands(document: Document, labels: [&str; 4]) -> Document {
    let [rename, open, share, trash] = labels;
    let command = |id: &str, label: &str| ItemCommand::new(id, label);
    let commands = vec![
        ItemCommand {
            destructive: true,
            shortcut: Some(Shortcut::new(ShortcutKey::Delete)),
            ..command("trash", trash)
        },
        ItemCommand {
            shortcut: Some(Shortcut::new(ShortcutKey::F(2))),
            ..command("rename", rename)
        },
        command("open", open),
        ItemCommand {
            enabled: false,
            ..command("share", share)
        },
    ];
    let standard = |command| StandardDecl {
        command,
        enabled: true,
        shortcut: None,
    };
    let standards = vec![
        standard(StandardCommand::Copy),
        standard(StandardCommand::Paste),
    ];
    document
        .with_item_commands("files", commands)
        .unwrap()
        .with_standard_commands("files", standards)
        .unwrap()
}

/// The French command labels of the file list.
const FRENCH_COMMANDS: [&str; 4] = ["Renommer", "Ouvrir", "Partager", "Mettre à la corbeille"];

/// A short file list: its first row's menu fits below it.
fn files_menu() -> Document {
    let rows = [
        ("rapport-annuel.odt", "2 Mo"),
        ("photos", "18 Mo"),
        ("notes.txt", "4 ko"),
    ];
    let table = menu_table(("Nom", "Taille"), &rows);
    let document = document("files", "Fichiers", vec![table], vec![]);
    with_menu_commands(document, FRENCH_COMMANDS)
}

/// A long file list: its last row's menu fits only above it.
fn long_files_menu() -> Document {
    let names: Vec<String> = (1..=30).map(|n| format!("photo-{n:03}.jpg")).collect();
    let rows: Vec<(&str, &str)> = names.iter().map(|name| (name.as_str(), "3 Mo")).collect();
    let table = menu_table(("Nom", "Taille"), &rows);
    let document = document("files", "Photos", vec![table], vec![]);
    with_menu_commands(document, FRENCH_COMMANDS)
}

/// The short file list in Arabic, right to left (UT-20).
fn right_to_left_files_menu() -> Document {
    let rows = [
        ("التقرير السنوي.odt", "2 MB"),
        ("الصور", "18 MB"),
        ("ملاحظات.txt", "4 KB"),
    ];
    let table = menu_table(("الاسم", "الحجم"), &rows);
    let document = document("files", "الملفات", vec![table], vec![])
        .with_dir(manyui_core::Direction::Rtl)
        .with_lang("ar")
        .unwrap();
    let names = ["إعادة التسمية", "فتح", "مشاركة", "نقل إلى المهملات"];
    with_menu_commands(document, names)
}

#[test]
fn row_menus_match_their_golden_images() {
    let update = std::env::var_os("MANYUI_RASTER_UPDATE_GOLDENS").is_some();
    let directory = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/goldens");
    // Each case: its name, the document, the keys pressed, each on the
    // frame before it, the labels, the canvas, and whether it is drawn in
    // the dark scheme too.
    let cases = [
        (
            "menu",
            files_menu(),
            vec![RasterKey::Menu],
            FRENCH,
            (800, 600),
            true,
        ),
        (
            "menu-above",
            long_files_menu(),
            vec![RasterKey::Bottom, RasterKey::Menu],
            FRENCH,
            (800, 600),
            false,
        ),
        // Lower than the menu: paged, the focused entry on the second
        // page.
        (
            "menu-paged",
            files_menu(),
            vec![RasterKey::Menu, RasterKey::Bottom],
            FRENCH,
            (480, 300),
            false,
        ),
        (
            "menu-rtl",
            right_to_left_files_menu(),
            vec![RasterKey::Menu, RasterKey::Next],
            ARABIC_MENU,
            (800, 600),
            true,
        ),
    ];
    let mut failures = Vec::new();
    for (name, document, keys, labels, (width, height), dark) in cases {
        let schemes = [("light", Style::light()), ("dark", Style::dark())];
        let count = if dark { 2 } else { 1 };
        for (scheme, style) in schemes.into_iter().take(count) {
            let mut renderer = GraphicalRenderer::new(
                Fonts::noto_sans().unwrap(),
                style,
                MissingGlyphs::Replace,
                width,
                height,
                None,
            )
            .unwrap();
            let mut gate = ControllerGate::new(document.clone()).unwrap();
            let token = renderer
                .draw(&mut gate, &labels)
                .unwrap_or_else(|error| panic!("{name}: {error:?}"));
            gate.presented(token).unwrap();
            for key in &keys {
                let outcome = gate.handle(key.clone());
                assert!(outcome.is_ok(), "{name} {key:?}: {outcome:?}");
                let token = renderer
                    .draw(&mut gate, &labels)
                    .unwrap_or_else(|error| panic!("{name} {key:?}: {error:?}"));
                gate.presented(token).unwrap();
            }
            let (w, h, rgb) = png_bytes(&renderer);
            let path = directory.join(format!("{name}-{scheme}-{width}x{height}.png"));
            if update {
                write_png(&path, w, h, &rgb);
            } else if read_png(&path) != Some((w, h, rgb)) {
                failures.push(path.display().to_string());
            }
        }
    }
    assert!(
        failures.is_empty(),
        "differs from its golden: {failures:#?}"
    );
}

/// The texts of FileManager's browser in one language (MUI-070).
struct BrowserTexts {
    title: &'static str,
    location: &'static str,
    path: &'static str,
    places: &'static str,
    files: &'static str,
    preview: &'static str,
    name: &'static str,
    details: &'static str,
    status: &'static str,
    warning: &'static str,
}

const FRENCH_BROWSER: BrowserTexts = BrowserTexts {
    title: "Dossier personnel",
    location: "Emplacement",
    path: "Chemin",
    places: "Raccourcis",
    files: "Fichiers",
    preview: "Aperçu",
    name: "Nom",
    details: "notes.txt, 4 Kio",
    status: "3 fichiers",
    warning: "Le disque est occupé",
};

const ARABIC_BROWSER: BrowserTexts = BrowserTexts {
    title: "المنزل",
    location: "الموقع",
    path: "المسار",
    places: "الأماكن",
    files: "الملفات",
    preview: "معاينة",
    name: "الاسم",
    details: "notes.txt: ٤ ك.ب",
    status: "٣ ملفات",
    warning: "القرص مشغول",
};

/// Labels in Arabic for the browser's region bar and footer.
const ARABIC_REGIONS: Labels<'static> = Labels {
    regions: "المناطق",
    status: "الحالة",
    ..ARABIC
};

/// A table of one column whose row IDs are their names.
fn name_table(id: &str, header: &str, rows: &[&str]) -> Widget {
    Widget::Table {
        id: id.into(),
        columns: vec![column(header, Align::Start)],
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

/// FileManager's browser in `texts`: a path bar (`Toolbar`), places
/// (`Navigation`), files (`Main`), a preview (`Aside`) and the footer as
/// its status, the preview holding a warning when `warned`.
fn browser(texts: &BrowserTexts, dir: Direction, warned: bool) -> Document {
    browser_on(texts, dir, warned, None)
}

/// [`browser`], the places' `focused` row `place` (MUI-024).
fn browser_on(texts: &BrowserTexts, dir: Direction, warned: bool, place: Option<&str>) -> Document {
    let path = Widget::TextEntry {
        id: "path".into(),
        label: texts.path.into(),
        value: "/home/user".into(),
        caret: 10,
        max_length: 1024,
        enabled: true,
        error: None,
    };
    let places = match name_table("place-list", texts.name, &["home", "music", "usb"]) {
        Widget::Table {
            id,
            columns,
            sort,
            rows,
            window,
            ..
        } => Widget::Table {
            id,
            columns,
            sort,
            rows,
            window,
            focused: place.map(Into::into),
        },
        other => other,
    };
    let rows = ["notes.txt", "photo.png", "report.pdf"];
    let files = name_table("file-list", texts.name, &rows);
    let mut preview = vec![text("details", texts.details)];
    if warned {
        preview.push(Widget::Warning {
            id: "busy".into(),
            text: texts.warning.into(),
        });
    }
    let group = |id: &str, label: &str, children: Vec<Widget>| Widget::Group {
        id: id.into(),
        label: label.into(),
        children,
    };
    let children = vec![
        group("bar", texts.location, vec![path]),
        group("places", texts.places, vec![places]),
        group("files", texts.files, vec![files]),
        group("preview", texts.preview, preview),
    ];
    let footer = vec![text("status", texts.status)];
    let document = document("browser", texts.title, children, footer);
    let document = match dir {
        Direction::Rtl => document.with_dir(dir).with_lang("ar").unwrap(),
        _ => document.with_dir(dir),
    };
    let roles = [
        ("bar", RegionRole::Toolbar),
        ("places", RegionRole::Navigation),
        ("files", RegionRole::Main),
        ("preview", RegionRole::Aside),
    ];
    document.with_regions(&roles).unwrap()
}

#[test]
fn regions_match_their_golden_images() {
    let update = std::env::var_os("MANYUI_RASTER_UPDATE_GOLDENS").is_some();
    let directory = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/goldens");
    let french = || browser(&FRENCH_BROWSER, Direction::Ltr, false);
    let arabic = browser(&ARABIC_BROWSER, Direction::Rtl, false);
    let warned = browser(&FRENCH_BROWSER, Direction::Ltr, true);
    // Back from a question, the initial focus on the places (MUI-075
    // IF-16, IF-17): one at a time, as Shift+F6 draws them; side by side,
    // on their `focused` row.
    let marked = |place: Option<&str>| {
        browser_on(&FRENCH_BROWSER, Direction::Ltr, false, place)
            .with_initial_focus("place-list")
            .unwrap()
    };
    // The places' splitter, the region after the path bar.
    let splitter = RasterKey::Point(Target::Splitter(1));
    // Each case: its name, the document, the keys pressed, each on the
    // frame before it, the labels, the canvas, the rule, and whether it
    // is drawn in the dark scheme too.
    let cases = [
        (
            "regions",
            french(),
            vec![],
            FRENCH,
            (1280, 800),
            SideBySide::Kms,
            true,
        ),
        (
            "regions",
            french(),
            vec![],
            FRENCH,
            (1024, 768),
            SideBySide::Kms,
            false,
        ),
        (
            "regions",
            french(),
            vec![],
            FRENCH,
            (800, 600),
            SideBySide::Kms,
            false,
        ),
        (
            "regions-places",
            french(),
            vec![RasterKey::PreviousRegion],
            FRENCH,
            (800, 600),
            SideBySide::Kms,
            false,
        ),
        (
            "regions-preview",
            french(),
            vec![RasterKey::NextRegion],
            FRENCH,
            (800, 600),
            SideBySide::Kms,
            false,
        ),
        (
            "regions-places",
            marked(None),
            vec![],
            FRENCH,
            (800, 600),
            SideBySide::Kms,
            false,
        ),
        (
            "regions-marked",
            marked(Some("music")),
            vec![],
            FRENCH,
            (1280, 800),
            SideBySide::Kms,
            false,
        ),
        (
            "regions-expanded",
            french(),
            vec![],
            FRENCH,
            (1024, 768),
            SideBySide::Expanded,
            false,
        ),
        (
            "regions-splitter",
            french(),
            vec![splitter, RasterKey::Right],
            FRENCH,
            (1280, 800),
            SideBySide::Kms,
            false,
        ),
        (
            "regions-rtl",
            arabic,
            vec![],
            ARABIC_REGIONS,
            (1280, 800),
            SideBySide::Kms,
            true,
        ),
        (
            "regions-stacked",
            warned,
            vec![],
            FRENCH,
            (800, 600),
            SideBySide::Kms,
            false,
        ),
    ];
    let mut failures = Vec::new();
    for (name, document, keys, labels, (width, height), rule, dark) in cases {
        let schemes = [("light", Style::light()), ("dark", Style::dark())];
        let count = if dark { 2 } else { 1 };
        for (scheme, style) in schemes.into_iter().take(count) {
            let mut renderer = GraphicalRenderer::new(
                Fonts::noto_sans().unwrap(),
                style,
                MissingGlyphs::Replace,
                width,
                height,
                None,
            )
            .unwrap();
            renderer.set_side_by_side(rule);
            let mut gate = ControllerGate::new(document.clone()).unwrap();
            let token = renderer
                .draw(&mut gate, &labels)
                .unwrap_or_else(|error| panic!("{name}: {error:?}"));
            gate.presented(token).unwrap();
            for key in &keys {
                let outcome = gate.handle(key.clone());
                assert!(outcome.is_ok(), "{name} {key:?}: {outcome:?}");
                let token = renderer
                    .draw(&mut gate, &labels)
                    .unwrap_or_else(|error| panic!("{name} {key:?}: {error:?}"));
                gate.presented(token).unwrap();
            }
            let (w, h, rgb) = png_bytes(&renderer);
            let path = directory.join(format!("{name}-{scheme}-{width}x{height}.png"));
            if update {
                write_png(&path, w, h, &rgb);
            } else if read_png(&path) != Some((w, h, rgb)) {
                failures.push(path.display().to_string());
            }
        }
    }
    assert!(
        failures.is_empty(),
        "differs from its golden: {failures:#?}"
    );
}

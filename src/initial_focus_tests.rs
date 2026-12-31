// SPDX-FileCopyrightText: 2026 ManyUI-rs contributors
// SPDX-License-Identifier: MIT

//! The initial focus chosen by the host (MUI-075 IF-27): a new screen
//! starts on it, before `first_focus()` (IF-11), the row of a tree or
//! table staying its `focused`; the region holding it is shown, one at a
//! time too, and active, F6 then reaching `Main`'s first zone (IF-16,
//! IF-17); the first frame opens at the top (IF-18); a revision never
//! moves the focus to it (IF-12); a key acts there only once a frame has
//! shown it (IF-19). A document without the mark starts as before.

use super::*;
use manyui_core::{Align, Choice, Column, RegionRole, Select, TableRow, TextEdit};
use manyui_gate::{Controller, GateError};

fn renderer(width: u32, height: u32) -> GraphicalRenderer {
    GraphicalRenderer::new(
        Fonts::noto_sans().unwrap(),
        Style::light(),
        MissingGlyphs::Replace,
        width,
        height,
        None,
    )
    .unwrap()
}

/// Draw the gate's document and present the frame.
fn show(renderer: &mut GraphicalRenderer, gate: &mut ControllerGate) {
    let token = renderer.draw(gate, &Labels::english()).unwrap();
    gate.presented(token).unwrap();
}

/// `key` on the frame on screen, then the next frame presented.
fn press(
    renderer: &mut GraphicalRenderer,
    gate: &mut ControllerGate,
    key: RasterKey,
) -> RasterOutcome {
    let outcome = gate.handle(key.clone());
    let outcome = outcome.unwrap_or_else(|error| panic!("{key:?}: {error:?}"));
    show(renderer, gate);
    outcome
}

fn focus_key(renderer: &GraphicalRenderer) -> String {
    renderer.accessibility().focus().unwrap().key.clone()
}

fn has(renderer: &GraphicalRenderer, target: Target) -> bool {
    renderer.targets().rect(target).is_some()
}

fn group(id: &str, label: &str, children: Vec<Widget>) -> Widget {
    Widget::Group {
        id: id.into(),
        label: label.into(),
        children,
    }
}

fn table(id: &str, rows: &[&str], focused: Option<&str>) -> Widget {
    Widget::Table {
        id: id.into(),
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
        focused: focused.map(Into::into),
    }
}

fn choice(id: &str, label: &str) -> Widget {
    Widget::Choice(Choice {
        id: id.into(),
        label: label.into(),
        enabled: true,
    })
}

fn text(id: &str, text: &str) -> Widget {
    Widget::Text {
        id: id.into(),
        text: text.into(),
    }
}

fn entry(id: &str, label: &str) -> Widget {
    Widget::TextEntry {
        id: id.into(),
        label: label.into(),
        value: "/home/user".into(),
        caret: 10,
        max_length: 1024,
        enabled: true,
        error: None,
    }
}

/// The regions' indices in document order.
const PLACES: usize = 1;
const FILES: usize = 2;
const PREVIEW: usize = 3;

/// FileManager's browser, screen instance `screen`: a path bar
/// (`Toolbar`), the places (`Navigation`) holding `places` with their
/// `focused` row, the files (`Main`) with `extra` after their table, a
/// preview (`Aside`) with a Share choice, and a status footer.
fn browser_with(
    screen: &str,
    places: &[&str],
    focused: Option<&str>,
    extra: Vec<Widget>,
) -> Document {
    let files = table("file-list", &["notes.txt", "photo.png", "report.pdf"], None);
    let mut files = vec![files];
    files.extend(extra);
    let root = group(
        "root",
        "",
        vec![
            group("bar", "Location", vec![entry("path", "Path")]),
            group(
                "places",
                "Places",
                vec![table("place-list", places, focused)],
            ),
            group("files", "Files", files),
            group(
                "preview",
                "Preview",
                vec![
                    text("details", "notes.txt: 4 KiB"),
                    choice("share", "Share"),
                ],
            ),
        ],
    );
    let roles = [
        ("bar", RegionRole::Toolbar),
        ("places", RegionRole::Navigation),
        ("files", RegionRole::Main),
        ("preview", RegionRole::Aside),
    ];
    Document::new(screen.into(), "Home".into(), root)
        .unwrap()
        .with_revision(1)
        .with_footer(vec![text("status", "3 files")])
        .unwrap()
        .with_regions(&roles)
        .unwrap()
}

fn browser(screen: &str) -> Document {
    browser_with(
        screen,
        &["home", "music", "server-1"],
        Some("music"),
        Vec::new(),
    )
}

/// An erase confirmation whose first choice is the destructive one, and
/// Back a safe choice after it (IF-20).
fn erase_question() -> Document {
    let root = group(
        "root",
        "",
        vec![
            text("text", "Erase every partition of the disk?"),
            choice("erase", "Erase the disk"),
            choice("back", "Back"),
        ],
    );
    Document::new("erase-1".into(), "Erase the disk?".into(), root).unwrap()
}

/// Installer's rule (2026-12-28): a document marked with the initial focus
/// on a safe choice, Back, whose first choice is a destructive Erase,
/// starts on Back after `RasterController::new`, never on Erase, and so
/// does every way the gate builds a new screen without a host's choice.
#[test]
fn a_safe_choice_marked_is_focused_never_the_destructive_first_one() {
    let plain = erase_question();
    // Without the mark, the controller's own first focus is the first
    // enabled choice, as before.
    assert_eq!(
        RasterController::new(&plain).focused_choice(),
        Some("erase")
    );
    let doc = plain.with_initial_focus("back").unwrap();
    assert_eq!(doc.initial_focus(), Some("back"));

    let c = RasterController::new(&doc);
    assert_eq!(c.focused_choice(), Some("back"));
    assert_ne!(c.focused_choice(), Some("erase"));

    // The gate's new screens: `None` is no choice from the host, and the
    // mark stands (IF-14).
    let gate = ControllerGate::new(doc.clone()).unwrap();
    assert_eq!(gate.focused_choice(), Some("back"));
    let gate = ControllerGate::new_focused(doc.clone(), None).unwrap();
    assert_eq!(gate.focused_choice(), Some("back"));
    let mut gate = ControllerGate::new(browser("browser-1")).unwrap();
    gate.replace_document_focused(doc.clone(), None).unwrap();
    assert_eq!(gate.focused_choice(), Some("back"));
    let mut gate = ControllerGate::new(browser("browser-1")).unwrap();
    gate.replace_document(doc.clone());
    assert_eq!(gate.focused_choice(), Some("back"));
    // A host's focused choice still wins over the mark (IF-13, IF-14).
    let gate = ControllerGate::new_focused(doc.clone(), Some("erase")).unwrap();
    assert_eq!(gate.focused_choice(), Some("erase"));

    // Drawn, Enter selects Back, and the frame's focus is on it.
    let mut r = renderer(1280, 800);
    let mut gate = ControllerGate::new_focused(doc, None).unwrap();
    show(&mut r, &mut gate);
    assert_eq!(focus_key(&r), "choice:back");
    assert_eq!(
        press(&mut r, &mut gate, RasterKey::Activate),
        RasterOutcome::Select(Select {
            screen_id: "erase-1".into(),
            choice_id: "back".into(),
        })
    );
}

/// IF-19: arriving on the mark acts on nothing: before a frame has shown
/// it, Enter gives nothing, on a screen without regions and with them.
#[test]
fn enter_acts_on_the_mark_only_once_a_frame_has_shown_it() {
    let question = erase_question().with_initial_focus("back").unwrap();
    let shared = browser("browser-2").with_initial_focus("share").unwrap();
    for (doc, id) in [(question, "back"), (shared, "share")] {
        let mut c = RasterController::new(&doc);
        assert_eq!(
            c.handle(&doc, RasterKey::Activate),
            Ok(RasterOutcome::Continue)
        );
        assert_eq!(c.focused_choice(), Some(id));

        let mut r = renderer(1280, 800);
        let mut gate = ControllerGate::new(doc.clone()).unwrap();
        show(&mut r, &mut gate);
        assert_eq!(focus_key(&r), format!("choice:{id}"));
        assert_eq!(
            press(&mut r, &mut gate, RasterKey::Activate),
            RasterOutcome::Select(Select {
                screen_id: doc.screen_id().into(),
                choice_id: id.into(),
            })
        );
    }
    // Without the mark, nothing changes: the controller alone acts.
    let plain = erase_question();
    let mut c = RasterController::new(&plain);
    assert!(matches!(
        c.handle(&plain, RasterKey::Activate),
        Ok(RasterOutcome::Select(_))
    ));
}

/// IF-11, IF-16, IF-17, IF-32: FileManager's case, back from a question
/// to a browser marked on its places tree, the row its `focused`. One at a
/// time at 800 × 600, the places are shown and `Main` is named in the
/// region bar; F6 then reaches `Main`'s first zone, and Shift+F6 the row
/// the places last had.
#[test]
fn back_from_a_question_the_places_have_the_focus_one_at_a_time() {
    let mut r = renderer(800, 600);
    let mut gate = ControllerGate::new(browser("browser-1")).unwrap();
    show(&mut r, &mut gate);
    assert_eq!(gate.focused_item(), Some(("file-list", "notes.txt")));
    let question = erase_question().with_initial_focus("back").unwrap();
    gate.replace_document_focused(question, None).unwrap();
    show(&mut r, &mut gate);
    assert_eq!(gate.focused_choice(), Some("back"));

    let doc = browser("browser-2")
        .with_initial_focus("place-list")
        .unwrap();
    gate.replace_document_focused(doc, None).unwrap();
    assert_eq!(gate.focused_item(), Some(("place-list", "music")));
    show(&mut r, &mut gate);
    assert_eq!(focus_key(&r), "item:place-list/music");
    assert!(!has(&r, Target::Region(PLACES)));
    assert!(has(&r, Target::Region(FILES)));
    assert!(has(&r, Target::Region(PREVIEW)));

    press(&mut r, &mut gate, RasterKey::NextRegion);
    assert_eq!(gate.focused_item(), Some(("file-list", "notes.txt")));
    assert!(has(&r, Target::Region(PLACES)));
    press(&mut r, &mut gate, RasterKey::PreviousRegion);
    assert_eq!(gate.focused_item(), Some(("place-list", "music")));
}

/// IF-17, IF-32: side by side at 1280 × 800, the places are the active
/// region: their row has the focus, the frame opens at the top (IF-18),
/// and F6 moves from them to `Main`, Shift+F6 to the path bar.
#[test]
fn back_from_a_question_the_places_are_active_side_by_side() {
    let doc = browser("browser-2")
        .with_initial_focus("place-list")
        .unwrap();
    let mut r = renderer(1280, 800);
    let mut gate = ControllerGate::new_focused(doc.clone(), None).unwrap();
    show(&mut r, &mut gate);
    assert_eq!(focus_key(&r), "item:place-list/music");
    assert!(has(&r, Target::Splitter(PLACES)));
    press(&mut r, &mut gate, RasterKey::NextRegion);
    assert_eq!(gate.focused_item(), Some(("file-list", "notes.txt")));

    let mut gate = ControllerGate::new_focused(doc, None).unwrap();
    show(&mut r, &mut gate);
    press(&mut r, &mut gate, RasterKey::PreviousRegion);
    assert_eq!(focus_key(&r), "widget:path");
    press(&mut r, &mut gate, RasterKey::NextRegion);
    assert_eq!(focus_key(&r), "item:place-list/music");
}

/// IF-17: LR-19's memory starts with the mark as its region's last zone:
/// marked on `Main`'s Open choice, after its file table, the person
/// clicks a place, then F6 into `Main` comes back to Open, not to the
/// table, `Main`'s first zone.
#[test]
fn the_memory_of_a_region_starts_with_the_mark() {
    let open = vec![choice("open", "Open")];
    let places = ["home", "music", "server-1"];
    let doc = browser_with("browser-2", &places, None, open.clone());
    let mut r = renderer(1280, 800);
    let mut gate = ControllerGate::new(doc).unwrap();
    show(&mut r, &mut gate);
    assert_eq!(focus_key(&r), "item:file-list/notes.txt");
    let place = Target::Item {
        collection: 0,
        index: 1,
    };
    press(&mut r, &mut gate, RasterKey::Point(place));
    assert_eq!(gate.focused_item(), Some(("place-list", "music")));
    press(&mut r, &mut gate, RasterKey::NextRegion);
    assert_eq!(focus_key(&r), "item:file-list/notes.txt");

    let doc = browser_with("browser-3", &places, None, open)
        .with_initial_focus("open")
        .unwrap();
    let mut gate = ControllerGate::new(doc).unwrap();
    show(&mut r, &mut gate);
    assert_eq!(focus_key(&r), "choice:open");
    press(&mut r, &mut gate, RasterKey::Point(place));
    assert_eq!(gate.focused_item(), Some(("place-list", "music")));
    press(&mut r, &mut gate, RasterKey::NextRegion);
    assert_eq!(focus_key(&r), "choice:open");
}

/// IF-11 on a screen without regions: the mark comes before the
/// renderer's own first focus, the first table, whose row stays the
/// widget's `focused`; a mark on a choice leaves the tables.
#[test]
fn without_regions_a_marked_table_comes_first() {
    let root = group(
        "root",
        "",
        vec![
            table("disks", &["sda", "sdb"], Some("sdb")),
            table("parts", &["sda1", "sda2"], Some("sda2")),
            choice("erase", "Erase"),
            choice("next", "Next"),
        ],
    );
    let plain = Document::new("disks".into(), "Disks".into(), root).unwrap();
    let c = RasterController::new(&plain);
    assert_eq!(c.focused_item(), Some(("disks", "sdb")));

    let doc = plain.clone().with_initial_focus("parts").unwrap();
    let c = RasterController::new(&doc);
    assert_eq!(c.focused_item(), Some(("parts", "sda2")));
    let mut r = renderer(1024, 768);
    let mut gate = ControllerGate::new_focused(doc.clone(), None).unwrap();
    show(&mut r, &mut gate);
    assert_eq!(focus_key(&r), "item:parts/sda2");
    // Enter acts on the row, never on a choice.
    let outcome = press(&mut r, &mut gate, RasterKey::Activate);
    assert!(
        matches!(&outcome, RasterOutcome::Intent(intent) if intent.widget == "parts"),
        "{outcome:?}"
    );

    let doc = plain.with_initial_focus("next").unwrap();
    let c = RasterController::new(&doc);
    assert_eq!(c.focused_choice(), Some("next"));
    assert_eq!(c.focused_item(), None);
}

/// IF-11, IF-17, IF-32: a mark on the entry of the path bar focuses it,
/// and typing edits it; F6 moves on to the places.
#[test]
fn a_marked_entry_in_the_toolbar_takes_the_focus() {
    let doc = browser("browser-2").with_initial_focus("path").unwrap();
    let mut r = renderer(800, 600);
    let mut gate = ControllerGate::new_focused(doc, None).unwrap();
    assert_eq!(gate.focused_item(), None);
    show(&mut r, &mut gate);
    assert_eq!(focus_key(&r), "widget:path");
    assert!(!r.accessibility().get("widget:path").unwrap().offscreen);
    let edit = RasterKey::Edit(TextEdit::Insert("s".into()));
    assert!(matches!(
        press(&mut r, &mut gate, edit),
        RasterOutcome::Entry(_)
    ));
    press(&mut r, &mut gate, RasterKey::NextRegion);
    assert_eq!(gate.focused_item(), Some(("place-list", "music")));
}

/// IF-17: a mark on an entry of the footer is in no region: the footer
/// holds the focus, and F6 moves from it to the first region.
#[test]
fn a_marked_entry_in_the_footer_is_in_no_region() {
    let doc = browser("browser-2")
        .with_footer(vec![entry("search", "Search")])
        .unwrap()
        .with_initial_focus("search")
        .unwrap();
    let mut r = renderer(1280, 800);
    let mut gate = ControllerGate::new(doc).unwrap();
    show(&mut r, &mut gate);
    assert_eq!(focus_key(&r), "widget:search");
    press(&mut r, &mut gate, RasterKey::NextRegion);
    assert_eq!(focus_key(&r), "widget:path");
    // Back to the footer, to the zone it last had.
    press(&mut r, &mut gate, RasterKey::PreviousRegion);
    assert_eq!(focus_key(&r), "widget:search");
}

/// IF-16: a choice in a region the renderer collapsed for lack of room
/// (the preview, at 800 × 600) is shown for the mark, `Main` named in the
/// region bar, and Enter selects it once shown.
#[test]
fn a_marked_choice_in_a_region_collapsed_for_room_is_shown() {
    let plain = browser("browser-2");
    let mut r = renderer(800, 600);
    let mut gate = ControllerGate::new(plain.clone()).unwrap();
    show(&mut r, &mut gate);
    assert!(has(&r, Target::Region(PREVIEW)));

    let doc = plain.with_initial_focus("share").unwrap();
    let mut gate = ControllerGate::new_focused(doc, None).unwrap();
    show(&mut r, &mut gate);
    assert_eq!(focus_key(&r), "choice:share");
    assert!(!has(&r, Target::Region(PREVIEW)));
    assert!(has(&r, Target::Region(FILES)));
    assert_eq!(
        press(&mut r, &mut gate, RasterKey::Activate),
        RasterOutcome::Select(Select {
            screen_id: "browser-2".into(),
            choice_id: "share".into(),
        })
    );
}

/// IF-06: a mark on an empty table, after the last server was forgotten:
/// the places have the focus, no row does, and Enter and the arrows act on
/// nothing; F6 moves on.
#[test]
fn a_marked_empty_table_takes_the_focus_and_enter_acts_on_nothing() {
    let doc = browser_with("browser-2", &[], None, Vec::new())
        .with_initial_focus("place-list")
        .unwrap();
    let mut r = renderer(800, 600);
    let mut gate = ControllerGate::new_focused(doc, None).unwrap();
    show(&mut r, &mut gate);
    assert_eq!(gate.focused_item(), None);
    assert!(!has(&r, Target::Region(PLACES)));
    assert!(has(&r, Target::Region(FILES)));
    for key in [RasterKey::Activate, RasterKey::Next, RasterKey::Previous] {
        assert_eq!(press(&mut r, &mut gate, key), RasterOutcome::Continue);
        assert_eq!(gate.focused_item(), None);
    }
    press(&mut r, &mut gate, RasterKey::NextRegion);
    assert_eq!(gate.focused_item(), Some(("file-list", "notes.txt")));
}

/// IF-12: a revision of the screen on display, with the mark changed,
/// removed or kept, never moves the focus.
#[test]
fn a_revision_never_moves_the_focus_to_the_mark() {
    let doc = browser("browser-2")
        .with_initial_focus("place-list")
        .unwrap();
    let mut r = renderer(1280, 800);
    let mut gate = ControllerGate::new(doc).unwrap();
    show(&mut r, &mut gate);
    press(&mut r, &mut gate, RasterKey::NextRegion);
    assert_eq!(gate.focused_item(), Some(("file-list", "notes.txt")));
    for (revision, mark) in [(2, Some("path")), (3, None), (4, Some("place-list"))] {
        let next = browser("browser-2").with_revision(revision);
        let next = match mark {
            Some(id) => next.with_initial_focus(id).unwrap(),
            None => next,
        };
        gate.replace_document_focused(next, None).unwrap();
        show(&mut r, &mut gate);
        assert_eq!(
            gate.focused_item(),
            Some(("file-list", "notes.txt")),
            "{revision}"
        );
        assert_eq!(focus_key(&r), "item:file-list/notes.txt", "{revision}");
    }
}

/// IF-02: a document without the mark starts where it did: `Main`'s first
/// zone on a screen with regions, the first table without them.
#[test]
fn without_the_mark_the_first_focus_is_unchanged() {
    let doc = browser("browser-2");
    assert_eq!(doc.initial_focus(), None);
    let mut r = renderer(800, 600);
    let mut gate = ControllerGate::new_focused(doc.clone(), None).unwrap();
    show(&mut r, &mut gate);
    assert_eq!(gate.focused_item(), Some(("file-list", "notes.txt")));
    assert_eq!(gate.focused_choice(), None);
    assert!(has(&r, Target::Region(PLACES)));
}

/// IF-14, IF-20: a mark on a text entry, or on a tree or table, leaves
/// the list without a cursor, as the host's `None` did: Enter in the entry
/// never selects the first choice, a destructive one here; Tab into the
/// list puts the cursor on it as the person's own move, and only the next
/// Enter, once a frame shows it, acts.
#[test]
fn a_mark_off_the_choices_leaves_the_list_without_a_cursor() {
    let form = |mark: Option<&str>| {
        let root = group(
            "root",
            "",
            vec![
                table("disks", &["sda", "sdb"], None),
                entry("name", "Name"),
                choice("erase", "Erase"),
                choice("back", "Back"),
            ],
        );
        let doc = Document::new("format".into(), "Format".into(), root).unwrap();
        match mark {
            Some(id) => doc.with_initial_focus(id).unwrap(),
            None => doc,
        }
    };
    for mark in ["name", "disks"] {
        let doc = form(Some(mark));
        assert_eq!(RasterController::new(&doc).focused_choice(), None, "{mark}");
        let mut r = renderer(1024, 768);
        let mut gate = ControllerGate::new_focused(doc, None).unwrap();
        assert_eq!(gate.focused_choice(), None, "{mark}");
        show(&mut r, &mut gate);
        if mark == "name" {
            assert_eq!(focus_key(&r), "widget:name");
            let enter = press(&mut r, &mut gate, RasterKey::Activate);
            assert_eq!(enter, RasterOutcome::Continue);
            assert_eq!(gate.focused_choice(), None);
        } else {
            assert_eq!(focus_key(&r), "item:disks/sda");
            press(&mut r, &mut gate, RasterKey::NextZone);
        }
        press(&mut r, &mut gate, RasterKey::NextZone);
        assert_eq!(gate.focused_choice(), Some("erase"), "{mark}");
        assert_eq!(focus_key(&r), "choice:erase");
    }
    // Without the mark, as before: the gate's `None` clears the cursor, and
    // `Controller::new` alone keeps its first enabled choice.
    let plain = form(None);
    assert_eq!(
        RasterController::new(&plain).focused_choice(),
        Some("erase")
    );
    let gate = ControllerGate::new_focused(plain, None).unwrap();
    assert_eq!(gate.focused_choice(), None);
}

/// MUI-052: a form marked OK keeps its first enabled choice as the cursor
/// when the mark is on its entry or its table, so that Enter in the field
/// and OK answer the screen, as on the same form without the mark
/// (Installer's review). A click on OK first focuses it, and the next
/// one, once a frame shows OK focused, acts.
#[test]
fn a_form_marked_ok_keeps_its_cursor_for_enter_and_ok() {
    let form = |mark: Option<&str>| {
        let root = group(
            "root",
            "",
            vec![
                entry("host", "Host"),
                table("disks", &["sda", "sdb"], None),
                choice("next", "Next"),
                choice("back", "Back"),
            ],
        );
        let doc = Document::new("install".into(), "Install".into(), root)
            .unwrap()
            .with_ok();
        match mark {
            Some(id) => doc.with_initial_focus(id).unwrap(),
            None => doc,
        }
    };
    let next = RasterOutcome::Select(Select {
        screen_id: "install".into(),
        choice_id: "next".into(),
    });
    for mark in [None, Some("host"), Some("disks")] {
        for focused in [false, true] {
            let doc = form(mark);
            let build = || match focused {
                false => ControllerGate::new(doc.clone()).unwrap(),
                true if mark.is_some() => ControllerGate::new_focused(doc.clone(), None).unwrap(),
                true => ControllerGate::new_focused(doc.clone(), Some("next")).unwrap(),
            };
            let case = format!("{mark:?} focused {focused}");
            assert_eq!(build().focused_choice(), Some("next"), "{case}");
            let mut r = renderer(1024, 768);

            // Enter in the entry, once a frame is drawn.
            let mut gate = build();
            show(&mut r, &mut gate);
            if mark != Some("host") {
                // The table, marked or as the renderer's own first focus;
                // Tab goes to the entry, after the tables (MUI-048).
                assert_eq!(focus_key(&r), "item:disks/sda", "{case}");
                press(&mut r, &mut gate, RasterKey::NextZone);
            }
            assert_eq!(focus_key(&r), "widget:host", "{case}");
            let enter = press(&mut r, &mut gate, RasterKey::Activate);
            assert_eq!(enter, next, "{case}");

            // A click on OK, twice. The first, released before the frame
            // focusing OK is on screen, only focuses it.
            let mut gate = build();
            show(&mut r, &mut gate);
            let ok = RasterKey::Point(Target::Ok);
            assert_eq!(gate.handle(ok.clone()), Ok(RasterOutcome::Continue));
            let first = gate.handle(RasterKey::Press(Target::Ok));
            assert_eq!(first, Err(GateError::UnseenFocus), "{case}");
            show(&mut r, &mut gate);
            // The second, with a frame on screen between its press and its
            // release, answers the screen as Enter does.
            press(&mut r, &mut gate, ok);
            let second = press(&mut r, &mut gate, RasterKey::Press(Target::Ok));
            assert_eq!(second, next, "{case}");
        }
    }
    // Arriving on the mark still acts on nothing before a frame (IF-19).
    let doc = form(Some("host"));
    let mut c = RasterController::new(&doc);
    assert_eq!(
        c.handle(&doc, RasterKey::Activate),
        Ok(RasterOutcome::Continue)
    );
}

/// A form marked OK: two entries, a table, then Next and Erase.
fn held_form(revision: u64) -> Document {
    let root = group(
        "root",
        "",
        vec![
            entry("host", "Host"),
            entry("subject", "Subject"),
            table("disks", &["sda", "sdb"], None),
            choice("next", "Next"),
            choice("erase", "Erase"),
        ],
    );
    Document::new("form".into(), "Form".into(), root)
        .unwrap()
        .with_revision(revision)
        .with_ok()
        .with_initial_focus("host")
        .unwrap()
}

/// MUI-048 §4: a focus move by the person drops the key held behind an
/// edit, so that Enter, pressed as the screen's OK, never acts on what the
/// focus reached afterwards (Installer's review).
#[test]
fn a_focus_move_drops_a_held_enter() {
    let next = RasterOutcome::Select(Select {
        screen_id: "form".into(),
        choice_id: "next".into(),
    });
    // The moves, where they lead, and what the release gives.
    let cases = [
        (vec![], "widget:host", next),
        (
            vec![RasterKey::NextZone],
            "widget:subject",
            RasterOutcome::Continue,
        ),
        (
            vec![RasterKey::PreviousZone],
            "item:disks/sda",
            RasterOutcome::Continue,
        ),
        (
            vec![RasterKey::NextZone, RasterKey::NextZone, RasterKey::Next],
            "choice:erase",
            RasterOutcome::Continue,
        ),
    ];
    let mut wrong = Vec::new();
    for (moves, reached, expected) in cases {
        let mut r = renderer(1024, 768);
        let mut gate = ControllerGate::new(held_form(1)).unwrap();
        show(&mut r, &mut gate);
        let edit = RasterKey::Edit(TextEdit::Insert("x".into()));
        assert!(matches!(
            press(&mut r, &mut gate, edit),
            RasterOutcome::Entry(_)
        ));
        assert_eq!(
            press(&mut r, &mut gate, RasterKey::Activate),
            RasterOutcome::Continue
        );
        for key in moves {
            assert_eq!(press(&mut r, &mut gate, key), RasterOutcome::Continue);
        }
        gate.replace_document(held_form(2));
        show(&mut r, &mut gate);
        assert_eq!(focus_key(&r), reached);
        let released = gate.handle(RasterKey::ReleaseHeld).unwrap();
        if released != expected {
            wrong.push((reached, released));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

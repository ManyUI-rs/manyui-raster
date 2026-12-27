// SPDX-FileCopyrightText: 2026 ManyUI-rs contributors
// SPDX-License-Identifier: MIT

//! Layout regions (MUI-070 step 4): the arrangements by width and rule,
//! mirroring, F6 and Tab between regions, the region shown read-only, the
//! reveal rule, the splitters' drags, keys and assistive technology's
//! moves, the hints followed and the resize rule, and the accessibility
//! tree's landmarks, splitters, footer and region bar.

use super::*;
use manyui_core::{Align, Choice, Column, Direction, RegionRole, SplitHint, SplitIntent, TableRow};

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

/// A gate on `document` whose first frame is on screen.
fn shown(renderer: &mut GraphicalRenderer, document: Document) -> ControllerGate {
    let mut gate = ControllerGate::new(document).unwrap();
    show(renderer, &mut gate);
    gate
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

fn group(id: &str, label: &str, children: Vec<Widget>) -> Widget {
    Widget::Group {
        id: id.into(),
        label: label.into(),
        children,
    }
}

fn table(id: &str, rows: &[&str]) -> Widget {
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
        focused: None,
    }
}

fn choice(id: &str) -> Widget {
    Widget::Choice(Choice {
        id: id.into(),
        label: format!("Choice {id}"),
        enabled: true,
    })
}

fn text(id: &str, text: &str) -> Widget {
    Widget::Text {
        id: id.into(),
        text: text.into(),
    }
}

/// FileManager's browser: a path bar (`Toolbar`), places (`Navigation`),
/// files (`Main`), a preview (`Aside`) holding text only, and a status
/// footer; `files` gets `extra` after its table, and `preview` `aside`.
fn browser_with(dir: Direction, extra: Vec<Widget>, aside: Vec<Widget>) -> Document {
    let path = Widget::TextEntry {
        id: "path".into(),
        label: "Path".into(),
        value: "/home/user".into(),
        caret: 10,
        max_length: 1024,
        enabled: true,
        error: None,
    };
    let list = table("file-list", &["notes.txt", "photo.png", "report.pdf"]);
    let mut files = vec![list];
    files.extend(extra);
    let mut preview = vec![text("details", "notes.txt: 4 KiB")];
    preview.extend(aside);
    let root = group(
        "root",
        "",
        vec![
            group("bar", "Location", vec![path]),
            group(
                "places",
                "Places",
                vec![table("place-list", &["home", "music", "usb"])],
            ),
            group("files", "Files", files),
            group("preview", "Preview", preview),
        ],
    );
    let roles = [
        ("bar", RegionRole::Toolbar),
        ("places", RegionRole::Navigation),
        ("files", RegionRole::Main),
        ("preview", RegionRole::Aside),
    ];
    Document::new("browser".into(), "Home".into(), root)
        .unwrap()
        .with_footer(vec![text("status", "3 files")])
        .unwrap()
        .with_dir(dir)
        .with_regions(&roles)
        .unwrap()
}

fn browser() -> Document {
    browser_with(Direction::Ltr, Vec::new(), Vec::new())
}

/// The regions' indices in document order.
const BAR: usize = 0;
const PLACES: usize = 1;
const FILES: usize = 2;
const PREVIEW: usize = 3;

/// A press on the places' splitter.
fn on_places() -> RasterKey {
    RasterKey::Point(Target::Splitter(PLACES))
}

fn has(renderer: &GraphicalRenderer, target: Target) -> bool {
    renderer.targets().rect(target).is_some()
}

/// Whether the frame drew a splitter or a region bar's button.
fn arranged(renderer: &GraphicalRenderer) -> bool {
    let region = |target: Target| matches!(target, Target::Splitter(_) | Target::Region(_));
    renderer.targets().iter().any(|(target, _)| region(target))
}

fn node<'t>(renderer: &'t GraphicalRenderer, key: &str) -> &'t AccessNode {
    let tree = renderer.accessibility();
    tree.get(key)
        .unwrap_or_else(|| panic!("no node {key}: {:#?}", tree.nodes()))
}

fn value(renderer: &GraphicalRenderer, key: &str) -> ValueRange {
    node(renderer, key).value_range.unwrap()
}

fn focus_key(renderer: &GraphicalRenderer) -> String {
    renderer.accessibility().focus().unwrap().key.clone()
}

fn split(region: &str, pixels: u16, collapsed: bool) -> RasterOutcome {
    RasterOutcome::Split(SplitIntent {
        screen_id: "browser".into(),
        revision: None,
        region: region.into(),
        pixels,
        collapsed,
    })
}

#[test]
fn a_document_without_regions_has_no_landmark_splitter_or_bar() {
    let files = group("files", "Files", vec![table("file-list", &["a", "b"])]);
    let root = group("root", "", vec![files]);
    let document = Document::new("plain".into(), "Plain".into(), root)
        .unwrap()
        .with_footer(vec![text("status", "2 files")])
        .unwrap();
    let mut r = renderer(1280, 800);
    let _gate = shown(&mut r, document);
    assert_eq!(node(&r, "widget:files").role, Role::Group);
    assert!(r.accessibility().get("footer").is_none());
    assert!(r.accessibility().get("regions").is_none());
    assert!(!arranged(&r));
}

#[test]
fn regions_stand_side_by_side_on_kms_where_main_keeps_640_pixels() {
    let mut r = renderer(1280, 800);
    let _gate = shown(&mut r, browser());
    // 1280 logical pixels: 220 and 280 beside a `Main` of 764.
    assert!(has(&r, Target::Splitter(PLACES)));
    assert!(has(&r, Target::Splitter(PREVIEW)));
    assert!(!has(&r, Target::Region(PREVIEW)));
    assert_eq!(node(&r, "widget:bar").role, Role::Toolbar);
    assert_eq!(node(&r, "widget:places").role, Role::Navigation);
    assert_eq!(node(&r, "widget:files").role, Role::Main);
    assert_eq!(node(&r, "widget:preview").role, Role::Complementary);
    let places = value(&r, "splitter:places");
    assert_eq!((places.value, places.min, places.step), (220, 120, 16));
    // As wide as leaves `Main` its 640 pixels.
    assert_eq!(places.max, 220 + (764 - 640));
    assert_eq!(value(&r, "splitter:preview").value, 280);
    let splitter = node(&r, "splitter:places");
    assert_eq!(splitter.role, Role::Splitter);
    assert_eq!(splitter.name, "Places");
    assert!(splitter.actions.focus && splitter.actions.adjust);
    // The panes stand in a row: places, files, preview.
    let x = |key: &str| node(&r, key).bounds.unwrap().x;
    assert!(x("widget:places") < x("widget:files"));
    assert!(x("widget:files") < x("widget:preview"));
}

#[test]
fn aside_collapses_first_then_the_regions_are_drawn_one_at_a_time() {
    let mut r = renderer(1024, 768);
    let _gate = shown(&mut r, browser());
    assert!(has(&r, Target::Splitter(PLACES)));
    assert!(!has(&r, Target::Splitter(PREVIEW)));
    assert!(has(&r, Target::Region(PREVIEW)));
    assert!(node(&r, "widget:preview").offscreen);

    let mut r = renderer(800, 600);
    let _gate = shown(&mut r, browser());
    assert!(!has(&r, Target::Splitter(PLACES)));
    assert!(has(&r, Target::Region(PLACES)));
    assert!(has(&r, Target::Region(PREVIEW)));
    assert!(!has(&r, Target::Region(FILES)));
    // `Toolbar` keeps its place above `Main` (LR-11).
    assert!(!has(&r, Target::Region(BAR)));
    assert!(!node(&r, "widget:path").offscreen);
}

#[test]
fn the_desktop_rule_stands_side_by_side_from_960_pixels() {
    let mut r = renderer(1024, 768);
    r.set_side_by_side(SideBySide::Expanded);
    let _gate = shown(&mut r, browser());
    assert!(has(&r, Target::Splitter(PLACES)));
    assert!(has(&r, Target::Splitter(PREVIEW)));

    let mut r = renderer(900, 700);
    r.set_side_by_side(SideBySide::Expanded);
    let _gate = shown(&mut r, browser());
    assert!(!has(&r, Target::Splitter(PLACES)));
    assert!(has(&r, Target::Region(PLACES)));
}

#[test]
fn right_to_left_puts_navigation_on_the_right() {
    let mut r = renderer(1280, 800);
    let document = browser_with(Direction::Rtl, Vec::new(), Vec::new());
    let _gate = shown(&mut r, document);
    let x = |key: &str| node(&r, key).bounds.unwrap().x;
    assert!(x("widget:preview") < x("widget:files"));
    assert!(x("widget:files") < x("widget:places"));
}

#[test]
fn the_first_focus_is_mains() {
    let mut r = renderer(1280, 800);
    let gate = shown(&mut r, browser());
    assert_eq!(gate.focused_item(), Some(("file-list", "notes.txt")));
    assert_eq!(focus_key(&r), "item:file-list/notes.txt");
}

#[test]
fn f6_moves_to_each_region_with_a_focus_zone_and_wraps_around() {
    let mut r = renderer(1280, 800);
    let mut gate = shown(&mut r, browser());
    // The preview and the footer hold no zone and are drawn: skipped.
    press(&mut r, &mut gate, RasterKey::NextRegion);
    assert_eq!(focus_key(&r), "widget:path");
    press(&mut r, &mut gate, RasterKey::NextRegion);
    assert_eq!(gate.focused_item(), Some(("place-list", "home")));
    press(&mut r, &mut gate, RasterKey::NextRegion);
    assert_eq!(gate.focused_item(), Some(("file-list", "notes.txt")));
    press(&mut r, &mut gate, RasterKey::PreviousRegion);
    assert_eq!(gate.focused_item(), Some(("place-list", "home")));
    // F6 gives no intent (LR-22).
    let outcome = press(&mut r, &mut gate, RasterKey::NextRegion);
    assert_eq!(outcome, RasterOutcome::Continue);
}

#[test]
fn f6_comes_back_to_the_zone_that_last_had_the_focus() {
    let mut r = renderer(1280, 800);
    let document = browser_with(Direction::Ltr, vec![choice("open")], Vec::new());
    let mut gate = shown(&mut r, document);
    // From the file list to the choices, both in `Main`.
    press(&mut r, &mut gate, RasterKey::NextZone);
    assert_eq!(focus_key(&r), "choice:open");
    press(&mut r, &mut gate, RasterKey::NextRegion);
    assert_eq!(focus_key(&r), "widget:path");
    press(&mut r, &mut gate, RasterKey::NextRegion);
    press(&mut r, &mut gate, RasterKey::NextRegion);
    assert_eq!(focus_key(&r), "choice:open");
}

#[test]
fn a_collapsed_region_without_zones_is_shown_read_only() {
    let mut r = renderer(800, 600);
    let mut gate = shown(&mut r, browser());
    press(&mut r, &mut gate, RasterKey::NextRegion);
    // Shown in `Main`'s place: its landmark has the focus, `Main` is in
    // the bar, and nothing else has the focus.
    assert_eq!(focus_key(&r), "widget:preview");
    assert!(!node(&r, "widget:preview").offscreen);
    assert!(!has(&r, Target::Region(PREVIEW)));
    assert!(has(&r, Target::Region(FILES)));
    assert_eq!(gate.focused_item(), None);
    assert_eq!(
        press(&mut r, &mut gate, RasterKey::Activate),
        RasterOutcome::Continue
    );
    assert_eq!(
        press(&mut r, &mut gate, RasterKey::Next),
        RasterOutcome::Continue
    );
    // Tab goes to the next zone in another region: the footer has none,
    // so the path bar.
    press(&mut r, &mut gate, RasterKey::NextZone);
    assert_eq!(focus_key(&r), "widget:path");
}

#[test]
fn a_key_acts_in_another_region_only_once_a_frame_has_drawn_it() {
    let mut r = renderer(800, 600);
    let mut gate = shown(&mut r, browser());
    // Shift+F6 from the files: the places, collapsed in the frame on
    // screen (LR-20).
    gate.handle(RasterKey::PreviousRegion).unwrap();
    assert_eq!(gate.focused_item(), Some(("place-list", "home")));
    assert_eq!(gate.handle(RasterKey::Next), Ok(RasterOutcome::Continue));
    assert_eq!(gate.focused_item(), Some(("place-list", "home")));
    show(&mut r, &mut gate);
    assert!(!node(&r, "widget:places").offscreen);
    press(&mut r, &mut gate, RasterKey::Next);
    assert_eq!(gate.focused_item(), Some(("place-list", "music")));
}

#[test]
fn tab_goes_through_every_zone_of_every_region() {
    let mut r = renderer(1280, 800);
    let mut gate = shown(&mut r, browser());
    press(&mut r, &mut gate, RasterKey::NextZone);
    assert_eq!(focus_key(&r), "widget:path");
    press(&mut r, &mut gate, RasterKey::NextZone);
    assert_eq!(gate.focused_item(), Some(("place-list", "home")));
    press(&mut r, &mut gate, RasterKey::NextZone);
    assert_eq!(gate.focused_item(), Some(("file-list", "notes.txt")));
    press(&mut r, &mut gate, RasterKey::PreviousZone);
    assert_eq!(gate.focused_item(), Some(("place-list", "home")));
}

#[test]
fn up_and_down_stay_among_the_choices_of_one_region() {
    let root = group(
        "root",
        "",
        vec![
            group("side", "Sections", vec![choice("a1"), choice("a2")]),
            group("body", "Content", vec![choice("b1"), choice("b2")]),
        ],
    );
    let roles = [
        ("side", RegionRole::Navigation),
        ("body", RegionRole::Main),
    ];
    let document = Document::new("sections".into(), "Sections".into(), root)
        .unwrap()
        .with_regions(&roles)
        .unwrap();
    let mut r = renderer(1280, 800);
    let mut gate = shown(&mut r, document);
    // The first focus is `Main`'s first choice (LR-17).
    assert_eq!(gate.focused_choice(), Some("b1"));
    press(&mut r, &mut gate, RasterKey::Next);
    press(&mut r, &mut gate, RasterKey::Next);
    assert_eq!(gate.focused_choice(), Some("b2"));
    press(&mut r, &mut gate, RasterKey::Previous);
    press(&mut r, &mut gate, RasterKey::Previous);
    assert_eq!(gate.focused_choice(), Some("b1"));
    // F6 reaches the other region's choices.
    press(&mut r, &mut gate, RasterKey::NextRegion);
    assert_eq!(gate.focused_choice(), Some("a1"));
}

#[test]
fn a_cursor_in_a_collapsed_region_is_never_acted_on() {
    let root = group(
        "root",
        "",
        vec![
            group("side", "Places", vec![table("place-list", &["home"])]),
            group("body", "Content", vec![choice("b1")]),
        ],
    );
    let roles = [
        ("side", RegionRole::Navigation),
        ("body", RegionRole::Main),
    ];
    let document = Document::new("cursor".into(), "Cursor".into(), root)
        .unwrap()
        .with_regions(&roles)
        .unwrap();
    let mut r = renderer(800, 600);
    let mut gate = shown(&mut r, document);
    assert_eq!(gate.focused_choice(), Some("b1"));
    assert!(gate.can_act_on_choice());
    // One at a time: `Main`, holding the cursor, collapses (LR-10a).
    press(&mut r, &mut gate, RasterKey::NextRegion);
    assert_eq!(gate.focused_item(), Some(("place-list", "home")));
    assert!(gate.page().unwrap().cursor_unseen);
    assert!(!gate.can_act_on_choice());
}

#[test]
fn a_drag_moves_the_splitter_and_gives_one_intent_when_it_ends() {
    let mut r = renderer(1280, 800);
    let mut gate = shown(&mut r, browser());
    let rect = r.targets().rect(Target::Splitter(PLACES)).unwrap();
    let x = (rect.x + rect.width / 2) as i32;
    let down = RasterKey::Point(Target::Splitter(PLACES));
    assert_eq!(press(&mut r, &mut gate, down), RasterOutcome::Continue);
    assert_eq!(focus_key(&r), "splitter:places");
    // While it is dragged, nothing reaches the host (LR-26).
    let drag = RasterKey::Split(SplitMove::Drag(x + 40));
    assert_eq!(press(&mut r, &mut gate, drag), RasterOutcome::Continue);
    let moved = value(&r, "splitter:places").value;
    assert_eq!(moved, 260);
    let drop = RasterKey::Split(SplitMove::Drop(x + 40));
    assert_eq!(press(&mut r, &mut gate, drop), split("places", 260, false));
    // Once.
    let again = RasterKey::Split(SplitMove::Drop(x + 40));
    assert_eq!(press(&mut r, &mut gate, again), RasterOutcome::Continue);
}

#[test]
fn a_press_and_release_on_a_splitter_without_a_drag_gives_nothing() {
    let mut r = renderer(1280, 800);
    let mut gate = shown(&mut r, browser());
    let rect = r.targets().rect(Target::Splitter(PLACES)).unwrap();
    let down = RasterKey::Point(Target::Splitter(PLACES));
    press(&mut r, &mut gate, down);
    let drop = RasterKey::Split(SplitMove::Drop(rect.x as i32));
    assert_eq!(press(&mut r, &mut gate, drop), RasterOutcome::Continue);
    assert_eq!(value(&r, "splitter:places").value, 220);
}

#[test]
fn left_and_right_move_a_focused_splitter_as_it_moves_on_the_canvas() {
    let mut r = renderer(1280, 800);
    let mut gate = shown(&mut r, browser());
    press(&mut r, &mut gate, on_places());
    let right = press(&mut r, &mut gate, RasterKey::Right);
    assert_eq!(right, split("places", 236, false));
    let left = press(&mut r, &mut gate, RasterKey::Left);
    assert_eq!(left, split("places", 220, false));
    // `Aside` is on the end side: moving its splitter right narrows it.
    let down = RasterKey::Point(Target::Splitter(PREVIEW));
    press(&mut r, &mut gate, down);
    let right = press(&mut r, &mut gate, RasterKey::Right);
    assert_eq!(right, split("preview", 264, false));
    // Not a Tab stop: Tab goes back to the zone it was focused from.
    press(&mut r, &mut gate, RasterKey::NextZone);
    assert_eq!(gate.focused_item(), Some(("file-list", "notes.txt")));

    let mut r = renderer(1280, 800);
    let document = browser_with(Direction::Rtl, Vec::new(), Vec::new());
    let mut gate = shown(&mut r, document);
    press(&mut r, &mut gate, on_places());
    let right = press(&mut r, &mut gate, RasterKey::Right);
    assert_eq!(right, split("places", 204, false));
}

#[test]
fn enter_collapses_a_splitters_region_and_its_button_restores_it() {
    let mut r = renderer(1280, 800);
    let mut gate = shown(&mut r, browser());
    press(&mut r, &mut gate, on_places());
    let collapsed = press(&mut r, &mut gate, RasterKey::Activate);
    assert_eq!(collapsed, split("places", 220, true));
    // Collapsed although there is room (LR-31), the focus back in `Main`.
    assert!(has(&r, Target::Region(PLACES)));
    assert!(!has(&r, Target::Splitter(PLACES)));
    assert_eq!(gate.focused_item(), Some(("file-list", "notes.txt")));
    let restored = press(&mut r, &mut gate, RasterKey::Press(Target::Region(PLACES)));
    assert_eq!(restored, split("places", 220, false));
    assert!(has(&r, Target::Splitter(PLACES)));
    assert_eq!(gate.focused_item(), Some(("place-list", "home")));
}

#[test]
fn assistive_technology_sets_and_steps_a_splitter_within_its_bounds() {
    let mut r = renderer(1280, 800);
    let mut gate = shown(&mut r, browser());
    let set = RasterKey::Split(SplitMove::Set {
        region: PLACES,
        pixels: 500,
    });
    assert_eq!(press(&mut r, &mut gate, set), split("places", 344, false));
    let step = RasterKey::Split(SplitMove::Step {
        region: PLACES,
        larger: false,
    });
    assert_eq!(press(&mut r, &mut gate, step), split("places", 328, false));
    assert_eq!(value(&r, "splitter:places").value, 328);
}

#[test]
fn a_changed_hint_is_followed_and_an_unchanged_one_keeps_the_split() {
    let hinted = |revision: u64, pixels: u16| {
        let hint = SplitHint {
            pixels: Some(pixels),
            ..SplitHint::default()
        };
        browser()
            .with_split_hint("places", hint)
            .unwrap()
            .with_revision(revision)
    };
    let mut r = renderer(1280, 800);
    let mut gate = shown(&mut r, hinted(1, 300));
    assert_eq!(value(&r, "splitter:places").value, 300);
    let set = RasterKey::Split(SplitMove::Set {
        region: PLACES,
        pixels: 250,
    });
    press(&mut r, &mut gate, set);
    gate.replace_document(hinted(2, 300));
    show(&mut r, &mut gate);
    assert_eq!(value(&r, "splitter:places").value, 250);
    gate.replace_document(hinted(3, 260));
    show(&mut r, &mut gate);
    assert_eq!(value(&r, "splitter:places").value, 260);
}

#[test]
fn a_resize_keeps_the_sidebars_widths_and_gives_main_the_rest() {
    let mut small = renderer(1280, 800);
    let mut gate = shown(&mut small, browser());
    let set = RasterKey::Split(SplitMove::Set {
        region: PLACES,
        pixels: 260,
    });
    press(&mut small, &mut gate, set);
    let main = node(&small, "widget:files").bounds.unwrap().width;
    // The same gate drawn on a larger canvas: no intent, the same width.
    let mut large = renderer(1600, 900);
    show(&mut large, &mut gate);
    assert_eq!(value(&large, "splitter:places").value, 260);
    assert_eq!(value(&large, "splitter:preview").value, 280);
    let wider = node(&large, "widget:files").bounds.unwrap().width;
    assert_eq!(wider, main + 320);
}

#[test]
fn the_footer_and_the_region_bar_are_named_groups() {
    let mut r = renderer(800, 600);
    let _gate = shown(&mut r, browser());
    let footer = node(&r, "footer");
    assert_eq!((footer.role, footer.name.as_str()), (Role::Group, "Status"));
    let tree = r.accessibility();
    let child = &tree.nodes()[footer.children[0]];
    assert_eq!(child.key, "widget:status");
    let bar = node(&r, "regions");
    assert_eq!((bar.role, bar.name.as_str()), (Role::Group, "Regions"));
    let buttons: Vec<&str> = bar
        .children
        .iter()
        .map(|&index| tree.nodes()[index].key.as_str())
        .collect();
    assert_eq!(buttons, ["region:places", "region:preview"]);
    let places = node(&r, "region:places");
    assert_eq!(places.role, Role::Button);
    assert_eq!(places.target, Some(Target::Region(PLACES)));
}

#[test]
fn a_sidebar_holding_a_warning_makes_a_narrow_screen_stacked() {
    let warning = Widget::Warning {
        id: "busy".into(),
        text: "The disk is busy".into(),
    };
    let document = browser_with(Direction::Ltr, Vec::new(), vec![warning]);
    let mut r = renderer(800, 600);
    let _gate = shown(&mut r, document);
    // Every region drawn under its title, none collapsed (LR-13, LR-14).
    assert!(!arranged(&r));
    assert!(r.accessibility().get("regions").is_none());
    assert_eq!(node(&r, "widget:preview").role, Role::Complementary);
}

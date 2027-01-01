//! Focus, selection and scroll for the graphical renderer.
//!
//! Keys mean what they mean in the text console (`manyui-tui`'s
//! `DocumentController`), so the hints stay true: Previous and Next move
//! between enabled choices, or scroll one line without them; Page Up and
//! Down, Top and Bottom scroll; Activate selects the focused enabled
//! choice; Cancel and Interrupt leave.
//!
//! # Trees, tables and tiles (MUI-022, MUI-029)
//!
//! Each tree, table or tiles of the document has its focus, the core's
//! `ListFocus` or `TileFocus`, which make every intent
//! ([`RasterOutcome::Intent`]), already checked against the document.
//! Focus starts in the first of them. Tab and Shift+Tab move between them,
//! then the choices, Back and OK. In a tree or table, Previous and Next,
//! the page keys, Top and Bottom move the focused row (asking for rows the
//! window does not hold), Left and Right collapse, expand or walk a tree,
//! the sort keys sort a table, and Activate activates. On tiles, Previous,
//! Next, Left and Right move the selection to the neighbouring tile,
//! Activate zooms in and [`RasterKey::ZoomOut`] zooms out; the page keys
//! scroll. Activation acts only on a focus that a frame drew in view: a
//! focus moved by a key or a revision, or scrolled away, is not activated
//! until a frame shows it (and the gate only takes an action on the frame
//! on screen).
//!
//! # OK and Back (MUI-052)
//!
//! A screen marked `with_back()` gets a Back button, and one marked
//! `with_ok()` without actions of its own (MUI-051) gets an OK button.
//! They are not choices of the document: Back does what Escape does
//! ([`RasterOutcome::Cancel`]); OK does what Enter in a text entry does,
//! and only on such a screen: the selection of the screen's answer, or
//! [`RasterOutcome::Confirm`] on a screen without choices. The selected
//! choice and the focus are kept apart: in the list they move together;
//! Tab moves the focus to the buttons (Back, then OK) and the selection
//! stays.
//!
//! The answer of OK and of Enter in a text entry (MUI-052, the owner,
//! 2026-12-31) is the screen's first choice, only when it is enabled and
//! not an action, and otherwise nothing: never a later choice. The list's
//! cursor answers instead only when the person put it there on purpose
//! (an arrow or a press on its row, the host's focus for the person's key
//! or whenever it moves the cursor, a revision's confirmed first, or its
//! initial focus on a choice); a cursor this controller put there by
//! itself, on a new screen, on the fallback of a revision or on Tab into
//! the list, does not. With no cursor that answers and an enabled first
//! choice, the first Enter or OK puts the cursor on that choice and shows
//! it, and the next one acts (KG-08d). The owner confirmed this reading of
//! a cursor on 2026-12-31: [`answers`] holds it. On a screen marked OK,
//! while a text entry or area or OK has the focus, a revision that changes
//! the screen's choices puts a cursor nobody chose (the first enabled choice this controller took, a
//! revision's fallback, Tab into the list) on its own first enabled choice,
//! so that a first choice it enables answers again (KG-08e). When no choice
//! answered before the revision, on the document that was on screen (the
//! cursor on none, on an action, on a
//! disabled choice, or on one OK would not take), that is no move of
//! KG-08d from there (the owner, 2027-01-01): the first Enter, OK or
//! Primary+Enter takes it at once, unless the frame on screen did not draw
//! it whole in view, where the first press shows it (KG-08a). When a choice
//! answered, its dot shown, the move is one of KG-08d: the first press
//! shows where the cursor went, the next acts. While the
//! list has the focus, its cursor is kept by ID while its choice is
//! enabled, and every move a revision makes is confirmed first there, as
//! on any screen (Installer's review); back in a field or on OK with a
//! cursor nobody chose that no revision placed, the first press puts the
//! cursor on an enabled first option and shows it, and the next acts, as
//! with any cursor that answers nothing (KG-08e). A cursor the person or the host
//! chose stays where it is, and a revision that moves it is confirmed
//! first from everywhere (KG-08d).
//!
//! # Show, then act (KG-08a, KG-08c, KG-08d)
//!
//! Enter and OK act on the list's cursor only where the person has seen
//! it. When the frame on screen did not draw the cursor's row whole in
//! view, or a revision moved the cursor to another choice by itself (the
//! one it was on became unavailable or was removed), the first Enter or OK
//! only shows it, gives [`RasterOutcome::Continue`] and acts on nothing;
//! the next press, once a frame shows it, acts. The person's own
//! navigation (the arrows outside a text entry, Tab and Shift+Tab, the
//! line and page keys, Home and End outside a text entry, a press or a
//! click on a choice) acknowledges a moved cursor. A host that acts on
//! Enter itself asks [`crate::HostActivation`] instead.
//!
//! # No focused choice (WCAG 2.1.1)
//!
//! A host may show a screen with no choice focused
//! ([`manyui_gate::ControllerGate::new_focused`] with `None`). The list is
//! still reached from the keyboard: in the list zone, the first Next
//! (Down) puts the cursor on the first enabled choice and the first
//! Previous (Up) on the last one, as the person's own move; without other
//! zones, Tab and Shift+Tab do the same. With other zones, Tab or
//! Shift+Tab into the list puts the cursor on its first enabled choice.
//! Enter still acts only on a cursor a presented frame showed, so the key
//! that puts the cursor there never acts by itself, and Enter or OK with
//! no focused choice selects nothing. A screen without an enabled choice
//! is unchanged: there, Previous and Next scroll.
//!
//! # Pointer
//!
//! A press on a target is [`RasterKey::Point`]: it focuses it, a
//! navigation key; on a row or a tile it selects that item. A release is
//! [`RasterKey::Press`]: it acts only when the target already has the
//! focus, else it only focuses; through the gate, it acts only on the
//! frame on screen. [`Clicks`] turns presses and releases into these keys:
//! a release acts on a button and on a tree's expander (which toggles its
//! row), and on a list row, a tree or table row or a tile only as the
//! second click of a double click. The item a target names is found in
//! the gate's document, which is the one the frame on screen drew: a new
//! document closes keys until its frame is presented.
//!
//! # Text entries (MUI-048)
//!
//! Each enabled `Widget::TextEntry`, of the body then of the footer, in
//! document order, is a zone of its own: Tab and Shift+Tab go through the
//! trees, tables and tiles, the entries, the list, Back and OK. Focus
//! starts in the first tree, table or tiles, else in the first entry. An
//! entry never keeps a value: every key it takes gives an
//! [`RasterOutcome::Entry`] with a relative edit, checked against the
//! document shown (`Document::check_entry_intent`), and the host answers
//! with a new revision of the screen. [`RasterKey::Edit`] inserts committed
//! text, deletes or moves the caret; Left, Right, Top and Bottom move the
//! caret by grapheme cluster, to the start and to the end; `ZoomOut`
//! (Backspace) deletes back; Activate is the screen's Enter, only on a
//! screen marked `with_ok()`, as OK (above). A press in an
//! entry's box ([`Target::Entry`]) focuses it and puts the caret at the
//! nearest grapheme-cluster boundary.
//!
//! [`RasterKey::PrimaryEnter`] (Primary+Enter) in a text entry is
//! Activate there (MUI-059 TA-23a), by the same path, except that it does
//! nothing at all in a document holding a `SecretEntry` (MK-06). Outside
//! a text entry or area it does nothing.
//!
//! Each frame laid out gives the caret bar of the focused entry or area as
//! drawn ([`RasterPage::caret`]), for the input method's candidates.
//!
//! # Text areas (MUI-059 stage 1)
//!
//! A text area is an entry of several lines, in the same zone and the same
//! order as the text entries. Typing, Delete and Backspace are edits as in
//! an entry, and an insert keeps its line breaks, normalised to LF, each
//! TAB becoming one space (TA-11); [`paste_keys`](crate::paste_keys) splits a paste at grapheme
//! clusters into inserts of at most
//! [`manyui_core::MAX_AREA_INSERT_BYTES`] bytes (TA-13).
//! Activate (Enter) inserts LF (TA-22) and never answers the screen; the
//! platform must not send Activate for Ctrl+Enter or Primary+Enter in an
//! area. Primary+Enter is [`RasterKey::PrimaryEnter`], the screen's OK
//! (TA-23): what Activate does in a text entry, never a line break.
//! Tab and Shift+Tab leave it. Previous and Next (Up and Down), `PageUp`,
//! `PageDown`, Top and Bottom (Home and End of the visual row) move the caret
//! by the rows this renderer drew in the frame on screen: each gives
//! `Caret(To(n))` bound to that frame's revision, nothing before a frame
//! drew the area or when the revision moved on, and is held behind edits
//! in flight like Activate (TA-21). Up and Down keep the column they
//! started from. A press puts the caret on the nearest boundary of the
//! nearest drawn row. Keys of a later stage (selection, word moves) give
//! nothing (TA-60).
//!
//! While edits are in flight (made on a document with a revision and not
//! answered yet: each new revision of the screen counts one off), keys
//! that would act on a value the person has not seen are held, as in the
//! text console: Activate, [`RasterKey::PrimaryEnter`], `ZoomOut` outside
//! an entry, a press that acts, and the shortcuts and standard commands'
//! keys. Only the latest is
//! kept; an edit drops it, and so does a focus move by the person (Tab,
//! F6, an arrow that moves the cursor or the focused row, a press that
//! focuses elsewhere), so that it never acts on where the focus went;
//! [`RasterController::release`] or
//! [`RasterKey::ReleaseHeld`] gives it once every answer has arrived.
//! Cancel and Interrupt are never held. Without revisions nothing is held.
//!
//! # Shortcuts (MUI-068, MUI-061 IA-10 to IA-15)
//!
//! [`RasterKey::Shortcut`] is a key of the shortcut vocabulary with its
//! modifiers, as the platform decoded it. The core routes it
//! (`manyui_core::route_shortcut`), as it does for the text console, so
//! that two renderers cannot give different intents for one key on one
//! screen: the action whose shortcut it is ([`RasterOutcome::Select`]),
//! then, on the focused tree, table or tiles, its item command
//! ([`RasterOutcome::Command`] on the focused row or tile), then its
//! standard command, the host's key or the platform's ([`standard_key`]):
//! Copy and Cut on the focused row, Paste and Undo on the widget
//! ([`RasterOutcome::Command`]), Back and Forward
//! ([`RasterOutcome::Intent`]). Everything the core refuses gives
//! [`RasterOutcome::Continue`]: a key bound to nothing, a disabled
//! command, a command the row does not take, a stale focus, any shortcut
//! on a screen holding a secret entry or a slot, a letter alone on literal
//! or untrusted text, and in a text entry anything but an action's key
//! with Primary or Alt, or on a function key alone. What is this
//! renderer's, and gives [`RasterOutcome::Continue`] too:
//!
//! - a key the platform does not receive ([`crate::receivable`]): on KMS,
//!   Ctrl+C, which the platform gives as [`RasterKey::Interrupt`] before
//!   any shortcut whatever the screen declares (SC-07); on macOS, Cmd+H
//!   and Cmd+M. The platform is the renderer's
//!   ([`crate::GraphicalRenderer::set_key_platform`]), recorded by each
//!   frame laid out;
//! - any shortcut before a frame of the revision followed was laid out,
//!   and, through the gate, presented (IA-15);
//! - a command on a row or tile no frame drew focused, whole in view: that
//!   press scrolls it into view, as the menu key does, and the next one
//!   acts (CM-05);
//! - a second outcome on one revision (MK-12a, IA-15): once a shortcut, a
//!   standard command's key or a menu entry has given one, further ones
//!   give nothing until a new revision is followed, or, without revisions,
//!   another document of the screen is drawn. Other keys, Enter included,
//!   are not affected;
//! - while the row menu is open, whose keys are its own (CM-17).
//!
//! While edits are in flight a shortcut is held, as Enter is (MK-03).
//! [`RasterKey::Standard`] (Alt+Left and Alt+Right, Cmd+[ and Cmd+]) and
//! [`RasterKey::StandardButton`] (the mouse's Back and Forward buttons)
//! give Back's and Forward's intents under the same guards.
//!
//! # The row menu (MUI-068 §7, CM-18)
//!
//! On a screen that declares item commands, or Copy, Cut or Paste, for a
//! tree, table or tiles, [`RasterKey::Menu`] (Shift+F10 and the Menu key)
//! opens the menu of the focused row or tile, once a frame has drawn it
//! whole in view; otherwise it scrolls it into view and opens nothing
//! (CM-05). [`RasterKey::MenuAt`] (a secondary click) focuses the row or
//! tile under the pointer and opens its menu. A row with no applicable
//! command opens none (CM-06), and neither does a screen without
//! commands: there both keys do nothing at all (CM-20). The menu is
//! renderer state (IA-23): its entries are the commands the document
//! declares for the row, Copy, Cut and Paste first, then the host's in
//! its order, then its destructive ones (CM-01, SC-11, IA-24).
//!
//! While it is open, every key is the menu's (CM-17): Previous and Next
//! move between enabled entries without wrapping, Top and Bottom go to the
//! first and the last (CM-09); Activate chooses the focused entry once a
//! frame of the revision followed has shown it focused (CM-10, CM-13a),
//! and gives a [`RasterOutcome::Command`], checked with
//! `Document::check_command_intent` (CM-02); Cancel, Tab and Shift+Tab
//! close it and give nothing, so that one Escape leaves one level
//! (CM-11); Interrupt closes it and is still [`RasterOutcome::Interrupt`].
//! A printable key, an edit, the scroll, sort and tree keys do nothing:
//! the rows under the menu are not focusable, scrollable or clickable, and
//! there is no type-ahead and no access key (CM-09, CM-17). A press on an
//! entry ([`Target::MenuItem`]) focuses it, and its release chooses it
//! once a frame has shown it focused, as Enter (CM-10): a fast click whose
//! press and release both come before that frame only focuses the entry,
//! the menu stays open on it, and a second click chooses it. A
//! disabled entry is never chosen and leaves the menu open (CM-07); a
//! press outside the box ([`Target::OutsideMenu`]) closes the menu and does
//! nothing else (CM-11). When the menu closes, the focus is on the row it
//! was opened on, which kept it (CM-12).
//!
//! Once an entry has been chosen, Activate in the zone the menu closed
//! onto gives nothing until a new revision is followed, or, without
//! revisions, another document of the screen is drawn: a held Enter's
//! repeats never activate the row under the menu (CM-10). A new revision
//! keeps the menu open only while it still holds its row, focused, with
//! the same entries (CM-13), and an entry acts again only once a frame of
//! that revision has shown it (CM-13a). Otherwise the menu closes, a key
//! that arrives with that revision gives nothing, and the next frame says
//! why, once (`Labels::menu_closed`), to assistive technology too.
//!
//! # Initial focus (MUI-075)
//!
//! A document may name the zone a new screen starts in
//! (`Document::with_initial_focus`): [`RasterController::new`], which the
//! gate calls for its first document and for every document with another
//! screen ID, puts the focus there before `Document::first_focus` and its
//! own first focus (IF-11, IF-13). A tree or table keeps its `focused` row;
//! a choice becomes the list's cursor, so that a mark on Back or a safe
//! choice keeps the cursor off a destructive first choice, and a mark on
//! any other zone leaves the list without a cursor, as the host's `None`
//! did before the mark, so that Enter in a marked entry selects nothing
//! (IF-14, IF-20), except on a screen marked OK, which keeps its first
//! enabled choice so that Enter in a field and OK answer it (MUI-052). The
//! region
//! holding it is the active one and is drawn, one at a time too, and
//! LR-19's memory starts with it (IF-16, IF-17); the first frame opens at
//! the top, as on any new screen (IF-18). Arriving there gives nothing,
//! and only F6, Tab, a press, Cancel and Interrupt act until a frame has
//! drawn it (IF-19). A revision of the screen on display never moves the
//! focus to the mark, changed, removed or kept (IF-12). A document without
//! the mark starts as before.
//!
//! # Layout regions (MUI-070 §5, §6)
//!
//! On a screen with regions the focus starts in `Main`'s first zone
//! (`Document::first_focus`, LR-17), unless the document names an initial
//! focus. [`RasterKey::NextRegion`] (F6) and
//! [`RasterKey::PreviousRegion`] (Shift+F6) move it to the next, or
//! previous, region that has a focus zone, in document order, the footer
//! (with OK and Back) last, wrapping around, to the zone that last had the
//! focus there, else its first (LR-18, LR-19). A region without a focus
//! zone is skipped where it is drawn; where the frame on screen collapsed
//! it into the region bar, it is shown read-only: nothing has the focus,
//! Enter and every other key act on nothing, the scroll keys scroll it,
//! F6 moves on, and Tab and Shift+Tab go to the next, or previous, zone in
//! another region (LR-18). Tab and Shift+Tab go through every zone of every
//! region, in document order, wrapping around (LR-23); Up and Down stay
//! among the choices of the focused one. Once the focus moves into another
//! region, only F6, Tab, a press, Cancel and Interrupt act until a frame
//! has drawn that region (LR-20). F6 gives no intent (LR-22).
//!
//! A press on a splitter ([`Target::Splitter`]) focuses it and starts a
//! drag: [`SplitMove::Drag`] moves it as renderer state, which reaches the
//! host only once [`SplitMove::Drop`] ends it, as one
//! [`RasterOutcome::Split`] (LR-26, LR-27). Once it has the focus, Left and
//! Right move it by [`crate::SPLIT_STEP`] logical pixels, as it moves on
//! the canvas, Enter and a double click collapse its region, and Tab goes
//! back to the zone it was focused from: it is not a Tab stop (LR-30,
//! LR-31). Assistive technology sets its width ([`SplitMove::Set`]) or
//! steps it ([`SplitMove::Step`]). Each move gives its intent, checked with
//! `Document::check_split_intent`; it is a navigation, never held behind
//! edits (LR-27). A release on a region bar's button ([`Target::Region`])
//! shows that region, and restores it when the person had collapsed it
//! (LR-12, LR-31). The renderer follows a split hint that changed from one
//! revision to the next, else keeps its own split (LR-28), and each region's
//! pane keeps its scroll.

use std::sync::Arc;

use manyui_core::{
    has_menus, menu_entries, route_shortcut, route_standard, CaretMove, CommandIntent, Document,
    EntryIntent, ItemAction, ItemIntent, ListFocus, ListKey, Screen, Select, Shortcut,
    ShortcutFocus, ShortcutRoute, SplitIntent, StandardCommand, StandardSource, TextEdit,
    TileFocus, TileKey, Widget, NEED_BLOCK,
};
use manyui_gate::{Controller, FocusCause, FocusRefused, KeyKind, StaleScreen};

use crate::canvas::PixelRect;
use crate::drawing::DrawingArea;
use crate::menu::{receivable, shortcut_bindings, standard_key, KeyPlatform, Menu};

mod region_focus;

use region_focus::RegionState;

/// What a pointer can hit in a drawn frame. A choice is its index among
/// the document's choices, in the order of `Document::choice_screen`. A
/// collection is the index of a tree, table or tiles among those of the
/// document, in document order; an item is the index of a row among the
/// rows the widget holds, or of a tile among its tiles.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Target {
    /// A choice drawn as a list row.
    Row(usize),
    /// A choice drawn as a button: an action of the document (MUI-051).
    Button(usize),
    /// The OK button (MUI-052).
    Ok,
    /// The Back button (MUI-052).
    Back,
    /// A tree or table row, or a tile.
    Item { collection: usize, index: usize },
    /// The expander of an expandable tree row: one click toggles it.
    Expander { collection: usize, index: usize },
    /// The box of an enabled text entry (MUI-048): `entry` is its index
    /// among the document's text entries, body then footer, in document
    /// order. From [`Targets::hit`], `caret` is the grapheme-cluster
    /// boundary nearest the pointer, through the box's scroll, where a
    /// press puts the caret; elsewhere it is the document's caret. Two
    /// targets of the same entry are the same place whatever their caret.
    Entry { entry: usize, caret: u32 },
    /// The open row menu's box, outside its entries (MUI-068 CM-18): a
    /// press there does nothing.
    Menu,
    /// Entry `index` of the open row menu, in the menu's order: a press
    /// focuses it, and its release chooses it once a frame has shown it
    /// focused; before that frame, a second click chooses it (CM-10). A
    /// disabled entry is a target too, so that a press on it leaves the
    /// menu open (CM-07).
    MenuItem(usize),
    /// Everywhere outside the open row menu's box: a press closes the
    /// menu and does nothing else (CM-11).
    OutsideMenu,
    /// The splitter of the layout region `region`, a `Navigation` or
    /// `Aside`, as an index of the document's regions in document order
    /// (MUI-070 LR-30): a press focuses it and starts a drag
    /// ([`SplitMove::Drag`]); a double click collapses its region.
    Splitter(usize),
    /// The button of the layout region `region` in the region bar (MUI-070
    /// LR-12): one click shows the region, and acts on nothing in it.
    Region(usize),
}

impl Target {
    /// Whether one click acts on it: every target but a list row, a tree
    /// or table row, a tile and a text entry, which a press alone acts on,
    /// the row menu's box and what is outside it, where a press does all
    /// there is to do, and a splitter, which a double click collapses.
    pub fn is_button(self) -> bool {
        !matches!(
            self,
            Target::Row(_)
                | Target::Item { .. }
                | Target::Entry { .. }
                | Target::Menu
                | Target::OutsideMenu
                | Target::Splitter(_)
        )
    }

    /// Whether `self` and `other` are the same place: equal, or the same
    /// text entry.
    fn same(self, other: Target) -> bool {
        match (self, other) {
            (Target::Entry { entry: a, .. }, Target::Entry { entry: b, .. }) => a == b,
            (a, b) => a == b,
        }
    }
}

/// Abstract keys; decoding the keyboard and the pointer is the host's.
///
/// Not `Copy`, since an edit holds its text (MUI-048). More variants may
/// come: match with a wildcard arm.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RasterKey {
    /// Focus the previous enabled choice or button, row or tile above, or
    /// scroll one line without one (Up). In the list with no focused
    /// choice, focus its last enabled choice.
    Previous,
    /// Focus the next enabled choice or button, row or tile below, or
    /// scroll one line without one (Down). In the list with no focused
    /// choice, focus its first enabled choice.
    Next,
    /// The previous zone (Shift+Tab): a tree, table or tiles, the list,
    /// Back, OK. As `Previous` on a screen without any but the list. Into
    /// the list with no focused choice, focus its first enabled choice.
    PreviousZone,
    /// The next zone (Tab). As `Next` on a screen without any but the
    /// list. Into the list with no focused choice, focus its first enabled
    /// choice.
    NextZone,
    /// Tree: collapse the focused row, or go to its parent. Tiles: the
    /// tile on the left. Text entry: the caret one grapheme cluster left.
    Left,
    /// Tree: expand the focused row, or go to its first child. Tiles: the
    /// tile on the right. Text entry: the caret one grapheme cluster right.
    Right,
    /// Table: sort by the next column, ascending (`s`).
    SortNext,
    /// Table: reverse the sort (`S`).
    SortReverse,
    /// Tiles: leave the current level (Backspace). Text entry: delete the
    /// grapheme cluster before the caret, as `Edit(TextEdit::Backspace)`.
    ZoomOut,
    /// One line up or down, as the wheel gives them ([`wheel_keys`]): the
    /// content scrolls. Past the end of what is drawn, over a windowed tree
    /// or table that holds no more rows that way (the one with the focus,
    /// else, on a screen without regions, the only one), an
    /// `ItemAction::Need` asks for the block around the next row, once
    /// until a revision holds it, the focus left where it is and nothing
    /// activated (MUI-026); the frame of that revision shows that row where
    /// the scroll goes on.
    LineUp,
    LineDown,
    PageUp,
    PageDown,
    /// Scroll to the top (Home). Text entry: the caret to its start. Text
    /// area: the caret to the start of its visual row.
    Top,
    /// Scroll to the bottom (End). Text entry: the caret to its end. Text
    /// area: the caret to the end of its visual row.
    Bottom,
    /// Act on the focus: select the selected enabled choice in the list,
    /// press the focused OK or Back, or activate the focused row or the
    /// selected tile once a frame drew it in view. In a text entry, the
    /// screen's Enter: what OK does when the screen draws it, else what
    /// Enter does in the list. In a text area, a line break (TA-22); the
    /// platform sends it for plain Enter only, never for Ctrl+Enter or
    /// Primary+Enter, which are [`Self::PrimaryEnter`].
    Activate,
    /// The user asked to leave this screen without choosing.
    Cancel,
    /// The user interrupted the program, for example with Ctrl+C.
    Interrupt,
    /// A pointer press on a target of the frame on screen: focus it (a
    /// choice is also selected). A target this screen does not have, or a
    /// disabled choice, changes nothing.
    Point(Target),
    /// A pointer release that acts: on the focused target, as `Activate`
    /// on it; on any other target, and on a text entry, as `Point`.
    Press(Target),
    /// An edit of the focused text entry (MUI-048); nothing when no entry
    /// has the focus. The platform decodes it: the text a printable key
    /// gives, an input method's committed text or a paste as `Insert`,
    /// Backspace and Delete as theirs. In a text entry, an insert's line
    /// breaks and TABs become spaces and its other control characters are
    /// removed first; in a text area, its line breaks become LF, its TABs
    /// spaces, and its other control characters are removed (TA-11). What
    /// the document refuses gives [`RasterOutcome::Continue`].
    Edit(TextEdit),
    /// Give the key held while edits were in flight, once the host has
    /// answered them all ([`RasterController::release`]), else the select
    /// of the row a person's `need` asked for, once a revision holding it
    /// is presented (MUI-026, MUI-027). Through a gate, which never lends
    /// its controller out, send it after EVERY new revision of the screen
    /// is presented and before the next key, even when
    /// [`RasterController::held_key`] is `None`: nothing else delivers that
    /// select. It gives [`RasterOutcome::Continue`] when there is nothing
    /// to give.
    ReleaseHeld,
    /// Show the list's cursor and act on nothing (KG-08c): scroll it into
    /// view when the frame on screen did not draw its row whole in view,
    /// and acknowledge it when a revision moved it there (KG-08d). Gives
    /// [`RasterOutcome::Continue`], a navigation. A host that acts on
    /// Enter itself sends it through
    /// [`crate::HostActivation::reveal_focused_choice`].
    ShowCursor,
    /// Primary+Enter (Ctrl+Enter, Cmd+Enter on macOS) while a text entry
    /// or a text area has the focus: the screen's OK (MUI-059 TA-23,
    /// TA-23a). It is the act of [`Self::Activate`] in a text entry, by the
    /// same path and with the same guards: only on a screen marked
    /// `with_ok()`, the screen's answer ([`RasterOutcome::Select`] of the
    /// first choice when it is enabled and not an action, or of a cursor
    /// the person put on a choice), the first press only showing a cursor
    /// that is not seen or that no choice answers yet (KG-08a, KG-08d),
    /// [`RasterOutcome::Confirm`] on a screen without choices; an action,
    /// which a gate gives only on the frame on screen. It never inserts a
    /// line break.
    ///
    /// It gives nothing at all on a screen not marked `with_ok()`, in a
    /// document holding a `SecretEntry` anywhere (MK-06), while the row
    /// menu is open, and while anything but a text entry or a text area
    /// has the focus: outside a field it is no Enter (until MK-07c, an
    /// action's Primary+Enter, which would come as [`Self::Shortcut`]).
    /// While edits are in flight it is held as Activate is, released by
    /// [`Self::ReleaseHeld`] once they are answered, and dropped by an
    /// edit or a focus move. The platform sends it once per press, never
    /// on auto-repeat (a held key would show the cursor, then act), and
    /// never while an input method composes (TA-53).
    PrimaryEnter,
    /// Open the menu of the focused row or tile (MUI-068 CM-03): the
    /// platform gives it for Shift+F10, the Menu key and AccessKit's
    /// `ShowContextMenu` on a row, never for a printable key. It opens
    /// once a frame has drawn the row whole in view, else that frame
    /// scrolls to it first (CM-05); nothing on a row without commands
    /// (CM-06), on a screen without commands, nor while a text entry,
    /// the list or a button has the focus. A navigation.
    Menu,
    /// A secondary click (right click, Ctrl+click on macOS, a long press)
    /// on `target` of the frame on screen (MUI-068 CM-03, CM-20): on a row
    /// or tile, focus it, as [`Self::Point`], and open its menu; with the
    /// menu open, close it, as a press outside. On a screen without
    /// commands, and on any other target, nothing at all. See
    /// [`Clicks::secondary`]. A navigation.
    MenuAt(Target),
    /// A key of the shortcut vocabulary with its modifiers (MUI-068 MK-07,
    /// MK-16), as the platform decoded it from the active layout (MK-09):
    /// what the screen binds to it, routed by the core
    /// (`manyui_core::route_shortcut`) under this renderer's guards; see
    /// the module's documentation. It gives [`RasterOutcome::Select`],
    /// [`RasterOutcome::Command`] or [`RasterOutcome::Intent`], all
    /// actions, and [`RasterOutcome::Continue`] otherwise.
    ///
    /// The platform gives Interrupt first where it stays Interrupt (Ctrl+C
    /// on KMS, SC-07; Ctrl+Q everywhere), never a key with Super (Ctrl on
    /// macOS), never a key that types text (AltGr, Option on macOS, MK-11),
    /// and nothing while an input method composes (MK-17), which only it
    /// knows. A key that matches nothing the screen binds keeps the meaning
    /// the platform gives it otherwise, such as a letter typed into an
    /// entry: whether to send it as a shortcut is the platform's, with the
    /// core's rule ([`RasterController::binds`], [`crate::shortcut_bindings`],
    /// MK-16a).
    Shortcut(Shortcut),
    /// The platform's own key of the standard command Back or Forward
    /// (MUI-068 SC-05), outside the shortcut vocabulary: Alt+Left and
    /// Alt+Right, Cmd+[ and Cmd+] on macOS. Its intent
    /// ([`ItemAction::Back`], [`ItemAction::Forward`]) on the focused tree,
    /// table or tiles that declares it, never while a text entry has the
    /// focus, whose keys these are (SC-09), under the guards of
    /// [`Self::Shortcut`]. Any other command gives nothing. The core
    /// routes it (`manyui_core::route_standard`). Whether to send it is the
    /// platform's, with the core's rule
    /// ([`RasterController::binds_standard`], MK-16a). On KMS the console
    /// keeps Alt+Left and Alt+Right (SC-05): the platform does not send it
    /// there.
    Standard(StandardCommand),
    /// The mouse's Back or Forward button (MUI-068 SC-05, SC-09): Back's or
    /// Forward's intent on the focused tree, table or tiles that declares
    /// it, else on the one widget of the screen that does, if exactly one
    /// does, whatever has the focus, a text entry included, under the
    /// guards of [`Self::Shortcut`]; never a widget of the footer
    /// (SC-09a). The core routes it (`manyui_core::route_standard`), for
    /// every platform alike. Never sent while an input method composes.
    /// Any other command gives nothing.
    StandardButton(StandardCommand),
    /// F6 (MUI-070 LR-18): the focus to the next layout region that has a
    /// focus zone, the footer last, wrapping around; a region collapsed
    /// into the region bar without one is shown read-only. Nothing on a
    /// screen without regions. A focus move only (LR-22): the platform
    /// never sends it on auto-repeat or while an input method composes.
    NextRegion,
    /// Shift+F6: as [`Self::NextRegion`], to the previous region.
    PreviousRegion,
    /// A move of a splitter (MUI-070 LR-26 to LR-30): see [`SplitMove`].
    Split(SplitMove),
}

/// A move of a splitter between a sidebar and `Main` (MUI-070 §6). More
/// variants may come: match with a wildcard arm.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SplitMove {
    /// The pointer, its button held since a press on a splitter
    /// ([`Target::Splitter`]), is at canvas column `x`: the splitter
    /// follows it, as renderer state, and nothing reaches the host (LR-26).
    Drag(i32),
    /// The button went up at canvas column `x`: the drag ends, and its
    /// intent is given once, if the splitter moved (LR-27).
    Drop(i32),
    /// Assistive technology's `SetValue` on the splitter of `region`: its
    /// width in logical pixels, clamped to the splitter's bounds.
    Set { region: usize, pixels: u16 },
    /// Assistive technology's `Increment` (`larger`) or `Decrement` on the
    /// splitter of `region`: [`crate::SPLIT_STEP`] logical pixels.
    Step { region: usize, larger: bool },
}

/// What a key gave. More variants may come: match with a wildcard arm.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RasterOutcome {
    /// Focus or offset may have changed; redraw.
    Continue,
    Select(Select),
    /// OK on a screen without choices: the host handles it as its Enter
    /// (MUI-052). An action.
    Confirm,
    /// An intent on a tree, table or tiles, checked against the document
    /// shown (MUI-027). The application checks it again and decides.
    /// Select and need are navigation, every other action an action.
    Intent(ItemIntent),
    /// An edit of a text entry, checked against the document shown
    /// (MUI-048). The application checks it again, applies it to its own
    /// value and answers with exactly one new revision of the screen.
    /// Navigation: edits compose on the host's echo of earlier ones, so
    /// typing before the next frame is shown is not refused.
    Entry(EntryIntent),
    Cancel,
    Interrupt,
    /// An entry of the row menu, chosen (MUI-061 IA-03, MUI-068 CM-02,
    /// SC-03), or a shortcut's item command or standard command
    /// ([`RasterKey::Shortcut`]): an item command or a standard command on
    /// its target, checked against the document shown with
    /// `Document::check_command_intent`. The application checks it again
    /// and decides; it confirms a destructive one on a screen of its own
    /// (IA-04). An action.
    Command(CommandIntent),
    /// The width the person gave a layout region by a move of its splitter,
    /// or its collapse (MUI-070 LR-27, LR-31), checked against the document
    /// shown with `Document::check_split_intent`. The host keeps it and gives
    /// it back as a `SplitHint`. A navigation: it changes no decision and is
    /// never held.
    Split(SplitIntent),
}

/// What a draw laid out: scroll bounds, in pixels. No document text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RasterPage {
    /// First content row shown.
    pub offset: u32,
    /// Largest offset; 0 when everything fits.
    pub max_offset: u32,
    /// Height of the scrolling content area.
    pub visible: u32,
    /// One line of body text, the step of `LineUp` and `LineDown`.
    pub line: u32,
    /// The list's cursor is not seen where it is: this frame did not draw
    /// its row whole in view (KG-08a), or a revision moved it there and no
    /// key of the person's has acknowledged it since (KG-08d). Enter or OK
    /// then only shows it; a host that acts on Enter itself must not act
    /// (KG-08c, [`crate::HostActivation`]).
    pub cursor_unseen: bool,
    /// The caret of the focused text entry or text area, as this frame drew
    /// it: the bar, in canvas pixels (physical, as every rectangle of the
    /// frame), clipped to the field's box and to its scrolling area
    /// (MUI-048, MUI-059 TA-53). Where the platform puts an input method's
    /// candidates. It is the bar drawn, so it agrees with the screen on a
    /// row that mixes directions. `None` when no entry or area has the
    /// focus, when the frame draws no caret for it (an entry drawn as text
    /// in a narrow column), and when the caret is out of view.
    pub caret: Option<PixelRect>,
}

/// Where the focus is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Zone {
    /// A tree, table or tiles: its index among those of the document.
    Collection(usize),
    /// An enabled text entry: its index among the controller's entries.
    Entry(usize),
    /// The choices: the list and the document's own buttons.
    Choices,
    Back,
    Ok,
    /// The splitter of a layout region, as an index of the document's
    /// regions (MUI-070 LR-30).
    Splitter(usize),
    /// A layout region shown read-only, as an index of the document's
    /// regions: nothing has the focus (MUI-070 LR-18).
    Region(usize),
}

/// An enabled text entry or text area the focus can rest on (MUI-048,
/// MUI-059).
#[derive(Clone, Debug, PartialEq, Eq)]
struct EntryFocus {
    id: String,
    /// Its index among the document's text entries and areas
    /// ([`Target::Entry`]).
    index: usize,
    /// Its caret in the document last followed.
    caret: u32,
    /// A text area: Enter a line break, and the caret moves of TA-21.
    area: bool,
}

/// How far a text entry's box was scrolled, in pixels, and where its caret
/// was, in the last frame laid out with this state (MUI-048); for a text
/// area, its first row shown and its height in rows (MUI-059 TA-61, TA-62):
/// renderer state, never sent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct EntryScroll {
    /// The entry's widget ID.
    pub id: String,
    pub scroll: i32,
    pub caret: u32,
    /// A text area's height in rows; 0 for a text entry.
    pub rows: usize,
}

/// Where a pointer press puts the caret of one text entry's box: each
/// caret position and its x on the canvas, as the frame drew it; for a
/// text area, the same for each row drawn (MUI-059).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct EntryHit {
    /// The entry's index, as in [`Target::Entry`].
    pub entry: usize,
    pub carets: Vec<(u32, i32)>,
    /// A text area's rows in view, top to bottom, in content coordinates
    /// as laid out; on the canvas in [`Targets`]. Empty for an entry.
    pub rows: Vec<HitRow>,
    /// The scrolling area it is in, as [`crate::layout::PlanTarget::pane`].
    pub pane: usize,
}

/// One row of a text area drawn (MUI-059): its top and bottom, and each
/// caret stop on it with its x on the canvas.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct HitRow {
    pub top: i32,
    pub bottom: i32,
    pub carets: Vec<(u32, i32)>,
}

/// The caret moves of the focused text area as the frame laid out with
/// this state drew it (MUI-059 TA-21), with its widget ID and the revision
/// drawn: each the offset `Caret(To(n))` sends, `None` when the move would
/// not move the caret, and the column Up and Down keep, in canvas pixels.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct AreaMoves {
    pub id: String,
    pub revision: Option<u64>,
    pub up: Option<u32>,
    pub down: Option<u32>,
    pub page_up: Option<u32>,
    pub page_down: Option<u32>,
    /// The start and end of the caret's visual row.
    pub home: Option<u32>,
    pub end: Option<u32>,
    pub goal: i32,
}

/// What lifts a guard set when an outcome was given on a document: the
/// one against a held Enter's repeats after a menu's entry was chosen
/// (MUI-068 CM-10), and the one against a second shortcut outcome on one
/// revision (MK-12a, MUI-061 IA-15).
#[derive(Clone, Debug)]
enum Given {
    /// A new revision of the screen, as [`RasterController::follow`] sees
    /// it.
    Revision,
    /// On a document without revisions, another document of the screen,
    /// drawn: this is the one the outcome was given on.
    Document(Box<Document>),
}

impl Given {
    /// What lifts the guard set on `document`: its next revision, or,
    /// without revisions, another document drawn.
    fn on(document: &Document) -> Self {
        match document.revision() {
            Some(_) => Self::Revision,
            None => Self::Document(Box::new(document.clone())),
        }
    }

    /// Whether drawing `document` lifts it: without revisions, another
    /// document than the one it was set on. A revision is lifted by
    /// [`RasterController::follow`].
    fn lifted_by(&self, document: &Document) -> bool {
        match self {
            Self::Revision => false,
            Self::Document(given) => **given != *document,
        }
    }
}

/// A menu's entry was chosen: until what lifts it, Activate in the zone
/// the menu closed onto gives nothing (CM-10).
#[derive(Clone, Debug)]
struct Chosen {
    zone: Zone,
    until: Given,
}

/// The focus of one tree, table or tiles.
#[derive(Clone, Debug)]
enum Collection {
    List(ListFocus),
    Tiles(TileFocus),
}

// Ported from manyui-slint keys.rs (gui-slint c6f3072), relicensed under MIT by its sole author Sébastien Celles on 2026-12-24.
// The helpers of one zone's focus, `point` and `activate` included.
impl Collection {
    fn widget(&self) -> &str {
        match self {
            Self::List(focus) => focus.widget(),
            Self::Tiles(focus) => focus.widget(),
        }
    }

    fn item(&self) -> Option<&str> {
        match self {
            Self::List(focus) => focus.focused_item(),
            Self::Tiles(focus) => focus.selected(),
        }
    }

    fn shown(&mut self) {
        match self {
            Self::List(focus) => focus.shown(),
            Self::Tiles(focus) => focus.shown(),
        }
    }

    fn rebase(&mut self, document: &Document) {
        match self {
            Self::List(focus) => focus.rebase(document),
            Self::Tiles(focus) => focus.rebase(document),
        }
    }

    fn point(&mut self, document: &Document, item: &str) -> Option<ItemIntent> {
        match self {
            Self::List(focus) => focus.focus(document, item),
            Self::Tiles(focus) => focus.select(document, item),
        }
    }

    fn activate(&mut self, document: &Document) -> Option<ItemIntent> {
        match self {
            Self::List(focus) => focus.handle(document, ListKey::Activate, 1),
            Self::Tiles(focus) => focus.handle(document, TileKey::Activate),
        }
    }
}

/// The trees, tables and tiles of `document`, in document order: the
/// order of [`Target::Item`]'s `collection`.
pub(crate) fn collections(document: &Document) -> Vec<&Widget> {
    document
        .entries()
        .into_iter()
        .map(|entry| entry.widget)
        .filter(|widget| {
            matches!(
                widget,
                Widget::Tree { .. } | Widget::Table { .. } | Widget::Tiles { .. }
            )
        })
        .collect()
}

/// The text entries and text areas of `document`, body then footer, in
/// document order: the order of [`Target::Entry`]'s `entry` (MUI-048,
/// MUI-059).
pub(crate) fn text_entries(document: &Document) -> Vec<&Widget> {
    document
        .entries()
        .into_iter()
        .chain(document.footer_entries())
        .map(|entry| entry.widget)
        .filter(|widget| matches!(widget, Widget::TextEntry { .. } | Widget::TextArea { .. }))
        .collect()
}

/// The enabled text entries of `document`, body then footer, in document
/// order.
fn enabled_entries(document: &Document) -> Vec<EntryFocus> {
    text_entries(document)
        .into_iter()
        .enumerate()
        .filter_map(|(index, widget)| match widget {
            Widget::TextEntry {
                id,
                caret,
                enabled: true,
                ..
            } => Some(EntryFocus {
                id: id.clone(),
                index,
                caret: *caret,
                area: false,
            }),
            Widget::TextArea {
                id,
                caret,
                enabled: true,
                ..
            } => Some(EntryFocus {
                id: id.clone(),
                index,
                caret: *caret,
                area: true,
            }),
            _ => None,
        })
        .collect()
}

/// Committed text as an insert takes it (MUI-048): each line break, CR LF
/// included, and each TAB becomes a space (the owner, 2026-12-31), and
/// every other control or bidirectional control character is removed.
fn insertable(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                out.push(' ');
            }
            '\n' | '\u{0B}' | '\u{0C}' | '\u{85}' | '\u{2028}' | '\u{2029}' => out.push(' '),
            '\t' => out.push(' '),
            c if c.is_control() || manyui_core::is_bidi_control(c) => {}
            c => out.push(c),
        }
    }
    out
}

/// Committed or pasted text as an insert into a text area takes it
/// (MUI-059 TA-11): CR LF, CR, NEL, U+2028 and U+2029 become LF, each TAB
/// one space (the owner, 2026-12-31), and every other control or
/// bidirectional control character is removed, as for a text entry.
fn area_insertable(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                out.push('\n');
            }
            '\n' | '\u{85}' | '\u{2028}' | '\u{2029}' => out.push('\n'),
            '\t' => out.push(' '),
            c if c.is_control() || manyui_core::is_bidi_control(c) => {}
            c => out.push(c),
        }
    }
    out
}

/// The keys a paste gives (MUI-059 TA-11, TA-13; MUI-048), in order, each
/// to be handed to the gate in turn: the text with CR LF, CR, NEL, U+2028
/// and U+2029 turned into LF, each TAB into one space and every other
/// control removed, cut at
/// grapheme-cluster boundaries into inserts of at most
/// [`manyui_core::MAX_AREA_INSERT_BYTES`] (a cluster longer than that alone
/// is cut between its scalar values). A text area takes each as it is; a
/// text entry turns each line break into a space, as for any insert, and
/// refuses an insert longer than [`manyui_core::MAX_INSERT_BYTES`], so that
/// a paste into an entry is never cut. Nothing for an empty paste.
pub fn paste_keys(text: &str) -> Vec<RasterKey> {
    use unicode_segmentation::UnicodeSegmentation;
    let limit = manyui_core::MAX_AREA_INSERT_BYTES;
    let normal = area_insertable(text);
    let mut inserts = Vec::new();
    let mut current = String::new();
    for cluster in normal.graphemes(true) {
        if current.len() + cluster.len() > limit && !current.is_empty() {
            inserts.push(std::mem::take(&mut current));
        }
        if cluster.len() > limit {
            for c in cluster.chars() {
                if current.len() + c.len_utf8() > limit {
                    inserts.push(std::mem::take(&mut current));
                }
                current.push(c);
            }
            continue;
        }
        current.push_str(cluster);
    }
    if !current.is_empty() {
        inserts.push(current);
    }
    inserts
        .into_iter()
        .map(|text| RasterKey::Edit(TextEdit::Insert(text)))
        .collect()
}

/// Whether `key` is a caret move of a text area computed from the frame
/// on screen (MUI-059 TA-21): Up, Down, Page Up, Page Down, and Home and
/// End of the visual row.
fn computed_move(key: &RasterKey) -> bool {
    matches!(
        key,
        RasterKey::Previous
            | RasterKey::Next
            | RasterKey::PageUp
            | RasterKey::PageDown
            | RasterKey::Top
            | RasterKey::Bottom
    )
}

/// The ID of item `index` of a tree, table or tiles, and for a tree row
/// whether it is expandable.
fn item_at(widget: &Widget, index: usize) -> Option<(&str, bool)> {
    match widget {
        Widget::Tree { rows, .. } => rows.get(index).map(|row| (row.id.as_str(), row.expandable)),
        Widget::Table { rows, .. } => rows.get(index).map(|row| (row.id.as_str(), false)),
        Widget::Tiles { tiles, .. } => tiles.get(index).map(|tile| (tile.id.as_str(), false)),
        _ => None,
    }
}

/// Focus, selection and scroll state for one document instance.
#[derive(Clone, Debug)]
pub struct RasterController {
    screen: Screen,
    /// The selected choice; it has the focus when `zone` is `Choices`.
    selected: Option<usize>,
    zone: Zone,
    /// Whether the screen draws OK and Back.
    ok: bool,
    back: bool,
    /// One focus per tree, table or tiles, in document order.
    collections: Vec<Collection>,
    /// The revision the collections follow.
    revision: Option<u64>,
    /// The focused row's or selected tile's index in its widget, in the
    /// last document seen.
    item_index: Option<usize>,
    /// The frame laid out with this state drew the focused row or tile
    /// whole, in view.
    in_view: bool,
    offset: u32,
    page: Option<RasterPage>,
    /// Rows a page key moves in a tree or table.
    page_rows: u64,
    /// A key moved the focus or acted on it since the last draw: the next
    /// draw scrolls it into view. A new screen starts without it, at the
    /// top, so its heading and state are seen first.
    reveal: bool,
    /// The next draw scrolls the list's cursor into view rather than the
    /// focus: Enter or OK would act on it from another zone.
    reveal_cursor: bool,
    /// The frame laid out with this state drew the list's cursor as a row
    /// not whole in view: Enter or OK then shows it first (MUI-029's rule
    /// for list rows, the owner, 2026-12-26).
    cursor_hidden: bool,
    /// A revision moved the list's cursor to another choice by itself (the
    /// one it was on became unavailable or was removed, or there was none),
    /// and no key of the person's has acknowledged it since: Enter or OK
    /// then only confirms where it went, and the dot is not drawn until
    /// then (KG-08d, the owner, 2026-12-26).
    cursor_moved: bool,
    /// That move was a revision's re-placing a cursor nobody chose, when no
    /// choice answered before it (see [`Self::follow`]): OK and Enter in a text entry or area need no
    /// confirmation of it (the owner, 2027-01-01), the list still does.
    /// Meaningful only while `cursor_moved`; read through
    /// [`Self::cursor_moved`].
    cursor_placed: bool,
    /// Of the document last followed: whether it was marked OK, and the
    /// IDs of its choices that are actions (MUI-051). Whether a choice
    /// answered before a revision is decided on the document that was on
    /// screen, not on the revision (KG-08e).
    shown_ok: bool,
    shown_actions: Vec<String>,
    /// The choice, by ID, that the person put the list's cursor on on
    /// purpose: an arrow or a press on its row, or the host's focus for
    /// the person's key or its initial focus on it. While the cursor is on
    /// it, OK and Enter in a text entry take it ([`answers`]); a cursor
    /// this controller put elsewhere by itself does not answer.
    chosen_cursor: Option<String>,
    /// The enabled text entries, body then footer, in document order.
    entries: Vec<EntryFocus>,
    /// Each text entry's scroll as the last frame laid out with this state
    /// drew it, by ID (MUI-048). Kept here, so that the scroll of the
    /// frame on screen is the gate's, and a new screen starts without one.
    scrolls: Vec<EntryScroll>,
    /// Entry intents given on a document with a revision whose answer has
    /// not been seen: the host answers each edit with exactly one new
    /// revision of the screen, and each new revision seen counts one off.
    edits_in_flight: u32,
    /// The one key held while edits are in flight.
    held: Option<RasterKey>,
    /// The focused row or tile, widget and item, that the frame laid out
    /// with this state drew whole in view: the menu key opens its menu
    /// only then (MUI-068 CM-05).
    drawn_item: Option<(String, String)>,
    /// The open row menu, renderer state (MUI-061 IA-23).
    menu: Option<Menu>,
    /// A new revision closed the menu: the next frame says so, once
    /// (MUI-068 CM-13).
    menu_closed: bool,
    /// A menu's entry was chosen: the guard against a held Enter (CM-10).
    chosen: Option<Chosen>,
    /// Set once a shortcut, a standard command's key or a menu entry has
    /// given an outcome, until what lifts it: one shortcut outcome per
    /// revision (MUI-068 MK-12a, MUI-061 IA-15).
    given: Option<Given>,
    /// A frame of the revision followed was laid out with this state, and
    /// so, through the gate, presented: only then does a shortcut act
    /// (IA-15). Without revisions, of the document followed: see
    /// `drawn_on`.
    drawn: bool,
    /// The document of the last frame laid out with this state, when it
    /// has no revision: another document of the screen followed, with
    /// other content, clears `drawn` and `drawn_item` until a frame of it
    /// is laid out, as a new revision does. Shared, so that the gate's
    /// copy of the controller for each key stays cheap.
    drawn_on: Option<Arc<Document>>,
    /// The platform whose keys [`RasterKey::Shortcut`] is routed with: the
    /// renderer's, recorded by each frame laid out (MUI-068 SC-05, MK-12).
    platform: KeyPlatform,
    /// The layout regions' focus memory, splits and panes (MUI-070).
    regions: RegionState,
    /// The focused text entry that a revision removed or disabled, by ID,
    /// until the person or the host moves the focus (MUI-027), as in the
    /// text console: the focus is on the choices meanwhile (KG-08d), the
    /// shortcuts are routed as in an entry (IA-13, IA-14), and a revision
    /// that holds it enabled again gives it the focus back. The person's
    /// navigation, the confirming Enter, or a focus the host moves ends it.
    kept_entry: Option<String>,
    /// Whether the list's cursor had moved by itself (KG-08d) when the
    /// entry was lost: losing it marks the cursor moved, so that Enter
    /// first confirms it, and giving it back restores this.
    kept_moved: bool,
    /// A wheel step past the rows a windowed tree or table holds asked for
    /// more (MUI-026): where the scroll goes on once they arrive.
    anchor: Option<Anchor>,
    /// The focused text area's caret moves as the frame laid out with this
    /// state drew them (MUI-059 TA-21).
    area_moves: Option<AreaMoves>,
    /// The column Up and Down keep in a text area while they are pressed
    /// one after the other, so that the caret comes back to it past a
    /// shorter row.
    area_goal: Option<i32>,
    /// Per tree, table or tiles, in document order, as the frame laid out
    /// with this state drew them in the controller's scrolling area: the
    /// top of its first and of its last held row, in pixels from the top
    /// of the view, when that row is drawn there, even in part.
    row_edges: Vec<RowEdges>,
}

/// Where the first and the last rows a tree or table holds were drawn, in
/// pixels from the top of the view; `None` when not in view.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct RowEdges {
    pub first: Option<i32>,
    pub last: Option<i32>,
}

/// A wheel step past the rows held (MUI-026): the edge row the view showed
/// and where, the row asked for just past it, and whether a `need` is out.
/// Once a revision holds that row, the frame draws the edge row where it
/// was, so that the scroll goes on with the new rows beside it.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Anchor {
    /// The tree or table, as an index of the document's collections.
    collection: usize,
    /// The last row held going down, the first going up: absolute.
    edge: u64,
    /// Its top, in pixels from the top of the view.
    y: i32,
    /// The row asked for, just past `edge`: absolute.
    next: u64,
    down: bool,
    /// A `need` is out: nothing more is asked that way. A revision that
    /// does not hold `next` yet lets the wheel ask again, the anchor kept.
    asked: bool,
}

/// Whether Enter or OK in `zone` acts on the list's cursor `cursor`, a
/// choice ID of `document`: in the list always; on OK and in a text entry,
/// where Enter is the screen's, only on a screen marked OK, when the cursor
/// is the screen's answer (`answers`, from [`answers`]) and is an option,
/// since an action (MUI-051) acts only from the list itself; from Back, or a tree, table or tiles,
/// never. Never either while `moved`: a revision moved the cursor there
/// and no key of the person's has acknowledged it, so that Enter or OK
/// only confirms it (KG-08d). From a text entry or area and from OK, a
/// cursor nobody chose that a revision placed when no choice answered is
/// not `moved`
/// ([`RasterController::cursor_moved`], the owner, 2027-01-01): it is
/// picked, and marked, at once; from the list it is. The one rule for what activation picks, for
/// the radio dot that marks the cursor and for the accessibility tree's
/// selected row, so that the three agree (the owner, 2026-12-26). A cursor
/// not drawn whole in view is still picked: Enter or OK scrolls to it
/// first (KG-08a), and its dot is drawn where it is.
pub(crate) fn picks_cursor(
    document: &Document,
    zone: Zone,
    cursor: &str,
    moved: bool,
    answers: bool,
) -> bool {
    !moved
        && match zone {
            Zone::Choices => true,
            Zone::Ok | Zone::Entry(_) => {
                document.has_ok() && answers && !document.is_action(cursor)
            }
            Zone::Back | Zone::Collection(_) | Zone::Splitter(_) | Zone::Region(_) => false,
        }
}

/// Whether the list's cursor, the choice at `cursor` of `screen`, is the
/// screen's answer for OK and Enter in a text entry (MUI-052, the owner,
/// 2026-12-31): the first choice, or the one the person put the cursor on
/// on purpose (`chosen`), as the owner confirmed on 2026-12-31.
pub(crate) fn answers(screen: &Screen, cursor: usize, chosen: Option<&str>) -> bool {
    cursor == 0
        || screen
            .choices
            .get(cursor)
            .is_some_and(|choice| chosen == Some(choice.id.as_str()))
}

/// Whether `key` is the person's own navigation, which acknowledges a
/// list's cursor that a revision moved (KG-08d): the arrows, Tab and
/// Shift+Tab, the line and page keys, Home and End, and a press or a click
/// on a choice. In a text entry the arrows, Home and End move its caret,
/// which is an edit, not a look at the list. Enter, OK and edits never
/// acknowledge it.
fn acknowledges(zone: Zone, key: &RasterKey) -> bool {
    match key {
        RasterKey::PreviousZone
        | RasterKey::NextZone
        | RasterKey::LineUp
        | RasterKey::LineDown
        | RasterKey::PageUp
        | RasterKey::PageDown => true,
        RasterKey::Previous
        | RasterKey::Next
        | RasterKey::Left
        | RasterKey::Right
        | RasterKey::Top
        | RasterKey::Bottom => !matches!(zone, Zone::Entry(_)),
        RasterKey::Point(target) | RasterKey::Press(target) => {
            matches!(target, Target::Row(_) | Target::Button(_))
        }
        _ => false,
    }
}

/// The window of the tree or table `widget`: the absolute position of its
/// first row held, the rows held and its total (MUI-026).
pub(crate) fn window_of(widget: &Widget) -> Option<(u64, u64, u64)> {
    let (held, window) = match widget {
        Widget::Tree { rows, window, .. } => (rows.len() as u64, window),
        Widget::Table { rows, window, .. } => (rows.len() as u64, window),
        _ => return None,
    };
    Some(match window {
        Some(window) => (window.offset, held, window.total),
        None => (0, held, held),
    })
}

/// The host's `focused` row of a tree or table (MUI-024).
fn host_focused(widget: &Widget) -> Option<&str> {
    match widget {
        Widget::Tree { focused, .. } | Widget::Table { focused, .. } => focused.as_deref(),
        _ => None,
    }
}

fn first_enabled(screen: &Screen) -> Option<usize> {
    screen.choices.iter().position(|choice| choice.enabled)
}

fn last_enabled(screen: &Screen) -> Option<usize> {
    screen.choices.iter().rposition(|choice| choice.enabled)
}

/// Whether `document` draws OK and Back: OK on a screen marked `with_ok()`
/// that has no actions of its own drawn as buttons.
pub(crate) fn chrome(document: &Document) -> (bool, bool) {
    let ok = document.has_ok() && crate::layout::buttons(document).is_empty();
    (ok, document.has_back())
}

impl RasterController {
    /// The document may be a new revision of this screen: keep the
    /// selected choice by ID when it is still enabled, else the first
    /// enabled one, which the person has not chosen (KG-08d); keep the
    /// focus on OK or Back while the screen has it.
    /// Rows and tiles follow a new revision as the core says (MUI-027),
    /// and are not activated until a frame draws them. A focused text
    /// entry keeps the focus by ID while it is enabled; a new revision is
    /// the host's answer to one edit in flight (MUI-048).
    pub(crate) fn follow(&mut self, document: &Document) {
        (self.ok, self.back) = chrome(document);
        let entries = enabled_entries(document);
        let find = |id: &str| entries.iter().position(|entry| entry.id == id);
        if let Zone::Entry(at) = self.zone {
            let id = self.entries.get(at).map(|entry| entry.id.clone());
            match id.as_deref().and_then(find) {
                Some(at) => self.zone = Zone::Entry(at),
                // Removed or disabled: the focus to the choices, the entry
                // kept by ID (MUI-027).
                // The cursor, if any, is one the person did not choose
                // from there: Enter or OK first confirms it (KG-08d).
                None => {
                    self.zone = Zone::Choices;
                    self.kept_entry = id;
                    self.kept_moved = self.cursor_moved && !self.cursor_placed;
                    self.cursor_moved = self.selected.is_some();
                    self.cursor_placed = false;
                }
            }
        } else if self.zone == Zone::Choices {
            // Enabled again before the person or the host moved the focus:
            // given back, where the person left it, the cursor as it was.
            if let Some(at) = self.kept_entry.as_deref().and_then(find) {
                self.zone = Zone::Entry(at);
                self.kept_entry = None;
                self.cursor_moved = self.kept_moved;
                self.cursor_placed = false;
            }
        }
        self.entries = entries;
        if !self.has(self.zone) {
            self.zone = Zone::Choices;
        }
        if document.revision() != self.revision {
            self.revision = document.revision();
            self.edits_in_flight = self.edits_in_flight.saturating_sub(1);
            let before = self.focused_item_owned();
            // A row a person's `need` reached is the core's
            // `ListFocus::reached`, told by `tell_reached` (MUI-026).
            for collection in &mut self.collections {
                collection.rebase(document);
            }
            self.in_view = false;
            if self.focused_item_owned() != before {
                self.reveal = true;
            }
            // The rows a wheel step asked for: still awaited while this
            // revision does not hold them, the anchor kept, and the wheel may
            // ask again.
            if let Some(anchor) = &mut self.anchor {
                let holds = collections(document)
                    .get(anchor.collection)
                    .and_then(|widget| window_of(widget))
                    .is_some_and(|(offset, held, _)| {
                        (offset..offset + held).contains(&anchor.next)
                    });
                if !holds {
                    anchor.asked = false;
                }
            }
            // Nothing of the new revision has been drawn yet, and it lifts
            // the guards against a held Enter (CM-10) and against a second
            // shortcut outcome (MK-12a, IA-15).
            self.drawn_item = None;
            self.drawn = false;
            self.chosen = None;
            self.given = None;
            if let Some(open) = &mut self.menu {
                // Chosen again only once a frame of it shows the menu
                // (CM-13a).
                open.drawn = None;
            }
        }
        let another = match &self.drawn_on {
            Some(drawn) => self.drawn && document.revision().is_none() && **drawn != *document,
            None => false,
        };
        if another {
            // Another document of the screen without revisions, as a host
            // driving the controller without the gate may give: nothing of
            // it has been drawn yet (IA-15).
            self.drawn = false;
            self.drawn_item = None;
        }
        self.sync_index(document);
        self.follow_menu(document);
        let screen = document.choice_screen();
        if screen != self.screen {
            let before = self.focused_choice().map(str::to_owned);
            let kept = before.as_deref().and_then(|id| {
                screen
                    .choices
                    .iter()
                    .position(|choice| choice.id == id && choice.enabled)
            });
            // A cursor nobody chose: not the person's (an arrow, a press),
            // nor the host's (its focus, its initial focus): none, this
            // controller's first enabled choice, a revision's fallback, Tab
            // into the list.
            let chosen = before.is_some() && self.chosen_cursor == before;
            let nobody_chose = !chosen;
            // A move of KG-08d not confirmed yet, which a later revision
            // does not lift.
            let pending = self.cursor_moved && !self.cursor_placed;
            // Whether a choice answered OK and Enter in a text entry before
            // this revision: on the document that was on screen, marked OK,
            // the cursor on an enabled option that is the screen's answer
            // ([`answers`]), its dot drawn from there.
            let answered = self.shown_ok
                && self.selected.is_some_and(|index| {
                    self.screen.choices.get(index).is_some_and(|choice| {
                        choice.enabled
                            && !self.shown_actions.contains(&choice.id)
                            && answers(&self.screen, index, self.chosen_cursor.as_deref())
                    })
                });
            // On a screen marked OK, while the focus is where Enter is the
            // screen's (a text entry or area) or on OK, a revision that
            // changes the screen's choices (only then: this is the branch
            // for another choice screen) makes such a cursor follow its
            // first enabled choice, so that a first
            // choice the revision enables is the screen's answer again
            // (MUI-052, the owner, 2027-01-01). While the list has the
            // focus, the cursor is the person's to see: kept by ID while
            // its choice is enabled, as on any screen.
            let away = matches!(self.zone, Zone::Entry(_) | Zone::Ok);
            let replace = document.has_ok() && nobody_chose && away;
            let kept = kept.filter(|_| !replace);
            self.selected = kept.or_else(|| first_enabled(&screen));
            // The revision, not the person, put the cursor on another
            // choice: Enter or OK confirms it before acting on it (KG-08d).
            // A cursor kept by ID, even one moved to another row, is the
            // person's. In the list this holds for every move. A move of a
            // cursor nobody chose, with no other move pending, when no
            // choice answered before the revision (the cursor on none, on
            // an action, a disabled choice, or one OK would not take), is
            // marked placed: OK and Enter in a text entry or area take it at
            // once, once a frame draws it whole in view (KG-08a). Where a
            // choice answered, its dot shown, the move is one of KG-08d
            // from everywhere: the first press shows where the cursor went
            // (the owner, 2027-01-01).
            let after = self
                .selected
                .and_then(|index| screen.choices.get(index))
                .map(|choice| choice.id.as_str());
            if after != before.as_deref() {
                let placed = nobody_chose && !pending && !answered;
                self.cursor_moved = after.is_some();
                self.cursor_placed = self.cursor_moved && placed;
                // While an entry is lost, the state given back with it
                // (KG-08d): this move stays one the person did not make.
                if self.kept_entry.is_some() {
                    self.kept_moved = self.cursor_moved;
                }
            }
            self.screen = screen;
        }
        self.remember_shown(document);
        // The regions, their splits and the region shown read-only
        // (MUI-070 LR-18, LR-28).
        self.follow_regions(document);
    }

    /// Keep what the next revision decides whether a choice answered on:
    /// whether `document` is marked OK, and its actions (KG-08e).
    fn remember_shown(&mut self, document: &Document) {
        self.shown_ok = document.has_ok();
        self.shown_actions = self
            .screen
            .choices
            .iter()
            .filter(|choice| document.is_action(&choice.id))
            .map(|choice| choice.id.clone())
            .collect();
    }

    fn focused_item_owned(&self) -> Option<(String, String)> {
        self.focused_item()
            .map(|(widget, item)| (widget.to_owned(), item.to_owned()))
    }

    /// The open menu on the document followed (MUI-068 CM-13): kept only
    /// while it holds the menu's row, focused, with the same entries (IDs,
    /// labels, enabled states, destructive marks, applicability, keys);
    /// otherwise closed, the focus on its row as MUI-027 has it (CM-12),
    /// and the next frame says why, once.
    fn follow_menu(&mut self, document: &Document) {
        let Some(open) = &self.menu else {
            return;
        };
        let target = (open.widget.as_str(), open.item.as_str());
        let kept = self.focused_item() == Some(target)
            && menu_entries(document, target.0, target.1) == open.entries;
        if !kept {
            self.menu = None;
            self.menu_closed = true;
        }
    }

    /// Whether entry `index` of the open menu has the focus.
    fn menu_focused(&self, index: usize) -> bool {
        self.menu.as_ref().and_then(|open| open.focused) == Some(index)
    }

    /// Whether Activate is a held Enter's repeat: a menu's entry was
    /// chosen in this zone, and no new revision has come since (CM-10).
    fn repeat(&self) -> bool {
        matches!(&self.chosen, Some(chosen) if chosen.zone == self.zone)
    }

    /// The row or tile whose menu is open, widget and item (MUI-068
    /// CM-04).
    pub fn menu_target(&self) -> Option<(&str, &str)> {
        let open = self.menu.as_ref()?;
        Some((open.widget.as_str(), open.item.as_str()))
    }

    /// The open menu, to lay out.
    pub(crate) fn menu_mut(&mut self) -> Option<&mut Menu> {
        self.menu.as_mut()
    }

    /// Whether this frame says why a menu closed by itself (CM-13): true
    /// once, then false in the state that drew it.
    pub(crate) fn take_menu_closed(&mut self) -> bool {
        std::mem::take(&mut self.menu_closed)
    }

    /// The frame being laid out draws `document`: without revisions,
    /// another document than the one a menu's entry was chosen on lifts
    /// the guard against a held Enter (CM-10), and another document than
    /// the one an outcome was given on lifts the guard against a second
    /// shortcut outcome (MK-12a, IA-15).
    pub(crate) fn drawing(&mut self, document: &Document) {
        if matches!(&self.chosen, Some(chosen) if chosen.until.lifted_by(document)) {
            self.chosen = None;
        }
        if matches!(&self.given, Some(given) if given.lifted_by(document)) {
            self.given = None;
        }
        // What `follow` compares a document without revisions with.
        self.drawn_on = match (document.revision(), self.drawn_on.take()) {
            (None, Some(drawn)) if *drawn == *document => Some(drawn),
            (None, _) => Some(Arc::new(document.clone())),
            (Some(_), _) => None,
        };
    }

    /// The platform whose keys the next shortcuts are routed with: the
    /// renderer's, for the frame being laid out.
    pub(crate) fn set_key_platform(&mut self, platform: KeyPlatform) {
        self.platform = platform;
    }

    /// The platform whose keys [`RasterKey::Shortcut`] is routed with: that
    /// of the renderer that laid out the last frame with this state,
    /// [`KeyPlatform::Kms`] before any.
    pub fn key_platform(&self) -> KeyPlatform {
        self.platform
    }

    /// Whether the screen `document`, the one this state follows, binds
    /// `shortcut` with this state's focus, on its key platform
    /// ([`Self::key_platform`]): the platform layer's question, "send this
    /// key as [`RasterKey::Shortcut`], or let it keep its normal meaning?"
    /// (MUI-068 MK-16, MK-16a). The core's rule, [`shortcut_bindings`]: an
    /// action's shortcut, an item command's, the host's or the platform's
    /// key of a standard command declared, disabled ones included, of the
    /// whole screen and not only of the focused widget, so that a key
    /// another widget binds gives nothing rather than another meaning;
    /// never a letter or digit alone of a standard command the row menu
    /// does not list; in a text entry, only an action's key that acts
    /// there, every other key being the entry's; nothing on a screen
    /// holding a secret entry or a slot (MK-06).
    ///
    /// Being bound is not acting: the key is still routed against the
    /// document shown, under this renderer's guards. A platform that holds
    /// a [`crate::ControllerGate`], which never lends its controller, asks
    /// [`shortcut_bindings`] with the focus the gate gives
    /// (`ControllerGate::focused_item`) and the focused entry
    /// ([`Self::focused_entry`], read in a draw): only whether a text entry
    /// has the focus changes the answer.
    pub fn binds(&self, document: &Document, shortcut: &Shortcut) -> bool {
        shortcut_bindings(document, self.platform).binds(self.shortcut_focus(), shortcut)
    }

    /// Whether the screen `document` binds the platform's own key of the
    /// standard command `command`, outside the shortcut vocabulary:
    /// Alt+Left or Alt+Right, `Cmd+[` or `Cmd+]` on macOS (MUI-068 SC-05,
    /// MK-16a), with this state's focus. The platform layer's question for
    /// [`RasterKey::Standard`], as [`Self::binds`] is for
    /// [`RasterKey::Shortcut`]: Back or Forward, once a tree, table or
    /// tiles of the body declares it, enabled or not, whichever widget has
    /// the focus, so that a tree that does not declare it never takes the
    /// key as Left or Right; never in a text entry, whose keys these are
    /// (SC-09), nor on a screen holding a secret entry or a slot (MK-06).
    /// Off the widget that declares it, the key then gives nothing.
    pub fn binds_standard(&self, document: &Document, command: StandardCommand) -> bool {
        let bindings = shortcut_bindings(document, self.platform);
        bindings.binds_standard(self.shortcut_focus(), command)
    }

    /// Record where the focused item is in `document`.
    fn sync_index(&mut self, document: &Document) {
        self.item_index = match self.zone {
            Zone::Collection(c) => self.collections.get(c).and_then(|collection| {
                let item = collection.item()?;
                let widget = *collections(document).get(c)?;
                (0..)
                    .map_while(|index| item_at(widget, index).map(|(id, _)| (index, id)))
                    .find(|(_, id)| *id == item)
                    .map(|(index, _)| index)
            }),
            _ => None,
        };
    }

    /// Whether this screen has `zone`. The list zone always exists: it
    /// scrolls when there is nothing to focus.
    fn has(&self, zone: Zone) -> bool {
        match zone {
            Zone::Collection(c) => c < self.collections.len(),
            Zone::Entry(at) => at < self.entries.len(),
            Zone::Choices => true,
            Zone::Back => self.back,
            Zone::Ok => self.ok,
            Zone::Splitter(region) | Zone::Region(region) => self.regions.has(region),
        }
    }

    pub(crate) fn zone(&self) -> Zone {
        self.zone
    }

    pub(crate) fn offset(&self) -> u32 {
        self.offset
    }

    pub(crate) fn reveal(&self) -> bool {
        self.reveal
    }

    /// Whether the next draw scrolls the list's cursor into view, rather
    /// than the focus.
    pub(crate) fn reveal_cursor(&self) -> bool {
        self.reveal_cursor
    }

    /// Whether a revision moved the list's cursor and no key of the
    /// person's has acknowledged it since (KG-08d), as the focused zone
    /// sees it: from a text entry or area and from OK, a cursor nobody chose
    /// that a revision placed when no choice answered is not a move to
    /// confirm (the owner,
    /// 2027-01-01); from the list it is. What activation picks, the dot and
    /// the accessibility tree all read this, so that they agree.
    pub(crate) fn cursor_moved(&self) -> bool {
        self.cursor_moved && !(self.cursor_placed && matches!(self.zone, Zone::Entry(_) | Zone::Ok))
    }

    /// Whether the list's cursor is the screen's answer for OK and Enter in
    /// a text entry ([`answers`]): `false` without a cursor.
    pub(crate) fn cursor_answers(&self) -> bool {
        self.selected
            .is_some_and(|cursor| answers(&self.screen, cursor, self.chosen_cursor.as_deref()))
    }

    /// The widget ID of the focused text entry (MUI-048), or `None`.
    ///
    /// This is the platform's switch for text input: while it names an
    /// entry, the platform enables its input method and sends typed and
    /// committed text as [`RasterKey::Edit`]`(TextEdit::Insert)`, right-to-
    /// left text and bidirectional marks included (MUI-057); otherwise it
    /// turns the input method off and decodes keys as navigation. It stays
    /// public for that reason.
    pub fn focused_entry(&self) -> Option<&str> {
        match self.zone {
            Zone::Entry(at) => self.entries.get(at).map(|entry| entry.id.as_str()),
            _ => None,
        }
    }

    /// The widget ID of the focused text area (MUI-059).
    pub fn focused_area(&self) -> Option<&str> {
        match self.zone {
            Zone::Entry(at) => self
                .entries
                .get(at)
                .filter(|entry| entry.area)
                .map(|entry| entry.id.as_str()),
            _ => None,
        }
    }

    /// The column Up and Down keep in the focused text area (TA-21).
    pub(crate) fn area_goal(&self) -> Option<i32> {
        self.area_goal
    }

    /// Record the focused text area's caret moves as a frame laid them out.
    pub(crate) fn set_area_moves(&mut self, moves: Option<AreaMoves>) {
        self.area_moves = moves;
    }

    /// The key held while edits are in flight, if any (MUI-048).
    pub fn held_key(&self) -> Option<&RasterKey> {
        self.held.as_ref()
    }

    /// Each text entry's scroll in the last frame laid out with this state.
    pub(crate) fn entry_scrolls(&self) -> &[EntryScroll] {
        &self.scrolls
    }

    /// Record each text entry's scroll as a frame laid it out.
    pub(crate) fn set_entry_scrolls(&mut self, scrolls: Vec<EntryScroll>) {
        self.scrolls = scrolls;
    }

    /// The key held while edits were in flight (see [`Controller::handle`]
    /// for this controller), applied to `document` once it is the host's
    /// answer to every edit: [`RasterOutcome::Continue`] when no key is
    /// held, or while an edit is still in flight, when the key stays held.
    /// Without a held key, the select of the row a person's `need` asked
    /// for, once, when the revision answering it went there and a frame of
    /// it has shown that row focused (MUI-026, MUI-027): the host learns
    /// where the focus is without waiting for the next key.
    /// Call it with each new document of the screen, after drawing it and
    /// before the next key, whether a key is held or not: a held key not
    /// released before the next key is dropped, and a reached row is told
    /// only here. A new screen needs a new controller, so a held key never
    /// crosses screens. Through a gate, send [`RasterKey::ReleaseHeld`].
    pub fn release(&mut self, document: &Document) -> Result<RasterOutcome, StaleScreen> {
        if document.screen_id() != self.screen.id {
            return Err(StaleScreen);
        }
        self.follow(document);
        if self.edits_in_flight > 0 {
            return Ok(RasterOutcome::Continue);
        }
        match self.held.take() {
            Some(key) => self.handle(document, key),
            None => Ok(self.tell_reached(document)),
        }
    }

    /// The select of the row a person's `need` asked for, once the
    /// revision answering it went there (MUI-026, MUI-027), so that the
    /// host knows where the focus is without waiting for the next key: only
    /// once a frame of the revision followed has drawn that row focused,
    /// whole in view, and so, through the gate, presented it, while its
    /// tree or table still has the focus on it; once. A navigation, as the
    /// select of a key's move is. Given by [`Self::release`], which a host
    /// calls after each new revision is presented.
    fn tell_reached(&mut self, document: &Document) -> RasterOutcome {
        let focused = match self.zone {
            Zone::Collection(c) => Some(c),
            _ => None,
        };
        // The core keeps the row reached, and ends it with any move of
        // that list's focus and with a host's `focused` naming it or moving
        // the focus (`ListFocus::reached`). A tree or table without the
        // focus is never told: the person left it.
        for (c, collection) in self.collections.iter_mut().enumerate() {
            if let Collection::List(list) = collection {
                if Some(c) != focused {
                    list.take_reached();
                }
            }
        }
        let Some(c) = focused else {
            return RasterOutcome::Continue;
        };
        let Some(Collection::List(list)) = self.collections.get_mut(c) else {
            return RasterOutcome::Continue;
        };
        let Some(item) = list.reached().map(str::to_owned) else {
            return RasterOutcome::Continue;
        };
        let host = collections(document)
            .into_iter()
            .find(|widget| widget.id() == list.widget())
            .and_then(host_focused);
        if host == Some(item.as_str()) {
            // The host says it already.
            list.take_reached();
            return RasterOutcome::Continue;
        }
        let widget = list.widget().to_owned();
        let shown = self
            .drawn_item
            .as_ref()
            .is_some_and(|(drawn, row)| *drawn == widget && *row == item);
        if !self.drawn || !shown {
            // Not shown yet: told once a frame shows it.
            return RasterOutcome::Continue;
        }
        list.take_reached();
        let intent = ItemIntent {
            screen_id: document.screen_id().to_owned(),
            revision: document.revision(),
            widget,
            action: ItemAction::Select(item),
        };
        match document.check_item_intent(&intent) {
            Ok(()) => RasterOutcome::Intent(intent),
            Err(_) => RasterOutcome::Continue,
        }
    }

    /// Whether [`RasterKey::PrimaryEnter`] is the screen's OK here (MUI-059
    /// TA-23, TA-23a): a text entry or area has the focus, no row menu is
    /// open, the screen is marked `with_ok()`, and the document holds no
    /// `SecretEntry` (MK-06).
    fn primary_enter_acts(&self, document: &Document) -> bool {
        matches!(self.zone, Zone::Entry(_))
            && self.menu.is_none()
            && document.has_ok()
            && !document.has_secret_entry()
    }

    /// Whether `key` is held while edits are in flight: one that would
    /// act on a value the person has not seen, a shortcut included
    /// (MUI-068 MK-03). Edits, focus moves and scrolling are not, nor
    /// Cancel and Interrupt.
    fn holds(&self, key: &RasterKey) -> bool {
        match key {
            // A text area's Up, Down, Page Up, Page Down, Home and End are
            // `Caret(To(n))`, computed from the frame on screen and bound
            // to its revision: held until that frame shows the answers
            // (MUI-059 TA-21).
            key if computed_move(key) && self.focused_area().is_some() => true,
            // A splitter's moves change no decision (MUI-070 LR-27).
            RasterKey::Activate if matches!(self.zone, Zone::Splitter(_)) => false,
            RasterKey::Press(Target::Splitter(_) | Target::Region(_)) => false,
            RasterKey::Activate
            | RasterKey::PrimaryEnter
            | RasterKey::Shortcut(_)
            | RasterKey::Standard(_)
            | RasterKey::StandardButton(_) => true,
            RasterKey::ZoomOut => !matches!(self.zone, Zone::Entry(_)),
            // A release on the menu's focused entry chooses it.
            RasterKey::Press(Target::MenuItem(index)) => self.menu_focused(*index),
            RasterKey::Press(target) => {
                !matches!(target, Target::Entry { .. }) && self.is_focused(*target)
            }
            _ => false,
        }
    }

    /// The focused row or selected tile of each tree, table or tiles, in
    /// document order, drawn as such even when another zone has the focus.
    pub(crate) fn collection_items(&self) -> Vec<Option<&str>> {
        self.collections.iter().map(Collection::item).collect()
    }

    /// The focused target, as drawn: the selected choice in the list zone,
    /// the focused row or selected tile of a tree, table or tiles, a text
    /// entry with the caret of the document last followed, OK or Back, or a
    /// splitter; `None` while a layout region is shown read-only. A row and
    /// a button of the same choice are the same focus.
    pub fn focus(&self) -> Option<Target> {
        match self.zone {
            Zone::Collection(collection) => self
                .item_index
                .map(|index| Target::Item { collection, index }),
            Zone::Entry(at) => self.entries.get(at).map(|entry| Target::Entry {
                entry: entry.index,
                caret: entry.caret,
            }),
            Zone::Choices => self.selected.map(Target::Row),
            Zone::Back => Some(Target::Back),
            Zone::Ok => Some(Target::Ok),
            Zone::Splitter(region) => Some(Target::Splitter(region)),
            // Shown read-only: nothing has the focus (MUI-070 LR-18).
            Zone::Region(_) => None,
        }
    }

    /// Record what a draw laid out, with the offset it used, whether it
    /// drew the focused row or tile whole, in view: only then may it be
    /// activated, and whether it drew the list's cursor as a row not whole
    /// in view: then Enter or OK shows it first.
    pub(crate) fn laid_out(&mut self, page: RasterPage, in_view: bool, cursor_hidden: bool) {
        self.offset = page.offset;
        self.page = Some(page);
        self.reveal = false;
        self.reveal_cursor = false;
        self.in_view = in_view;
        self.cursor_hidden = cursor_hidden;
        self.drawn = true;
        self.drawn_item = if in_view {
            self.focused_item_owned()
        } else {
            None
        };
        if in_view {
            if let Zone::Collection(c) = self.zone {
                if let Some(collection) = self.collections.get_mut(c) {
                    collection.shown();
                }
            }
        }
    }

    /// Rows a page key moves, from the last frame laid out.
    pub(crate) fn set_page_rows(&mut self, rows: u64) {
        self.page_rows = rows.max(1);
    }

    fn scroll(&mut self, next: impl FnOnce(u32, RasterPage) -> u32) {
        if let Some(page) = self.page {
            self.offset = next(self.offset, page).min(page.max_offset);
        }
    }

    /// Move the list's cursor to the next or previous enabled choice. With
    /// no focused choice (the host's `None`), the first step goes to the
    /// first enabled choice, or back to the last one: the person's own
    /// move, so Enter acts on it once a frame shows it.
    fn step(&mut self, forward: bool) {
        let enabled = |index: &usize| {
            self.screen
                .choices
                .get(*index)
                .is_some_and(|choice| choice.enabled)
        };
        let next = match self.selected {
            None if forward => first_enabled(&self.screen),
            None => last_enabled(&self.screen),
            Some(current) if forward => (current + 1..self.screen.choices.len()).find(enabled),
            Some(current) => (0..current).rev().find(enabled),
        };
        if let Some(next) = next {
            self.selected = Some(next);
            self.choose_cursor();
        }
        self.reveal = true;
    }

    /// The person put the list's cursor where it is on purpose: it is the
    /// screen's answer for OK and Enter in a text entry while it stays
    /// there ([`answers`]).
    pub(crate) fn choose_cursor(&mut self) {
        self.chosen_cursor = self.focused_choice().map(str::to_owned);
    }

    /// The zones in order: each tree, table or tiles, each enabled text
    /// entry, the list, Back, OK.
    fn zones(&self) -> Vec<Zone> {
        (0..self.collections.len())
            .map(Zone::Collection)
            .chain((0..self.entries.len()).map(Zone::Entry))
            .chain([Zone::Choices, Zone::Back, Zone::Ok])
            .collect()
    }

    /// Move to the previous or next zone. Returns whether it moved. The
    /// list is skipped when it has no enabled choice. Entered with no
    /// focused choice (the host's `None`), in either direction, it puts
    /// the cursor on its first enabled choice, as the person's own move.
    fn change_zone(&mut self, forward: bool) -> bool {
        let order = self.zones();
        let Some(at) = order.iter().position(|zone| *zone == self.zone) else {
            return false;
        };
        let usable = |zone: &Zone| match zone {
            Zone::Choices => self.selected.is_some() || first_enabled(&self.screen).is_some(),
            other => self.has(*other),
        };
        let next = if forward {
            order[at + 1..].iter().copied().find(|zone| usable(zone))
        } else {
            order[..at].iter().rev().copied().find(|zone| usable(zone))
        };
        match next {
            Some(zone) => {
                if zone == Zone::Choices && self.selected.is_none() {
                    self.selected = first_enabled(&self.screen);
                }
                self.zone = zone;
                self.reveal = true;
                true
            }
            None => false,
        }
    }

    /// Whether Tab moves between zones rather than along the list.
    fn has_zones(&self) -> bool {
        self.ok || self.back || !self.collections.is_empty() || !self.entries.is_empty()
    }

    /// Act on the focus, as Enter or a click on it.
    fn activate(&mut self, document: &Document) -> RasterOutcome {
        match self.zone {
            Zone::Back => RasterOutcome::Cancel,
            // Keys of their own (MUI-070 LR-18, LR-30).
            Zone::Splitter(_) | Zone::Region(_) => RasterOutcome::Continue,
            Zone::Collection(c) => {
                if !self.in_view {
                    // Not drawn in view: show it first.
                    self.reveal = true;
                    return RasterOutcome::Continue;
                }
                match self
                    .collections
                    .get_mut(c)
                    .and_then(|collection| collection.activate(document))
                {
                    Some(intent) => RasterOutcome::Intent(intent),
                    None => RasterOutcome::Continue,
                }
            }
            // In a text entry, the screen's Enter, as OK: only on a screen
            // marked OK (MUI-052).
            Zone::Entry(_) if !document.has_ok() => RasterOutcome::Continue,
            Zone::Choices | Zone::Ok | Zone::Entry(_) => {
                let answers = self.cursor_answers();
                let cursor = self
                    .selected
                    .and_then(|index| self.screen.choices.get(index))
                    .filter(|choice| choice.enabled)
                    .map(|choice| choice.id.clone());
                if let Some(id) = cursor.clone() {
                    if picks_cursor(document, self.zone, &id, self.cursor_moved(), answers) {
                        if self.cursor_hidden {
                            // Not drawn whole in view: show it first, and
                            // act on the next press, once it is seen.
                            return self.show_cursor();
                        }
                        return RasterOutcome::Select(Select {
                            screen_id: self.screen.id.clone(),
                            choice_id: id,
                        });
                    }
                    if picks_cursor(document, self.zone, &id, false, answers) {
                        // A revision moved it there: this press only
                        // confirms where it went, the next one acts.
                        return self.show_cursor();
                    }
                }
                if self.zone == Zone::Choices {
                    return RasterOutcome::Continue;
                }
                // OK, or Enter in a text entry, on a screen marked OK.
                if self.screen.choices.is_empty() {
                    return RasterOutcome::Confirm;
                }
                // No cursor that answers: the first choice, enabled and an
                // option, is the answer. Put the cursor on it and show it;
                // the next press acts (KG-08d). Never a later choice.
                let first = self.screen.choices.first();
                if first.is_some_and(|first| first.enabled && !document.is_action(&first.id))
                    && (cursor.is_none() || !answers)
                {
                    self.selected = Some(0);
                    self.cursor_moved = false;
                    self.reveal = true;
                    self.reveal_cursor = true;
                }
                RasterOutcome::Continue
            }
        }
    }

    /// Show the list's cursor and act on nothing (KG-08a, KG-08c, KG-08d):
    /// scroll it into view when the frame on screen did not draw its row
    /// whole in view, and acknowledge it when a revision moved it there.
    /// The next press, once a frame shows it, acts.
    fn show_cursor(&mut self) -> RasterOutcome {
        self.cursor_moved = false;
        if self.cursor_hidden {
            self.reveal = true;
            self.reveal_cursor = true;
        }
        RasterOutcome::Continue
    }

    /// Focus `target`; `None` when this screen has no such enabled target,
    /// else what focusing it gave.
    fn point(&mut self, document: &Document, target: Target) -> Option<RasterOutcome> {
        match target {
            Target::Row(index) | Target::Button(index) => {
                if !self
                    .screen
                    .choices
                    .get(index)
                    .is_some_and(|choice| choice.enabled)
                {
                    return None;
                }
                self.selected = Some(index);
                self.choose_cursor();
                self.zone = Zone::Choices;
            }
            Target::Ok if self.ok => self.zone = Zone::Ok,
            Target::Back if self.back => self.zone = Zone::Back,
            Target::Ok | Target::Back => return None,
            // Only an open menu has these; the regions' own are handled
            // before (MUI-070).
            Target::Menu
            | Target::MenuItem(_)
            | Target::OutsideMenu
            | Target::Splitter(_)
            | Target::Region(_) => return None,
            Target::Entry { entry, caret } => {
                let at = self.entries.iter().position(|focus| focus.index == entry)?;
                self.zone = Zone::Entry(at);
                self.reveal = true;
                if caret == self.entries[at].caret {
                    return Some(RasterOutcome::Continue);
                }
                let edit = TextEdit::Caret(CaretMove::To(caret));
                return Some(self.entry_intent(document, at, edit));
            }
            Target::Item { collection, index } | Target::Expander { collection, index } => {
                let widget = *collections(document).get(collection)?;
                let (item, expandable) = item_at(widget, index)?;
                if matches!(target, Target::Expander { .. }) && !expandable {
                    return None;
                }
                let focus = self.collections.get_mut(collection)?;
                let intent = focus.point(document, item);
                self.zone = Zone::Collection(collection);
                self.item_index = Some(index);
                self.reveal = true;
                return Some(intent.map_or(RasterOutcome::Continue, RasterOutcome::Intent));
            }
        }
        self.reveal = true;
        Some(RasterOutcome::Continue)
    }

    /// Whether `target` has the focus.
    fn is_focused(&self, target: Target) -> bool {
        match (target, self.focus()) {
            (Target::Row(a) | Target::Button(a), Some(Target::Row(b))) => a == b,
            (
                Target::Item { collection, index } | Target::Expander { collection, index },
                Some(Target::Item {
                    collection: c,
                    index: i,
                }),
            ) => collection == c && index == i,
            (Target::Entry { entry: a, .. }, Some(Target::Entry { entry: b, .. })) => a == b,
            (a, b) => Some(a) == b,
        }
    }

    /// Open the menu of the focused row or tile (MUI-068 CM-03 to CM-06):
    /// only on a screen with a row menu, on a row a frame drew whole in
    /// view, else scrolled into view first; only when it has an entry.
    fn open_menu(&mut self, document: &Document) -> RasterOutcome {
        if !has_menus(document) {
            return RasterOutcome::Continue;
        }
        let Some((widget, item)) = self.focused_item_owned() else {
            return RasterOutcome::Continue;
        };
        if self.drawn_item.as_ref() != Some(&(widget.clone(), item.clone())) {
            // Shown first; the next press, once it is seen, opens (CM-05).
            self.reveal = true;
            return RasterOutcome::Continue;
        }
        let entries = menu_entries(document, &widget, &item);
        if !entries.is_empty() {
            self.menu = Some(Menu::new(widget, item, entries));
        }
        RasterOutcome::Continue
    }

    /// A secondary click on `target` (CM-03, CM-20): on a row or tile of a
    /// screen with a row menu, focus it and open its menu; nothing
    /// elsewhere. The pointer names the item the frame on screen drew, so
    /// the menu opens at once.
    fn menu_at(&mut self, document: &Document, target: Target) -> RasterOutcome {
        if !has_menus(document) || !matches!(target, Target::Item { .. }) {
            return RasterOutcome::Continue;
        }
        let Some(outcome) = self.point(document, target) else {
            return RasterOutcome::Continue;
        };
        if let Some((widget, item)) = self.focused_item_owned() {
            let entries = menu_entries(document, &widget, &item);
            if !entries.is_empty() {
                self.menu = Some(Menu::new(widget, item, entries));
            }
        }
        outcome
    }

    /// A key while the row menu is open; see the module's documentation.
    fn menu_key(&mut self, document: &Document, key: RasterKey) -> RasterOutcome {
        let Some(open) = self.menu.as_mut() else {
            return RasterOutcome::Continue;
        };
        match key {
            RasterKey::Previous => open.step(false),
            RasterKey::Next => open.step(true),
            RasterKey::Top => open.edge(false),
            RasterKey::Bottom => open.edge(true),
            RasterKey::Activate => return self.choose(document),
            RasterKey::Point(Target::MenuItem(index)) => open.point(index),
            RasterKey::Press(Target::MenuItem(index)) => {
                if open.focused == Some(index) {
                    return self.choose(document);
                }
                open.point(index);
            }
            // The box outside its entries.
            RasterKey::Point(Target::Menu) | RasterKey::Press(Target::Menu) => {}
            // One Escape leaves one level; a press outside the menu closes
            // it and does nothing else (CM-11).
            RasterKey::Cancel
            | RasterKey::NextZone
            | RasterKey::PreviousZone
            | RasterKey::Point(_)
            | RasterKey::Press(_)
            | RasterKey::MenuAt(_) => self.menu = None,
            RasterKey::Interrupt => {
                self.menu = None;
                return RasterOutcome::Interrupt;
            }
            // No type-ahead, no access key, and the rows under the menu
            // neither move, scroll nor sort (CM-09, CM-17).
            _ => {}
        }
        RasterOutcome::Continue
    }

    /// Enter on the open menu: the command of its focused entry, enabled,
    /// once a frame of the revision followed has shown it focused (CM-07,
    /// CM-10, CM-13a), checked against `document` (CM-02). The menu then
    /// closes, the focus on its row (CM-12), and Activate in that zone
    /// gives nothing until a new revision (CM-10).
    fn choose(&mut self, document: &Document) -> RasterOutcome {
        let Some(open) = &self.menu else {
            return RasterOutcome::Continue;
        };
        let Some(entry) = open.chosen() else {
            return RasterOutcome::Continue;
        };
        let intent = CommandIntent {
            screen_id: document.screen_id().to_owned(),
            revision: document.revision(),
            widget: open.widget.clone(),
            target: entry.target.clone(),
            command: entry.command.clone(),
        };
        if document.check_command_intent(&intent).is_err() {
            return RasterOutcome::Continue;
        }
        self.menu = None;
        self.chosen = Some(Chosen {
            zone: self.zone,
            until: Given::on(document),
        });
        // Nor does a shortcut give anything more on this revision (MK-12a,
        // IA-15), as after a shortcut.
        self.given = Some(Given::on(document));
        RasterOutcome::Command(intent)
    }

    /// Where the focus is, as the core routes a shortcut from it. A text
    /// entry too while the one a revision took away is kept
    /// ([`Self::kept_entry`]), as in the text console: the person may still
    /// be typing, so that a letter alone is never an action's shortcut
    /// there, and a function key or Ctrl with a letter acts as in an entry
    /// (MUI-027, IA-13, IA-14).
    fn shortcut_focus(&self) -> ShortcutFocus<'_> {
        if self.kept_entry.is_some() {
            return ShortcutFocus::Entry;
        }
        match self.zone {
            Zone::Collection(c) => match self.collections.get(c) {
                Some(collection) => ShortcutFocus::Collection {
                    widget: collection.widget(),
                    item: collection.item(),
                },
                None => ShortcutFocus::Elsewhere,
            },
            Zone::Entry(_) => ShortcutFocus::Entry,
            Zone::Choices | Zone::Back | Zone::Ok | Zone::Splitter(_) | Zone::Region(_) => {
                ShortcutFocus::Elsewhere
            }
        }
    }

    /// Whether a shortcut may give an outcome now (IA-15, MK-12a): a frame
    /// of the revision followed was laid out, no outcome was given on it
    /// yet, and the menu is closed (CM-17).
    fn shortcuts_act(&self) -> bool {
        self.drawn && self.given.is_none() && self.menu.is_none()
    }

    /// What `shortcut` gives on `document`, the one shown (MUI-068 MK-02,
    /// SC-03 to SC-10): the core's route ([`route_shortcut`]) with this
    /// platform's keys, under this renderer's guards; see the module's
    /// documentation.
    fn shortcut(&mut self, document: &Document, shortcut: &Shortcut) -> RasterOutcome {
        if !self.shortcuts_act() || !receivable(self.platform, shortcut) {
            return RasterOutcome::Continue;
        }
        let platform = self.platform;
        let standard = |command| standard_key(platform, command);
        let focus = self.shortcut_focus();
        let Some(route) = route_shortcut(document, focus, shortcut, standard) else {
            return RasterOutcome::Continue;
        };
        if let Some(item) = route.item() {
            let drawn = self
                .drawn_item
                .as_ref()
                .is_some_and(|(widget, shown)| (widget.as_str(), shown.as_str()) == item);
            if !drawn {
                // Never on a row the person has not seen focused (IA-15,
                // MUI-029): shown first, and the next press acts (CM-05).
                self.reveal = true;
                return RasterOutcome::Continue;
            }
        }
        let outcome = match route {
            ShortcutRoute::Activate(event) => RasterOutcome::Select(event),
            ShortcutRoute::Command(intent) => RasterOutcome::Command(intent),
            ShortcutRoute::Intent(intent) => RasterOutcome::Intent(intent),
            _ => return RasterOutcome::Continue,
        };
        self.given = Some(Given::on(document));
        outcome
    }

    /// Back's or Forward's intent from the platform's own key of
    /// `command`, or with `button` from the mouse's (MUI-068 SC-05, SC-09,
    /// SC-09a): the core's route ([`route_standard`]) under this
    /// renderer's guards; see [`RasterKey::Standard`] and
    /// [`RasterKey::StandardButton`]. Back and Forward act on the widget,
    /// never on its focused row, so no frame need have drawn that row
    /// (unlike `shortcut`).
    fn standard(
        &mut self,
        document: &Document,
        command: StandardCommand,
        button: bool,
    ) -> RasterOutcome {
        if !self.shortcuts_act() {
            return RasterOutcome::Continue;
        }
        let source = if button {
            StandardSource::Button
        } else {
            StandardSource::Key
        };
        let route = route_standard(document, self.shortcut_focus(), command, source);
        let Some(ShortcutRoute::Intent(intent)) = route else {
            return RasterOutcome::Continue;
        };
        self.given = Some(Given::on(document));
        RasterOutcome::Intent(intent)
    }

    /// Toggle the focused tree row through its expander.
    fn toggle(&self, document: &Document, collection: usize, index: usize) -> RasterOutcome {
        let toggle = collections(document)
            .get(collection)
            .and_then(|widget| {
                let (item, expandable) = item_at(widget, index)?;
                expandable.then(|| ItemIntent {
                    screen_id: document.screen_id().to_owned(),
                    revision: document.revision(),
                    widget: widget.id().to_owned(),
                    action: ItemAction::Toggle(item.to_owned()),
                })
            })
            .filter(|intent| document.check_item_intent(intent).is_ok());
        toggle.map_or(RasterOutcome::Continue, RasterOutcome::Intent)
    }

    /// A key in a tree or table.
    fn list_key(&mut self, document: &Document, c: usize, key: &RasterKey) -> RasterOutcome {
        let list_key = match key {
            RasterKey::Previous => ListKey::Up,
            RasterKey::Next => ListKey::Down,
            RasterKey::PageUp => ListKey::PageUp,
            RasterKey::PageDown => ListKey::PageDown,
            RasterKey::Top => ListKey::Home,
            RasterKey::Bottom => ListKey::End,
            RasterKey::Left => ListKey::Left,
            RasterKey::Right => ListKey::Right,
            RasterKey::SortNext => ListKey::SortNext,
            RasterKey::SortReverse => ListKey::SortReverse,
            _ => return RasterOutcome::Continue,
        };
        let page = self.page_rows;
        let Some(Collection::List(list)) = self.collections.get_mut(c) else {
            return RasterOutcome::Continue;
        };
        let intent = list.handle(document, list_key, page);
        if !matches!(key, RasterKey::SortNext | RasterKey::SortReverse) {
            self.reveal = true;
        }
        intent.map_or(RasterOutcome::Continue, RasterOutcome::Intent)
    }

    /// A key on tiles; `None` for the keys that scroll.
    fn tile_key(
        &mut self,
        document: &Document,
        c: usize,
        key: &RasterKey,
    ) -> Option<RasterOutcome> {
        let tile_key = match key {
            RasterKey::Previous => TileKey::Up,
            RasterKey::Next => TileKey::Down,
            RasterKey::Left => TileKey::Left,
            RasterKey::Right => TileKey::Right,
            RasterKey::ZoomOut => TileKey::Back,
            RasterKey::SortNext | RasterKey::SortReverse => return Some(RasterOutcome::Continue),
            _ => return None,
        };
        let Some(Collection::Tiles(tiles)) = self.collections.get_mut(c) else {
            return Some(RasterOutcome::Continue);
        };
        let intent = tiles.handle(document, tile_key);
        self.reveal = true;
        Some(intent.map_or(RasterOutcome::Continue, RasterOutcome::Intent))
    }

    /// A line step, the wheel's, at the end of what is drawn, where that
    /// end is a windowed tree or table that holds no more rows that way
    /// (MUI-026: every row is reachable): its last row held drawn in view
    /// going down, its first going up. Then a `need` for the block around
    /// the next row, as a key's would ask, centred on it, leaving the focus
    /// where it is and activating nothing; nothing more that way until a
    /// revision comes, and the frame that holds the next row draws the edge
    /// row where it was ([`Anchor`]). The tree or table is the one with the
    /// focus, else, on a screen without regions, the only windowed one.
    /// `None` when the step scrolls the page as before: other content
    /// drawn at the end keeps scrolling normally.
    fn wheel_need(&mut self, document: &Document, down: bool) -> Option<RasterOutcome> {
        if self
            .anchor
            .as_ref()
            .is_some_and(|anchor| anchor.down != down)
        {
            // The other way: the rows asked for are no longer awaited.
            self.anchor = None;
        }
        let page = self.page?;
        let at_end = if down {
            self.offset >= page.max_offset
        } else {
            self.offset == 0
        };
        if !at_end {
            return None;
        }
        let widgets = collections(document);
        // A tree or table with rows past its window that way, its edge row
        // drawn in view: its index, the edge and next rows, where the edge
        // was drawn, and the total.
        let beyond = |c: usize| -> Option<(usize, u64, u64, i32, u64)> {
            let widget = widgets.get(c)?;
            let (offset, held, total) = window_of(widget)?;
            let edges = self.row_edges.get(c)?;
            let (edge, next, y) = if down {
                let next = Some(offset + held).filter(|next| *next < total)?;
                (next - 1, next, edges.last?)
            } else {
                (offset, offset.checked_sub(1)?, edges.first?)
            };
            Some((c, edge, next, y, total))
        };
        let (c, edge, next, y, total) = match self.zone {
            Zone::Collection(c) => beyond(c),
            _ if !self.has_regions() => {
                let mut windowed = (0..widgets.len()).filter_map(beyond);
                match (windowed.next(), windowed.next()) {
                    (Some(only), None) => Some(only),
                    _ => None,
                }
            }
            _ => None,
        }?;
        if self.anchor.as_ref().is_some_and(|anchor| anchor.asked) {
            // Asked already: nothing more until a revision comes.
            return Some(RasterOutcome::Continue);
        }
        let count = u64::from(NEED_BLOCK).min(total);
        let first = next.saturating_sub(count / 2).min(total - count);
        let intent = ItemIntent {
            screen_id: document.screen_id().to_owned(),
            revision: document.revision(),
            widget: widgets[c].id().to_owned(),
            action: ItemAction::Need {
                first,
                count: count as u32,
            },
        };
        document.check_item_intent(&intent).ok()?;
        self.anchor = Some(Anchor {
            collection: c,
            edge,
            y,
            next,
            down,
            asked: true,
        });
        Some(RasterOutcome::Intent(intent))
    }

    /// Where the frame laid out on `document` puts the view, once a wheel
    /// step's rows arrived: its tree or table, the edge row's index among
    /// the rows held if held, the next row's, and the edge row's top in the
    /// view. `None` when nothing is awaited or `document` does not hold the
    /// next row yet.
    pub(crate) fn anchor_rows(
        &self,
        document: &Document,
    ) -> Option<(usize, Option<usize>, usize, i32)> {
        let anchor = self.anchor.as_ref()?;
        let (offset, held, _) = window_of(*collections(document).get(anchor.collection)?)?;
        let index = |position: u64| {
            let index = position.checked_sub(offset)?;
            (index < held).then_some(index as usize)
        };
        let next = index(anchor.next)?;
        Some((anchor.collection, index(anchor.edge), next, anchor.y))
    }

    /// A frame drew the rows the wheel asked for: no longer awaited.
    pub(crate) fn clear_anchor(&mut self) {
        self.anchor = None;
    }

    /// Record where the frame laid out drew each tree's or table's edge
    /// rows.
    pub(crate) fn set_row_edges(&mut self, edges: Vec<RowEdges>) {
        self.row_edges = edges;
    }

    fn scroll_key(&mut self, key: &RasterKey) {
        match key {
            RasterKey::Previous | RasterKey::PreviousZone | RasterKey::LineUp => {
                self.scroll(|offset, page| offset.saturating_sub(page.line.max(1)));
            }
            RasterKey::Next | RasterKey::NextZone | RasterKey::LineDown => {
                self.scroll(|offset, page| offset.saturating_add(page.line.max(1)));
            }
            RasterKey::PageUp => {
                self.scroll(|offset, page| offset.saturating_sub(page.visible.max(1)));
            }
            RasterKey::PageDown => {
                self.scroll(|offset, page| offset.saturating_add(page.visible.max(1)));
            }
            RasterKey::Top => self.scroll(|_, _| 0),
            RasterKey::Bottom => self.scroll(|_, page| page.max_offset),
            _ => {}
        }
    }

    /// An entry intent for the enabled text entry `at`, made on `document`:
    /// [`RasterOutcome::Entry`] when the document accepts it, else nothing.
    fn entry_intent(&self, document: &Document, at: usize, edit: TextEdit) -> RasterOutcome {
        let Some(entry) = self.entries.get(at) else {
            return RasterOutcome::Continue;
        };
        let intent = EntryIntent {
            screen_id: document.screen_id().to_owned(),
            revision: document.revision(),
            widget: entry.id.clone(),
            edit,
        };
        match document.check_entry_intent(&intent) {
            Ok(()) => RasterOutcome::Entry(intent),
            Err(_) => RasterOutcome::Continue,
        }
    }

    /// A key while the text area `at` has the focus (MUI-059): edits and
    /// caret moves by cluster as in a text entry, an insert normalised to
    /// LF (TA-11); Up, Down, Page Up, Page Down, and Top and Bottom, which
    /// go to the start and end of the visual row, give `Caret(To(n))`
    /// computed from the layout of the frame laid out with this state, only
    /// once it drew this area focused on the revision shown, and nothing
    /// when the caret would not move (TA-21). The edits of stage 2 give
    /// nothing (TA-60).
    fn area_key(&mut self, document: &Document, at: usize, key: &RasterKey) -> RasterOutcome {
        let Some(id) = self.entries.get(at).map(|entry| entry.id.clone()) else {
            return RasterOutcome::Continue;
        };
        let edit = match key {
            RasterKey::Edit(TextEdit::Insert(text)) => {
                let text = area_insertable(text);
                if text.is_empty() {
                    return RasterOutcome::Continue;
                }
                TextEdit::Insert(text)
            }
            RasterKey::Edit(edit) if edit.is_stage_two() => return RasterOutcome::Continue,
            RasterKey::Edit(edit) => edit.clone(),
            RasterKey::Left => TextEdit::Caret(CaretMove::Left),
            RasterKey::Right => TextEdit::Caret(CaretMove::Right),
            RasterKey::ZoomOut => TextEdit::Backspace,
            key if computed_move(key) => {
                let drawn = self.drawn;
                let Some(moves) = self.area_moves.as_ref().filter(|moves| {
                    drawn && moves.id == id && moves.revision == document.revision()
                }) else {
                    return RasterOutcome::Continue;
                };
                let (target, goal) = match key {
                    RasterKey::Previous => (moves.up, Some(moves.goal)),
                    RasterKey::Next => (moves.down, Some(moves.goal)),
                    RasterKey::PageUp => (moves.page_up, Some(moves.goal)),
                    RasterKey::PageDown => (moves.page_down, Some(moves.goal)),
                    RasterKey::Top => (moves.home, None),
                    _ => (moves.end, None),
                };
                if goal.is_some() {
                    self.area_goal = goal;
                }
                let Some(target) = target else {
                    return RasterOutcome::Continue;
                };
                TextEdit::Caret(CaretMove::To(target))
            }
            _ => return RasterOutcome::Continue,
        };
        self.reveal = true;
        self.entry_intent(document, at, edit)
    }

    /// A key while the text entry `at` has the focus (MUI-048): edits and
    /// caret moves give an entry intent when the document accepts it, the
    /// page keys scroll, and Up, Down and sorting do nothing.
    fn entry_key(&mut self, document: &Document, at: usize, key: &RasterKey) -> RasterOutcome {
        if self.entries.get(at).is_some_and(|entry| entry.area) {
            return self.area_key(document, at, key);
        }
        let edit = match key {
            RasterKey::Edit(TextEdit::Insert(text)) => {
                let text = insertable(text);
                if text.is_empty() {
                    return RasterOutcome::Continue;
                }
                TextEdit::Insert(text)
            }
            RasterKey::Edit(edit) => edit.clone(),
            RasterKey::Left => TextEdit::Caret(CaretMove::Left),
            RasterKey::Right => TextEdit::Caret(CaretMove::Right),
            RasterKey::Top => TextEdit::Caret(CaretMove::Home),
            RasterKey::Bottom => TextEdit::Caret(CaretMove::End),
            RasterKey::ZoomOut => TextEdit::Backspace,
            RasterKey::PageUp | RasterKey::PageDown => {
                self.scroll_key(key);
                return RasterOutcome::Continue;
            }
            _ => return RasterOutcome::Continue,
        };
        // Typing goes where the person can see it: a new screen opens at
        // the top, so the first edit scrolls the entry into view.
        self.reveal = true;
        self.entry_intent(document, at, edit)
    }

    fn handle_key(&mut self, document: &Document, key: RasterKey) -> RasterOutcome {
        // F6, Tab across regions, a splitter, a region shown read-only and
        // the region bar (MUI-070).
        if let Some(outcome) = self.region_key(document, &key) {
            return outcome;
        }
        // A cursor to move, or one the first step puts on an enabled choice
        // when no choice has the focus.
        let has_focus = self.selected.is_some() || first_enabled(&self.screen).is_some();
        match key {
            RasterKey::Cancel => return RasterOutcome::Cancel,
            RasterKey::Interrupt => return RasterOutcome::Interrupt,
            // A held Enter's repeat after a menu's entry was chosen, in the
            // zone it closed onto, until a new revision (CM-10).
            RasterKey::Activate | RasterKey::PrimaryEnter if self.repeat() => {
                return RasterOutcome::Continue
            }
            // Primary+Enter reaches here only in a text entry or area on a
            // screen marked OK (`Self::primary_enter_acts`): the act of
            // Enter in a text entry, by its path (MUI-059 TA-23, TA-23a).
            RasterKey::Activate | RasterKey::PrimaryEnter => return self.activate(document),
            RasterKey::Menu => return self.open_menu(document),
            RasterKey::MenuAt(target) => return self.menu_at(document, target),
            RasterKey::Shortcut(shortcut) => return self.shortcut(document, &shortcut),
            RasterKey::Standard(command) => return self.standard(document, command, false),
            RasterKey::StandardButton(command) => return self.standard(document, command, true),
            RasterKey::ShowCursor => return self.show_cursor(),
            RasterKey::Point(target) => {
                return self
                    .point(document, target)
                    .unwrap_or(RasterOutcome::Continue);
            }
            RasterKey::Press(target) => {
                if !self.is_focused(target) || matches!(target, Target::Entry { .. }) {
                    return self
                        .point(document, target)
                        .unwrap_or(RasterOutcome::Continue);
                }
                return match target {
                    Target::Expander { collection, index } => {
                        self.toggle(document, collection, index)
                    }
                    _ => self.activate(document),
                };
            }
            RasterKey::PreviousZone | RasterKey::NextZone if self.has_zones() => {
                self.change_zone(key == RasterKey::NextZone);
                return RasterOutcome::Continue;
            }
            RasterKey::LineUp | RasterKey::LineDown => {
                let down = key == RasterKey::LineDown;
                if let Some(outcome) = self.wheel_need(document, down) {
                    return outcome;
                }
                self.scroll_key(&key);
                return RasterOutcome::Continue;
            }
            _ => {}
        }
        if let Zone::Entry(at) = self.zone {
            return self.entry_key(document, at, &key);
        }
        if let Zone::Collection(c) = self.zone {
            if matches!(self.collections.get(c), Some(Collection::Tiles(_))) {
                if let Some(outcome) = self.tile_key(document, c, &key) {
                    return outcome;
                }
                self.scroll_key(&key);
                return RasterOutcome::Continue;
            }
            return self.list_key(document, c, &key);
        }
        match &key {
            // Between the buttons, Up and Down move along them; the list
            // is reached with Shift+Tab.
            RasterKey::Previous if self.zone != Zone::Choices => {
                if self.zone == Zone::Ok && self.back {
                    self.zone = Zone::Back;
                }
            }
            RasterKey::Next if self.zone != Zone::Choices => {
                if self.zone == Zone::Back && self.ok {
                    self.zone = Zone::Ok;
                }
            }
            RasterKey::Previous | RasterKey::PreviousZone if has_focus => self.step(false),
            RasterKey::Next | RasterKey::NextZone if has_focus => self.step(true),
            // Tree, table, tiles and entry keys do nothing on choices.
            RasterKey::Left
            | RasterKey::Right
            | RasterKey::SortNext
            | RasterKey::SortReverse
            | RasterKey::ZoomOut
            | RasterKey::Edit(_) => {}
            other => self.scroll_key(other),
        }
        RasterOutcome::Continue
    }
}

impl Controller for RasterController {
    type Key = RasterKey;
    type Outcome = RasterOutcome;
    type Page = RasterPage;

    fn new(document: &Document) -> Self {
        let screen = document.choice_screen();
        let mut selected = first_enabled(&screen);
        let mut chosen_cursor = None;
        let (ok, back) = chrome(document);
        let collections: Vec<Collection> = collections(document)
            .into_iter()
            .filter_map(|widget| match widget {
                Widget::Tiles { .. } => {
                    TileFocus::new(document, widget.id()).map(Collection::Tiles)
                }
                _ => ListFocus::new(document, widget.id()).map(Collection::List),
            })
            .collect();
        let entries = enabled_entries(document);
        // Focus starts in the first tree, table or tiles, the screen's
        // content, else in the first text entry, as in the text console.
        // The screen still opens at the top: the focus is scrolled into
        // view only once a key moves it or acts on it.
        let mut zone = if !collections.is_empty() {
            Zone::Collection(0)
        } else if !entries.is_empty() {
            Zone::Entry(0)
        } else {
            Zone::Choices
        };
        // The host's initial focus, the zone of a new screen (MUI-075
        // IF-11, IF-27), as in the text console; else, on a screen with
        // regions, `Main`'s first zone, not the region that comes first,
        // such as a path bar (MUI-070 LR-17). Within a tree or table, the
        // row stays its `focused`; the frame shows the region that holds
        // it (IF-16).
        let marked = document.initial_focus();
        for first in marked.into_iter().chain(document.first_focus()) {
            let collection = collections.iter().position(|c| c.widget() == first);
            let entry = entries.iter().position(|entry| entry.id == first);
            let choice = screen
                .choices
                .iter()
                .position(|choice| choice.id == first && choice.enabled);
            // A mark on another zone than a choice leaves the list without
            // a cursor, as the host's `None` did before the mark: Enter in a
            // marked entry never selects the first choice, which may be a
            // destructive one (IF-14, IF-20), and Tab into the list puts
            // the cursor on its first choice as the person's own move. A
            // screen marked OK keeps its first enabled choice as the
            // cursor, which the person did not choose: Enter in a field and
            // OK take it only when it is the first choice (MUI-052); a host
            // never marks OK where the first choice is destructive.
            let off_choices = collection.is_some() || entry.is_some();
            if off_choices && marked == Some(first) && !document.has_ok() {
                selected = None;
            }
            if let Some(index) = collection {
                zone = Zone::Collection(index);
                break;
            } else if let Some(at) = entry {
                zone = Zone::Entry(at);
                break;
            } else if let Some(index) = choice {
                zone = Zone::Choices;
                selected = Some(index);
                // The host's initial focus on a choice is its answer.
                if marked == Some(first) {
                    chosen_cursor = Some(first.to_owned());
                }
                break;
            }
        }
        let mut controller = Self {
            screen,
            selected,
            zone,
            ok,
            back,
            collections,
            revision: document.revision(),
            item_index: None,
            in_view: false,
            offset: 0,
            page: None,
            page_rows: 1,
            reveal: false,
            reveal_cursor: false,
            cursor_hidden: false,
            cursor_moved: false,
            cursor_placed: false,
            shown_ok: false,
            shown_actions: Vec::new(),
            chosen_cursor,
            entries,
            scrolls: Vec::new(),
            edits_in_flight: 0,
            held: None,
            drawn_item: None,
            menu: None,
            menu_closed: false,
            chosen: None,
            given: None,
            drawn: false,
            drawn_on: None,
            platform: KeyPlatform::default(),
            regions: RegionState::new(document),
            kept_entry: None,
            kept_moved: false,
            anchor: None,
            area_moves: None,
            area_goal: None,
            row_edges: Vec::new(),
        };
        if marked.is_some() {
            controller.start_on_mark(document);
        }
        controller.sync_index(document);
        controller.remember_shown(document);
        controller
    }

    /// Apply one key to the document on screen.
    ///
    /// Holding (MUI-048), as in the text console: each
    /// [`RasterOutcome::Entry`] on a document with a revision is an edit in
    /// flight until the host's answer, a new revision of the screen, is
    /// seen. While edits are in flight, Activate, `ZoomOut` outside an
    /// entry, a press that would act, [`RasterKey::Shortcut`],
    /// [`RasterKey::Standard`] and [`RasterKey::StandardButton`] are held
    /// (MUI-068 MK-03): they give [`RasterOutcome::Continue`], and only
    /// the latest is kept, until [`RasterController::release`] gives it.
    /// An edit typed while a key is held drops it, in key order: the person
    /// goes on typing and presses Enter again on the value they see. A
    /// focus move by the person drops it too; a key that moves nothing
    /// keeps it. Edits, focus moves, scrolling, Cancel and Interrupt are never held. Without
    /// revisions there is no answer to wait for, so nothing is held.
    fn handle(
        &mut self,
        document: &Document,
        key: RasterKey,
    ) -> Result<RasterOutcome, StaleScreen> {
        if document.screen_id() != self.screen.id {
            return Err(StaleScreen);
        }
        if matches!(key, RasterKey::ReleaseHeld) {
            return self.release(document);
        }
        let had_menu = self.menu.is_some();
        self.follow(document);
        if had_menu && self.menu.is_none() && key != RasterKey::Interrupt {
            // Meant for the menu, which this revision closed (CM-13).
            return Ok(RasterOutcome::Continue);
        }
        // In a text area, Enter inserts a line break (MUI-059 TA-22): an
        // edit, never held, never the screen's Enter.
        let in_area = self.focused_area().is_some();
        let key = match key {
            RasterKey::Activate if in_area && self.menu.is_none() => {
                RasterKey::Edit(TextEdit::Insert("\n".into()))
            }
            key => key,
        };
        if key == RasterKey::PrimaryEnter && !self.primary_enter_acts(document) {
            // Nothing at all, neither held nor acted on (TA-23a, MK-06).
            if self.edits_in_flight == 0 {
                self.held = None;
            }
            return Ok(RasterOutcome::Continue);
        }
        if self.edits_in_flight == 0 {
            // Held, then not released before this key: the person has gone
            // on, so it is dropped rather than acted on late.
            self.held = None;
        } else if self.holds(&key) {
            self.held = Some(key);
            return Ok(RasterOutcome::Continue);
        }
        if self.menu.is_some() {
            // Every key is the menu's (CM-17).
            let outcome = self.menu_key(document, key);
            self.sync_index(document);
            return Ok(outcome);
        }
        // Up and Down keep their column in a text area only one after the
        // other (TA-21).
        let vertical = matches!(
            key,
            RasterKey::Previous | RasterKey::Next | RasterKey::PageUp | RasterKey::PageDown
        );
        if !(in_area && vertical) {
            self.area_goal = None;
        }
        if acknowledges(self.zone, &key) {
            self.cursor_moved = false;
            // The person's own navigation ends a lost entry's memory; the
            // line and page keys only scroll (MUI-027).
            if !matches!(
                key,
                RasterKey::LineUp | RasterKey::LineDown | RasterKey::PageUp | RasterKey::PageDown
            ) {
                self.kept_entry = None;
            }
        }
        let unconfirmed = self.cursor_moved;
        if !matches!(key, RasterKey::LineUp | RasterKey::LineDown) {
            // Any other key of the person's: the wheel's rows are no longer
            // shown by themselves (the focus may be scrolled into view).
            self.anchor = None;
        }
        let focus = (self.zone, self.selected);
        let item = self.focused_item_owned();
        let outcome = self.handle_key(document, key);
        if self.held.is_some()
            && ((self.zone, self.selected) != focus || self.focused_item_owned() != item)
        {
            // The person moved the focus while a key was held behind an
            // edit: they have gone on, so it is dropped, as after an edit
            // (MUI-048 §4). Released, it would act on where the focus went,
            // a row or another choice, not as the key pressed. A key that
            // moves nothing keeps it.
            self.held = None;
        }
        if (self.zone, self.selected) != focus || (unconfirmed && !self.cursor_moved) {
            // The person moved the focus, or confirmed the cursor: the entry
            // a revision took away is not given back, nor routed as
            // (MUI-027).
            self.kept_entry = None;
        }
        self.sync_index(document);
        if matches!(outcome, RasterOutcome::Entry(_)) && document.revision().is_some() {
            self.edits_in_flight = self.edits_in_flight.saturating_add(1);
            self.held = None;
        }
        Ok(outcome)
    }

    fn kind(outcome: &RasterOutcome) -> KeyKind {
        match outcome {
            RasterOutcome::Cancel | RasterOutcome::Interrupt => KeyKind::Exit,
            RasterOutcome::Continue => KeyKind::Navigation,
            // An edit is relative and composes on the host's echo of the
            // earlier ones (MUI-048): typing fast before the next frame is
            // shown must not be refused as an unseen focus.
            RasterOutcome::Entry(_) => KeyKind::Navigation,
            // A split changes no decision (MUI-070 LR-27).
            RasterOutcome::Split(_) => KeyKind::Navigation,
            RasterOutcome::Intent(intent) => match intent.action {
                ItemAction::Select(_) | ItemAction::Need { .. } => KeyKind::Navigation,
                _ => KeyKind::Action,
            },
            _ => KeyKind::Action,
        }
    }

    /// The focused row or selected tile, while a tree, table or tiles has
    /// the focus.
    fn focused_item(&self) -> Option<(&str, &str)> {
        let Zone::Collection(c) = self.zone else {
            return None;
        };
        let collection = self.collections.get(c)?;
        Some((collection.widget(), collection.item()?))
    }

    /// The selected choice, which has the focus unless OK, Back or a
    /// tree, table or tiles has it.
    fn focused_choice(&self) -> Option<&str> {
        self.selected
            .and_then(|index| self.screen.choices.get(index))
            .map(|choice| choice.id.as_str())
    }

    /// The host's focus, as one the person chose:
    /// [`Self::set_focused_choice_by`] with [`FocusCause::Person`], so that
    /// it acknowledges a cursor a revision moved. The gate calls it only
    /// for a new screen ([`manyui_gate::ControllerGate::new_focused`], or
    /// another screen ID), where nothing moved.
    fn set_focused_choice(
        &mut self,
        document: &Document,
        id: Option<&str>,
    ) -> Result<(), FocusRefused> {
        self.set_focused_choice_by(document, id, FocusCause::Person)
    }

    /// The host's focus on the screen on display, with why it changed
    /// (KG-08d): [`FocusCause::Person`] acknowledges the cursor; any other
    /// cause, [`FocusCause::Revision`] included, follows the rule of a new
    /// revision: a focus on another choice than the cursor before is one
    /// the person never chose, so Enter or OK only confirms it, and the
    /// same choice keeps the cursor as it was.
    fn set_focused_choice_by(
        &mut self,
        document: &Document,
        id: Option<&str>,
        cause: FocusCause,
    ) -> Result<(), FocusRefused> {
        if document.screen_id() != self.screen.id {
            return Err(FocusRefused);
        }
        let before = self.focused_choice().map(str::to_owned);
        let screen = document.choice_screen();
        let selected = match id {
            None => None,
            Some(id) => Some(
                screen
                    .choices
                    .iter()
                    .position(|choice| choice.id == id && choice.enabled)
                    .ok_or(FocusRefused)?,
            ),
        };
        self.screen = screen;
        self.selected = selected;
        self.remember_shown(document);
        // The host's focus, given by the person's key or on another choice:
        // an entry a revision took away is not given back (MUI-027). A host
        // repeating its focus on each revision changes nothing.
        if matches!(cause, FocusCause::Person) || self.focused_choice() != before.as_deref() {
            self.kept_entry = None;
        }
        // Into another layout region: shown before a key acts there
        // (MUI-070 LR-20).
        self.choice_moved_region(document, before.as_deref());
        let after = self.focused_choice();
        let moved = match cause {
            FocusCause::Person => false,
            // A revision, or a cause this version does not know: the safe
            // side.
            _ if after != before.as_deref() => after.is_some(),
            _ => self.cursor_moved,
        };
        if moved != self.cursor_moved || after != before.as_deref() {
            // The host's move, or the person's: never one nobody chose.
            self.cursor_placed = false;
        }
        self.cursor_moved = moved;
        // The host's focus is chosen on purpose for the person's key, and
        // whenever it moves the cursor: a revision's is confirmed first
        // (KG-08d), then answers. Repeating a cursor this controller put
        // there by itself does not make it the answer (Installer's review).
        if matches!(cause, FocusCause::Person) || self.focused_choice() != before.as_deref() {
            self.choose_cursor();
        }
        (self.ok, self.back) = chrome(document);
        if !self.has(self.zone) {
            self.zone = Zone::Choices;
        }
        // The host's focus on a screen already drawn follows its key, so
        // it is scrolled into view; a new screen still opens at the top.
        if self.page.is_some() {
            self.reveal = true;
        }
        Ok(())
    }
}

/// How long a second click may come after the first, as a double click.
pub const DOUBLE_CLICK_MS: u64 = 400;

/// Wheel lines per wheel step.
pub const WHEEL_LINES: u32 = 3;

/// Turns pointer presses and releases into keys (design 6.2).
///
/// A press on a target gives [`RasterKey::Point`]. A release on the target
/// pressed gives [`RasterKey::Press`] when it is a button or an expander
/// ([`Target::is_button`]), or a list row, a tree or table row or a tile
/// pressed for the second time within [`DOUBLE_CLICK_MS`]; anything else,
/// a text entry included, gives nothing. The host sends the key to the gate: a `Press` refused
/// because the frame focusing the target is not on screen yet acts on
/// nothing, so the person clicks again. Hit-test against the targets of
/// the frame on screen. Times are a monotonic clock in milliseconds.
#[derive(Clone, Debug, Default)]
pub struct Clicks {
    down: Option<Target>,
    /// The last release on a row, for a double click: the row and when.
    last: Option<(Target, u64)>,
}

impl Clicks {
    pub fn new() -> Self {
        Self::default()
    }

    /// The button went down over `target` (`None`: nothing).
    pub fn press(&mut self, target: Option<Target>, now_ms: u64) -> Option<RasterKey> {
        self.down = target;
        if let Some((last, at)) = self.last {
            if Some(last) != target || now_ms.saturating_sub(at) > DOUBLE_CLICK_MS {
                self.last = None;
            }
        }
        target.map(RasterKey::Point)
    }

    /// The button went up over `target` (`None`: nothing).
    pub fn release(&mut self, target: Option<Target>, now_ms: u64) -> Option<RasterKey> {
        let down = self.down.take();
        let Some(target) = target.filter(|target| Some(*target) == down) else {
            self.last = None;
            return None;
        };
        // A press in a text entry already placed the caret, and one on the
        // row menu's box or outside it did all there is to do.
        if matches!(
            target,
            Target::Entry { .. } | Target::Menu | Target::OutsideMenu
        ) {
            self.last = None;
            return None;
        }
        if target.is_button() {
            self.last = None;
            return Some(RasterKey::Press(target));
        }
        match self.last.take() {
            Some((last, at)) if last == target && now_ms.saturating_sub(at) <= DOUBLE_CLICK_MS => {
                Some(RasterKey::Press(target))
            }
            _ => {
                self.last = Some((target, now_ms));
                None
            }
        }
    }

    /// A secondary press (right click, Ctrl+click on macOS, a long press
    /// on touch) over `target` (MUI-068 CM-03): [`RasterKey::MenuAt`], which
    /// opens the menu of a row or tile, and closes an open menu. It forgets
    /// any primary press. `None` over nothing.
    pub fn secondary(&mut self, target: Option<Target>) -> Option<RasterKey> {
        self.reset();
        target.map(RasterKey::MenuAt)
    }

    /// Forget any press, after a key, a new screen or a loss.
    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

/// The keys for `steps` wheel steps, counted as evdev's `REL_WHEEL`
/// (positive away from the user: up): [`WHEEL_LINES`] lines per step.
pub fn wheel_keys(steps: i32) -> impl Iterator<Item = RasterKey> {
    let key = if steps > 0 {
        RasterKey::LineUp
    } else {
        RasterKey::LineDown
    };
    let count = steps.unsigned_abs().saturating_mul(WHEEL_LINES).min(300);
    (0..count).map(move |_| key.clone())
}

/// One target of a drawn frame.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct TargetEntry {
    pub target: Target,
    /// The choice's ID, `manyui.ok` or `manyui.back`, or the item's ID.
    pub id: String,
    /// The tree, table or tiles holding the item; empty for a choice.
    pub widget: String,
    pub rect: PixelRect,
}

/// The pointer targets of one drawn frame, in canvas pixels: list rows,
/// tree and table rows, tree expanders, tiles and text entries' boxes as
/// far as they are visible in the content area, and buttons. Keep them
/// with the frame's token and hit-test against those of the frame on
/// screen, never of one being drawn.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Targets {
    screen: String,
    revision: Option<u64>,
    entries: Vec<TargetEntry>,
    drawings: Vec<DrawingArea>,
    fallbacks: Vec<(String, manyui_core::InstrumentKind)>,
    /// Where a press puts the caret in each text entry's box.
    carets: Vec<EntryHit>,
}

impl Targets {
    pub(crate) fn new(screen: String, revision: Option<u64>, entries: Vec<TargetEntry>) -> Self {
        Self {
            screen,
            revision,
            entries,
            drawings: Vec::new(),
            fallbacks: Vec::new(),
            carets: Vec::new(),
        }
    }

    pub(crate) fn with_carets(mut self, carets: Vec<EntryHit>) -> Self {
        self.carets = carets;
        self
    }

    /// The caret position of text entry `entry` nearest canvas column `x`,
    /// as this frame drew its box; in a text area, on the row drawn at
    /// canvas row `y`, else the nearest row drawn (MUI-059).
    fn caret_at(&self, entry: usize, x: u32, y: u32) -> Option<u32> {
        let hit = self.carets.iter().find(|hit| hit.entry == entry)?;
        let y = i64::from(y);
        let carets = match hit.rows.as_slice() {
            [] => &hit.carets,
            rows => {
                let distance = |row: &HitRow| {
                    if y < i64::from(row.top) {
                        i64::from(row.top) - y
                    } else if y >= i64::from(row.bottom) {
                        y - i64::from(row.bottom) + 1
                    } else {
                        0
                    }
                };
                &rows.iter().min_by_key(|row| distance(row))?.carets
            }
        };
        carets
            .iter()
            .min_by_key(|(_, at)| (i64::from(*at) - i64::from(x)).abs())
            .map(|(caret, _)| *caret)
    }

    /// The rows of text area `entry` drawn, on the canvas.
    #[cfg(test)]
    pub(crate) fn area_rows(&self, entry: usize) -> &[HitRow] {
        self.carets
            .iter()
            .find(|hit| hit.entry == entry)
            .map_or(&[], |hit| hit.rows.as_slice())
    }

    pub(crate) fn with_fallbacks(
        mut self,
        fallbacks: Vec<(String, manyui_core::InstrumentKind)>,
    ) -> Self {
        self.fallbacks = fallbacks;
        self
    }

    /// The instruments of this frame drawn as their text equivalent in a
    /// box (MUI-056), in document order: the widget ID (public) and the
    /// kind, never a text, so that the host can log them. An instrument
    /// falls back when this version does not draw its kind, or when the
    /// column is narrower than its minimum width.
    pub fn instrument_fallbacks(&self) -> &[(String, manyui_core::InstrumentKind)] {
        &self.fallbacks
    }

    pub(crate) fn with_drawings(mut self, drawings: Vec<DrawingArea>) -> Self {
        self.drawings = drawings;
        self
    }

    /// The drawing areas of this frame (MUI-055), in document order, as
    /// far as they are visible. They are not pointer targets: a pen or
    /// pointer over one acts on nothing, and the host reads positions in
    /// it as input of its own.
    pub fn drawings(&self) -> &[DrawingArea] {
        &self.drawings
    }

    /// The drawing area under canvas position (`x`, `y`), with the
    /// position in its own coordinates (0 to 1), if one is visible there.
    pub fn drawing_at(&self, x: f64, y: f64) -> Option<(&DrawingArea, (f64, f64))> {
        self.drawings
            .iter()
            .find_map(|area| area.locate(x, y).map(|at| (area, at)))
    }

    /// The target at pixel (`x`, `y`), if any: the last drawn there, so a
    /// tile rather than the frame holding it, an expander rather than its
    /// row. In a text entry's box, the caret position nearest `x`, through
    /// the box's scroll.
    pub fn hit(&self, x: u32, y: u32) -> Option<Target> {
        let inside =
            |r: &PixelRect| x >= r.x && x - r.x < r.width && y >= r.y && y - r.y < r.height;
        let target = self
            .entries
            .iter()
            .rev()
            .find(|entry| inside(&entry.rect))
            .map(|entry| entry.target)?;
        Some(match target {
            Target::Entry { entry, caret } => Target::Entry {
                entry,
                caret: self.caret_at(entry, x, y).unwrap_or(caret),
            },
            other => other,
        })
    }

    /// Where `target` is drawn, if it is; a text entry's box whatever the
    /// caret named.
    pub fn rect(&self, target: Target) -> Option<PixelRect> {
        self.entries
            .iter()
            .find(|entry| entry.target.same(target))
            .map(|entry| entry.rect)
    }

    /// The tree, table or tiles and the item ID a row, expander or tile
    /// target names in this frame: the item the person saw. The
    /// application checks it against the document it saw drawn.
    pub fn item(&self, target: Target) -> Option<(&str, &str)> {
        if !matches!(target, Target::Item { .. } | Target::Expander { .. }) {
            return None;
        }
        self.entries
            .iter()
            .find(|entry| entry.target == target)
            .map(|entry| (entry.widget.as_str(), entry.id.as_str()))
    }

    /// The revision of the document this frame drew.
    pub fn revision(&self) -> Option<u64> {
        self.revision
    }

    /// Every target and its rectangle, in drawing order.
    pub fn iter(&self) -> impl Iterator<Item = (Target, PixelRect)> + '_ {
        self.entries.iter().map(|entry| (entry.target, entry.rect))
    }

    /// A public line for tests that drive the pointer:
    /// `manyui-targets screen=<id> <id>@x,y,w,h ...`. Screen, choice,
    /// widget and item IDs are percent-encoded: every byte outside
    /// `A-Z a-z 0-9 - _ ~`, including `.` and `/`, so that the reserved
    /// `manyui.ok` and `manyui.back` never collide with a choice. A row or
    /// tile is written `<widget>/<item>`, an expander `<widget>/<item>/+`,
    /// a text entry's box by its widget ID, a splitter
    /// `manyui.splitter/<region>` and a region bar's button
    /// `manyui.region/<region>`. No label and no value is written.
    pub fn log_line(&self) -> String {
        let mut line = format!("manyui-targets screen={}", encode(&self.screen));
        for entry in &self.entries {
            let id = match entry.target {
                Target::Ok | Target::Back => entry.id.clone(),
                Target::Row(_) | Target::Button(_) | Target::Entry { .. } => encode(&entry.id),
                Target::Item { .. } => format!("{}/{}", encode(&entry.widget), encode(&entry.id)),
                Target::Expander { .. } => {
                    format!("{}/{}/+", encode(&entry.widget), encode(&entry.id))
                }
                Target::Menu => "manyui.menu".to_owned(),
                Target::MenuItem(index) => format!("manyui.menu/{index}"),
                Target::OutsideMenu => "manyui.outside-menu".to_owned(),
                Target::Splitter(_) => format!("manyui.splitter/{}", encode(&entry.id)),
                Target::Region(_) => format!("manyui.region/{}", encode(&entry.id)),
            };
            let r = entry.rect;
            line.push_str(&format!(" {id}@{},{},{},{}", r.x, r.y, r.width, r.height));
        }
        line
    }
}

/// Percent-encoding of every byte outside `A-Z a-z 0-9 - _ ~`.
fn encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'~') {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

#[cfg(test)]
mod shortcut_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use manyui_core::{Choice, Widget};

    fn document(choices: &[(&str, bool)]) -> Document {
        Document::new(
            "s".into(),
            "T".into(),
            Widget::Group {
                id: "root".into(),
                label: String::new(),
                children: choices
                    .iter()
                    .map(|(id, enabled)| {
                        Widget::Choice(Choice {
                            id: (*id).into(),
                            label: (*id).into(),
                            enabled: *enabled,
                        })
                    })
                    .collect(),
            },
        )
        .unwrap()
    }

    #[test]
    fn next_and_previous_skip_disabled_choices_and_stop_at_the_ends() {
        let doc = document(&[("a", true), ("off", false), ("b", true)]);
        let mut c = RasterController::new(&doc);
        assert_eq!(c.focused_choice(), Some("a"));
        c.handle(&doc, RasterKey::Next).unwrap();
        assert_eq!(c.focused_choice(), Some("b"));
        c.handle(&doc, RasterKey::NextZone).unwrap();
        assert_eq!(c.focused_choice(), Some("b"));
        c.handle(&doc, RasterKey::Previous).unwrap();
        assert_eq!(c.focused_choice(), Some("a"));
    }

    #[test]
    fn activate_selects_the_focused_choice_and_exits_are_exits() {
        let doc = document(&[("a", true), ("b", true)]);
        let mut c = RasterController::new(&doc);
        c.handle(&doc, RasterKey::Next).unwrap();
        let outcome = c.handle(&doc, RasterKey::Activate).unwrap();
        assert_eq!(
            outcome,
            RasterOutcome::Select(Select {
                screen_id: "s".into(),
                choice_id: "b".into()
            })
        );
        assert_eq!(RasterController::kind(&outcome), KeyKind::Action);
        let cancel = c.handle(&doc, RasterKey::Cancel).unwrap();
        assert_eq!(RasterController::kind(&cancel), KeyKind::Exit);
        assert_eq!(
            RasterController::kind(&c.handle(&doc, RasterKey::Top).unwrap()),
            KeyKind::Navigation
        );
    }

    #[test]
    fn without_choices_keys_scroll_within_the_last_page() {
        let doc = document(&[]);
        let mut c = RasterController::new(&doc);
        // Before any draw, scrolling does nothing.
        c.handle(&doc, RasterKey::Next).unwrap();
        assert_eq!(c.offset(), 0);
        c.laid_out(
            RasterPage {
                offset: 0,
                max_offset: 50,
                visible: 40,
                line: 20,
                cursor_unseen: false,
                caret: None,
            },
            false,
            false,
        );
        c.handle(&doc, RasterKey::Next).unwrap();
        assert_eq!(c.offset(), 20);
        c.handle(&doc, RasterKey::PageDown).unwrap();
        assert_eq!(c.offset(), 50);
        c.handle(&doc, RasterKey::Top).unwrap();
        assert_eq!(c.offset(), 0);
    }

    #[test]
    fn host_focus_is_validated_and_a_stale_screen_refused() {
        let doc = document(&[("a", true), ("off", false)]);
        let mut c = RasterController::new(&doc);
        assert_eq!(c.set_focused_choice(&doc, Some("off")), Err(FocusRefused));
        assert_eq!(c.set_focused_choice(&doc, Some("z")), Err(FocusRefused));
        assert_eq!(c.focused_choice(), Some("a"));
        assert_eq!(c.set_focused_choice(&doc, None), Ok(()));
        assert_eq!(c.focused_choice(), None);
        let other = Document::new(
            "t".into(),
            "T".into(),
            Widget::Group {
                id: "root".into(),
                label: String::new(),
                children: vec![],
            },
        )
        .unwrap();
        assert_eq!(c.handle(&other, RasterKey::Next), Err(StaleScreen));
    }

    /// A controller on `doc` with no focused choice, as the host's
    /// `ControllerGate::new_focused(doc, None)` makes it.
    fn unfocused(doc: &Document) -> RasterController {
        let mut c = RasterController::new(doc);
        c.set_focused_choice(doc, None).unwrap();
        assert_eq!(c.focused_choice(), None);
        c
    }

    #[test]
    fn with_no_focused_choice_down_focuses_the_first_enabled_choice() {
        let doc = document(&[("off", false), ("a", true), ("b", true), ("x", false)]);
        for key in [RasterKey::Next, RasterKey::NextZone] {
            let mut c = unfocused(&doc);
            assert_eq!(c.handle(&doc, key.clone()), Ok(RasterOutcome::Continue));
            assert_eq!(c.focused_choice(), Some("a"), "{key:?}");
            assert_eq!(c.focus(), Some(Target::Row(1)));
            // The person's own move, scrolled into view by the next draw:
            // no revision moved it, so it needs no confirming press.
            assert!(!c.cursor_moved());
            assert!(c.reveal());
            // Then Down moves along the list, as before.
            c.handle(&doc, RasterKey::Next).unwrap();
            assert_eq!(c.focused_choice(), Some("b"));
        }
    }

    #[test]
    fn with_no_focused_choice_up_focuses_the_last_enabled_choice() {
        let doc = document(&[("off", false), ("a", true), ("b", true), ("x", false)]);
        for key in [RasterKey::Previous, RasterKey::PreviousZone] {
            let mut c = unfocused(&doc);
            assert_eq!(c.handle(&doc, key.clone()), Ok(RasterOutcome::Continue));
            assert_eq!(c.focused_choice(), Some("b"), "{key:?}");
            assert_eq!(c.focus(), Some(Target::Row(2)));
            assert!(!c.cursor_moved());
            c.handle(&doc, RasterKey::Previous).unwrap();
            assert_eq!(c.focused_choice(), Some("a"));
        }
    }

    #[test]
    fn with_no_focused_choice_enter_never_selects_and_ok_first_shows_the_first_choice() {
        let doc = document(&[("a", true), ("b", true)]).with_ok().with_back();
        let mut c = unfocused(&doc);
        assert_eq!(
            c.handle(&doc, RasterKey::Activate),
            Ok(RasterOutcome::Continue)
        );
        assert_eq!(c.focused_choice(), None);
        // From the list, Tab goes to Back, then Down to OK: OK answers the
        // screen with its first choice (MUI-052), but there is no cursor to
        // show it, so the first press puts the cursor there, and the next
        // one acts (KG-08d).
        c.handle(&doc, RasterKey::NextZone).unwrap();
        assert_eq!(c.focus(), Some(Target::Back));
        c.handle(&doc, RasterKey::Next).unwrap();
        assert_eq!(c.focus(), Some(Target::Ok));
        assert_eq!(
            c.handle(&doc, RasterKey::Activate),
            Ok(RasterOutcome::Continue)
        );
        assert_eq!(c.focused_choice(), Some("a"));
        assert_eq!(
            c.handle(&doc, RasterKey::Press(Target::Ok)),
            Ok(RasterOutcome::Select(Select {
                screen_id: "s".into(),
                choice_id: "a".into()
            }))
        );
        // With the first choice disabled, nothing, and no cursor.
        let doc = document(&[("a", false), ("b", true)]).with_ok().with_back();
        let mut c = unfocused(&doc);
        c.handle(&doc, RasterKey::Point(Target::Ok)).unwrap();
        assert_eq!(
            c.handle(&doc, RasterKey::Press(Target::Ok)),
            Ok(RasterOutcome::Continue)
        );
        assert_eq!(c.focused_choice(), None);
    }

    #[test]
    fn with_no_focused_choice_tab_into_the_list_focuses_its_first_enabled_choice() {
        let entry = Widget::TextEntry {
            id: "name".into(),
            label: "Name".into(),
            value: String::new(),
            caret: 0,
            max_length: 63,
            enabled: true,
            error: None,
        };
        let choice = |id: &str, enabled: bool| {
            Widget::Choice(Choice {
                id: id.into(),
                label: id.into(),
                enabled,
            })
        };
        let doc = Document::new(
            "s".into(),
            "T".into(),
            Widget::Group {
                id: "root".into(),
                label: String::new(),
                children: vec![
                    entry,
                    choice("off", false),
                    choice("a", true),
                    choice("b", true),
                ],
            },
        )
        .unwrap()
        .with_back();
        let mut c = unfocused(&doc);
        assert_eq!(c.focused_entry(), Some("name"));
        // Tab from the entry into the list.
        c.handle(&doc, RasterKey::NextZone).unwrap();
        assert_eq!(c.focus(), Some(Target::Row(1)));
        assert_eq!(c.focused_choice(), Some("a"));
        assert!(!c.cursor_moved());
        // Shift+Tab from Back into the list: the same first enabled choice.
        c.set_focused_choice(&doc, None).unwrap();
        c.handle(&doc, RasterKey::NextZone).unwrap();
        assert_eq!(c.focus(), Some(Target::Back));
        assert_eq!(c.focused_choice(), None);
        c.handle(&doc, RasterKey::PreviousZone).unwrap();
        assert_eq!(c.focus(), Some(Target::Row(1)));
        assert!(!c.cursor_moved());
    }

    #[test]
    fn with_no_enabled_choice_the_keys_do_what_they_did() {
        let doc = document(&[("off", false), ("gone", false)]);
        let mut c = unfocused(&doc);
        c.laid_out(
            RasterPage {
                offset: 0,
                max_offset: 50,
                visible: 40,
                line: 20,
                cursor_unseen: false,
                caret: None,
            },
            false,
            false,
        );
        // Down, Up and Tab scroll, as on a screen without choices.
        c.handle(&doc, RasterKey::Next).unwrap();
        assert_eq!(c.offset(), 20);
        c.handle(&doc, RasterKey::Previous).unwrap();
        assert_eq!(c.offset(), 0);
        c.handle(&doc, RasterKey::NextZone).unwrap();
        assert_eq!(c.offset(), 20);
        assert_eq!(
            c.handle(&doc, RasterKey::Activate),
            Ok(RasterOutcome::Continue)
        );
        assert_eq!(c.focused_choice(), None);
        assert_eq!(c.focus(), None);
        // With Back and OK, Tab and Shift+Tab never enter the list.
        let doc = doc.with_ok().with_back();
        let mut c = unfocused(&doc);
        c.handle(&doc, RasterKey::NextZone).unwrap();
        assert_eq!(c.focus(), Some(Target::Back));
        c.handle(&doc, RasterKey::PreviousZone).unwrap();
        assert_eq!(c.focus(), Some(Target::Back));
        assert_eq!(c.focused_choice(), None);
    }

    #[test]
    fn a_new_revision_keeps_the_focused_choice_by_id() {
        let doc = document(&[("a", true), ("b", true)]);
        let mut c = RasterController::new(&doc);
        c.handle(&doc, RasterKey::Next).unwrap();
        let revised = document(&[("new", true), ("b", true)]);
        c.follow(&revised);
        assert_eq!(c.focused_choice(), Some("b"));
        let without_b = document(&[("x", true)]);
        c.follow(&without_b);
        assert_eq!(c.focused_choice(), Some("x"));
    }

    #[test]
    fn tab_moves_from_the_list_to_back_then_ok_and_the_selection_stays() {
        let doc = document(&[("a", true), ("b", true)]).with_ok().with_back();
        let mut c = RasterController::new(&doc);
        c.handle(&doc, RasterKey::Next).unwrap();
        assert_eq!(c.focus(), Some(Target::Row(1)));
        c.handle(&doc, RasterKey::NextZone).unwrap();
        assert_eq!(c.focus(), Some(Target::Back));
        assert_eq!(
            c.handle(&doc, RasterKey::Activate),
            Ok(RasterOutcome::Cancel)
        );
        c.handle(&doc, RasterKey::Next).unwrap();
        assert_eq!(c.focus(), Some(Target::Ok));
        c.handle(&doc, RasterKey::NextZone).unwrap();
        assert_eq!(c.focus(), Some(Target::Ok));
        assert_eq!(c.focused_choice(), Some("b"));
        let outcome = c.handle(&doc, RasterKey::Activate).unwrap();
        assert_eq!(
            outcome,
            RasterOutcome::Select(Select {
                screen_id: "s".into(),
                choice_id: "b".into()
            })
        );
        c.handle(&doc, RasterKey::Previous).unwrap();
        assert_eq!(c.focus(), Some(Target::Back));
        c.handle(&doc, RasterKey::PreviousZone).unwrap();
        assert_eq!(c.focus(), Some(Target::Row(1)));
    }

    #[test]
    fn ok_on_a_screen_without_choices_confirms() {
        let doc = document(&[]).with_ok();
        let mut c = RasterController::new(&doc);
        // Enter in the list is the host's on such a screen.
        assert_eq!(
            c.handle(&doc, RasterKey::Activate),
            Ok(RasterOutcome::Continue)
        );
        c.handle(&doc, RasterKey::NextZone).unwrap();
        assert_eq!(c.focus(), Some(Target::Ok));
        let outcome = c.handle(&doc, RasterKey::Activate).unwrap();
        assert_eq!(outcome, RasterOutcome::Confirm);
        assert_eq!(RasterController::kind(&outcome), KeyKind::Action);
        // Without the flag, there is no OK to point at.
        let plain = document(&[]);
        let mut c = RasterController::new(&plain);
        c.handle(&plain, RasterKey::Point(Target::Ok)).unwrap();
        assert_eq!(c.focus(), None);
    }

    #[test]
    fn a_press_acts_only_on_the_focused_target() {
        let doc = document(&[("a", true), ("off", false), ("b", true)]).with_ok();
        let mut c = RasterController::new(&doc);
        assert_eq!(
            c.handle(&doc, RasterKey::Press(Target::Row(2))),
            Ok(RasterOutcome::Continue)
        );
        assert_eq!(c.focused_choice(), Some("b"));
        assert!(matches!(
            c.handle(&doc, RasterKey::Press(Target::Row(2))),
            Ok(RasterOutcome::Select(_))
        ));
        // A disabled choice or a missing one changes nothing.
        c.handle(&doc, RasterKey::Point(Target::Row(1))).unwrap();
        c.handle(&doc, RasterKey::Point(Target::Row(9))).unwrap();
        c.handle(&doc, RasterKey::Point(Target::Back)).unwrap();
        assert_eq!(c.focus(), Some(Target::Row(2)));
        c.handle(&doc, RasterKey::Point(Target::Ok)).unwrap();
        assert_eq!(c.focus(), Some(Target::Ok));
        assert_eq!(c.focused_choice(), Some("b"));
    }

    #[test]
    fn clicks_act_on_buttons_and_on_double_clicked_rows() {
        let mut clicks = Clicks::new();
        let ok = Some(Target::Ok);
        assert_eq!(clicks.press(ok, 0), Some(RasterKey::Point(Target::Ok)));
        assert_eq!(clicks.release(ok, 50), Some(RasterKey::Press(Target::Ok)));
        // Released elsewhere: nothing.
        clicks.press(ok, 100);
        assert_eq!(clicks.release(None, 150), None);
        clicks.press(ok, 200);
        assert_eq!(clicks.release(Some(Target::Back), 250), None);
        // A row: the second click within the delay acts.
        let row = Some(Target::Row(3));
        assert_eq!(
            clicks.press(row, 1000),
            Some(RasterKey::Point(Target::Row(3)))
        );
        assert_eq!(clicks.release(row, 1050), None);
        clicks.press(row, 1200);
        assert_eq!(
            clicks.release(row, 1250),
            Some(RasterKey::Press(Target::Row(3)))
        );
        // Too slow, or another row in between: no double click.
        clicks.press(row, 2000);
        assert_eq!(clicks.release(row, 2050), None);
        clicks.press(row, 2050 + DOUBLE_CLICK_MS + 1);
        assert_eq!(clicks.release(row, 2100 + DOUBLE_CLICK_MS), None);
        let other = Some(Target::Row(4));
        clicks.press(other, 3000);
        clicks.release(other, 3050);
        clicks.press(row, 3100);
        assert_eq!(clicks.release(row, 3150), None);
        assert_eq!(clicks.press(None, 4000), None);
    }

    #[test]
    fn wheel_steps_are_three_lines_each() {
        let up: Vec<RasterKey> = wheel_keys(1).collect();
        assert_eq!(up, vec![RasterKey::LineUp; 3]);
        let down: Vec<RasterKey> = wheel_keys(-2).collect();
        assert_eq!(down, vec![RasterKey::LineDown; 6]);
        assert_eq!(wheel_keys(0).count(), 0);
    }

    #[test]
    fn the_targets_line_encodes_ids_and_writes_no_label() {
        let rect = |x| PixelRect {
            x,
            y: 2,
            width: 3,
            height: 4,
        };
        let entry = |target, id: &str, x| TargetEntry {
            target,
            id: id.into(),
            widget: String::new(),
            rect: rect(x),
        };
        let targets = Targets::new(
            "disk choice".into(),
            None,
            vec![
                entry(Target::Row(0), "manyui.ok", 1),
                entry(Target::Ok, "manyui.ok", 5),
            ],
        );
        assert_eq!(
            targets.log_line(),
            "manyui-targets screen=disk%20choice manyui%2Eok@1,2,3,4 manyui.ok@5,2,3,4"
        );
        assert_eq!(targets.hit(1, 2), Some(Target::Row(0)));
        assert_eq!(targets.hit(4, 2), None);
        assert_eq!(targets.hit(5, 5), Some(Target::Ok));
        assert_eq!(targets.hit(5, 6), None);
    }
}

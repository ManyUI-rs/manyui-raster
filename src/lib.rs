//! Draws public ManyUI documents as antialiased graphics, for Linux KMS.
//!
//! A second renderer for the same documents as the text console and
//! `manyui-cells`: proportional text in both directions (Noto Sans, with
//! Noto Sans Arabic and Hebrew as fallbacks, shaped by `harfrust`, hinted
//! and rasterised by `swash`), a header, a centred content column, list rows and buttons
//! with a focus ring, progress bars and masked fields drawn as shapes, in
//! a light or dark scheme whose contrast is checked (design
//! `kms-graphical-renderer.md`, stage 1), trees, tables and tiles
//! (MUI-024 to MUI-031, MUI-053), drawing areas, instruments and text
//! entries, for KMS and the desktop alike.
//!
//! # Public screens only
//!
//! The renderer gets a [`manyui_core::Document`], never a `PrivateView`,
//! and refuses a document holding a `Slot` before drawing anything
//! ([`DrawError::OnScreenOnly`]). A masked field reaches it as
//! `Widget::SecretEntry`: a count, drawn as dots. Errors carry a category,
//! never document text, and nothing is logged.
//!
//! With the `private` feature (off by default), `draw_private` draws a
//! `PrivateView`'s notice, such as a recovery key and its QR code, into a
//! `PrivateFrame` of its own, never into the public canvas (MUI-050). The
//! platform must then wipe and never export the buffers it copies the
//! frame to. See the `private` module.
//!
//! # Whole frames or nothing
//!
//! A frame is laid out and checked completely before any pixel changes:
//! a display too small for the page, or text the embedded fonts cannot
//! draw while the host refuses it ([`MissingGlyphs::Refuse`]), refuses the
//! frame, and the canvas is left as it was. The host then draws that
//! screen with `manyui-cells`.
//!
//! # Text in both directions (MUI-057)
//!
//! Each text field is drawn as a bidirectional isolate of its first-strong
//! direction, else the document's `dir` (UAX #9 with `unicode-bidi`), so
//! that no field reorders another, a label or a separator; what a field
//! leaves open is closed at its end (UT-10, UT-11). Controls are drawn as
//! their visible escapes (`<ESC>`, `<U+0007>`), and so are the formatting
//! characters of untrusted text and of text the host marks literal
//! (`Document::with_literal`, UT-12, UT-13). Text is split into runs by
//! script; each grapheme cluster takes the first embedded font whose cmap
//! covers all of it (Noto Sans, then Noto Sans Arabic and Hebrew, the
//! run's own font first), so a base and its marks share one font; runs are
//! shaped with `harfrust` in the document's `lang`, Latin included, and
//! lines are put in visual order. A right-to-left document is laid out
//! mirrored (UT-20; see the layout's module): start and end swap, the
//! buttons stand at the bottom left with OK first, and the scroll bar is
//! on the left; instruments stay physical.
//!
//! # Missing glyphs
//!
//! What is done with a grapheme cluster no embedded font draws, such as
//! CJK or an emoji, is the host's explicit choice, given to
//! [`GraphicalRenderer::new`]: there is no default. Most screens choose
//! [`MissingGlyphs::Replace`]: the cluster is drawn as one replacement
//! character, U+FFFD, measured and cut like any other. A screen where a
//! replaced character could mislead, such as an installer's destructive
//! confirmation, where two different names must never look alike, chooses
//! [`MissingGlyphs::Refuse`], at construction or with
//! [`GraphicalRenderer::set_missing_glyphs`] for that screen: the frame is
//! then refused with [`DrawError::MissingGlyph`], which names the
//! cluster's script and its offset in the field, never the text. A masked
//! field's label and a private draw always refuse, whatever the host
//! chose, and a private draw still refuses right-to-left text, formatting
//! characters and controls (UT-15).
//!
//! # Trees, tables and tiles
//!
//! A tree or table is drawn as rows under column headers, a tiles widget
//! as a treemap in an area of [`GraphicalRenderer::tiles_size`], for which
//! the host lays its tiles out (MUI-037). Keys go to the core's
//! `ListFocus` and `TileFocus` (see [`RasterController`]), which give
//! checked intents ([`RasterOutcome::Intent`]); every row, tile and tree
//! expander drawn is a pointer target naming its item
//! ([`Targets::item`]). Tile tones come from [`tone_colour`].
//!
//! # Drawing areas (MUI-055)
//!
//! A `Widget::Drawing` is drawn as its name and a framed area holding the
//! host's strokes, antialiased and of varying width, clipped inside the
//! frame. The renderer keeps no stroke. [`Targets::drawings`] gives where
//! each area was drawn, so that a host turns pen positions over the frame
//! on screen into the area's own coordinates ([`DrawingArea::locate`]).
//!
//! A host showing a new document on each pen frame turns the stroke cache
//! on ([`GraphicalRenderer::set_stroke_cache`]): the renderer then keeps,
//! per drawing area, the pixels of the strokes already drawn, all but the
//! last, and a frame whose earlier strokes are unchanged paints only the
//! last one, the stroke being drawn, instead of every stroke again. Its
//! pixels are byte-identical to a full repaint. The cache keeps pixels and
//! a keyed fingerprint of the strokes they hold, never the strokes, and
//! never anything of a private frame.

//! # Instruments (MUI-056)
//!
//! A `Widget::Instrument` of a stage-1 kind is drawn natively from its
//! traits, as shapes in the scheme's colours: ranges by role and by shape
//! (solid, dashed, thick), limits as marks, the value always as text too,
//! then the host's text equivalent. One that cannot be drawn is shown as
//! its text equivalent in a box and listed in
//! [`Targets::instrument_fallbacks`]; the frame is never refused for it.
//!
//! # Text entries (MUI-048)
//!
//! A `Widget::TextEntry` is drawn as its label, then a one-line box as wide
//! as the column holding the value in the body text, and the host's error
//! under it in the error colour, after `labels.warning`. In a column
//! narrower than 12 body ems it is drawn as its text form,
//! `{label}{separator}{value}`, and the frame is never refused for the
//! width. A disabled entry is drawn muted, marked unavailable, and takes
//! no focus. The value comes from the document only: the renderer keeps
//! none, and never echoes a key. While the entry has the focus, the caret
//! is a bar 2 pixels wide at scale 1 in the text colour, which does not
//! blink, and the box gets the focus ring. A value that fits is never
//! scrolled; otherwise the box scrolls as little as it can to keep the
//! caret in view, with one body em beside it on the side it moves
//! towards, from the scroll of the last frame laid out with the gate's
//! controller, which keeps it per entry. In the footer, the label, the box
//! and the error take their lines, the footer grows and the body pages.
//!
//! Keys and presses give [`RasterOutcome::Entry`] with a relative edit
//! ([`RasterKey::Edit`], and see [`RasterController`] for the holding of
//! Enter while edits are in flight); a press in a box
//! ([`Target::Entry`]) puts the caret at the nearest grapheme-cluster
//! boundary. The accessibility node is a [`Role::TextInput`]. Text being
//! composed by an input method is not drawn in this version.
//!
//! # Drawn is not presented
//!
//! The same rule as the cells: a [`ControllerGate`] (from `manyui-gate`)
//! owns the document and the [`RasterController`]; [`GraphicalRenderer::draw`]
//! lays out a copy and returns a [`FrameToken`]; the host passes it to
//! [`ControllerGate::presented`] only when the platform reports that very
//! frame on screen. Keys act only on the frame on screen.
//!
//! The host's loop, for each new revision of the screen: hand it to the
//! gate (`replace_document` or `replace_document_focused_by`), draw, pass
//! the token to [`ControllerGate::presented`] once that frame is on
//! screen, then send [`RasterKey::ReleaseHeld`] before the next key, after
//! EVERY presented revision, even when no key is held: it gives the key
//! held behind edits, or the select of the row a `need` asked for once the
//! revision answering it shows that row (MUI-026, MUI-027), and nothing
//! else delivers that select.
//!
//! Enter and OK act on the list's cursor only once the person has seen it:
//! a first press on a cursor the frame on screen did not draw whole in
//! view, or one a revision moved by itself, only shows it (KG-08a,
//! KG-08d). A host that acts on Enter itself asks [`HostActivation`].
//!
//! # The canvas and damage
//!
//! The renderer draws into its own public XRGB8888 canvas
//! ([`GraphicalRenderer::pixels`]). After each draw, the host asks for the
//! damage of the back buffer it is about to fill
//! ([`GraphicalRenderer::damage_into`]) and copies those rectangles: the
//! renderer keeps, per buffer, everything that changed since that buffer
//! was last brought up to date, so any sequence of draws and buffers stays
//! correct. [`GraphicalRenderer::repaint_all`] after a loss or new buffers
//! makes the next damage the whole canvas.
//!
//! # Pointer (MUI-052)
//!
//! Each draw keeps the frame's pointer targets ([`GraphicalRenderer::targets`]):
//! the host keeps them with the frame's token, hit-tests the pointer
//! against those of the frame on screen, and turns presses and releases
//! into keys with [`Clicks`]. The cursor is a sprite the renderer draws on
//! the canvas ([`GraphicalRenderer::set_cursor`]), with its damage.
//!
//! # Row menus (MUI-068 §7, CM-18)
//!
//! On a screen whose tree, table or tiles declares item commands
//! (`Document::with_item_commands`) or Copy, Cut and Paste
//! (`Document::with_standard_commands`), [`RasterKey::Menu`] (the
//! platform's Shift+F10 and Menu key) and [`RasterKey::MenuAt`] (a
//! secondary click, [`Clicks::secondary`]) open the menu of a row or tile:
//! a box drawn in the frame, over everything else, with a border and no
//! shadow or effect, within the canvas; below the focused row when it
//! fits, else above it, else from the top of the canvas, and paged around
//! its focused entry when it is taller than the canvas, whole entries only,
//! a triangle marking where more are. Its title is the row's first cell or
//! the tile's label (CM-04); each entry is its label, then the hint of its
//! shortcut at the end of the line ([`shortcut_hint`], with the platform's
//! keys of the standard commands, [`GraphicalRenderer::set_key_platform`]);
//! the focused entry is filled and marked with a triangle, a disabled one
//! is muted and marked unavailable (CM-07), and destructive commands come
//! last after a rule (IA-24). A right-to-left document mirrors it (UT-20).
//! While it is open its entries ([`Target::MenuItem`]), its box and what is
//! outside it ([`Target::OutsideMenu`]) are the frame's only pointer
//! targets, and the accessibility tree holds a [`Role::Menu`] of
//! [`Role::MenuItem`]s with the focus in it. Choosing an entry gives
//! [`RasterOutcome::Command`]; see [`RasterController`] for the keys, the
//! guards and revisions. A screen without commands draws and behaves as
//! before.
//!
//! # Shortcuts (MUI-068)
//!
//! The platform gives a key of the shortcut vocabulary as
//! [`RasterKey::Shortcut`], and Back and Forward's own keys and buttons
//! as [`RasterKey::Standard`] and [`RasterKey::StandardButton`]; a key
//! only where the screen binds it ([`shortcut_bindings`],
//! [`RasterController::binds`], MK-16a), so that every other key keeps
//! its own meaning. The core routes a shortcut
//! (`manyui_core::route_shortcut`) and Back and Forward
//! (`manyui_core::route_standard`), as for the text console, and the
//! controller gives its outcome under the renderer's guards: only keys
//! the platform receives ([`receivable`]: on KMS never Ctrl+C, which
//! stays Interrupt, SC-07; on macOS never Cmd+H or Cmd+M), only once a
//! frame is presented, on a row only once a frame drew it focused, one
//! outcome per revision, and held while edits are in flight. See
//! [`RasterController`].
//!
//! # Layout regions (MUI-070)
//!
//! A screen whose root group's children are marked as regions
//! (`Document::with_regions`) is drawn in one of three arrangements, chosen
//! for each frame from the canvas width in logical pixels (canvas pixels
//! divided by [`Scale::factor`]) and the rule the host sets with
//! [`GraphicalRenderer::set_side_by_side`]:
//!
//! - **side by side**: the title, `Toolbar` across the column, then
//!   `Navigation`, `Main` and `Aside` in a row, each in a pane that scrolls
//!   apart, with a splitter between a sidebar and `Main`; mirrored in a
//!   right-to-left document (LR-09). A sidebar keeps its width in logical
//!   pixels when the canvas grows and `Main` takes the rest (LR-07, LR-29);
//!   where they do not fit, `Aside` is collapsed first, then `Navigation`
//!   (LR-11);
//! - **one at a time**: the region that holds the focus, else `Main`, in
//!   full width, the others collapsed (LR-10a, LR-21);
//! - **stacked**: every region under its title as groups are drawn, where
//!   a region that must not be collapsed cannot stand beside `Main`
//!   (LR-13), and where a region bar wider than the column cannot be drawn
//!   (LR-14).
//!
//! The region bar above the footer names each collapsed region after the
//! key that reaches it, F6, with a button per region ([`Target::Region`]):
//! a click shows the region and acts on nothing in it (LR-12). The region
//! that holds the focus, or is shown read-only, has its title marked with
//! a bar under it (LR-25). Every choice of such a screen is a row of its
//! region: none is drawn as a button at the bottom, which would act on a
//! region the frame may have collapsed.
//!
//! F6 and Shift+F6 ([`RasterKey::NextRegion`], [`RasterKey::PreviousRegion`])
//! move the focus between regions, Tab and Shift+Tab through every focus
//! zone across them, and the focus starts in `Main` (LR-17 to LR-23); see
//! [`RasterController`]. A splitter takes the pointer: a drag moves it, a
//! double click collapses its region; once a click or assistive technology
//! has focused it, Left and Right move it by [`SPLIT_STEP`] logical pixels
//! and Enter collapses or restores its region (LR-30, LR-31). The move is
//! renderer state until it ends, then one [`RasterOutcome::Split`] carries
//! a `SplitIntent` checked with `Document::check_split_intent`, through the
//! gate on the presented frame, never held (LR-26, LR-27). A host's
//! `SplitHint` is followed when it changes from one revision to the next
//! (LR-28); a resize sends nothing (LR-29).
//!
//! The accessibility tree gives each region its landmark role
//! ([`Role::Toolbar`], [`Role::Navigation`], [`Role::Main`],
//! [`Role::Complementary`]), named by its label and never with a role
//! description (LR-33, LR-34a), the footer as a [`Role::Group`] named by
//! `Labels::status`, each splitter as a [`Role::Splitter`] with its width,
//! least and greatest width ([`AccessNode::value_range`]), and the region
//! bar as a group named by `Labels::regions`. A document without regions
//! draws and behaves as before (LR-02).

mod access;
mod canvas;
mod controller;
mod drawing;
mod font;
mod layout;
mod logo;
mod menu;
#[cfg(feature = "private")]
mod private;
mod regions;
mod style;
mod text;

#[cfg(test)]
mod access_tests;
#[cfg(test)]
mod area_tests;
#[cfg(test)]
mod collection_tests;
#[cfg(test)]
mod drawing_tests;
#[cfg(test)]
mod enter_tests;
#[cfg(test)]
mod entry_tests;
#[cfg(test)]
mod initial_focus_tests;
#[cfg(test)]
mod instrument_tests;
#[cfg(test)]
mod menu_tests;
#[cfg(test)]
mod mirror_tests;
#[cfg(test)]
mod missing_tests;
#[cfg(test)]
mod primary_enter_tests;
#[cfg(test)]
mod region_tests;
#[cfg(test)]
mod shaping_tests;
#[cfg(test)]
mod tests;

pub use access::{AccessNode, AccessRect, AccessTree, Actions, Role, ValueRange};
pub use canvas::{PixelRect, MAX_TARGET_PIXELS, MAX_TARGET_SIDE};
pub use controller::{
    paste_keys, wheel_keys, Clicks, RasterController, RasterKey, RasterOutcome, RasterPage,
    SplitMove, Target, Targets, DOUBLE_CLICK_MS, WHEEL_LINES,
};
pub use drawing::{DrawingArea, StrokeCacheStats, MAX_STROKE_CACHE_AREAS};
pub use font::{
    FontError, FontNotice, Fonts, Weight, FONT_NOTICES, NOTO_SANS_ARABIC_NOTICE,
    NOTO_SANS_ARABIC_VERSION, NOTO_SANS_HEBREW_NOTICE, NOTO_SANS_HEBREW_VERSION, NOTO_SANS_NOTICE,
    NOTO_SANS_VERSION,
};
pub use layout::Scale;
pub use logo::MAX_LOGO_BYTES;
pub use manyui_core::shortcut_hint;
pub use manyui_gate::{FocusCause, FrameToken, GateError};
pub use menu::{receivable, shortcut_bindings, standard_key, KeyPlatform};
#[cfg(feature = "private")]
pub use private::{PrivateFrame, PrivatePixels};
pub use regions::{
    SideBySide, ASIDE_PIXELS, EXPANDED_PIXELS, KMS_MAIN_PIXELS, MAIN_PIXELS, NAVIGATION_PIXELS,
    REGION_PIXELS, SPLIT_STEP,
};
pub use style::{
    text_on, tone_colour, Rgb, Scheme, Style, MARK_CONTRAST, NEUTRAL_TONE, TEXT_CONTRAST,
    TONE_COLOURS, WARNING_TONE,
};
pub use text::MissingGlyphs;

use manyui_core::{Document, InstrumentKind, Labels, TraitValue, Widget};
use manyui_gate::DrawFailure;
use zeno::{Command, PathBuilder};

/// An instrument's value as this renderer writes it (MUI-056): the host's
/// `display` when given, else the value with the decimals of `step` (a
/// seven-segment's `decimals`), or at most three, and the unit; an en dash
/// for a value that cannot be written. `None` for an LED, a stack light or
/// a bar graph, whose value is not one number. The same text is
/// [`AccessNode::value`]; a platform layer describing an instrument to
/// assistive technology takes it from here, so that the formatting has one
/// source.
pub fn instrument_value_text(
    kind: InstrumentKind,
    traits: &[(String, TraitValue)],
    display: Option<&str>,
) -> Option<String> {
    layout::instruments::value_text(kind, traits, display)
}

/// The text beside each bar of a bar graph (MUI-056), in order, as this
/// renderer writes it: the bar's name, `labels.separator`, then the value
/// and the unit; the value alone for a bar without a name.
pub fn bargraph_texts(traits: &[(String, TraitValue)], labels: &Labels<'_>) -> Vec<String> {
    layout::instruments::bar_texts(traits, labels.separator)
}

/// A KPI tile's difference from its `target` (MUI-056), as this renderer
/// writes it: `+`, a minus sign (U+2212) or nothing, the magnitude and the
/// unit. `None` without a finite value and a target.
pub fn kpi_difference_text(traits: &[(String, TraitValue)]) -> Option<String> {
    layout::instruments::kpi_difference_text(traits)
}

use canvas::{Canvas, Clip};
use layout::{Direction, Look, MarkKind, Metrics, Op};
use text::TextEngine;

/// The gate of the graphical renderer.
pub type ControllerGate = manyui_gate::ControllerGate<RasterController>;

/// For a host that acts on Enter or OK itself (KG-08c).
///
/// A host that sends Enter and OK to [`ControllerGate::handle`] needs
/// none of this: the controller shows the list's cursor before acting on
/// it (KG-08a, KG-08d). A host whose own session owns the selection (it
/// makes the gate with [`ControllerGate::new_focused`], replaces documents
/// with [`ControllerGate::replace_document_focused`], and acts on Enter, or
/// on a click on OK, without the gate) asks the gate whether the person
/// has seen the cursor first, since a new screen opens at the top (KG-01)
/// and its default choice may be below the fold:
///
/// ```ignore
/// if gate.can_act_on_choice() && gate.focused_choice() == selection {
///     // Act on the selection, as before.
/// } else {
///     // Consume the key and act on nothing. When this returns true, the
///     // next frame shows the cursor; once it is presented, the next
///     // press acts.
///     gate.reveal_focused_choice();
/// }
/// ```
///
/// With each new document the host says why its focus changed,
/// [`ControllerGate::replace_document_focused_by`] with
/// [`FocusCause::Person`] when the person's key moved it this turn, else
/// [`FocusCause::Revision`] (what [`ControllerGate::replace_document_focused`]
/// assumes): a focus a revision moved to another choice is not admitted
/// until a press confirms it (KG-08d).
///
/// Both read the frame on screen ([`ControllerGate::page`] and its
/// [`RasterPage::cursor_unseen`]), so they are never stale: a new
/// document closes the gate until its own frame is presented.
pub trait HostActivation {
    /// [`ControllerGate::can_act`], and the frame on screen drew the
    /// list's cursor whole in view, where no revision moved it by itself
    /// since the person last looked at it (KG-08a, KG-08d). While it is
    /// false, the host must not act on its selection.
    fn can_act_on_choice(&self) -> bool;

    /// Show the list's cursor: the next frame scrolls it whole into view
    /// and acknowledges a cursor a revision moved, as
    /// [`RasterKey::ShowCursor`] through the gate. Returns whether
    /// anything changed: `false` when the gate cannot act (no frame on
    /// screen, or a key accepted since the last one) or the cursor is
    /// already seen. It never acts: the host consumes the key, and acts on
    /// a later press, once [`Self::can_act_on_choice`] is true.
    fn reveal_focused_choice(&mut self) -> bool;
}

impl HostActivation for ControllerGate {
    fn can_act_on_choice(&self) -> bool {
        self.can_act() && !self.page().is_some_and(|page| page.cursor_unseen)
    }

    fn reveal_focused_choice(&mut self) -> bool {
        let unseen = self.page().is_some_and(|page| page.cursor_unseen);
        self.can_act() && unseen && self.handle(RasterKey::ShowCursor).is_ok()
    }
}

/// Why a frame was not drawn. Never contains screen text. On every error
/// the canvas is unchanged.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DrawError {
    /// The document has a slot for on-screen-only content.
    OnScreenOnly,
    /// What this renderer does not draw yet: a text area with marks or a
    /// selection (`anchor` other than `caret`), which only a later stage
    /// of MUI-059 draws (TA-59, CR-02).
    Unsupported,
    /// A grapheme cluster no embedded font has glyphs for, and the
    /// renderer refuses it: when the host chose [`MissingGlyphs::Refuse`],
    /// and always in a masked field's label and a private draw (UT-14a,
    /// UT-15). It names the cluster's script, by its Unicode name (`Han`;
    /// `Common` for most emoji), and the offset of its first character in
    /// the field, in scalar values as a caret counts them, never the text
    /// itself, so that a recovery key or a disk name never reaches a log
    /// through an error (MUI-010).
    MissingGlyph {
        /// The Unicode name of the cluster's script.
        script: &'static str,
        /// Where the cluster starts in its field, in scalar values. For
        /// text that is not a single field, such as a composite label
        /// made of a label, a separator and a value, the offset counts
        /// within the composite text drawn: its fields as prepared, with
        /// their isolates and escapes, and the host's labels between them.
        /// Each field is checked first, so a cluster of the field itself
        /// still gives its offset in the field.
        offset: u32,
    },
    /// Right-to-left text or a bidirectional control character in a
    /// private draw (UT-15). Public text is drawn in both directions since
    /// MUI-057 and never gives it.
    Bidirectional,
    /// A control character in a private draw (UT-15). Public text shows
    /// controls as visible escapes since MUI-057 and never gives it.
    ControlCharacter,
    /// The display is too small for the page: the column, the footer, the
    /// buttons or the content area do not fit, or a full view cannot show
    /// every row of its text areas (MUI-059 TA-64).
    TooSmall,
    /// The canvas size is zero, or above [`MAX_TARGET_SIDE`] or
    /// [`MAX_TARGET_PIXELS`].
    CanvasSize,
    /// The gate is closed for good ([`GateError::Exhausted`]).
    Exhausted,
    /// The gate refused the host's focused choice
    /// ([`GateError::UnknownChoice`]); nothing was drawn.
    FocusRefused,
    /// A private draw's view is not of the gate's document.
    ViewMismatch,
    /// A slot's private text holds a character outside the private set:
    /// ASCII letters, digits, `-` and space (MUI-050).
    PrivateText,
}

/// How many back buffers damage is tracked for.
pub const BUFFERS: usize = 3;

/// Above this many rectangles, a buffer's damage becomes their bounds.
const MAX_RECTS: usize = 64;

/// The cursor on the canvas: where it points, and the pixels under it.
struct Cursor {
    at: (u32, u32),
    rect: PixelRect,
    under: Vec<u32>,
}

/// The cursor's arrow at scale 1, its tip at (0, 0): about 12 × 19.
const ARROW: [(f32, f32); 7] = [
    (0.0, 0.0),
    (0.0, 16.0),
    (4.0, 12.5),
    (7.0, 18.5),
    (9.5, 17.5),
    (6.5, 11.5),
    (11.5, 11.5),
];

#[derive(Default)]
struct Damage {
    full: bool,
    rects: Vec<PixelRect>,
}

/// Lays documents out and draws them on a canvas of fixed size.
pub struct GraphicalRenderer {
    engine: TextEngine,
    look: Look,
    scale: Scale,
    canvas: Canvas,
    scratch: Canvas,
    changed: Vec<PixelRect>,
    damage: [Damage; BUFFERS],
    targets: Targets,
    access: AccessTree,
    cursor: Option<Cursor>,
    /// The pixels of the strokes already drawn, per drawing area: off
    /// until [`Self::set_stroke_cache`].
    strokes: drawing::StrokeCache,
    /// The platform's keys of the standard commands, for the row menu's
    /// hints.
    keys: KeyPlatform,
    /// When layout regions stand side by side (MUI-070 §4).
    side_by_side: SideBySide,
}

impl GraphicalRenderer {
    /// A renderer for a `width` × `height` canvas. `missing` is what its
    /// draws do with a grapheme cluster no embedded font draws, chosen by
    /// the host, never by default: [`MissingGlyphs::Replace`] for most
    /// screens, [`MissingGlyphs::Refuse`] where a replaced character could
    /// mislead, such as a destructive confirmation. A masked field's label
    /// and a private draw refuse whatever it is (UT-14a, UT-15).
    /// `physical_mm` is the connector's size in millimetres when known (0
    /// or `None`: unknown); it chooses the text scale
    /// ([`Scale::for_display`]). The scheme's failing colour pairs are
    /// replaced ([`Scheme::accessible`]).
    pub fn new(
        fonts: Fonts,
        style: Style,
        missing: MissingGlyphs,
        width: u32,
        height: u32,
        physical_mm: Option<(u32, u32)>,
    ) -> Result<Self, DrawError> {
        if width == 0
            || height == 0
            || width > MAX_TARGET_SIDE
            || height > MAX_TARGET_SIDE
            || u64::from(width) * u64::from(height) > MAX_TARGET_PIXELS
        {
            return Err(DrawError::CanvasSize);
        }
        let mut engine = TextEngine::new(fonts);
        engine.set_missing(missing);
        let scale = Scale::for_display(width, height, physical_mm);
        let scheme = style.scheme.accessible();
        let metrics = Metrics::new(&engine, scale);
        let logo_h = (metrics.heading_line.height * 7 / 5).max(1) as u32;
        let logo = style
            .logo_svg
            .as_deref()
            .and_then(|svg| logo::rasterise(svg, logo_h));
        let look = Look {
            metrics,
            scheme,
            product: style.product,
            logo,
        };
        let canvas = Canvas::new(width, height, scheme.background);
        Ok(Self {
            engine,
            look,
            scale,
            scratch: canvas.clone(),
            canvas,
            changed: Vec::new(),
            damage: std::array::from_fn(|_| Damage {
                full: true,
                rects: Vec::new(),
            }),
            targets: Targets::default(),
            access: AccessTree::default(),
            cursor: None,
            strokes: drawing::StrokeCache::default(),
            keys: KeyPlatform::default(),
            side_by_side: SideBySide::default(),
        })
    }

    /// When the layout regions of a screen stand side by side (MUI-070
    /// §4): [`SideBySide::Kms`] by default, whenever `Main` keeps
    /// [`KMS_MAIN_PIXELS`] beside the sidebars; [`SideBySide::Expanded`]
    /// on the desktop, from [`EXPANDED_PIXELS`]. Applies from the next
    /// frame laid out.
    pub fn set_side_by_side(&mut self, rule: SideBySide) {
        self.side_by_side = rule;
    }

    /// When layout regions stand side by side.
    pub fn side_by_side(&self) -> SideBySide {
        self.side_by_side
    }

    /// The platform whose keys of the standard commands the row menu shows
    /// as hints, and gives assistive technology as keyboard shortcuts
    /// (MUI-068 SC-05, SC-07): [`KeyPlatform::Kms`] by default, where
    /// Ctrl+C stays Interrupt; [`KeyPlatform::Desktop`] and
    /// [`KeyPlatform::MacOs`] add Ctrl+C (Cmd+C) for Copy. A host's own
    /// shortcut always comes first, and a key the platform does not receive
    /// ([`receivable`]) has no hint.
    ///
    /// The same platform routes [`RasterKey::Shortcut`]: each frame laid
    /// out records it in the controller it draws with, so that the
    /// controller of the frame on screen routes the keys whose hints that
    /// frame drew. Set it before the first draw; a change applies from the
    /// next frame presented.
    pub fn set_key_platform(&mut self, platform: KeyPlatform) {
        self.keys = platform;
    }

    /// The platform whose keys the row menu shows.
    pub fn key_platform(&self) -> KeyPlatform {
        self.keys
    }

    /// The area a tiles widget is drawn in: width, height in pixels. Hosts
    /// lay tiles out for it, and again when it changes, so that their
    /// aspect ratio matches (MUI-037).
    pub fn tiles_size(&self) -> (u32, u32) {
        let (width, height) = (self.canvas.width(), self.canvas.height());
        layout::tiles_size(&self.look.metrics, width, height)
            .map_or((0, 0), |(w, h)| (w.max(0) as u32, h.max(0) as u32))
    }

    /// What to do with characters the embedded fonts cannot draw in the
    /// next draws, instead of what [`Self::new`] was given: refuse the
    /// frame or draw U+FFFD for each grapheme cluster.
    pub fn set_missing_glyphs(&mut self, missing: MissingGlyphs) {
        self.engine.set_missing(missing);
    }

    /// What is done with characters the font cannot draw.
    pub fn missing_glyphs(&self) -> MissingGlyphs {
        self.engine.missing()
    }

    /// The text scale chosen for this display.
    pub fn scale(&self) -> Scale {
        self.scale
    }

    /// Whether the style's logo was accepted and is drawn. A logo that
    /// is too large, unreadable or too wide is left out.
    pub fn has_logo(&self) -> bool {
        self.look.logo.is_some()
    }

    /// The scheme drawn with, after the contrast check.
    pub fn scheme(&self) -> Scheme {
        self.look.scheme
    }

    /// Keep, for up to `areas` drawing areas ([`MAX_STROKE_CACHE_AREAS`]
    /// at most), the pixels of the strokes already drawn, so that a public
    /// frame whose earlier strokes are unchanged paints only the last one,
    /// the stroke being drawn (MUI-055). 0, the default, keeps none. What
    /// was kept is dropped. Off or on, every frame is byte-identical.
    ///
    /// For a host that shows a new document on each pen frame, with the
    /// strokes growing: without the cache, every frame paints every stroke
    /// again. An area's kept pixels are used only when its ID, place, clip
    /// and scroll, its widths and ink, the colour under its strokes and
    /// each earlier stroke, compared by a keyed 128-bit fingerprint, are
    /// those they were painted with; a new screen and a private draw drop
    /// them all, and an area a frame does not paint is dropped after it.
    /// Each area kept takes 4 bytes per pixel of its visible part: after
    /// each frame, all of them together at most as much as the canvas.
    pub fn set_stroke_cache(&mut self, areas: usize) {
        self.strokes.set_limit(areas);
    }

    /// How often public frames started drawing areas from their kept
    /// pixels, and how often they painted them whole: a diagnostic of
    /// [`Self::set_stroke_cache`].
    pub fn stroke_cache_stats(&self) -> StrokeCacheStats {
        self.strokes.stats()
    }

    /// The canvas size: width, height.
    pub fn size(&self) -> (u32, u32) {
        (self.canvas.width(), self.canvas.height())
    }

    /// The canvas: XRGB8888, row-major, `width` pixels per row.
    pub fn pixels(&self) -> &[u32] {
        self.canvas.pixels()
    }

    /// Everything that changed since back buffer `buffer` was last brought
    /// up to date, as rectangles appended to `out`; the buffer then counts
    /// as up to date. A buffer index of [`BUFFERS`] or more always gets the
    /// whole canvas.
    pub fn damage_into(&mut self, buffer: usize, out: &mut Vec<PixelRect>) {
        let whole = PixelRect {
            x: 0,
            y: 0,
            width: self.canvas.width(),
            height: self.canvas.height(),
        };
        match self.damage.get_mut(buffer) {
            Some(damage) if !damage.full => out.append(&mut damage.rects),
            Some(damage) => {
                damage.full = false;
                damage.rects.clear();
                out.push(whole);
            }
            None => out.push(whole),
        }
    }

    /// The buffers' contents are unknown (a loss, a VT switch, new
    /// buffers): the next damage of every buffer is the whole canvas.
    pub fn repaint_all(&mut self) {
        for damage in &mut self.damage {
            damage.full = true;
            damage.rects.clear();
        }
    }

    /// Lay the gate's document out with a copy of its controller and
    /// `labels`, then draw it on the canvas. Returns the token to
    /// acknowledge once this frame is presented; the gate's controller is
    /// unchanged until then. On any error the canvas is unchanged and the
    /// gate is as it was.
    pub fn draw(
        &mut self,
        gate: &mut ControllerGate,
        labels: &Labels<'_>,
    ) -> Result<FrameToken, DrawError> {
        if has_slot(gate.document()) {
            return Err(DrawError::OnScreenOnly);
        }
        let (token, (targets, access)) = gate
            .draw(
                |draft| -> Result<(RasterPage, (Targets, AccessTree)), DrawError> {
                    let document = draft.document();
                    let (plan, page) = self.lay_out(draft.controller(), labels, document, &[])?;
                    self.strokes.begin(document.screen_id());
                    paint_plan(
                        &mut self.scratch,
                        &mut self.engine,
                        &self.look,
                        &plan,
                        page,
                        Some(&mut self.strokes),
                    );
                    self.strokes.end();
                    let targets = self.targets_of(document, &plan, page);
                    let controller = draft.controller();
                    let access = access::build(&access::Frame {
                        document,
                        labels,
                        plan: &plan,
                        page,
                        focus: controller.focus(),
                        items: controller
                            .collection_items()
                            .into_iter()
                            .map(|item| item.map(str::to_owned))
                            .collect(),
                        selected: manyui_gate::Controller::focused_choice(controller)
                            .map(str::to_owned),
                        zone: controller.zone(),
                        cursor_moved: controller.cursor_moved(),
                        cursor_answers: controller.cursor_answers(),
                        canvas: (self.canvas.width(), self.canvas.height()),
                        product: self.look.product.as_deref().filter(|p| !p.is_empty()),
                    });
                    // From here on the canvas no longer holds the pending frame.
                    draft.before_writing();
                    // The cursor stays where it is: lifted for the comparison,
                    // then drawn again on the new frame.
                    let at = self.lift_cursor();
                    self.changed.clear();
                    self.canvas.take_from(&self.scratch, &mut self.changed);
                    self.record_changed();
                    if let Some(at) = at {
                        self.place_cursor(at);
                    }
                    Ok((page, (targets, access)))
                },
            )
            .map_err(from_gate)?;
        self.targets = targets;
        self.access = access;
        Ok(token)
    }

    /// The accessibility tree of the last public frame drawn (empty after a
    /// private one). Keep a copy with its token, as the targets: publish it
    /// only once that frame is presented.
    pub fn accessibility(&self) -> &AccessTree {
        &self.access
    }

    /// The pointer targets of the last frame drawn, public or private.
    /// Keep a copy with its token: hit-test against the frame on screen.
    pub fn targets(&self) -> &Targets {
        &self.targets
    }

    /// Show the cursor with its tip at (`x`, `y`), or hide it (`None`):
    /// shown on a pointer event, hidden after a key. Its pixels count as
    /// damage. The private frame has no cursor.
    pub fn set_cursor(&mut self, at: Option<(u32, u32)>) {
        if self.cursor.as_ref().map(|cursor| cursor.at) == at {
            return;
        }
        self.changed.clear();
        if let Some(cursor) = self.cursor.take() {
            self.canvas.write_rect(cursor.rect, &cursor.under);
            self.changed.push(cursor.rect);
        }
        if let Some(at) = at {
            self.place_cursor(at);
            if let Some(cursor) = &self.cursor {
                self.changed.push(cursor.rect);
            }
        }
        self.record_changed();
    }

    /// Where the cursor points, when shown.
    pub fn cursor(&self) -> Option<(u32, u32)> {
        self.cursor.as_ref().map(|cursor| cursor.at)
    }

    /// Take the cursor off the canvas without counting damage; returns
    /// where it pointed.
    fn lift_cursor(&mut self) -> Option<(u32, u32)> {
        let cursor = self.cursor.take()?;
        self.canvas.write_rect(cursor.rect, &cursor.under);
        Some(cursor.at)
    }

    /// Draw the cursor at `at`, keeping the pixels under it, without
    /// counting damage.
    fn place_cursor(&mut self, (x, y): (u32, u32)) {
        let f = self.scale.factor();
        let margin = (f * 1.5).ceil() as u32 + 1;
        let (width, height) = (self.canvas.width(), self.canvas.height());
        if x >= width || y >= height {
            return;
        }
        let x0 = x.saturating_sub(margin);
        let y0 = y.saturating_sub(margin);
        let x1 = (x + (12.0 * f).ceil() as u32 + margin).min(width);
        let y1 = (y + (19.0 * f).ceil() as u32 + margin).min(height);
        let rect = PixelRect {
            x: x0,
            y: y0,
            width: x1 - x0,
            height: y1 - y0,
        };
        let under = self.canvas.read_rect(rect);
        let mut path: Vec<Command> = Vec::new();
        let point = |(px, py): (f32, f32)| [x as f32 + px * f, y as f32 + py * f];
        path.move_to(point(ARROW[0]));
        for corner in &ARROW[1..] {
            path.line_to(point(*corner));
        }
        path.close();
        let clip = Clip {
            x0: x0 as i32,
            y0: y0 as i32,
            x1: x1 as i32,
            y1: y1 as i32,
        };
        self.canvas
            .stroke_path(&path, 2.0 * f, Rgb(0xFF, 0xFF, 0xFF), clip);
        self.canvas.fill_path(&path, Rgb(0, 0, 0), clip);
        self.cursor = Some(Cursor {
            at: (x, y),
            rect,
            under,
        });
    }

    /// Add `changed` to the damage of every buffer not already whole.
    fn record_changed(&mut self) {
        for damage in &mut self.damage {
            if damage.full {
                continue;
            }
            damage.rects.extend_from_slice(&self.changed);
            if damage.rects.len() > MAX_RECTS {
                let bounds = damage
                    .rects
                    .iter()
                    .copied()
                    .reduce(PixelRect::union)
                    .unwrap_or(PixelRect {
                        x: 0,
                        y: 0,
                        width: 0,
                        height: 0,
                    });
                damage.rects.clear();
                damage.rects.push(bounds);
            }
        }
    }

    /// The plan's targets on the canvas: rows clipped to their scrolling
    /// area, left out when scrolled away.
    fn targets_of(&self, document: &Document, plan: &layout::Plan, page: RasterPage) -> Targets {
        let (width, height) = (self.canvas.width() as i32, self.canvas.height() as i32);
        if let Some(menu) = &plan.menu {
            return self.menu_targets(document, menu);
        }
        let entries = plan
            .targets
            .iter()
            .filter_map(|target| {
                let (x, y, w, h) = target.rect;
                let view = plan.view(target.pane, page.offset);
                let (left, right, top, bottom) = if target.content {
                    (view.x0, view.x1, view.top, view.bottom)
                } else {
                    (0, width, 0, height)
                };
                let y = if target.content { y + view.dy } else { y };
                let x0 = x.max(left).max(0);
                let x1 = (x + w).min(right).min(width);
                let y0 = y.max(top).max(0);
                let y1 = (y + h).min(bottom).min(height);
                (x1 > x0 && y1 > y0).then(|| {
                    let rect = PixelRect {
                        x: x0 as u32,
                        y: y0 as u32,
                        width: (x1 - x0) as u32,
                        height: (y1 - y0) as u32,
                    };
                    controller::TargetEntry {
                        target: target.target,
                        id: target.id.clone(),
                        widget: target.widget.clone(),
                        rect,
                    }
                })
            })
            .collect();
        // Drawing areas, as far as they are visible in their area.
        let drawings = plan
            .drawings
            .iter()
            .filter_map(|drawing| {
                let (x, y, w, h) = drawing.rect;
                let view = plan.view(drawing.pane, page.offset);
                let y = y + view.dy;
                let x0 = x.max(view.x0).max(0);
                let x1 = (x + w).min(view.x1).min(width);
                let y0 = y.max(view.top).max(0);
                let y1 = (y + h).min(view.bottom).min(height);
                (x1 > x0 && y1 > y0).then(|| DrawingArea {
                    id: drawing.id.clone(),
                    area: (x, y, w, h),
                    visible: PixelRect {
                        x: x0 as u32,
                        y: y0 as u32,
                        width: (x1 - x0) as u32,
                        height: (y1 - y0) as u32,
                    },
                })
            })
            .collect();
        Targets::new(
            document.screen_id().to_owned(),
            document.revision(),
            entries,
        )
        .with_drawings(drawings)
        .with_fallbacks(plan.fallbacks.clone())
        .with_carets(
            plan.entry_hits
                .iter()
                .map(|hit| {
                    // A text area's rows on the canvas, as its box is.
                    let dy = plan.view(hit.pane, page.offset).dy;
                    let mut hit = hit.clone();
                    for row in &mut hit.rows {
                        row.top += dy;
                        row.bottom += dy;
                    }
                    hit
                })
                .collect(),
        )
    }

    /// The targets of a frame showing a row menu (MUI-068 CM-17): what is
    /// outside the box, the box, then its entries drawn, so that the rows
    /// under it take no press and no pen.
    fn menu_targets(&self, document: &Document, menu: &menu::MenuPlan) -> Targets {
        let (width, height) = (self.canvas.width() as i32, self.canvas.height() as i32);
        let on_canvas = |(x, y, w, h): (i32, i32, i32, i32)| {
            let (x0, y0) = (x.max(0), y.max(0));
            let (x1, y1) = ((x + w).min(width), (y + h).min(height));
            (x1 > x0 && y1 > y0).then(|| PixelRect {
                x: x0 as u32,
                y: y0 as u32,
                width: (x1 - x0) as u32,
                height: (y1 - y0) as u32,
            })
        };
        let entry = |target: Target, id: String, rect: PixelRect| controller::TargetEntry {
            target,
            id,
            widget: String::new(),
            rect,
        };
        let mut entries = Vec::new();
        if let Some(rect) = on_canvas((0, 0, width, height)) {
            entries.push(entry(
                Target::OutsideMenu,
                "manyui.outside-menu".into(),
                rect,
            ));
        }
        if let Some(rect) = on_canvas(menu.rect) {
            entries.push(entry(Target::Menu, "manyui.menu".into(), rect));
        }
        for (index, item) in menu.items.iter().enumerate() {
            if let Some(rect) = item.rect.and_then(on_canvas) {
                entries.push(entry(Target::MenuItem(index), item.key.clone(), rect));
            }
        }
        let screen = document.screen_id().to_owned();
        Targets::new(screen, document.revision(), entries)
    }

    /// Lay `document` out with `controller`, a copy the gate lent, and
    /// choose the scroll offset; the copy records the page.
    fn lay_out(
        &mut self,
        controller: &mut RasterController,
        labels: &Labels<'_>,
        document: &Document,
        slots: &[layout::SlotSize],
    ) -> Result<(layout::Plan, RasterPage), DrawError> {
        controller.follow(document);
        let size = (self.canvas.width(), self.canvas.height());
        // The arrangement of the layout regions (MUI-070 §4), from the
        // canvas width in logical pixels.
        let frame =
            controller.region_frame(document, self.side_by_side, size.0, self.scale.factor());
        let mut plan = layout::plan(
            &mut self.engine,
            &self.look,
            labels,
            (document, slots),
            layout::Focus {
                selected: manyui_gate::Controller::focused_choice(controller),
                items: controller.collection_items(),
                zone: controller.zone(),
                entry: controller.focused_entry(),
                scrolls: controller.entry_scrolls(),
                cursor_moved: controller.cursor_moved(),
                cursor_answers: controller.cursor_answers(),
                regions: frame.as_ref(),
                goal: controller.area_goal(),
            },
            size,
        )?;
        controller.set_entry_scrolls(plan.entry_scrolls.clone());
        controller.set_area_moves(plan.area_moves.clone());
        // Each pane scrolls apart: the controller's offset is the active
        // pane's, and it keeps the others' (MUI-070).
        controller.enter_pane(plan.pane_key);
        let visible = (plan.area.1 - plan.area.0).max(0) as u32;
        let max_offset = (plan.content_height - (plan.area.1 - plan.area.0)).max(0) as u32;
        let mut offset = controller.offset().min(max_offset);
        let ring = self.look.metrics.ring;
        // Enter or OK showing the list's cursor before acting on it: the
        // cursor's row, ringed as the focus is.
        let target = if controller.reveal_cursor() {
            plan.cursor_row
                .map(|(top, bottom)| (top - 2 * ring, bottom + 2 * ring))
        } else {
            plan.focus
        };
        if controller.reveal() {
            if let Some((top, bottom)) = target {
                let (top, bottom) = (top.max(0) as u32, bottom.max(0) as u32);
                if top < offset {
                    offset = top;
                } else if bottom > offset + visible {
                    offset = (bottom - visible).min(max_offset);
                }
            }
        }
        // The rows a wheel step asked for past the rows held (MUI-026), once
        // a revision holds them: the edge row the view showed is drawn where
        // it was, the new rows beside it, so that the scroll goes on.
        if let Some((collection, edge, next, y)) = controller.anchor_rows(document) {
            let top_of = |index: usize| {
                plan.targets
                    .iter()
                    .find(|target| {
                        target.content
                            && target.pane == 0
                            && target.target == Target::Item { collection, index }
                    })
                    .map(|target| target.rect.1)
            };
            if let Some(top) = edge.and_then(top_of).or_else(|| top_of(next)) {
                offset = ((top - y).max(0) as u32).min(max_offset);
            }
            controller.clear_anchor();
        }
        // Drawn whole and in view: only then may the focused row or tile be
        // activated (MUI-029).
        let in_view = plan.item_focus.is_some_and(|(top, bottom)| {
            top >= offset as i32 && bottom <= (offset + visible) as i32
        });
        // The other panes, each at the offset it had, clamped; the list's
        // cursor scrolled into its own pane when Enter or OK shows it.
        let reveal_other = controller.reveal() && controller.reveal_cursor();
        for (index, pane) in plan.panes.iter_mut().enumerate() {
            let pane_visible = (pane.rect.3 - pane.rect.1).max(0) as u32;
            let pane_max = (pane.content_height - (pane.rect.3 - pane.rect.1)).max(0) as u32;
            pane.offset = controller.pane_offset(pane.region).min(pane_max);
            let cursor = plan.cursor_row.filter(|_| plan.cursor_pane == index + 1);
            if let Some((top, bottom)) = cursor.filter(|_| reveal_other) {
                let (top, bottom) = ((top - 2 * ring).max(0) as u32, (bottom + 2 * ring) as u32);
                if top < pane.offset {
                    pane.offset = top;
                } else if bottom > pane.offset + pane_visible {
                    pane.offset = (bottom - pane_visible).min(pane_max);
                }
            }
        }
        // The list's cursor drawn as a row not whole in view; a cursor drawn
        // as a button is always in view.
        let cursor_view = match plan.cursor_pane.checked_sub(1) {
            Some(index) => plan.panes.get(index).map(|pane| {
                let visible = (pane.rect.3 - pane.rect.1).max(0) as u32;
                (pane.offset, visible)
            }),
            None => Some((offset, visible)),
        };
        let mut cursor_hidden = plan.cursor_row.is_some_and(|(top, bottom)| {
            cursor_view.is_none_or(|(offset, visible)| {
                top < offset as i32 || bottom > (offset + visible) as i32
            })
        });
        if plan.regions.is_some() {
            // Every choice of a screen with regions is a row: a cursor not
            // drawn is in a collapsed region, and nothing acts on it, nor
            // while a region is shown read-only or a splitter has the
            // focus (MUI-070 LR-10a, LR-18).
            let undrawn = manyui_gate::Controller::focused_choice(controller).is_some()
                && plan.cursor_row.is_none();
            cursor_hidden = cursor_hidden || undrawn || controller.region_unfocused();
        }
        let page = RasterPage {
            offset,
            max_offset,
            visible,
            line: self.look.metrics.body_line.height as u32,
            cursor_unseen: cursor_hidden || controller.cursor_moved(),
            caret: caret_on_canvas(&plan, offset, size),
        };
        if let Some(row) = plan.row_height.filter(|row| *row > 0) {
            controller.set_page_rows(u64::from(visible / row as u32));
        }
        controller.set_key_platform(self.keys);
        controller.set_row_edges(row_edges(document, &plan, offset, visible));
        controller.laid_out(page, in_view, cursor_hidden);
        let offsets = plan.panes.iter().map(|pane| (pane.region, pane.offset));
        controller.regions_drawn(document, plan.regions.clone(), offsets);
        controller.drawing(document);
        // The open row menu over everything else (MUI-068 CM-18), anchored
        // to the focused row as drawn in the content area; or, once, why a
        // revision closed it (CM-13).
        let dy = content_dy(&plan, page);
        if let Some(open) = controller.menu_mut() {
            let anchor = plan
                .item_focus
                .map(|(top, bottom)| (top + dy, bottom + dy))
                .filter(|(top, bottom)| *bottom > plan.area.0 && *top < plan.area.1);
            let place = menu::Place {
                anchor,
                column: plan.column,
                canvas: size,
            };
            let (ops, laid) = menu::lay_out(
                &mut self.engine,
                &self.look,
                labels,
                document,
                open,
                self.keys,
                place,
            )?;
            // This frame shows the focused entry: once it is presented,
            // Enter may choose it (CM-10).
            open.drawn = open.focused;
            plan.fixed.extend(ops);
            plan.menu = Some(laid);
        } else if controller.take_menu_closed() {
            let (ops, notice) = menu::notice(
                &mut self.engine,
                &self.look,
                labels,
                document,
                plan.area,
                plan.column,
            )?;
            plan.fixed.extend(ops);
            plan.notice = Some(notice);
        }
        Ok((plan, page))
    }
}

/// The caret bar of the focused text entry or area (MUI-048, MUI-059
/// TA-53) on the canvas, with the content area scrolled to `offset` and
/// each other pane at its own: clipped to its scrolling area, as the frame
/// paints it, and to the canvas; `None` when none of it is in view. Call it
/// once the panes' offsets are chosen.
fn caret_on_canvas(
    plan: &layout::Plan,
    offset: u32,
    (width, height): (u32, u32),
) -> Option<PixelRect> {
    let caret = plan.caret?;
    let (x, y, w, h) = caret.rect;
    let (width, height) = (width as i32, height as i32);
    let (left, right, top, bottom, y) = if caret.content {
        let view = plan.view(caret.pane, offset);
        (view.x0, view.x1, view.top, view.bottom, y + view.dy)
    } else {
        (0, width, 0, height, y)
    };
    let x0 = x.max(left).max(0);
    let x1 = (x + w).min(right).min(width);
    let y0 = y.max(top).max(0);
    let y1 = (y + h).min(bottom).min(height);
    (x1 > x0 && y1 > y0).then(|| PixelRect {
        x: x0 as u32,
        y: y0 as u32,
        width: (x1 - x0) as u32,
        height: (y1 - y0) as u32,
    })
}

/// A gate's refusal as a draw error.
fn from_gate(failure: DrawFailure<DrawError>) -> DrawError {
    match failure {
        DrawFailure::Draw(error) => error,
        DrawFailure::Gate(GateError::UnknownChoice) => DrawError::FocusRefused,
        DrawFailure::Gate(_) => DrawError::Exhausted,
    }
}

/// Paint `plan` on `canvas`, whole: the background, the scrolling
/// content, its scroll bar, then the fixed parts. Slots are left empty.
/// Drawing areas start from the pixels `cache` kept, when it has them; a
/// private draw passes none.
fn paint_plan(
    canvas: &mut Canvas,
    engine: &mut TextEngine,
    look: &Look,
    plan: &layout::Plan,
    page: RasterPage,
    mut cache: Option<&mut drawing::StrokeCache>,
) {
    let scheme = look.scheme;
    canvas.clear(scheme.background);
    let content = content_clip(canvas, plan);
    let dy = content_dy(plan, page);
    for op in &plan.content {
        paint_op(canvas, engine, look, op, dy, content, cache.as_deref_mut());
    }
    // A scroll bar when the content does not fit.
    let scroll = (page.offset, page.max_offset, page.visible);
    let x = scroll_x(look, plan.mirrored, plan.column, plan.area_x);
    scroll_bar(canvas, look, plan.area, scroll, x);
    // The other panes of a screen with layout regions (MUI-070), each
    // clipped to its own area, with its own scroll bar.
    for (index, pane) in plan.panes.iter().enumerate() {
        let view = plan.view(index + 1, page.offset);
        let clip = Clip {
            x0: view.x0,
            y0: view.top,
            x1: view.x1,
            y1: view.bottom,
        };
        let dy = view.dy;
        for op in &pane.ops {
            paint_op(canvas, engine, look, op, dy, clip, cache.as_deref_mut());
        }
        let visible = (view.bottom - view.top).max(0) as u32;
        let max_offset = (pane.content_height - (view.bottom - view.top)).max(0) as u32;
        let x = scroll_x(look, plan.mirrored, pane.column, (view.x0, view.x1));
        let scroll = (pane.offset, max_offset, visible);
        scroll_bar(canvas, look, (view.top, view.bottom), scroll, x);
    }
    let full = canvas.full();
    for op in &plan.fixed {
        paint_op(canvas, engine, look, op, 0, full, None);
    }
}

/// The column of the scroll bar of a scrolling area whose content column
/// is `column` (left edge and width), in canvas columns `x0..x1`: beside
/// the column's end, on its left in a right-to-left document, mirrored as
/// the rest (UT-20).
fn scroll_x(look: &Look, mirrored: bool, column: (i32, i32), (x0, x1): (i32, i32)) -> i32 {
    let m = look.metrics;
    if mirrored {
        (column.0 - m.unit - m.unit / 2).max(x0 + m.unit - m.unit / 2)
    } else {
        (column.0 + column.1 + m.unit).min(x1 - m.unit)
    }
}

/// A scroll bar in canvas column `x` for the area of canvas rows
/// `top..bottom`, scrolled to `offset` of `max_offset` and showing
/// `visible` rows; nothing when the content fits.
fn scroll_bar(
    canvas: &mut Canvas,
    look: &Look,
    (top, bottom): (i32, i32),
    (offset, max_offset, visible): (u32, u32, u32),
    x: i32,
) {
    if max_offset == 0 {
        return;
    }
    let m = look.metrics;
    let track_h = bottom - top - 2 * m.unit;
    let total = max_offset + visible;
    let thumb_h = ((i64::from(track_h) * i64::from(visible)) / i64::from(total.max(1)))
        .max(i64::from(m.unit)) as i32;
    let thumb_y = top
        + m.unit
        + ((i64::from(track_h - thumb_h) * i64::from(offset)) / i64::from(max_offset)) as i32;
    let full = canvas.full();
    canvas.round_rect(
        (x, thumb_y, m.unit / 2, thumb_h),
        m.unit as f32 / 4.0,
        look.scheme.muted,
        full,
    );
}

/// Where the scrolling content may be painted: the content area, or the
/// pane with the focus on a screen with layout regions side by side.
fn content_clip(canvas: &Canvas, plan: &layout::Plan) -> Clip {
    Clip {
        x0: plan.area_x.0.max(0),
        y0: plan.area.0,
        x1: plan.area_x.1.min(canvas.width() as i32),
        y1: plan.area.1,
    }
}

/// Where `plan` draws the first and the last rows each tree or table of
/// `document` holds in the scrolling area of the focus, at `offset`: their
/// tops in pixels from the top of the view, when drawn there even in part.
fn row_edges(
    document: &Document,
    plan: &layout::Plan,
    offset: u32,
    visible: u32,
) -> Vec<controller::RowEdges> {
    let widgets = controller::collections(document);
    let mut edges = vec![controller::RowEdges::default(); widgets.len()];
    let (offset, visible) = (offset as i32, visible as i32);
    for target in plan
        .targets
        .iter()
        .filter(|target| target.content && target.pane == 0)
    {
        let Target::Item { collection, index } = target.target else {
            continue;
        };
        let Some((_, held, _)) = widgets
            .get(collection)
            .and_then(|widget| controller::window_of(widget))
        else {
            continue;
        };
        let (_, y, _, h) = target.rect;
        if y + h <= offset || y >= offset + visible {
            continue;
        }
        let edge = &mut edges[collection];
        if index == 0 {
            edge.first = Some(y - offset);
        }
        if index as u64 + 1 == held {
            edge.last = Some(y - offset);
        }
    }
    edges
}

/// How far content coordinates move down on the canvas.
fn content_dy(plan: &layout::Plan, page: RasterPage) -> i32 {
    plan.area.0 - page.offset as i32
}

fn paint_op(
    canvas: &mut Canvas,
    engine: &mut TextEngine,
    look: &Look,
    op: &Op,
    dy: i32,
    clip: Clip,
    cache: Option<&mut drawing::StrokeCache>,
) {
    match op {
        // Painted by the private draw only, from the slot's content.
        Op::Slot { .. } => {}
        Op::ClipX { x0, x1, op } => {
            let inside = Clip {
                x0: clip.x0.max(*x0),
                x1: clip.x1.min(*x1),
                ..clip
            };
            if inside.x0 < inside.x1 {
                paint_op(canvas, engine, look, op, dy, inside, cache);
            }
        }
        Op::Logo { x, y } => {
            if let Some(logo) = &look.logo {
                canvas.composite((*x, y + dy), (logo.width, logo.height), &logo.rgba, clip);
            }
        }
        Op::Rect { x, y, w, h, colour } => canvas.fill_rect(*x, y + dy, *w, *h, *colour, clip),
        Op::RoundRect {
            x,
            y,
            w,
            h,
            radius,
            colour,
        } => canvas.round_rect((*x, y + dy, *w, *h), *radius, *colour, clip),
        Op::Mark {
            kind,
            x,
            y,
            size,
            colour,
            inner,
        } => paint_mark(
            canvas,
            *kind,
            (*x as f32, (y + dy) as f32),
            *size as f32,
            (*colour, *inner),
            clip,
        ),
        Op::Strokes {
            x,
            y,
            w,
            h,
            strokes,
            widths,
            ink,
            id,
        } => {
            let y = y + dy;
            let inside = Clip {
                x0: clip.x0.max(*x),
                y0: clip.y0.max(y),
                x1: clip.x1.min(x + w),
                y1: clip.y1.min(y + h),
            };
            if inside.x0 >= inside.x1 || inside.y0 >= inside.y1 {
                return;
            }
            let pen = drawing::Pen {
                area: (*x, y, *w, *h),
                inside,
                widths: *widths,
                ink: *ink,
            };
            match (id, cache) {
                (Some(id), Some(cache)) => cache.paint(canvas, id, pen, strokes),
                _ => pen.paint(canvas, strokes),
            }
        }
        Op::Text {
            x,
            baseline,
            line,
            weight,
            size,
            colour,
        } => {
            let baseline = baseline + dy;
            for glyph in &line.glyphs {
                let face = font::Face {
                    family: glyph.family,
                    weight: *weight,
                };
                let mask = engine.glyph(face, *size, glyph.id);
                if mask.width == 0 || mask.height == 0 {
                    continue;
                }
                let left = x + glyph.x.round() as i32 + mask.left;
                let top = baseline - glyph.y.round() as i32 - mask.top;
                canvas.blend_mask(
                    (left, top),
                    (mask.width, mask.height),
                    &mask.data,
                    *colour,
                    clip,
                );
            }
        }
    }
}

fn paint_mark(
    canvas: &mut Canvas,
    kind: MarkKind,
    (x, y): (f32, f32),
    s: f32,
    (colour, inner): (Rgb, Rgb),
    clip: Clip,
) {
    let stroke = (s * 0.14).max(1.5);
    let mut path: Vec<Command> = Vec::new();
    match kind {
        MarkKind::Check => {
            path.move_to([x + 0.15 * s, y + 0.55 * s])
                .line_to([x + 0.42 * s, y + 0.8 * s])
                .line_to([x + 0.88 * s, y + 0.22 * s]);
            canvas.stroke_path(&path, stroke, colour, clip);
        }
        MarkKind::Cross => {
            path.move_to([x + 0.2 * s, y + 0.2 * s])
                .line_to([x + 0.8 * s, y + 0.8 * s])
                .move_to([x + 0.8 * s, y + 0.2 * s])
                .line_to([x + 0.2 * s, y + 0.8 * s]);
            canvas.stroke_path(&path, stroke, colour, clip);
        }
        MarkKind::Dash => {
            path.move_to([x + 0.2 * s, y + 0.5 * s])
                .line_to([x + 0.8 * s, y + 0.5 * s]);
            canvas.stroke_path(&path, stroke, colour, clip);
        }
        MarkKind::Plus => {
            path.move_to([x + 0.15 * s, y + 0.5 * s])
                .line_to([x + 0.85 * s, y + 0.5 * s])
                .move_to([x + 0.5 * s, y + 0.15 * s])
                .line_to([x + 0.5 * s, y + 0.85 * s]);
            canvas.stroke_path(&path, stroke, colour, clip);
        }
        MarkKind::Ring | MarkKind::RingDot => {
            let r = s / 2.0 - stroke / 2.0;
            path.add_circle([x + s / 2.0, y + s / 2.0], r);
            canvas.stroke_path(&path, stroke, colour, clip);
            if kind == MarkKind::RingDot {
                canvas.circle(x + s / 2.0, y + s / 2.0, s * 0.22, inner, clip);
            }
        }
        MarkKind::Activity(frame) => {
            let r = s / 2.0 - stroke / 2.0;
            path.add_circle([x + s / 2.0, y + s / 2.0], r);
            canvas.stroke_path(&path, stroke * 0.6, colour, clip);
            // A quarter turn per frame, from the top, clockwise.
            let (dx, dy) =
                [(0.0, -1.0), (1.0, 0.0), (0.0, 1.0), (-1.0, 0.0)][usize::from(frame % 4)];
            canvas.circle(
                x + s / 2.0 + dx * r,
                y + s / 2.0 + dy * r,
                stroke * 1.4,
                inner,
                clip,
            );
        }
        MarkKind::Dot => canvas.circle(x + s / 2.0, y + s / 2.0, s / 2.0, colour, clip),
        MarkKind::Triangle(direction) => {
            let [a, b, c] = match direction {
                Direction::Right => [[0.25, 0.12], [0.85, 0.5], [0.25, 0.88]],
                Direction::Left => [[0.75, 0.12], [0.15, 0.5], [0.75, 0.88]],
                Direction::Down => [[0.12, 0.25], [0.88, 0.25], [0.5, 0.85]],
                Direction::Up => [[0.12, 0.75], [0.88, 0.75], [0.5, 0.15]],
            };
            let at = |[px, py]: [f32; 2]| [x + px * s, y + py * s];
            path.move_to(at(a)).line_to(at(b)).line_to(at(c)).close();
            canvas.fill_path(&path, colour, clip);
        }
        MarkKind::Warning => {
            path.move_to([x + s / 2.0, y + 0.05 * s])
                .line_to([x + 0.98 * s, y + 0.92 * s])
                .line_to([x + 0.02 * s, y + 0.92 * s])
                .close();
            canvas.fill_path(&path, colour, clip);
            let bar = (s * 0.11).max(1.5);
            let mut mark: Vec<Command> = Vec::new();
            mark.add_rect([x + s / 2.0 - bar / 2.0, y + 0.33 * s], bar, 0.32 * s);
            canvas.fill_path(&mark, inner, clip);
            canvas.circle(x + s / 2.0, y + 0.77 * s, bar * 0.6, inner, clip);
        }
    }
}

/// Whether the body or the footer has a slot, at any depth.
fn has_slot(document: &Document) -> bool {
    let mut pending: Vec<&Widget> = vec![document.root()];
    pending.extend(document.footer());
    while let Some(widget) = pending.pop() {
        match widget {
            Widget::Slot { .. } => return true,
            Widget::Group { children, .. } => pending.extend(children),
            _ => {}
        }
    }
    false
}

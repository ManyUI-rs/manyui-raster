# manyui-raster

Draws public ManyUI documents as antialiased graphics on a pixel canvas,
for Linux KMS: text in both directions, in Noto Sans with Noto Sans Arabic
and Hebrew as fallbacks, shaped by `harfrust` and hinted and rasterised by
`swash`, a header, a centred content column, list rows and buttons with a focus ring, warning
boxes, progress bars, and masked fields drawn as dots, in a light or dark
scheme whose contrast is checked.

It is the graphical renderer of the design `architecture/kms-graphical-renderer.md`
(stage 1), shared by the KMS interface and the desktop backend
(`architecture/desktop-backend.md`, MUI-053). Keys act only on the frame
on screen, through `manyui-gate`, as with `manyui-cells`. A frame it
cannot draw whole (a display too small, or text without glyphs when the
host refuses it) is refused before any pixel changes, and the host draws
that screen with `manyui-cells`.

Text in both directions (MUI-057 stage 4): each text field is drawn as a
bidirectional isolate of its first-strong direction, else the document's
`dir`, so that no field reorders another or a label; controls are drawn
as visible escapes, and untrusted text and text the host marks literal
show their formatting characters escaped too. Runs are split by script
and level, each grapheme cluster takes the first embedded font that
covers it (so a base keeps its marks), and runs are shaped by `harfrust`
in the document's `lang`, Latin included. A right-to-left document is
laid out mirrored (UT-20): text blocks end at the column's right edge, a
choice's mark and a field's label stand on the right, trees indent
leftwards, table columns run from the right, the buttons stand at the
bottom left with OK first, and the scroll bar is on the left.
Instruments stay physical, only their name and text following the
direction; tiles keep the host's geometry. A private draw stays strict, as
before: right-to-left text, formatting characters, controls and missing
glyphs refuse it.

Trees, tables and tiles (MUI-024 to MUI-031) are drawn too:

- a tree or table as rows under column headers, with measured columns:
  the name takes the room left and is cut with an ellipsis, other columns
  are dropped from the right and counted in the header (`+2`); the sort
  direction is a drawn triangle; a tree row is indented, with an expander;
  a window shows its range (`[1-6/14]`) and a windowed tree its path;
- tiles as a treemap in an area of `GraphicalRenderer::tiles_size()` (the
  column by half the display), for which the host lays its tiles out:
  frames outlined with their label in their band, files filled with their
  tone and separated, the selection ringed twice on at least a few pixels;
- the focused row is filled and ringed while its zone has the focus, and
  outlined otherwise; a focused row that was cut, and the selected tile,
  are named whole under their widget;
- tile tones (`tone_colour`, `TONE_COLOURS`) stay at least 14 apart
  (CIE76) with each other, the neutral and warning tones and both
  backgrounds, in normal vision and under simulated protanopia,
  deuteranopia and tritanopia; labels on them are black.

Keys go through the core's `ListFocus` and `TileFocus`, as in the text
console: Tab and Shift+Tab move between trees, tables, tiles, the list,
Back and OK; arrows, pages, Top and Bottom move the focused row (and ask
for rows a window does not hold); Left and Right walk a tree; `SortNext`
and `SortReverse` sort a table; arrows move the selected tile to its
neighbour and `ZoomOut` leaves a level. They give `RasterOutcome::Intent`
with an intent already checked against the document. Activation acts only
on a focus a presented frame drew whole and in view. After EVERY new
revision of the screen is presented, and before the next key, the host
sends `RasterKey::ReleaseHeld`, even when no key is held: it gives the key
held behind edits, or the select of the row a `need` asked for once the
revision answering it shows that row, which nothing else delivers. The
wheel's lines ask for rows past a window too, once the window's last (or
first) row is drawn at the end of the page. Every row, tile and
tree expander drawn is a pointer target naming its item
(`Targets::item`): a click selects, a double click activates, and a click
on an expander toggles its row.

A screen marked `with_ok()` or `with_back()` (MUI-052) gets OK and Back
buttons, and every step can be done with the pointer alone: each frame
keeps its pointer targets, `Clicks` turns presses and releases into keys,
and the renderer draws the cursor with its damage.

OK, and Enter in a text entry, answer only a screen marked `with_ok()`:
with its first choice when it is enabled and not an action, else with
nothing, never a later choice, and with `RasterOutcome::Confirm` on a
screen without choices. A list cursor the person moved there on purpose
answers instead (the owner, 2026-12-31); the radio dot
marks exactly what they would take.

A text area (MUI-059 stage 1) is drawn as a labelled box of whole rows,
wrapped at line-break opportunities, else between grapheme clusters,
each logical line taking its own direction; it scrolls inside to keep
the caret in view, and the rows a region or the body has to spare are
shared between its areas. Enter inserts a line
break, Tab leaves, and Up, Down, Page Up, Page Down, Home and End move the
caret by the rows of the frame on screen, as `Caret(To(n))` bound to its
revision. A paste goes through `paste_keys`. Selections and marks are
refused with `DrawError::Unsupported`, and a full view that cannot show
every row of an area with `DrawError::TooSmall`. Ctrl+Enter gives nothing
in an area: the platform sends `Activate` for plain Enter only.

A grapheme cluster no embedded font draws (CJK, an emoji) is drawn as
one replacement character U+FFFD, never dropped, and widths and ellipses
are measured on what is drawn: `MissingGlyphs::Replace`. There is no
default: the host passes its choice to `GraphicalRenderer::new`.
`Replace` suits most screens. A screen where a replaced character could
mislead, such as an installer's destructive confirmation, where two
different names must never look alike, uses `MissingGlyphs::Refuse`, at
construction or with `GraphicalRenderer::set_missing_glyphs` for that
screen: the frame is then refused with `DrawError::MissingGlyph { script, offset }`,
which names the cluster's script and its offset in the field, never the
text. A masked field's label and a private draw always refuse, whatever
the host chose. A U+FFFD
already in the text looks the same as a replaced character.

The `private` feature (off by default) draws one kind of private screen, a
notice with a recovery key and its QR code, into a `PrivateFrame` that is
never the public canvas and is overwritten when wiped or dropped
(`architecture/private-notice-kms.md`, MUI-050). It is meant only for a
platform that wipes and never exports the buffers the frame is copied to.

Each public frame drawn also has an accessibility tree
(`GraphicalRenderer::accessibility`): roles, names, values, bounds, states
(focused, selected, expanded, disabled, checked) and relations (level,
position in set, row and column counts), with the pointer target that acts
on each node. A host publishes it only once that frame is presented, and
maps it to its platform (AccessKit for `manyui-desktop`). A private frame
has none; a masked field says only its label and how many characters.

The embedded fonts are Noto Sans 2.015, Noto Sans Arabic 2.013 and Noto
Sans Hebrew 3.001, each in Regular and Bold, unmodified, under the SIL
Open Font License 1.1; see `PROVENANCE.md` in each directory of `fonts/`.
Ship every notice of `FONT_NOTICES` with any binary using this crate:
each gives the family, its release, its directory under `fonts/` and its
`OFL.txt`, so that a package copies them all without naming a directory.
`NOTO_SANS_NOTICE`, `NOTO_SANS_ARABIC_NOTICE` and
`NOTO_SANS_HEBREW_NOTICE` stay, each one of them.

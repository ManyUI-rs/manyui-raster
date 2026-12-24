# manyui-raster

Draws public ManyUI documents as antialiased graphics on a pixel canvas,
for Linux KMS: Noto Sans text shaped and hinted by `swash`, a header, a
centred content column, list rows and buttons with a focus ring, warning
boxes, progress bars, and masked fields drawn as dots, in a light or dark
scheme whose contrast is checked.

It is the graphical renderer of the design `architecture/kms-graphical-renderer.md`
(stage 1), shared by the KMS interface and the desktop backend
(`architecture/desktop-backend.md`, MUI-053). Keys act only on the frame
on screen, through `manyui-gate`, as with `manyui-cells`. A frame it
cannot draw whole (text without glyphs, right-to-left text, a display too
small) is refused before any pixel changes, and the host draws that
screen with `manyui-cells`.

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
on a focus a presented frame drew whole and in view. Every row, tile and
tree expander drawn is a pointer target naming its item
(`Targets::item`): a click selects, a double click activates, and a click
on an expander toggles its row.

A screen marked `with_ok()` or `with_back()` (MUI-052) gets OK and Back
buttons, and every step can be done with the pointer alone: each frame
keeps its pointer targets, `Clicks` turns presses and releases into keys,
and the renderer draws the cursor with its damage.

A host may opt in to drawing what the font lacks instead of refusing:
with `GraphicalRenderer::set_missing_glyphs(MissingGlyphs::Replace)`, each
character Noto Sans cannot draw (with the marks and joiners that follow
it) is drawn as one replacement character U+FFFD, never dropped, and
widths and ellipses are measured on what is drawn. The default,
`MissingGlyphs::Refuse`, refuses the whole frame as before; an installer
keeps the default. Right-to-left and control characters are refused
either way, and a masked field's label and a private draw always refuse.
A U+FFFD already in the text looks the same as a replaced character.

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

The embedded font is Noto Sans 2.015 under the SIL Open Font License 1.1;
see `fonts/noto-sans-2.015/PROVENANCE.md`. Ship `NOTO_SANS_NOTICE` with any
binary using this crate.

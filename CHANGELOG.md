# Changelog

## [Unreleased]

### Changed

- `RasterKey` gains variants and `Target` gains `Item` and `Expander`: exhaustive matches on them must add arms. `Targets` entries carry the widget of an item.
- Moved out of the `manyui-rs` workspace (`462624e`) into its own MIT repository, with its history, for KMS and desktop front ends (MUI-053). `manyui-core` and `manyui-gate` are pinned by revision.

### Added

- Drawing areas (MUI-055, for Sketcher). `Widget::Drawing` is drawn as its name, then a framed area as wide as the column and as high as the tiles' area, holding the strokes as antialiased lines of varying width (from 1 border to 2 spacing units wide, by each point's width factor), each a non-zero fill of discs and joining quadrilaterals, clipped to the inside of the frame. The strokes are copied into the frame's paint operations and dropped with them; the renderer keeps none.
- `Targets::drawings()` and `Targets::drawing_at(x, y)`: each drawing area of the frame (`DrawingArea { id, area, visible }`) and a canvas position in its own coordinates (0 to 1), only in its visible part. A drawing area is no pointer target: `hit` and `log_line` do not change.
- Accessibility: `Role::Drawing` (`Role` is `non_exhaustive`), named by the area's name, described by the host's text equivalent, with no action.
- Golden images of a pen test screen at 800 × 600, light and dark. Pins `manyui-core` and `manyui-gate` to `manyui-rs` `865806c` (`feat/drawing`); no other golden changes.

- An accessibility tree per drawn frame (`GraphicalRenderer::accessibility`, `AccessTree`, `AccessNode`, `Role`), toolkit-independent, kept like the pointer targets: built from the public document only (empty after a private draw, unchanged by a refused frame). The window named by the title; the title, the product name, texts, labelled groups, links, progress (with its amount), masked fields (their label and count, never content), choices as list items or buttons, OK and Back; trees of tree items (level, position in the window's total, expanded, selected), tables of rows and cells under column headers (with the sort), and tiles holding their selected tile named with its label and detail. Bounds in canvas pixels, the controller's focus as drawn, and the target through which keys and clicks act on each node.

- Trees, tables and tiles are drawn (MUI-024 to MUI-031, MUI-053), for KMS and the desktop alike, instead of being refused with `DrawError::Unsupported`: measured columns with an ellipsis, dropped columns counted in the header, a drawn sort mark, tree indentation and expanders, window ranges and paths, the focused row ringed or outlined and named whole when cut, and tiles as a treemap in `GraphicalRenderer::tiles_size()` with the selection ringed and named. Whole frames or nothing: text the font cannot draw in a row, header or tile label refuses the frame.
- Keys for trees, tables and tiles through the core's `ListFocus` and `TileFocus`: `RasterKey::Left`, `Right`, `SortNext`, `SortReverse` and `ZoomOut`, Tab between zones, and `RasterOutcome::Intent` with a checked `ItemIntent` (select and need are navigation, every other intent an action). Activation acts only on a focus a frame drew whole and in view, never on one moved by a key or a revision before it is drawn.
- Pointer targets `Target::Item` and `Target::Expander`: a click selects the row or tile drawn under the pointer, a double click activates it, a click on an expander selects its row and toggles it. `Targets::item` names the widget and item a target drew, `Targets::revision` the revision.
- Tile tones `tone_colour`, `TONE_COLOURS`, `NEUTRAL_TONE`, `WARNING_TONE` and `text_on`, kept apart under simulated colour vision deficiencies (A11Y-003, indicative criterion), and checked by a test.
- Opt-in replacement of missing glyphs: `MissingGlyphs` (`Refuse` by default, `Replace`) and `GraphicalRenderer::set_missing_glyphs` / `missing_glyphs`. Replaced, each character the embedded font lacks, with the marks and joiners that follow it, is drawn as one U+FFFD, measured and cut like any text. The default still refuses the whole frame; right-to-left and control characters are still refused, and masked field labels and private draws always refuse. A golden image of a table with CJK names replaced, at 800 × 600 in light.
- Golden images of a tree, a table and tiles at 800 × 600, light and dark.
- The focus helpers of one collection and `text_on` are ported from `manyui-slint` `keys.rs` and `theme.rs` (`gui-slint` `c6f3072`), relicensed under MIT by their sole author Sébastien Celles on 2026-12-24.
- `cargo deny check licenses` refuses copyleft and unknown licences and any dependency on `manyui-slint` (MUI-054).

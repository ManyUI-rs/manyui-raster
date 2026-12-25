# Changelog

## [Unreleased]

### Changed

- `manyui-core` and `manyui-gate` are pinned to `manyui-rs` main `802f647`, which holds MUI-056 stage 2 (`Widget::Instrument`). `Role` gains `Instrument` (`non_exhaustive`).
- `manyui-core` and `manyui-gate` are pinned to `manyui-rs` main `ccb18aa`, which holds MUI-055 (drawing areas) and `Scheme::link`, instead of the `feat/drawing` commit `865806c`.
- Links have their own colour, and the accent is a mark (ported from `manyui-rs` `41c50d0`, merged there at `af94855`; KmsConsole's request, approved by the owner on 2026-12-24). `Scheme` gains `link`: links are drawn in it, checked at 4.5:1 against the background and the surface. The accent fills and marks (focused rows and buttons, selection marks, checks, progress) and is no longer text, so it needs 3:1 against the background and the surface (WCAG 2, 1.4.11), and `on_accent` 4.5:1 on it. A brand accent between 3:1 and 4.5:1, such as KmsConsole's teal `#067b77` on `#0e1b1d`, is now kept instead of being replaced by the built-in blue. `Scheme::accessible` replaces a failing link with the built-in one, or with the text colour. The built-in schemes' link is their accent, so the goldens do not change. A product that builds `Scheme` as a struct literal must add `link`.
- `RasterKey` gains variants and `Target` gains `Item` and `Expander`: exhaustive matches on them must add arms. `Targets` entries carry the widget of an item.
- Moved out of the `manyui-rs` workspace (`462624e`) into its own MIT repository, with its history, for KMS and desktop front ends (MUI-053). `manyui-core` and `manyui-gate` are pinned by revision.

### Added

- `instrument_value_text(kind, traits, display)`, `bargraph_texts(traits, labels)` and `kpi_difference_text(traits)`: the texts this renderer writes for an instrument (MUI-056), public, so that a platform layer describing instruments to assistive technology, such as gui-desktop's AccessKit mapping, takes the number formatting from one source (DesktopApp's request). The bar graph and the KPI tile draw through them; the goldens do not change.

  Assisted-by: AI.

- Instruments (MUI-056 stage 3, display only). Each stage-1 kind is drawn natively from its traits in the scheme's colours, never in a colour from the traits:
  - gauges, meters and dials as an arc scale with ticks, a needle and its hub, limits (`lolo`, `lo`, `hi`, `hihi`) as marks across the track and the setpoint as an accent mark;
  - tanks, thermometers and vertical fills as a body filled from the bottom, ranges in a band on the left, limits and markers across it, ticks on the right;
  - horizontal fills and bar graphs as bars, a bar graph with each bar's name and value;
  - LEDs filled when on and a ring when off, round or square; stack lights as one lamp per tier, filled when on, hatched when blinking, an outline when off, with each tier's label (red, amber, green and blue tiers take the scheme's error, warning, accent and focus colours);
  - sevensegment and analog indicators as large digits (56 px at scale 1), the analog one with a bar under them; KPI tiles as the value, then a triangle and the signed difference from `target`. No sparkline is drawn, not even in a KPI tile.
  - Ranges are drawn by role and by shape: `Normal` solid and thin in the accent, `Warning` dashed in the warning colour, `Alarm` solid and thick in the error colour. The value is always written as text too: the host's `display`, else the value with the decimals of `step` (a sevensegment's `decimals`), or at most three, and the unit. The host's text equivalent is written under the instrument, unless, trimmed, it only repeats the value written. The renderer computes no alarm.
  - An instrument this version does not draw, wider than the column, or a stack light with a tier without a label (a tier is never drawn without its name), is drawn as its text equivalent in a box, and listed in `Targets::instrument_fallbacks()` (ID and kind, no text); the frame is never refused for it.
- Accessibility: `Role::Instrument`, named by the instrument's name, its value the value text, described by the host's text equivalent, with no action.
- Golden images of two plant screens (the scales; lamps, bars and digits) at 1024 × 3200, light and dark; no other golden changes.

- Drawing areas (MUI-055, for Sketcher). `Widget::Drawing` is drawn as its name, then a framed area as wide as the column and as high as the tiles' area, holding the strokes as antialiased lines of varying width (from 1 border to 2 spacing units wide, by each point's width factor), each a non-zero fill of discs and joining quadrilaterals, clipped to the inside of the frame. The strokes are copied into the frame's paint operations and dropped with them; the renderer keeps none.
- `Targets::drawings()` and `Targets::drawing_at(x, y)`: each drawing area of the frame (`DrawingArea { id, area, visible }`) and a canvas position in its own coordinates (0 to 1), only in its visible part. A drawing area is no pointer target: `hit` and `log_line` do not change.
- Accessibility: `Role::Drawing` (`Role` is `non_exhaustive`), named by the area's name, described by the host's text equivalent, with no action.
- Golden images of a pen test screen at 800 × 600, light and dark. No other golden changes.

- An accessibility tree per drawn frame (`GraphicalRenderer::accessibility`, `AccessTree`, `AccessNode`, `Role`), toolkit-independent, kept like the pointer targets: built from the public document only (empty after a private draw, unchanged by a refused frame). The window named by the title; the title, the product name, texts, labelled groups, links, progress (with its amount), masked fields (their label and count, never content), choices as list items or buttons, OK and Back; trees of tree items (level, position in the window's total, expanded, selected), tables of rows and cells under column headers (with the sort), and tiles holding their selected tile named with its label and detail. Bounds in canvas pixels, the controller's focus as drawn, and the target through which keys and clicks act on each node.

- Trees, tables and tiles are drawn (MUI-024 to MUI-031, MUI-053), for KMS and the desktop alike, instead of being refused with `DrawError::Unsupported`: measured columns with an ellipsis, dropped columns counted in the header, a drawn sort mark, tree indentation and expanders, window ranges and paths, the focused row ringed or outlined and named whole when cut, and tiles as a treemap in `GraphicalRenderer::tiles_size()` with the selection ringed and named. Whole frames or nothing: text the font cannot draw in a row, header or tile label refuses the frame.
- Keys for trees, tables and tiles through the core's `ListFocus` and `TileFocus`: `RasterKey::Left`, `Right`, `SortNext`, `SortReverse` and `ZoomOut`, Tab between zones, and `RasterOutcome::Intent` with a checked `ItemIntent` (select and need are navigation, every other intent an action). Activation acts only on a focus a frame drew whole and in view, never on one moved by a key or a revision before it is drawn.
- Pointer targets `Target::Item` and `Target::Expander`: a click selects the row or tile drawn under the pointer, a double click activates it, a click on an expander selects its row and toggles it. `Targets::item` names the widget and item a target drew, `Targets::revision` the revision.
- Tile tones `tone_colour`, `TONE_COLOURS`, `NEUTRAL_TONE`, `WARNING_TONE` and `text_on`, kept apart under simulated colour vision deficiencies (A11Y-003, indicative criterion), and checked by a test.
- Opt-in replacement of missing glyphs: `MissingGlyphs` (`Refuse` by default, `Replace`) and `GraphicalRenderer::set_missing_glyphs` / `missing_glyphs`. Replaced, each character the embedded font lacks, with the marks and joiners that follow it, is drawn as one U+FFFD, measured and cut like any text. The default still refuses the whole frame; right-to-left and control characters are still refused, and masked field labels and private draws always refuse. A golden image of a table with CJK names replaced, at 800 × 600 in light.
- Golden images of a tree, a table and tiles at 800 × 600, light and dark.
- The focus helpers of one collection and `text_on` are ported from `manyui-slint` `keys.rs` and `theme.rs` (`gui-slint` `c6f3072`), relicensed under MIT by their sole author Sébastien Celles on 2026-12-24.
- `cargo deny check licenses` refuses copyleft and unknown licences and any dependency on `manyui-slint` (MUI-054).

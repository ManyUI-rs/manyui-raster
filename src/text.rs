//! Bidirectional order, font fallback, shaping, line breaking and the
//! glyph cache (MUI-057, UT-33).
//!
//! Each text the layout hands over is first prepared as one field, as the
//! text renderers prepare it (`manyui_cli::bidi::prepare`): its controls
//! are written as visible escapes (UT-02), and it is wrapped in a
//! bidirectional isolate of its first-strong direction, whatever it leaves
//! open closed at its end (UT-10, UT-11). The layout prepares each field
//! of a composite text, such as a label, the separator and a value, the
//! same way first, so that no field reorders another.
//!
//! Then, for each paragraph:
//! - UAX #9 (`unicode-bidi`) gives each character its level, on a
//!   left-to-right paragraph level: each text drawn is one isolate of its
//!   own direction, else the document's (a composite text's too), so the
//!   paragraph level orders nothing, and the layout places each line at
//!   the start of the document's direction (UT-20);
//! - each grapheme cluster takes a script (`unicode-script`; common
//!   characters take the script of the run around them) and a font, the
//!   first embedded one whose cmap covers the whole cluster, so that a base
//!   and its marks always share one font;
//! - runs of one level, script and font are shaped with `harfrust`, Latin
//!   included, in the document's language when it sets one;
//! - lines are broken between shaped clusters at UAX #14 opportunities,
//!   measured in logical order, then each line is put in visual order
//!   (UAX #9 L2) and the glyphs rasterised and hinted by `swash`.
//!
//! A grapheme cluster no embedded font draws is drawn as one U+FFFD
//! ([`MissingGlyphs::Replace`]) or refuses the frame
//! ([`MissingGlyphs::Refuse`]), as the host chose, with its script and its offset, never the
//! text. A private draw is strict ([`TextEngine::set_strict`]): it refuses
//! controls, right-to-left text, bidirectional formatting characters and
//! missing glyphs, as before MUI-057 (UT-15).
//!
//! The glyph and plan caches never hold text: rendered glyphs are keyed by
//! font, glyph ID and pixel size, and shape plans by font, direction,
//! script and language. The text-area cache ([`TextEngine::area`]) keeps,
//! for the last few text areas drawn, their value and each logical line's
//! wrapped rows, so that an edit reshapes only the lines it changed
//! (MUI-059 TA-54); it is dropped with the engine.

use std::collections::HashMap;
use std::ops::Range;
use std::str::FromStr;
use std::sync::Arc;

use harfrust::{
    BufferFlags, Direction as HbDirection, Language, Script as HbScript, ShapeOptions, ShapePlan,
    ShaperData, Tag, UnicodeBuffer,
};
use manyui_cli::bidi;
use manyui_core::Direction;
use swash::scale::{Render, ScaleContext, Source};
use swash::text::{BidiClass, Properties};
use unicode_bidi::{BidiInfo, Level};
use unicode_linebreak::{linebreaks, BreakOpportunity};
use unicode_script::{Script, UnicodeScript};
use unicode_segmentation::UnicodeSegmentation;
use zeno::Format;

use crate::font::{Face, Family, Fonts, Weight};

/// Why text cannot be drawn. Carries no text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TextIssue {
    /// A grapheme cluster no embedded font has glyphs for, refused: the
    /// Unicode name of its script (`Han`, or `Common` for most emoji) and
    /// the offset of its first character in the text, in scalar values.
    Glyph { script: &'static str, offset: u32 },
    /// Right-to-left text or a bidirectional control, in strict text.
    Bidi,
    /// A control character other than a line feed, in strict text.
    Control,
}

/// What to do with a grapheme cluster no embedded font has glyphs for.
///
/// There is no default: the host chooses when it builds the renderer
/// ([`crate::GraphicalRenderer::new`]), and may change it between draws
/// ([`crate::GraphicalRenderer::set_missing_glyphs`]). `Replace` suits
/// most screens; `Refuse` suits a screen where a replaced character could
/// mislead, such as a destructive confirmation. A masked field's label and
/// a private draw refuse whatever the host chose (UT-14a, UT-15).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MissingGlyphs {
    /// Draw one U+FFFD, the replacement character, for the whole grapheme
    /// cluster (a base and its marks, an emoji ZWJ sequence, a flag),
    /// measured and cut like any text: one visible, distinct placeholder
    /// per cluster, never dropped (MUI-057, UT-14), as in `manyui-tui`.
    /// For most screens.
    Replace,
    /// Refuse the whole frame ([`crate::DrawError::MissingGlyph`], which
    /// names the cluster's script and offset, never the text): the host
    /// draws the screen otherwise, as with `manyui-cells` (UT-14a). For a
    /// screen where a replaced character could mislead, such as a
    /// destructive confirmation, where U+FFFD could make two different
    /// names look alike.
    Refuse,
}

/// The replacement character, which both weights of Noto Sans draw.
pub(crate) const REPLACEMENT: char = '\u{FFFD}';

/// One positioned glyph of a laid-out line, relative to the line's start
/// and baseline (y up), and the family of its font.
#[derive(Clone, Copy, Debug)]
pub(crate) struct PlacedGlyph {
    pub family: Family,
    pub id: u16,
    pub x: f32,
    pub y: f32,
}

/// One line of text, ready to paint, its glyphs left to right.
#[derive(Clone, Debug)]
pub(crate) struct Line {
    pub glyphs: Vec<PlacedGlyph>,
    /// Width of the inked part, trailing spaces excluded.
    pub width: f32,
}

/// A rendered glyph coverage mask, in pixels, relative to the pen
/// position on the baseline.
pub(crate) struct GlyphMask {
    pub left: i32,
    pub top: i32,
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct GlyphKey {
    face: Face,
    id: u16,
    size: u16,
}

/// What a shape plan depends on: never text.
#[derive(Clone, PartialEq, Eq, Hash)]
struct PlanKey {
    face: Face,
    rtl: bool,
    script: [u8; 4],
    language: Option<String>,
}

/// A shaped cluster: what the shaper keeps together (a grapheme cluster,
/// or several joined by a ligature), the unit of line breaking.
struct Group {
    /// Bytes of the paragraph it draws.
    bytes: Range<usize>,
    level: Level,
    /// Its glyphs in `Shaped::glyphs`, in visual order, x from the
    /// group's left edge.
    glyphs: Range<usize>,
    advance: f32,
    space: bool,
}

/// A paragraph shaped: its groups in logical order.
struct Shaped {
    groups: Vec<Group>,
    glyphs: Vec<PlacedGlyph>,
}

/// A text entry's value laid out on one line, unbroken (MUI-048).
#[derive(Clone, Debug)]
pub(crate) struct Run {
    /// The glyphs; `width` is the pen's advance, trailing spaces included.
    pub line: Line,
    /// Each caret position of the value (`manyui_core::entry_boundaries`),
    /// in order, and the pen's x there from the run's start: in a
    /// right-to-left run the start is on the right. At a boundary between
    /// runs of different directions the caret stands on the side of the
    /// character before it (UT-35).
    pub carets: Vec<(u32, f32)>,
    /// The value's own direction is right to left: its first strong
    /// character, else the screen's base direction (UT-05).
    pub rtl: bool,
}

/// A field prepared for one line ([`TextEngine::prepare`]): what is
/// drawn, where each caret position starts in it, the caret positions,
/// and the field's own direction.
struct Prepared {
    shown: String,
    starts: Vec<usize>,
    boundaries: Vec<u32>,
    direction: Direction,
}

/// One row of a text area's logical line, wrapped at its box's width
/// (MUI-059 TA-52): its glyphs from 0 in visual order, the scalar values
/// of the line it draws (`start..end`), and each caret stop on it with the
/// pen's x there from the row's left. A row that wraps has no stop at its
/// end, which is the next row's start; the last row of a line has one.
#[derive(Clone, Debug)]
pub(crate) struct Row {
    pub line: Line,
    pub start: u32,
    pub end: u32,
    pub carets: Vec<(u32, f32)>,
}

/// A text area's logical line, wrapped (MUI-059): its rows, its own
/// direction, the first strong character's of the whole line, else the
/// screen's (one for every row, so that a row that wraps keeps the
/// line's order), and its length in scalar values.
#[derive(Clone, Debug)]
pub(crate) struct Wrapped {
    pub rows: Vec<Row>,
    pub rtl: bool,
    pub chars: u32,
}

/// A text area's value as wrapped for one frame (MUI-059): each logical
/// line, with the scalar value it starts at in the value.
#[derive(Clone, Debug, Default)]
pub(crate) struct AreaText {
    pub lines: Vec<(u32, Arc<Wrapped>)>,
}

/// What a text area's rows depend on besides its value.
#[derive(Clone, Debug, PartialEq)]
struct AreaKey {
    weight: Weight,
    size: u16,
    literal: bool,
    /// The box's room, in pixels, as `f32` bits.
    width: u32,
    base: Direction,
    language: Option<String>,
    missing: MissingGlyphs,
    strict: bool,
}

/// A text area's value and rows as last laid out, by widget ID (MUI-059
/// TA-54): only the lines that changed since are shaped again.
struct AreaEntry {
    id: String,
    key: AreaKey,
    value: Arc<str>,
    /// Each logical line's length in bytes and its rows.
    lines: Vec<(usize, Arc<Wrapped>)>,
    used: u64,
}

/// The most text areas whose rows are kept.
const AREA_CACHE: usize = 8;

/// Vertical metrics of one size, in whole pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct LineMetrics {
    pub ascent: i32,
    pub height: i32,
}

/// One embedded font, ready for harfrust.
struct Shaping {
    font: harfrust::FontRef<'static>,
    data: ShaperData,
    units_per_em: f32,
}

/// Every face, in the order of [`Face::index`].
const FACES: [Face; 6] = [
    Face {
        family: Family::Latin,
        weight: Weight::Regular,
    },
    Face {
        family: Family::Latin,
        weight: Weight::Bold,
    },
    Face {
        family: Family::Arabic,
        weight: Weight::Regular,
    },
    Face {
        family: Family::Arabic,
        weight: Weight::Bold,
    },
    Face {
        family: Family::Hebrew,
        weight: Weight::Regular,
    },
    Face {
        family: Family::Hebrew,
        weight: Weight::Bold,
    },
];

pub(crate) struct TextEngine {
    fonts: Fonts,
    shaping: Vec<Option<Shaping>>,
    plans: HashMap<PlanKey, ShapePlan>,
    buffer: Option<UnicodeBuffer>,
    scaler: ScaleContext,
    cache: HashMap<GlyphKey, GlyphMask>,
    missing: MissingGlyphs,
    /// The screen's base direction: a field's without a strong character.
    base: Direction,
    /// The document's language, for the shaper.
    language: Option<(String, Language)>,
    /// A private draw: text as before MUI-057 (UT-15).
    strict: bool,
    /// The text areas' rows as last laid out (MUI-059 TA-54).
    areas: Vec<AreaEntry>,
    /// The count of text areas laid out, which orders `areas` by use.
    area_uses: u64,
}

/// Check strict text, as before MUI-057: a control character, right-to-
/// left text, a bidirectional formatting character, or a character Noto
/// Sans has no glyph for refuses it.
pub(crate) fn check(fonts: &Fonts, weight: Weight, text: &str) -> Result<(), TextIssue> {
    let charmap = fonts.get(weight).charmap();
    for (offset, c) in text.chars().enumerate() {
        if c == '\n' || c == '\u{AD}' {
            continue;
        }
        if c.is_control() {
            return Err(TextIssue::Control);
        }
        if matches!(
            Properties::from(c).bidi_class(),
            BidiClass::R
                | BidiClass::AL
                | BidiClass::AN
                | BidiClass::RLE
                | BidiClass::RLO
                | BidiClass::RLI
                | BidiClass::LRE
                | BidiClass::LRO
                | BidiClass::LRI
                | BidiClass::FSI
                | BidiClass::PDF
                | BidiClass::PDI
        ) || matches!(c, '\u{200E}' | '\u{200F}' | '\u{061C}')
        {
            return Err(TextIssue::Bidi);
        }
        if charmap.map(c) == 0 {
            return Err(TextIssue::Glyph {
                script: c.script().full_name(),
                offset: offset as u32,
            });
        }
    }
    Ok(())
}

/// The script of a grapheme cluster: that of its first character of a
/// real script, or `None` when all are common or inherited (spaces,
/// digits, punctuation, most emoji).
fn cluster_script(cluster: &str) -> Option<Script> {
    cluster
        .chars()
        .map(|c| c.script())
        .find(|script| !matches!(script, Script::Common | Script::Inherited | Script::Unknown))
}

/// The Unicode name of a cluster's script, for a refusal.
fn script_name(cluster: &str) -> &'static str {
    cluster_script(cluster)
        .or_else(|| cluster.chars().next().map(|c| c.script()))
        .map_or("Unknown", |script| script.full_name())
}

/// The family a cluster of `script` prefers.
fn preferred(script: Script) -> Family {
    match script {
        Script::Arabic => Family::Arabic,
        Script::Hebrew => Family::Hebrew,
        _ => Family::Latin,
    }
}

/// Whether a cluster is drawn with no glyph at all: bidirectional
/// formatting characters (applied, never drawn) and the soft hyphen.
fn invisible(cluster: &str) -> bool {
    cluster
        .chars()
        .all(|c| manyui_core::is_bidi_control(c) || c == '\u{AD}')
}

/// Whether a cluster is written as an escape when its field is prepared,
/// so that no font is needed for it.
fn escaped(cluster: &str) -> bool {
    cluster.chars().any(manyui_core::is_escaped_control)
}

/// The indices of `levels` in visual order (UAX #9 L2): from the highest
/// level to the lowest odd one, every run at that level or above is
/// reversed.
fn visual_order(levels: &[Level]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..levels.len()).collect();
    let highest = levels.iter().map(|level| level.number()).max().unwrap_or(0);
    let lowest_odd = levels
        .iter()
        .map(|level| level.number())
        .filter(|level| level % 2 == 1)
        .min();
    let Some(lowest_odd) = lowest_odd else {
        return order;
    };
    for level in (lowest_odd..=highest).rev() {
        let mut at = 0;
        while at < order.len() {
            if levels[order[at]].number() < level {
                at += 1;
                continue;
            }
            let start = at;
            while at < order.len() && levels[order[at]].number() >= level {
                at += 1;
            }
            order[start..at].reverse();
        }
    }
    order
}

/// At most the last few characters before `at`, or the first few from
/// `at`: the context of a run cut from its paragraph, for joining.
fn context(text: &str, range: Range<usize>, before: bool) -> &str {
    const CHARS: usize = 5;
    if before {
        let head = &text[..range.start];
        let from = head
            .char_indices()
            .rev()
            .nth(CHARS - 1)
            .map_or(0, |(at, _)| at);
        &head[from..]
    } else {
        let tail = &text[range.end..];
        let to = tail
            .char_indices()
            .nth(CHARS)
            .map_or(tail.len(), |(at, _)| at);
        &tail[..to]
    }
}

const LRI: char = '\u{2066}';
const RLI: char = '\u{2067}';
const FSI: char = '\u{2068}';
const PDI: char = '\u{2069}';

/// A grapheme cluster of a paragraph, before shaping.
struct Piece {
    bytes: Range<usize>,
    level: Level,
    script: Option<Script>,
    /// `None`: no embedded font draws it.
    face: Option<Face>,
}

/// One glyph as the shaper gives it: cluster (a byte offset in the run),
/// glyph ID, advance and offsets, in pixels.
type Shaped1 = (u32, u16, f32, f32, f32);

impl TextEngine {
    pub fn new(fonts: Fonts) -> Self {
        let shaping = FACES
            .iter()
            .map(|face| {
                let font = harfrust::FontRef::new(face.data()).ok()?;
                let data = ShaperData::new(&font);
                let units_per_em = f32::from(fonts.face(*face).metrics(&[]).units_per_em);
                Some(Shaping {
                    font,
                    data,
                    units_per_em,
                })
            })
            .collect();
        Self {
            fonts,
            shaping,
            plans: HashMap::new(),
            buffer: None,
            scaler: ScaleContext::new(),
            cache: HashMap::new(),
            // The engine alone, as the layout tests use it, replaces; the
            // renderer sets the host's choice as it builds it.
            missing: MissingGlyphs::Replace,
            base: Direction::Ltr,
            language: None,
            strict: false,
            areas: Vec::new(),
            area_uses: 0,
        }
    }

    /// What lines do with missing glyphs from now on; returns what they
    /// did until now.
    pub fn set_missing(&mut self, missing: MissingGlyphs) -> MissingGlyphs {
        std::mem::replace(&mut self.missing, missing)
    }

    pub fn missing(&self) -> MissingGlyphs {
        self.missing
    }

    /// The screen's base direction, for fields without a strong character
    /// (UT-05).
    pub fn set_base(&mut self, base: Direction) {
        self.base = base;
    }

    /// The document's language (a BCP 47 tag, UT-04), given to the
    /// shaper; `None`, or a tag the shaper does not read, for none.
    pub fn set_language(&mut self, tag: Option<&str>) {
        self.language = tag.and_then(|tag| {
            let language = Language::from_str(tag).ok()?;
            Some((tag.to_ascii_lowercase(), language))
        });
    }

    /// Strict text from now on, for a private draw (UT-15); returns what
    /// it was until now.
    #[cfg(any(test, feature = "private"))]
    pub fn set_strict(&mut self, strict: bool) -> bool {
        std::mem::replace(&mut self.strict, strict)
    }

    /// Noto Sans in `weight`, for laying out private text without the
    /// shaper.
    #[cfg(feature = "private")]
    pub fn font(&self, weight: Weight) -> swash::FontRef<'static> {
        self.fonts.get(weight)
    }

    /// What the glyph cache holds: weight, size and glyph ID, sorted.
    #[cfg(all(test, feature = "private"))]
    pub fn cached(&self) -> Vec<(bool, u16, u16)> {
        let mut keys: Vec<(bool, u16, u16)> = self
            .cache
            .keys()
            .map(|key| (key.face.weight == Weight::Bold, key.size, key.id))
            .collect();
        keys.sort_unstable();
        keys
    }

    /// Vertical metrics, from Noto Sans: the fallback fonts draw in its
    /// lines.
    pub fn metrics(&self, weight: Weight, size: u16) -> LineMetrics {
        let metrics = self.fonts.get(weight).metrics(&[]).scale(f32::from(size));
        let ascent = metrics.ascent.ceil() as i32;
        let descent = metrics.descent.abs().ceil() as i32;
        let leading = metrics.leading.max(0.0).round() as i32;
        LineMetrics {
            ascent,
            height: ascent + descent + leading,
        }
    }

    /// The face that draws `cluster`, among those the shaper reads.
    fn covering(&self, cluster: &str, weight: Weight, prefer: Option<Family>) -> Option<Face> {
        self.fonts
            .covering(cluster, weight, prefer)
            .filter(|face| self.shaping[face.index()].is_some())
    }

    /// One field of host text, while the renderer refuses missing glyphs:
    /// its first grapheme cluster no embedded font draws, in either
    /// weight, refuses it, with its script and its offset in the field, in
    /// scalar values. Controls, which are drawn as escapes, and
    /// bidirectional formatting characters, which are applied, need no
    /// glyph.
    pub fn check_field(&self, text: &str) -> Result<(), TextIssue> {
        if self.missing == MissingGlyphs::Replace {
            return Ok(());
        }
        let mut offset = 0u32;
        for cluster in text.graphemes(true) {
            let drawn = !invisible(cluster) && !escaped(cluster);
            let covered = |weight| self.covering(cluster, weight, None).is_some();
            if drawn && !(covered(Weight::Regular) && covered(Weight::Bold)) {
                return Err(TextIssue::Glyph {
                    script: script_name(cluster),
                    offset,
                });
            }
            offset += cluster.chars().count() as u32;
        }
        Ok(())
    }

    /// Lay `text` out in lines no wider than `max_width` pixels, breaking
    /// at UAX #14 opportunities and at line feeds; a word wider than a
    /// line is broken between shaped clusters. Empty text gives one empty
    /// line. `text` is prepared as one field first (see the module).
    pub fn lines(
        &mut self,
        weight: Weight,
        size: u16,
        text: &str,
        max_width: f32,
    ) -> Result<Vec<Line>, TextIssue> {
        if self.strict {
            check(&self.fonts, weight, text)?;
        } else {
            self.check_field(text)?;
        }
        let field = bidi::Field {
            base: self.base,
            literal: false,
            breaks: true,
            // No console placeholders or escapes: the raster renderer has
            // its own `MissingGlyphs`.
            ..bidi::Field::default()
        };
        let prepared = bidi::prepare(text, field);
        let mut lines = Vec::new();
        for paragraph in prepared.split('\n') {
            let shaped = self.shape_paragraph(weight, size, paragraph);
            break_lines(paragraph, &shaped, max_width, &mut lines);
        }
        Ok(lines)
    }

    /// The width of `text` on one line, unbroken.
    pub fn width(&mut self, weight: Weight, size: u16, text: &str) -> Result<f32, TextIssue> {
        let lines = self.lines(weight, size, &text.replace('\n', " "), f32::INFINITY)?;
        Ok(lines.iter().map(|line| line.width).fold(0.0, f32::max))
    }

    /// Lay a text entry's value out on one line, unbroken, with the pen's
    /// position at each of its caret positions (MUI-048). The value is one
    /// field: its controls escaped, its formatting characters applied
    /// (escaped too when `literal`, UT-13), in an isolate of its
    /// first-strong direction. A grapheme cluster no font draws is one
    /// U+FFFD, or refuses the value with its offset; the caret positions
    /// stay those of the value.
    pub fn run(
        &mut self,
        weight: Weight,
        size: u16,
        text: &str,
        literal: bool,
    ) -> Result<Run, TextIssue> {
        if self.strict {
            check(&self.fonts, weight, text)?;
        } else {
            self.check_field(text)?;
        }
        let Prepared {
            shown,
            starts,
            boundaries,
            direction,
        } = self.prepare(text, literal);
        let shaped = self.shape_paragraph(weight, size, &shown);
        let groups = &shaped.groups;
        let levels: Vec<Level> = groups.iter().map(|group| group.level).collect();
        let mut lefts = vec![0.0f32; groups.len()];
        let mut glyphs = Vec::with_capacity(shaped.glyphs.len());
        let mut pen = 0.0f32;
        for index in visual_order(&levels) {
            let group = &groups[index];
            lefts[index] = pen;
            glyphs.extend(
                shaped.glyphs[group.glyphs.clone()]
                    .iter()
                    .map(|glyph| PlacedGlyph {
                        x: pen + glyph.x,
                        ..*glyph
                    }),
            );
            pen += group.advance;
        }
        // The x of a share of group `index` from its logical start: from
        // the left in a left-to-right group, from the right otherwise.
        let edge = |index: usize, share: f32| -> f32 {
            let group = &groups[index];
            let along = group.advance * share;
            if group.level.is_rtl() {
                lefts[index] + group.advance - along
            } else {
                lefts[index] + along
            }
        };
        // A caret stands after the character before it: in the group
        // holding it, or before the first group when nothing is drawn
        // before it.
        let caret = |at: usize| -> f32 {
            match groups.iter().rposition(|group| group.bytes.start < at) {
                Some(index) => {
                    let group = &groups[index];
                    let done = at.min(group.bytes.end) - group.bytes.start;
                    edge(index, done as f32 / group.bytes.len().max(1) as f32)
                }
                None if groups.is_empty() => 0.0,
                None => edge(0, 0.0),
            }
        };
        let carets = boundaries
            .iter()
            .zip(&starts)
            .map(|(position, start)| (*position, caret(*start)))
            .collect();
        Ok(Run {
            line: Line { glyphs, width: pen },
            carets,
            rtl: direction == Direction::Rtl,
        })
    }

    /// A text area's value wrapped in rows no wider than `max_width`
    /// pixels (MUI-059 TA-52, TA-54), each logical line a field of its
    /// own as [`Self::wrap`] lays it out. The rows of the area `id` as last
    /// laid out are kept: the lines before the first byte that changed and
    /// after the last one, found by common prefix and suffix in O(n), are
    /// taken again, and only the lines between are shaped. A cluster no
    /// font draws refuses the value with its offset in the value.
    pub fn area(
        &mut self,
        id: &str,
        (weight, size): (Weight, u16),
        value: &Arc<str>,
        literal: bool,
        max_width: f32,
    ) -> Result<AreaText, TextIssue> {
        let key = AreaKey {
            weight,
            size,
            literal,
            width: max_width.to_bits(),
            base: self.base,
            language: self.language.as_ref().map(|(tag, _)| tag.clone()),
            missing: self.missing,
            strict: self.strict,
        };
        self.area_uses += 1;
        let kept = self
            .areas
            .iter()
            .position(|entry| entry.id == id && entry.key == key);
        let old = kept.map(|at| self.areas.swap_remove(at));
        let lines = match &old {
            Some(old) if Arc::ptr_eq(&old.value, value) || *old.value == **value => {
                old.lines.clone()
            }
            _ => self.area_lines(old.as_ref(), (weight, size), value, literal, max_width)?,
        };
        let mut text = AreaText {
            lines: Vec::with_capacity(lines.len()),
        };
        let mut start = 0u32;
        for (_, wrapped) in &lines {
            text.lines.push((start, Arc::clone(wrapped)));
            start = start.saturating_add(wrapped.chars + 1);
        }
        if self.areas.len() >= AREA_CACHE {
            if let Some(oldest) = (0..self.areas.len()).min_by_key(|&at| self.areas[at].used) {
                self.areas.swap_remove(oldest);
            }
        }
        self.areas.push(AreaEntry {
            id: id.to_owned(),
            key,
            value: Arc::clone(value),
            lines,
            used: self.area_uses,
        });
        Ok(text)
    }

    /// The logical lines of `value` wrapped, those `old` holds unchanged
    /// taken from it (TA-54).
    fn area_lines(
        &mut self,
        old: Option<&AreaEntry>,
        (weight, size): (Weight, u16),
        value: &str,
        literal: bool,
        max_width: f32,
    ) -> Result<Vec<(usize, Arc<Wrapped>)>, TextIssue> {
        let new: Vec<&str> = value.split('\n').collect();
        // The lines of `old` that are the same in `value`: those before
        // the common prefix's end, with their line feed, and those after
        // the common suffix's start, with the line feed before them.
        let (mut before, mut after) = (0usize, 0usize);
        if let Some(old) = old {
            let (a, b) = (old.value.as_bytes(), value.as_bytes());
            let prefix = a.iter().zip(b).take_while(|(x, y)| x == y).count();
            let room = a.len().min(b.len()) - prefix;
            let suffix = a
                .iter()
                .rev()
                .zip(b.iter().rev())
                .take(room)
                .take_while(|(x, y)| x == y)
                .count();
            let mut at = 0usize;
            for (bytes, _) in &old.lines {
                if at + bytes < prefix {
                    before += 1;
                } else {
                    break;
                }
                at += bytes + 1;
            }
            let mut end = a.len();
            for (index, (bytes, _)) in old.lines.iter().enumerate().rev() {
                let start = end - bytes;
                if index > 0 && start > a.len() - suffix {
                    after += 1;
                } else {
                    break;
                }
                end = start - 1;
            }
            let fewest = old.lines.len().min(new.len());
            before = before.min(fewest);
            after = after.min(fewest - before);
        }
        let mut lines = Vec::with_capacity(new.len());
        let mut start = 0u32;
        for (index, line) in new.iter().enumerate() {
            let reused = old.and_then(|old| {
                if index < before {
                    old.lines.get(index)
                } else if index >= new.len() - after {
                    old.lines.get(index + old.lines.len() - new.len())
                } else {
                    None
                }
            });
            let wrapped = match reused {
                Some((_, wrapped)) => Arc::clone(wrapped),
                None => {
                    let wrapped =
                        self.wrap(weight, size, line, literal, max_width)
                            .map_err(|issue| match issue {
                                TextIssue::Glyph { script, offset } => TextIssue::Glyph {
                                    script,
                                    offset: start.saturating_add(offset),
                                },
                                other => other,
                            })?;
                    Arc::new(wrapped)
                }
            };
            start = start.saturating_add(wrapped.chars + 1);
            lines.push((line.len(), wrapped));
        }
        Ok(lines)
    }

    /// One logical line of a text area, without line feeds, wrapped in
    /// rows no wider than `max_width` pixels (MUI-059 TA-52): prepared and
    /// shaped whole as one field, as a text entry's value is, so that every
    /// row keeps the line's direction (UT-05), then broken between grapheme
    /// clusters at UAX #14 opportunities, else between clusters, never
    /// inside one nor inside a ligature; a cluster wider than a row stands
    /// alone on its own. Spaces where a line wraps end the row before it,
    /// undrawn, so that each has a caret stop.
    pub fn wrap(
        &mut self,
        weight: Weight,
        size: u16,
        text: &str,
        literal: bool,
        max_width: f32,
    ) -> Result<Wrapped, TextIssue> {
        if self.strict {
            check(&self.fonts, weight, text)?;
        } else {
            self.check_field(text)?;
        }
        let Prepared {
            shown,
            starts,
            boundaries,
            direction,
        } = self.prepare(text, literal);
        let rtl = direction == Direction::Rtl;
        let chars = boundaries.last().copied().unwrap_or(0);
        let shaped = self.shape_paragraph(weight, size, &shown);
        let groups = &shaped.groups;
        let n = groups.len();
        let clusters = boundaries.len().saturating_sub(1);
        // The first group of each cluster, `n` past the last.
        let mut first = Vec::with_capacity(clusters + 1);
        let mut g = 0;
        for &start in &starts[..clusters] {
            while g < n && groups[g].bytes.start < start {
                g += 1;
            }
            first.push(g);
        }
        first.push(n);
        let advance: Vec<f32> = (0..clusters)
            .map(|k| {
                groups[first[k]..first[k + 1].max(first[k])]
                    .iter()
                    .map(|group| group.advance)
                    .sum()
            })
            .collect();
        let space: Vec<bool> = (0..clusters)
            .map(|k| {
                let own = &groups[first[k]..first[k + 1].max(first[k])];
                !own.is_empty() && own.iter().all(|group| group.space)
            })
            .collect();
        // A row may start at cluster `k` unless a group (a ligature) runs
        // across it.
        let inside = |k: usize| first[k] > 0 && groups[first[k] - 1].bytes.end > starts[k];
        let bytes: Vec<usize> = text
            .char_indices()
            .map(|(index, _)| index)
            .chain(std::iter::once(text.len()))
            .collect();
        let opportunities: Vec<usize> = linebreaks(text)
            .filter(|(_, opportunity)| matches!(opportunity, BreakOpportunity::Allowed))
            .map(|(at, _)| at)
            .collect();
        let allowed = |k: usize| {
            let at = bytes
                .get(boundaries[k] as usize)
                .copied()
                .unwrap_or(text.len());
            opportunities.binary_search(&at).is_ok() && !inside(k)
        };
        let mut xs = Vec::with_capacity(clusters + 1);
        let mut x = 0.0f32;
        for width in &advance {
            xs.push(x);
            x += width;
        }
        xs.push(x);
        let mut lefts = vec![0.0f32; n];
        let mut rows = Vec::new();
        let mut start = 0usize;
        loop {
            let mut end = start;
            let mut last_break = None;
            let mut ink_end = xs[start];
            while end < clusters {
                if end > start && allowed(end) {
                    last_break = Some(end);
                }
                let next_ink = if space[end] {
                    ink_end
                } else {
                    xs[end] + advance[end]
                };
                if end > start && next_ink - xs[start] > max_width {
                    break;
                }
                ink_end = next_ink;
                end += 1;
            }
            let cut = if end == clusters {
                clusters
            } else {
                last_break
                    .or_else(|| (start + 1..=end).rev().find(|&k| !inside(k)))
                    .or_else(|| (end + 1..clusters).find(|&k| !inside(k)))
                    .unwrap_or(clusters)
            };
            let (from, to) = (first[start], first[cut].max(first[start]));
            let row = &groups[from..to];
            // Trailing spaces are not drawn: their stops follow the line's
            // end in its direction.
            let ink = row
                .iter()
                .rposition(|group| !group.space)
                .map_or(from, |index| from + index + 1);
            let levels: Vec<Level> = groups[from..ink].iter().map(|group| group.level).collect();
            let mut pen = 0.0f32;
            for index in visual_order(&levels) {
                lefts[from + index] = pen;
                pen += groups[from + index].advance;
            }
            let mut beyond = 0.0f32;
            for index in ink..to {
                let width = groups[index].advance;
                lefts[index] = if rtl { -beyond - width } else { pen + beyond };
                beyond += width;
            }
            let edge = |index: usize, share: f32| -> f32 {
                let group = &groups[index];
                let along = group.advance * share;
                if group.level.is_rtl() {
                    lefts[index] + group.advance - along
                } else {
                    lefts[index] + along
                }
            };
            let caret = |at: usize| -> f32 {
                match row.iter().rposition(|group| group.bytes.start < at) {
                    Some(offset) => {
                        let index = from + offset;
                        let group = &groups[index];
                        let done = at.min(group.bytes.end) - group.bytes.start;
                        edge(index, done as f32 / group.bytes.len().max(1) as f32)
                    }
                    None if row.is_empty() => {
                        if rtl {
                            0.0
                        } else {
                            pen
                        }
                    }
                    None => edge(from, 0.0),
                }
            };
            let last = cut == clusters;
            let stops = if last { cut + 1 } else { cut };
            let carets = (start..stops)
                .map(|k| (boundaries[k], caret(starts[k])))
                .collect();
            rows.push(Row {
                line: line(&groups[from..to], &shaped.glyphs),
                start: boundaries[start],
                end: boundaries[cut],
                carets,
            });
            if last {
                break;
            }
            start = cut;
        }
        Ok(Wrapped { rows, rtl, chars })
    }

    /// A text entry's value or a text area's logical line as one field
    /// drawn on one line (MUI-048, MUI-059): its controls escaped, its
    /// formatting characters applied (escaped too when `literal`, UT-13),
    /// in an isolate of its first-strong direction, else the screen's;
    /// with where each caret position starts in what is drawn.
    fn prepare(&self, text: &str, literal: bool) -> Prepared {
        let boundaries = manyui_core::entry_boundaries(text);
        let bytes: Vec<usize> = text
            .char_indices()
            .map(|(index, _)| index)
            .chain(std::iter::once(text.len()))
            .collect();
        let field = bidi::Field {
            base: self.base,
            literal,
            breaks: false,
            // No console placeholders or escapes: the raster renderer has
            // its own `MissingGlyphs`.
            ..bidi::Field::default()
        };
        // The value as drawn, and where each caret position starts in it.
        let mut shown = String::with_capacity(text.len() + 8);
        let direction = bidi::field_direction(text, field);
        shown.push(match direction {
            Direction::Ltr => LRI,
            Direction::Rtl => RLI,
        });
        let mut open = 0usize;
        let mut starts = Vec::with_capacity(boundaries.len());
        for pair in boundaries.windows(2) {
            starts.push(shown.len());
            let from = bytes.get(pair[0] as usize).copied().unwrap_or(text.len());
            let to = bytes.get(pair[1] as usize).copied().unwrap_or(text.len());
            for c in text[from..to].chars() {
                let shown_escaped = if literal {
                    c == '<' || manyui_core::is_escaped_in_untrusted(c)
                } else {
                    manyui_core::is_escaped_control(c)
                };
                if shown_escaped {
                    let mut one = [0; 4];
                    shown.push(LRI);
                    shown.push_str(&manyui_core::escape_untrusted(c.encode_utf8(&mut one)));
                    shown.push(PDI);
                    continue;
                }
                match c {
                    LRI | RLI | FSI => {
                        open += 1;
                        shown.push(c);
                    }
                    // A PDI that closes nothing of the value would close
                    // the value's own isolate: dropped.
                    PDI if open == 0 => {}
                    PDI => {
                        open -= 1;
                        shown.push(c);
                    }
                    c => shown.push(c),
                }
            }
        }
        starts.push(shown.len());
        for _ in 0..=open {
            shown.push(PDI);
        }
        Prepared {
            shown,
            starts,
            boundaries,
            direction,
        }
    }

    /// One paragraph, without line feeds, shaped: levels, scripts, fonts,
    /// then runs shaped with harfrust; its groups in logical order. A
    /// cluster no font draws is one U+FFFD in Noto Sans.
    fn shape_paragraph(&mut self, weight: Weight, size: u16, text: &str) -> Shaped {
        let levels = paragraph_levels(text);
        let mut pieces: Vec<Piece> = text
            .grapheme_indices(true)
            .filter(|(_, cluster)| !invisible(cluster))
            .map(|(at, cluster)| Piece {
                bytes: at..at + cluster.len(),
                level: levels.get(at).copied().unwrap_or_else(Level::ltr),
                script: cluster_script(cluster),
                face: None,
            })
            .collect();
        // Common clusters take the script of the run they are in.
        let mut last = None;
        for piece in &mut pieces {
            match piece.script {
                Some(script) => last = Some(script),
                None => piece.script = last,
            }
        }
        let first = pieces.iter().find_map(|piece| piece.script);
        for piece in pieces.iter_mut().take_while(|piece| piece.script.is_none()) {
            piece.script = first;
        }
        let mut previous: Option<Family> = None;
        for piece in &mut pieces {
            let cluster = &text[piece.bytes.clone()];
            let prefer = match cluster_script(cluster) {
                Some(script) => Some(preferred(script)),
                None => previous.or(piece.script.map(preferred)),
            };
            piece.face = self.covering(cluster, weight, prefer);
            if let Some(face) = piece.face {
                previous = Some(face.family);
            }
        }
        let mut shaped = Shaped {
            groups: Vec::new(),
            glyphs: Vec::new(),
        };
        let mut index = 0;
        while index < pieces.len() {
            let piece = &pieces[index];
            let mut end = index + 1;
            if piece.face.is_some() {
                while end < pieces.len()
                    && pieces[end].face == piece.face
                    && pieces[end].level == piece.level
                    && pieces[end].script == piece.script
                    && pieces[end].bytes.start == pieces[end - 1].bytes.end
                {
                    end += 1;
                }
            }
            let range = piece.bytes.start..pieces[end - 1].bytes.end;
            let rtl = piece.level.is_rtl();
            match piece.face {
                Some(face) => {
                    let mut flags = BufferFlags::empty();
                    if range.start == 0 {
                        flags |= BufferFlags::BEGINNING_OF_TEXT;
                    }
                    if range.end == text.len() {
                        flags |= BufferFlags::END_OF_TEXT;
                    }
                    let script = piece
                        .script
                        .and_then(|script| script.short_name().as_bytes().try_into().ok())
                        .unwrap_or(*b"Zyyy");
                    let glyphs = self.shape(
                        face,
                        size,
                        &text[range.clone()],
                        (
                            context(text, range.clone(), true),
                            context(text, range.clone(), false),
                        ),
                        flags,
                        rtl,
                        script,
                    );
                    push_groups(&mut shaped, text, range, piece.level, face.family, glyphs);
                }
                None => {
                    let face = Face::latin(weight);
                    let mut one = [0; 4];
                    let replacement = REPLACEMENT.encode_utf8(&mut one);
                    let glyphs = self.shape(
                        face,
                        size,
                        replacement,
                        ("", ""),
                        BufferFlags::empty(),
                        rtl,
                        *b"Zyyy",
                    );
                    // The whole cluster is the one replacement.
                    push_replacement(&mut shaped, range, piece.level, glyphs);
                }
            }
            index = end;
        }
        shaped.groups.sort_by_key(|group| group.bytes.start);
        shaped
    }

    /// One run shaped with harfrust in `face` at `size` pixels: its
    /// glyphs in visual order.
    #[allow(clippy::too_many_arguments)]
    fn shape(
        &mut self,
        face: Face,
        size: u16,
        run: &str,
        (before, after): (&str, &str),
        flags: BufferFlags,
        rtl: bool,
        script: [u8; 4],
    ) -> Vec<Shaped1> {
        let Some(shaping) = self.shaping[face.index()].as_ref() else {
            return Vec::new();
        };
        let direction = if rtl {
            HbDirection::RightToLeft
        } else {
            HbDirection::LeftToRight
        };
        let hb_script =
            HbScript::from_iso15924_tag(Tag::new(&script)).unwrap_or(harfrust::script::COMMON);
        let mut buffer = self.buffer.take().unwrap_or_default();
        buffer.push_str(run);
        buffer.set_pre_context(before);
        buffer.set_post_context(after);
        buffer.set_direction(direction);
        buffer.set_script(hb_script);
        let language = self.language.as_ref().map(|(_, language)| language.clone());
        if let Some(language) = &language {
            buffer.set_language(language.clone());
        }
        buffer.set_flags(flags);
        let shaper = shaping.data.shaper(&shaping.font).build();
        let key = PlanKey {
            face,
            rtl,
            script,
            language: self.language.as_ref().map(|(tag, _)| tag.clone()),
        };
        let plan = self.plans.entry(key).or_insert_with(|| {
            ShapePlan::new(&shaper, direction, Some(hb_script), language.as_ref(), &[])
        });
        let glyphs = shaper.shape(buffer, ShapeOptions::new().plan(Some(plan)));
        let scale = f32::from(size) / shaping.units_per_em;
        let shaped = glyphs
            .glyph_infos()
            .iter()
            .zip(glyphs.glyph_positions())
            .map(|(info, position)| {
                (
                    info.cluster,
                    u16::try_from(info.glyph_id).unwrap_or(0),
                    position.x_advance as f32 * scale,
                    position.x_offset as f32 * scale,
                    position.y_offset as f32 * scale,
                )
            })
            .collect();
        self.buffer = Some(glyphs.clear());
        shaped
    }

    /// `text` shaped alone in `face`, in font units, as `hb-shape` prints
    /// it: glyph ID, cluster, x advance, x offset and y offset, in visual
    /// order. `lang` empty keeps the engine's language.
    #[cfg(test)]
    pub fn shape_units(
        &mut self,
        face: Face,
        text: &str,
        rtl: bool,
        script: &str,
        lang: &str,
    ) -> Vec<[i32; 5]> {
        if !lang.is_empty() {
            self.set_language(Some(lang));
        }
        let units = self.shaping[face.index()]
            .as_ref()
            .map_or(1000, |shaping| shaping.units_per_em as u16);
        let script: [u8; 4] = script.as_bytes().try_into().unwrap_or(*b"Zyyy");
        let flags = BufferFlags::BEGINNING_OF_TEXT | BufferFlags::END_OF_TEXT;
        self.shape(face, units, text, ("", ""), flags, rtl, script)
            .into_iter()
            .map(|(cluster, id, advance, dx, dy)| {
                [
                    i32::from(id),
                    cluster as i32,
                    advance.round() as i32,
                    dx.round() as i32,
                    dy.round() as i32,
                ]
            })
            .collect()
    }

    /// The coverage mask of one glyph, rendered once and kept.
    pub fn glyph(&mut self, face: Face, size: u16, id: u16) -> &GlyphMask {
        let key = GlyphKey { face, id, size };
        let font = self.fonts.face(face);
        let scaler = &mut self.scaler;
        self.cache.entry(key).or_insert_with(|| {
            let mut scaler = scaler
                .builder(font)
                .size(f32::from(size))
                .hint(true)
                .build();
            match Render::new(&[Source::Outline])
                .format(Format::Alpha)
                .render(&mut scaler, id)
            {
                Some(image) => GlyphMask {
                    left: image.placement.left,
                    top: image.placement.top,
                    width: image.placement.width,
                    height: image.placement.height,
                    data: image.data,
                },
                None => GlyphMask {
                    left: 0,
                    top: 0,
                    width: 0,
                    height: 0,
                    data: Vec::new(),
                },
            }
        })
    }
}

/// The level of each byte of a paragraph by UAX #9 on a left-to-right
/// line; empty, meaning all left to right, when it holds no right-to-left
/// character and no bidirectional formatting character.
fn paragraph_levels(text: &str) -> Vec<Level> {
    use unicode_bidi::BidiClass as Class;
    let needed = text.chars().any(|c| {
        manyui_core::is_bidi_control(c)
            || matches!(
                unicode_bidi::bidi_class(c),
                Class::R | Class::AL | Class::AN
            )
    });
    if !needed {
        return Vec::new();
    }
    BidiInfo::new(text, Some(Level::ltr())).levels
}

#[cfg(test)]
thread_local! {
    /// How many cluster starts `push_groups` compared on this thread.
    static SEARCH_STEPS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// How many cluster starts `push_groups` compared on this thread since it
/// started, for a test that the search stays far below quadratic.
#[cfg(test)]
pub(crate) fn search_steps() -> u64 {
    SEARCH_STEPS.with(std::cell::Cell::get)
}

/// The glyphs of one shaped run as groups: consecutive glyphs of one
/// cluster, each group spanning the bytes up to the next cluster.
fn push_groups(
    shaped: &mut Shaped,
    text: &str,
    range: Range<usize>,
    level: Level,
    family: Family,
    glyphs: Vec<Shaped1>,
) {
    let mut starts: Vec<u32> = glyphs.iter().map(|glyph| glyph.0).collect();
    starts.sort_unstable();
    starts.dedup();
    let length = range.end - range.start;
    let mut index = 0;
    while index < glyphs.len() {
        let cluster = glyphs[index].0;
        let first = shaped.glyphs.len();
        let mut pen = 0.0f32;
        while index < glyphs.len() && glyphs[index].0 == cluster {
            let (_, id, advance, dx, dy) = glyphs[index];
            shaped.glyphs.push(PlacedGlyph {
                family,
                id,
                x: pen + dx,
                y: dy,
            });
            pen += advance;
            index += 1;
        }
        // The next cluster's start, by binary search: `starts` is sorted,
        // and a search from the beginning for each group made a long
        // logical line quadratic (MUI-059 TA-54).
        let next = starts
            .get(starts.partition_point(|start| {
                #[cfg(test)]
                SEARCH_STEPS.with(|steps| steps.set(steps.get() + 1));
                *start <= cluster
            }))
            .map_or(length, |start| *start as usize);
        let bytes = range.start + cluster as usize..range.start + next.min(length);
        let space = text
            .get(bytes.clone())
            .is_some_and(|s| s.chars().all(char::is_whitespace));
        shaped.groups.push(Group {
            bytes,
            level,
            glyphs: first..shaped.glyphs.len(),
            advance: pen,
            space,
        });
    }
}

/// The replacement drawn for a cluster no font draws: one group.
fn push_replacement(shaped: &mut Shaped, range: Range<usize>, level: Level, glyphs: Vec<Shaped1>) {
    let first = shaped.glyphs.len();
    let mut pen = 0.0f32;
    for (_, id, advance, dx, dy) in glyphs {
        shaped.glyphs.push(PlacedGlyph {
            family: Family::Latin,
            id,
            x: pen + dx,
            y: dy,
        });
        pen += advance;
    }
    shaped.groups.push(Group {
        bytes: range,
        level,
        glyphs: first..shaped.glyphs.len(),
        advance: pen,
        space: false,
    });
}

/// Break a shaped paragraph into lines no wider than `max_width`, at UAX
/// #14 opportunities, else between groups; widths are summed in logical
/// order, then each line is put in visual order.
fn break_lines(text: &str, shaped: &Shaped, max_width: f32, lines: &mut Vec<Line>) {
    let groups = &shaped.groups;
    if groups.is_empty() {
        lines.push(Line {
            glyphs: Vec::new(),
            width: 0.0,
        });
        return;
    }
    let mut xs = Vec::with_capacity(groups.len());
    let mut x = 0.0f32;
    for group in groups {
        xs.push(x);
        x += group.advance;
    }
    // Break opportunities, as "a line may start at this group".
    let mut allowed = vec![false; groups.len()];
    let mut index = 0;
    for (offset, opportunity) in linebreaks(text) {
        if !matches!(opportunity, BreakOpportunity::Allowed) {
            continue;
        }
        while index < groups.len() && groups[index].bytes.start < offset {
            index += 1;
        }
        if let Some(slot) = allowed.get_mut(index) {
            if groups[index].bytes.start == offset {
                *slot = true;
            }
        }
    }
    let n = groups.len();
    let mut start = 0;
    while start < n {
        let mut end = start;
        let mut last_break = None;
        let mut ink_end = xs[start];
        while end < n {
            if end > start && allowed[end] {
                last_break = Some(end);
            }
            let group = &groups[end];
            let next_ink = if group.space {
                ink_end
            } else {
                xs[end] + group.advance
            };
            if end > start && next_ink - xs[start] > max_width {
                break;
            }
            ink_end = next_ink;
            end += 1;
        }
        let cut = if end == n {
            n
        } else {
            last_break.unwrap_or(end)
        };
        lines.push(line(&groups[start..cut], &shaped.glyphs));
        start = cut;
        while start < n && groups[start].space {
            start += 1;
        }
    }
}

/// The groups of one line, trailing spaces left out, in visual order from
/// 0.
fn line(groups: &[Group], glyphs: &[PlacedGlyph]) -> Line {
    let end = groups
        .iter()
        .rposition(|group| !group.space)
        .map_or(0, |index| index + 1);
    let groups = &groups[..end];
    let levels: Vec<Level> = groups.iter().map(|group| group.level).collect();
    let mut placed = Vec::new();
    let mut pen = 0.0f32;
    for index in visual_order(&levels) {
        let group = &groups[index];
        placed.extend(
            glyphs[group.glyphs.clone()]
                .iter()
                .map(|glyph| PlacedGlyph {
                    x: pen + glyph.x,
                    ..*glyph
                }),
        );
        pen += group.advance;
    }
    Line {
        glyphs: placed,
        width: pen,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn engine() -> TextEngine {
        TextEngine::new(Fonts::noto_sans().unwrap())
    }

    #[test]
    fn strict_text_refuses_controls_right_to_left_and_missing_glyphs() {
        let fonts = Fonts::noto_sans().unwrap();
        assert_eq!(check(&fonts, Weight::Regular, "Disque : « sda »…"), Ok(()));
        assert_eq!(
            check(&fonts, Weight::Regular, "a\tb"),
            Err(TextIssue::Control)
        );
        assert_eq!(check(&fonts, Weight::Regular, "שלום"), Err(TextIssue::Bidi));
        assert_eq!(
            check(&fonts, Weight::Regular, "a\u{202E}b"),
            Err(TextIssue::Bidi)
        );
        assert_eq!(
            check(&fonts, Weight::Regular, "a\u{200F}"),
            Err(TextIssue::Bidi)
        );
        assert_eq!(
            check(&fonts, Weight::Regular, "✓ fait"),
            Err(TextIssue::Glyph {
                script: "Common",
                offset: 0
            })
        );
    }

    #[test]
    fn breaks_at_spaces_within_the_width() {
        let mut engine = engine();
        let one = engine
            .lines(
                Weight::Regular,
                18,
                "Installer sur ce disque",
                f32::INFINITY,
            )
            .unwrap();
        assert_eq!(one.len(), 1);
        let narrow = one[0].width * 0.6;
        let lines = engine
            .lines(Weight::Regular, 18, "Installer sur ce disque", narrow)
            .unwrap();
        assert!(lines.len() >= 2);
        assert!(lines.iter().all(|line| line.width <= narrow));
    }

    #[test]
    fn a_word_wider_than_the_line_is_broken_between_characters() {
        let mut engine = engine();
        let lines = engine
            .lines(Weight::Regular, 18, "nvme0n1p1nvme0n1p2nvme0n1p3", 60.0)
            .unwrap();
        assert!(lines.len() > 1);
        assert!(lines.iter().all(|line| line.width <= 60.0));
    }

    #[test]
    fn line_feeds_break_and_empty_text_is_one_empty_line() {
        let mut engine = engine();
        assert_eq!(
            engine
                .lines(Weight::Regular, 18, "a\nb", f32::INFINITY)
                .unwrap()
                .len(),
            2
        );
        let empty = engine.lines(Weight::Regular, 18, "", 100.0).unwrap();
        assert_eq!(empty.len(), 1);
        assert_eq!(empty[0].width, 0.0);
    }

    #[test]
    fn glyphs_have_ink_and_spaces_do_not() {
        let mut engine = engine();
        let fonts = Fonts::noto_sans().unwrap();
        let a = fonts.get(Weight::Regular).charmap().map('a');
        let space = fonts.get(Weight::Regular).charmap().map(' ');
        assert!(engine
            .glyph(Face::latin(Weight::Regular), 18, a)
            .data
            .iter()
            .any(|v| *v > 0));
        assert!(engine
            .glyph(Face::latin(Weight::Regular), 18, space)
            .data
            .iter()
            .all(|v| *v == 0));
    }
}

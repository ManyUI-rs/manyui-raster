//! Shaping, line breaking and the glyph cache.
//!
//! Text is checked before anything is laid out: a control character, a
//! right-to-left or bidirectional control character, or a character the
//! embedded font has no glyph for refuses the whole frame (the host then
//! draws the screen with the cells). A host that opts in
//! ([`MissingGlyphs::Replace`]) gets one replacement character, U+FFFD,
//! for each character the font lacks instead; nothing else changes. The glyph cache is keyed by weight,
//! glyph ID and pixel size only: it never holds text.

use std::borrow::Cow;
use std::collections::HashMap;

use swash::scale::{Render, ScaleContext, Source};
use swash::shape::ShapeContext;
use swash::text::{BidiClass, Properties, Script};
use unicode_linebreak::{linebreaks, BreakOpportunity};
use zeno::Format;

use crate::font::{Fonts, Weight};

/// Why text cannot be drawn. Carries no text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TextIssue {
    /// A character the font has no glyph for.
    Glyph,
    /// Right-to-left text or a bidirectional control.
    Bidi,
    /// A control character other than a line feed.
    Control,
}

/// What to do with a character the embedded font has no glyph for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MissingGlyphs {
    /// Refuse the whole frame ([`crate::DrawError::MissingGlyph`]): the
    /// host draws the screen with `manyui-cells`. The default.
    #[default]
    Refuse,
    /// Draw U+FFFD, the replacement character, for each missing character,
    /// with the combining marks, joiners and joined characters that follow
    /// it: one visible, distinct placeholder per character, never dropped.
    /// Right-to-left text and control characters are still refused, and a
    /// masked field's label and a private draw still refuse a missing
    /// glyph. For hosts whose text is arbitrary, such as file names.
    Replace,
}

/// The replacement character, which both weights of the font draw.
pub(crate) const REPLACEMENT: char = '\u{FFFD}';

/// Whether `c` belongs to the character before it: a combining mark, a
/// joiner, a variation selector, an emoji modifier or a tag.
fn continues(c: char) -> bool {
    matches!(
        u32::from(c),
        0x0300..=0x036F
            | 0x1AB0..=0x1AFF
            | 0x1DC0..=0x1DFF
            | 0x200C..=0x200D
            | 0x20D0..=0x20FF
            | 0xFE00..=0xFE0F
            | 0xFE20..=0xFE2F
            | 0x1F3FB..=0x1F3FF
            | 0xE0020..=0xE007F
            | 0xE0100..=0xE01EF
    )
}

/// One positioned glyph of a laid-out line, relative to the line's start
/// and baseline.
#[derive(Clone, Copy, Debug)]
pub(crate) struct PlacedGlyph {
    pub id: u16,
    pub x: f32,
    pub y: f32,
}

/// One line of text, ready to paint.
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
    weight: Weight,
    id: u16,
    size: u16,
}

struct Cluster {
    start: usize,
    x: f32,
    advance: f32,
    space: bool,
    glyphs: std::ops::Range<usize>,
}

/// A text entry's value laid out on one line, unbroken (MUI-048).
#[derive(Clone, Debug)]
pub(crate) struct Run {
    /// The glyphs; `width` is the pen's advance, trailing spaces included.
    pub line: Line,
    /// Each caret position of the value (`manyui_core::entry_boundaries`),
    /// in order, and the pen's x there from the run's start.
    pub carets: Vec<(u32, f32)>,
}

/// Vertical metrics of one size, in whole pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct LineMetrics {
    pub ascent: i32,
    pub height: i32,
}

pub(crate) struct TextEngine {
    fonts: Fonts,
    shaper: ShapeContext,
    scaler: ScaleContext,
    cache: HashMap<GlyphKey, GlyphMask>,
    missing: MissingGlyphs,
}

/// Check `text` without laying it out.
pub(crate) fn check(fonts: &Fonts, weight: Weight, text: &str) -> Result<(), TextIssue> {
    check_with(fonts, weight, text, true)
}

/// [`check`], with or without the missing glyphs.
fn check_with(fonts: &Fonts, weight: Weight, text: &str, glyphs: bool) -> Result<(), TextIssue> {
    let charmap = fonts.get(weight).charmap();
    for c in text.chars() {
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
        if glyphs && charmap.map(c) == 0 {
            return Err(TextIssue::Glyph);
        }
    }
    Ok(())
}

/// `text` with each character the font lacks, and what continues it, as
/// one [`REPLACEMENT`]; refused as [`check`] refuses it otherwise.
pub(crate) fn replaced<'t>(
    fonts: &Fonts,
    weight: Weight,
    text: &'t str,
) -> Result<Cow<'t, str>, TextIssue> {
    check_with(fonts, weight, text, false)?;
    let charmap = fonts.get(weight).charmap();
    if charmap.map(REPLACEMENT) == 0 {
        return check(fonts, weight, text).map(|()| Cow::Borrowed(text));
    }
    let missing = |c: char| c != '\n' && c != '\u{AD}' && charmap.map(c) == 0;
    if !text.chars().any(missing) {
        return Ok(Cow::Borrowed(text));
    }
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if !missing(c) {
            out.push(c);
            continue;
        }
        out.push(REPLACEMENT);
        let regional = |c: char| ('\u{1F1E6}'..='\u{1F1FF}').contains(&c);
        // A flag: two regional indicators.
        if regional(c) && chars.peek().copied().is_some_and(regional) {
            chars.next();
        }
        while let Some(&next) = chars.peek() {
            if next == '\u{200D}' {
                // A joiner and the character it joins.
                chars.next();
                chars.next();
            } else if continues(next) {
                chars.next();
            } else {
                break;
            }
        }
    }
    Ok(Cow::Owned(out))
}

impl TextEngine {
    pub fn new(fonts: Fonts) -> Self {
        Self {
            fonts,
            shaper: ShapeContext::new(),
            scaler: ScaleContext::new(),
            cache: HashMap::new(),
            missing: MissingGlyphs::Refuse,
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

    /// The font of `weight`, for laying out private text without the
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
            .map(|key| (key.weight == Weight::Bold, key.size, key.id))
            .collect();
        keys.sort_unstable();
        keys
    }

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

    /// Lay `text` out in lines no wider than `max_width` pixels, breaking
    /// at UAX #14 opportunities and at line feeds; a word wider than a
    /// line is broken between characters. Empty text gives one empty line.
    pub fn lines(
        &mut self,
        weight: Weight,
        size: u16,
        text: &str,
        max_width: f32,
    ) -> Result<Vec<Line>, TextIssue> {
        let text = match self.missing {
            MissingGlyphs::Refuse => check(&self.fonts, weight, text).map(|()| Cow::Borrowed(text)),
            MissingGlyphs::Replace => replaced(&self.fonts, weight, text),
        }?;
        let mut lines = Vec::new();
        for paragraph in text.split('\n') {
            self.paragraph(weight, size, paragraph, max_width, &mut lines);
        }
        Ok(lines)
    }

    /// The width of `text` on one line, unbroken.
    pub fn width(&mut self, weight: Weight, size: u16, text: &str) -> Result<f32, TextIssue> {
        let lines = self.lines(weight, size, &text.replace('\n', " "), f32::INFINITY)?;
        Ok(lines.iter().map(|line| line.width).fold(0.0, f32::max))
    }

    /// Lay a text entry's value out on one line, unbroken, with the pen's
    /// position at each of its caret positions (MUI-048). Checked as
    /// [`Self::lines`] checks text; a grapheme cluster holding a character
    /// the font lacks is drawn as one U+FFFD when the host opted in, and
    /// its caret positions stay those of the value.
    pub fn run(&mut self, weight: Weight, size: u16, text: &str) -> Result<Run, TextIssue> {
        let boundaries = manyui_core::entry_boundaries(text);
        let bytes: Vec<usize> = text
            .char_indices()
            .map(|(index, _)| index)
            .chain(std::iter::once(text.len()))
            .collect();
        // The text as drawn, and where each caret position starts in it.
        let mut shown = String::with_capacity(text.len());
        let mut starts = Vec::with_capacity(boundaries.len());
        for pair in boundaries.windows(2) {
            starts.push(shown.len());
            let from = bytes.get(pair[0] as usize).copied().unwrap_or(text.len());
            let to = bytes.get(pair[1] as usize).copied().unwrap_or(text.len());
            let cluster = &text[from..to];
            match self.missing {
                MissingGlyphs::Refuse => {
                    check(&self.fonts, weight, cluster)?;
                    shown.push_str(cluster);
                }
                MissingGlyphs::Replace => shown.push_str(&replaced(&self.fonts, weight, cluster)?),
            }
        }
        starts.push(shown.len());
        let font = self.fonts.get(weight);
        let mut shaper = self
            .shaper
            .builder(font)
            .script(Script::Latin)
            .size(f32::from(size))
            .build();
        shaper.add_str(&shown);
        let mut glyphs: Vec<PlacedGlyph> = Vec::new();
        // Each shaped cluster: where it starts in `shown`, and the pen there.
        let mut clusters: Vec<(usize, f32)> = Vec::new();
        let mut pen = 0.0f32;
        shaper.shape_with(|cluster| {
            clusters.push((cluster.source.start as usize, pen));
            for glyph in cluster.glyphs {
                glyphs.push(PlacedGlyph {
                    id: glyph.id,
                    x: pen + glyph.x,
                    y: glyph.y,
                });
                pen += glyph.advance;
            }
        });
        clusters.sort_by_key(|cluster| cluster.0);
        // The pen at byte `at` of `shown`: a cluster's start, or a share of
        // the cluster holding it (a ligature across clusters of the value).
        let pen_at = |at: usize| -> f32 {
            let next = clusters.partition_point(|cluster| cluster.0 < at);
            let before = next.checked_sub(1).map(|index| clusters[index]);
            match (before, clusters.get(next)) {
                (_, Some(&(start, x))) if start == at => x,
                (Some((start, x)), after) => {
                    let (end, end_x) = after.map_or((shown.len(), pen), |&(end, x)| (end, x));
                    let share = (at - start) as f32 / (end - start).max(1) as f32;
                    x + (end_x - x) * share
                }
                (None, _) => 0.0,
            }
        };
        let carets = boundaries
            .iter()
            .zip(&starts)
            .map(|(position, start)| (*position, pen_at(*start)))
            .collect();
        Ok(Run {
            line: Line { glyphs, width: pen },
            carets,
        })
    }

    fn paragraph(
        &mut self,
        weight: Weight,
        size: u16,
        text: &str,
        max_width: f32,
        lines: &mut Vec<Line>,
    ) {
        let text: String = text.chars().filter(|c| *c != '\u{AD}').collect();
        let font = self.fonts.get(weight);
        let mut shaper = self
            .shaper
            .builder(font)
            .script(Script::Latin)
            .size(f32::from(size))
            .build();
        shaper.add_str(&text);
        let mut glyphs: Vec<PlacedGlyph> = Vec::new();
        let mut clusters: Vec<Cluster> = Vec::new();
        let mut pen = 0.0f32;
        shaper.shape_with(|cluster| {
            let first = glyphs.len();
            let x = pen;
            for glyph in cluster.glyphs {
                glyphs.push(PlacedGlyph {
                    id: glyph.id,
                    x: pen + glyph.x,
                    y: glyph.y,
                });
                pen += glyph.advance;
            }
            let start = cluster.source.start as usize;
            let end = (cluster.source.end as usize).min(text.len());
            clusters.push(Cluster {
                start,
                x,
                advance: pen - x,
                space: text
                    .get(start..end)
                    .is_some_and(|s| s.chars().all(char::is_whitespace)),
                glyphs: first..glyphs.len(),
            });
        });
        clusters.sort_by_key(|cluster| cluster.start);
        // Break opportunities, as "a line may start at this cluster".
        let mut allowed = vec![false; clusters.len()];
        let mut index = 0;
        for (offset, opportunity) in linebreaks(&text) {
            if !matches!(opportunity, BreakOpportunity::Allowed) {
                continue;
            }
            while index < clusters.len() && clusters[index].start < offset {
                index += 1;
            }
            if let Some(slot) = allowed.get_mut(index) {
                if clusters[index].start == offset {
                    *slot = true;
                }
            }
        }
        if clusters.is_empty() {
            lines.push(Line {
                glyphs: Vec::new(),
                width: 0.0,
            });
            return;
        }
        let n = clusters.len();
        let mut start = 0;
        while start < n {
            let mut end = start;
            let mut last_break = None;
            let mut ink_end = clusters[start].x;
            while end < n {
                if end > start && allowed[end] {
                    last_break = Some(end);
                }
                let cluster = &clusters[end];
                let next_ink = if cluster.space {
                    ink_end
                } else {
                    cluster.x + cluster.advance
                };
                if end > start && next_ink - clusters[start].x > max_width {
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
            lines.push(line(&clusters[start..cut], &glyphs));
            start = cut;
            while start < n && clusters[start].space {
                start += 1;
            }
        }
    }

    /// The coverage mask of one glyph, rendered once and kept.
    pub fn glyph(&mut self, weight: Weight, size: u16, id: u16) -> &GlyphMask {
        let key = GlyphKey { weight, id, size };
        let font = self.fonts.get(weight);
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

/// The clusters of one line, moved to start at 0.
fn line(clusters: &[Cluster], glyphs: &[PlacedGlyph]) -> Line {
    let Some(first) = clusters.first() else {
        return Line {
            glyphs: Vec::new(),
            width: 0.0,
        };
    };
    let origin = first.x;
    let width = clusters
        .iter()
        .rev()
        .find(|cluster| !cluster.space)
        .map_or(0.0, |cluster| cluster.x + cluster.advance - origin);
    let placed = clusters
        .iter()
        .flat_map(|cluster| glyphs[cluster.glyphs.clone()].iter())
        .map(|glyph| PlacedGlyph {
            id: glyph.id,
            x: glyph.x - origin,
            y: glyph.y,
        })
        .collect();
    Line {
        glyphs: placed,
        width,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn engine() -> TextEngine {
        TextEngine::new(Fonts::noto_sans().unwrap())
    }

    #[test]
    fn refuses_controls_right_to_left_and_missing_glyphs() {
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
            Err(TextIssue::Glyph)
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
            .glyph(Weight::Regular, 18, a)
            .data
            .iter()
            .any(|v| *v > 0));
        assert!(engine
            .glyph(Weight::Regular, 18, space)
            .data
            .iter()
            .all(|v| *v == 0));
    }
}

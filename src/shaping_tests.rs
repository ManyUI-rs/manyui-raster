//! Shaping, bidirectional order and font fallback (MUI-057, UT-33).
//!
//! The corpus follows HarfBuzz's own shaping tests: lam-alef, Arabic marks
//! and their order, a joined Arabic word, Arabic-Indic digits in a
//! left-to-right field, Hebrew points, Latin kerning and ligatures, and a
//! mixed-direction file name. Glyph IDs, clusters, advances and offsets
//! are compared, in font units, with what HarfBuzz 14.5.1's `hb-shape`
//! gives for the same embedded font files (`--utf8-clusters`, the script
//! and language given), so that a change of shaper shows as a test
//! failure, not only as pixels.

use manyui_cli::bidi;
use manyui_core::Direction;

use crate::font::{Face, Family, Fonts, Weight};
use crate::text::{MissingGlyphs, TextEngine, TextIssue};

fn engine() -> TextEngine {
    TextEngine::new(Fonts::noto_sans().unwrap())
}

/// One HarfBuzz test: the font, whether right to left, the script, the
/// language, the text, and the glyphs `hb-shape` gives in visual order:
/// glyph ID, cluster (a byte offset), x advance, x offset, y offset.
struct Case {
    face: Face,
    rtl: bool,
    script: &'static str,
    lang: &'static str,
    text: &'static str,
    glyphs: &'static [[i32; 5]],
}

const fn face(family: Family, weight: Weight) -> Face {
    Face { family, weight }
}

const CORPUS: [Case; 9] = [
    // Lam-alef, in both weights.
    Case {
        face: face(Family::Arabic, Weight::Regular),
        rtl: true,
        script: "Arab",
        lang: "ar",
        text: "\u{644}\u{627}",
        glyphs: &[[10, 2, 363, 0, 0], [73, 0, 219, 0, 0]],
    },
    Case {
        face: face(Family::Arabic, Weight::Bold),
        rtl: true,
        script: "Arab",
        lang: "ar",
        text: "\u{644}\u{627}",
        glyphs: &[[10, 2, 376, 0, 0], [73, 0, 256, 0, 0]],
    },
    // Lam-alef with a fatha on the lam: the mark joins the lam's cluster.
    Case {
        face: face(Family::Arabic, Weight::Regular),
        rtl: true,
        script: "Arab",
        lang: "ar",
        text: "\u{644}\u{64E}\u{627}",
        glyphs: &[
            [10, 4, 363, 0, 0],
            [370, 0, 0, -114, 256],
            [73, 0, 219, 0, 0],
        ],
    },
    // Beh, shadda, fatha: marks reordered and stacked, one cluster.
    Case {
        face: face(Family::Arabic, Weight::Regular),
        rtl: true,
        script: "Arab",
        lang: "ar",
        text: "\u{628}\u{651}\u{64E}",
        glyphs: &[
            [370, 0, 0, 307, 40],
            [367, 0, 0, 315, -160],
            [316, 0, 0, 410, -23],
            [14, 0, 993, 0, 0],
        ],
    },
    // A joined word: initial, medial and final forms, and the dots.
    Case {
        face: face(Family::Arabic, Weight::Regular),
        rtl: true,
        script: "Arab",
        lang: "ar",
        text: "\u{627}\u{644}\u{639}\u{631}\u{628}\u{64A}\u{629}",
        glyphs: &[
            [287, 12, 0, 101, 65],
            [85, 12, 486, 0, 0],
            [318, 10, 0, 39, -5],
            [18, 10, 373, 0, 0],
            [316, 8, 0, 31, -3],
            [19, 8, 269, 0, 0],
            [31, 6, 366, -30, 0],
            [48, 4, 521, 0, 0],
            [72, 2, 260, 0, 0],
            [8, 0, 238, 0, 0],
        ],
    },
    // Arabic-Indic digits, as they are shaped in a left-to-right field.
    Case {
        face: face(Family::Arabic, Weight::Regular),
        rtl: false,
        script: "Arab",
        lang: "ar",
        text: "\u{663}\u{664}\u{665}",
        glyphs: &[
            [131, 0, 572, 0, 0],
            [132, 2, 572, 0, 0],
            [133, 4, 572, 0, 0],
        ],
    },
    // Shalom with its points: each letter and its marks one cluster.
    Case {
        face: face(Family::Hebrew, Weight::Regular),
        rtl: true,
        script: "Hebr",
        lang: "he",
        text: "\u{5E9}\u{5C1}\u{5B8}\u{5DC}\u{5D5}\u{5B9}\u{5DD}",
        glyphs: &[
            [23, 12, 684, 0, 0],
            [46, 8, 0, 82, 0],
            [124, 8, 291, -10, 0],
            [55, 6, 522, 0, 0],
            [79, 0, 0, 227, 0],
            [100, 0, 0, 539, 0],
            [96, 0, 730, 0, 0],
        ],
    },
    // Latin is shaped by harfrust too: kerning...
    Case {
        face: face(Family::Latin, Weight::Regular),
        rtl: false,
        script: "Latn",
        lang: "en",
        text: "AVATAR Wolf",
        glyphs: &[
            [36, 0, 599, 0, 0],
            [57, 1, 560, 0, 0],
            [36, 2, 569, 0, 0],
            [55, 3, 486, 0, 0],
            [36, 4, 639, 0, 0],
            [53, 5, 622, 0, 0],
            [3, 6, 260, 0, 0],
            [58, 7, 910, 0, 0],
            [82, 8, 605, 0, 0],
            [79, 9, 258, 0, 0],
            [73, 10, 344, 0, 0],
        ],
    },
    // ...and ligatures.
    Case {
        face: face(Family::Latin, Weight::Bold),
        rtl: false,
        script: "Latn",
        lang: "en",
        text: "fi ffl T\u{E9}",
        glyphs: &[
            [1654, 0, 685, 0, 0],
            [3, 2, 260, 0, 0],
            [1657, 3, 1079, 0, 0],
            [3, 6, 260, 0, 0],
            [55, 7, 507, 0, 0],
            [171, 8, 597, 0, 0],
        ],
    },
];

#[test]
fn harfrust_gives_what_harfbuzz_gives_on_the_corpus() {
    let mut engine = engine();
    for case in &CORPUS {
        let shaped = engine.shape_units(case.face, case.text, case.rtl, case.script, case.lang);
        assert_eq!(shaped, case.glyphs, "{:?} {:?}", case.face, case.text);
    }
}

/// The glyphs of the one line `text` is laid out in, left to right: each
/// glyph's family and ID.
fn drawn(engine: &mut TextEngine, text: &str) -> Vec<(Family, u16)> {
    let lines = engine
        .lines(Weight::Regular, 18, text, f32::INFINITY)
        .unwrap();
    assert_eq!(lines.len(), 1, "{text:?}");
    let mut glyphs = lines[0].glyphs.clone();
    glyphs.sort_by(|a, b| a.x.total_cmp(&b.x));
    glyphs
        .iter()
        .map(|glyph| (glyph.family, glyph.id))
        .collect()
}

/// Each character of `text` as the glyph that draws it alone, in the font
/// of `family`.
fn glyphs_of(family: Family, text: &str) -> Vec<(Family, u16)> {
    let fonts = Fonts::noto_sans().unwrap();
    let charmap = fonts.face(face(family, Weight::Regular)).charmap();
    text.chars().map(|c| (family, charmap.map(c))).collect()
}

#[test]
fn an_arabic_word_is_drawn_right_to_left_in_the_arabic_font() {
    let mut engine = engine();
    let lines = engine
        .lines(
            Weight::Regular,
            18,
            "\u{627}\u{644}\u{639}\u{631}\u{628}\u{64A}\u{629}",
            f32::INFINITY,
        )
        .unwrap();
    // The glyphs HarfBuzz gives, in its visual order, all of the Arabic
    // font, the first letter (alef) rightmost.
    let ids: Vec<u16> = lines[0].glyphs.iter().map(|glyph| glyph.id).collect();
    assert_eq!(ids, [287, 85, 318, 18, 316, 19, 31, 48, 72, 8]);
    assert!(lines[0]
        .glyphs
        .iter()
        .all(|glyph| glyph.family == Family::Arabic));
    let alef = lines[0].glyphs.last().unwrap();
    assert!(lines[0].glyphs.iter().all(|glyph| glyph.x <= alef.x));
    // Positions: 18 px for 1000 units, advances summed left to right.
    let total: i32 = CORPUS[4].glyphs.iter().map(|glyph| glyph[2]).sum();
    assert!((lines[0].width - total as f32 * 18.0 / 1000.0).abs() < 0.01);
}

#[test]
fn arabic_indic_digits_keep_their_order_in_a_left_to_right_field() {
    let mut engine = engine();
    let mut expected = glyphs_of(Family::Latin, "Total ");
    expected.extend([
        (Family::Arabic, 131),
        (Family::Arabic, 132),
        (Family::Arabic, 133),
    ]);
    assert_eq!(drawn(&mut engine, "Total \u{663}\u{664}\u{665}"), expected);
}

#[test]
fn a_mixed_direction_file_name_reads_as_uax9_orders_it() {
    // "דוח-2024.pdf" is a right-to-left field (its first strong letter is
    // Hebrew): shown as "pdf.2024-חוד", the Hebrew letters reversed, the
    // number and the extension left to right.
    let mut engine = engine();
    let fonts = Fonts::noto_sans().unwrap();
    let drawn = drawn(&mut engine, "\u{5D3}\u{5D5}\u{5D7}-2024.pdf");
    let shown: String = drawn
        .iter()
        .map(|(family, id)| {
            let charmap = fonts.face(face(*family, Weight::Regular)).charmap();
            (' '..='\u{5FF}')
                .find(|c| charmap.map(*c) == *id)
                .unwrap_or('?')
        })
        .collect();
    assert_eq!(shown, "pdf.2024-\u{5D7}\u{5D5}\u{5D3}");
    // The hyphen after the Hebrew letters is common: it stays in their
    // font, which has one; the digits fall back to Noto Sans.
    let hebrew = drawn.iter().filter(|(family, _)| *family == Family::Hebrew);
    assert_eq!(hebrew.count(), 4);
}

#[test]
fn an_override_in_one_field_never_reorders_the_next() {
    // UT-10 and UT-11: an RLO left open in a label reverses the rest of
    // the label only; the separator and the value keep their order.
    let mut engine = engine();
    let field = bidi::Field {
        base: Direction::Ltr,
        literal: false,
        breaks: false,
        placeholders: false,
    };
    let label = bidi::prepare("a\u{202E}bc", field);
    let value = bidi::prepare("de", field);
    let text = format!("{label}: {value}");
    assert_eq!(
        drawn(&mut engine, &text),
        glyphs_of(Family::Latin, "acb: de")
    );
    // Without the label's isolate, the same override is still closed at
    // the end of the engine's text.
    assert_eq!(
        drawn(&mut engine, "x\u{202E}yz"),
        glyphs_of(Family::Latin, "xzy")
    );
}

#[test]
fn controls_are_drawn_escaped_never_passed_to_the_shaper() {
    let mut engine = engine();
    assert_eq!(
        drawn(&mut engine, "a\u{7}b"),
        glyphs_of(Family::Latin, "a<U+0007>b")
    );
}

#[test]
fn a_cluster_no_font_draws_is_one_replacement_by_default() {
    let mut engine = engine();
    assert_eq!(engine.missing(), MissingGlyphs::Replace);
    let replacement = glyphs_of(Family::Latin, "\u{FFFD}")[0];
    let a = glyphs_of(Family::Latin, "a")[0];
    // One per grapheme cluster: a family emoji joined by ZWJs, and an
    // ideograph.
    for text in [
        "a\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}a",
        "a\u{65E5}a",
    ] {
        assert_eq!(drawn(&mut engine, text), [a, replacement, a], "{text:?}");
    }
    // A base and its marks are replaced together.
    assert_eq!(drawn(&mut engine, "a\u{65E5}\u{301}a"), [a, replacement, a]);
}

#[test]
fn a_refusal_names_the_script_and_the_offset_never_the_text() {
    let mut engine = engine();
    engine.set_missing(MissingGlyphs::Refuse);
    let refused = engine.lines(Weight::Regular, 18, "ab\u{65E5}c", f32::INFINITY);
    assert_eq!(
        refused.unwrap_err(),
        TextIssue::Glyph {
            script: "Han",
            offset: 2
        }
    );
    // The offset counts the text's scalar values, as a caret does, the
    // formatting characters and controls of the text included.
    let refused = engine.lines(
        Weight::Regular,
        18,
        "\u{2067}\u{5D0}\u{2069}\u{7}\u{1F600}",
        f32::INFINITY,
    );
    assert_eq!(
        refused.unwrap_err(),
        TextIssue::Glyph {
            script: "Common",
            offset: 4
        }
    );
    // Arabic and Hebrew are drawn, not refused.
    assert!(engine
        .lines(
            Weight::Bold,
            18,
            "\u{5E9}\u{5DC}\u{5D5}\u{5DD} \u{644}\u{627}",
            100.0
        )
        .is_ok());
}

#[test]
fn a_base_and_its_marks_are_never_split_across_lines() {
    let mut engine = engine();
    let word = "\u{628}\u{651}\u{64E}".repeat(6);
    let one = engine
        .lines(Weight::Regular, 18, &word, f32::INFINITY)
        .unwrap();
    let lines = engine
        .lines(Weight::Regular, 18, &word, one[0].width / 3.0)
        .unwrap();
    assert!(lines.len() > 1);
    // Each line holds whole clusters: three marks for each beh.
    for line in &lines {
        assert_eq!(line.glyphs.len() % 4, 0, "{:?}", line.glyphs);
    }
}

#[test]
fn a_right_to_left_entry_puts_its_carets_from_the_right() {
    let mut engine = engine();
    let run = engine
        .run(Weight::Regular, 18, "\u{5E9}\u{5DC}\u{5D5}\u{5DD}", false)
        .unwrap();
    let width = run.line.width;
    let at = |position| {
        run.carets
            .iter()
            .find(|(caret, _)| *caret == position)
            .map(|(_, x)| *x)
            .unwrap()
    };
    // The start is on the right, the end on the left, and each caret
    // moves leftwards.
    assert!((at(0) - width).abs() < 0.01);
    assert!(at(4).abs() < 0.01);
    for position in 1..4 {
        assert!(at(position) < at(position - 1));
    }
    // A left-to-right value keeps its carets from the left.
    let run = engine.run(Weight::Regular, 18, "abc", false).unwrap();
    assert_eq!(run.carets[0], (0, 0.0));
    assert!(run.carets.windows(2).all(|pair| pair[0].1 < pair[1].1));
}

#[test]
fn the_document_language_reaches_the_shaper() {
    let mut engine = engine();
    engine.set_language(Some("ar"));
    let shaped = engine.shape_units(
        CORPUS[0].face,
        CORPUS[0].text,
        CORPUS[0].rtl,
        CORPUS[0].script,
        "",
    );
    assert_eq!(shaped, CORPUS[0].glyphs);
    engine.set_language(Some("not a tag"));
    assert_eq!(
        engine
            .lines(Weight::Regular, 18, "abc", f32::INFINITY)
            .map(|lines| lines.len()),
        Ok(1)
    );
}

#[test]
fn private_text_keeps_refusing_what_mui_057_draws_in_public_text() {
    // UT-15: in a private draw, right-to-left text, bidirectional
    // formatting characters, controls and missing glyphs refuse, as
    // before MUI-057.
    let mut engine = engine();
    engine.set_strict(true);
    for (text, issue) in [
        ("\u{5D0}", TextIssue::Bidi),
        ("a\u{202E}b", TextIssue::Bidi),
        ("a\u{7}", TextIssue::Control),
    ] {
        assert_eq!(
            engine
                .lines(Weight::Regular, 18, text, f32::INFINITY)
                .unwrap_err(),
            issue,
            "{text:?}"
        );
    }
    assert!(matches!(
        engine.lines(Weight::Regular, 18, "a\u{65E5}", f32::INFINITY),
        Err(TextIssue::Glyph { .. })
    ));
    engine.set_strict(false);
    assert!(engine.lines(Weight::Regular, 18, "\u{5D0}", 100.0).is_ok());
}

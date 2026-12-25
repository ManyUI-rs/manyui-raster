//! The embedded fonts, unmodified, under OFL-1.1: Noto Sans, Noto Sans
//! Arabic and Noto Sans Hebrew, each in Regular and Bold (MUI-057, UT-33).
//!
//! Noto Sans is the renderer's font: its metrics set the lines. The Arabic
//! and Hebrew fonts are fallbacks, chosen for each grapheme cluster by
//! cmap coverage ([`Fonts::covering`]), so that a base and its marks always
//! share one font.

use swash::FontRef;

/// Upstream release of the embedded Noto Sans files.
pub const NOTO_SANS_VERSION: &str = "2.015";

/// Upstream release of the embedded Noto Sans Arabic files.
pub const NOTO_SANS_ARABIC_VERSION: &str = "2.013";

/// Upstream release of the embedded Noto Sans Hebrew files.
pub const NOTO_SANS_HEBREW_VERSION: &str = "3.001";

/// The SIL Open Font License 1.1 text and copyright notice that must ship
/// with any binary embedding this crate's font (`OFL.txt`, unmodified).
pub const NOTO_SANS_NOTICE: &str = include_str!("../fonts/noto-sans-2.015/OFL.txt");

/// Noto Sans Arabic's `OFL.txt`, unmodified, which must ship with any
/// binary embedding this crate, as [`NOTO_SANS_NOTICE`] must.
pub const NOTO_SANS_ARABIC_NOTICE: &str = include_str!("../fonts/noto-sans-arabic-2.013/OFL.txt");

/// Noto Sans Hebrew's `OFL.txt`, unmodified, which must ship with any
/// binary embedding this crate, as [`NOTO_SANS_NOTICE`] must.
pub const NOTO_SANS_HEBREW_NOTICE: &str = include_str!("../fonts/noto-sans-hebrew-3.001/OFL.txt");

/// The licence notice of one embedded font family.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct FontNotice {
    /// The family's name, such as `Noto Sans Arabic`.
    pub family: &'static str,
    /// Its upstream release, such as `2.013`.
    pub version: &'static str,
    /// Its directory in this crate, relative to the crate's root, such as
    /// `fonts/noto-sans-arabic-2.013`: the font files, `OFL.txt`,
    /// `PROVENANCE.md` and `SHA256SUMS`.
    pub directory: &'static str,
    /// Its `OFL.txt`, unmodified: the SIL Open Font License 1.1 and the
    /// copyright notice.
    pub licence: &'static str,
}

/// Every embedded font family's notice, Noto Sans first: each must ship
/// with any binary using this crate. A product copies them from here,
/// so that a new font or release reaches its package without a path
/// written in it.
pub const FONT_NOTICES: &[FontNotice] = &[
    FontNotice {
        family: "Noto Sans",
        version: NOTO_SANS_VERSION,
        directory: "fonts/noto-sans-2.015",
        licence: NOTO_SANS_NOTICE,
    },
    FontNotice {
        family: "Noto Sans Arabic",
        version: NOTO_SANS_ARABIC_VERSION,
        directory: "fonts/noto-sans-arabic-2.013",
        licence: NOTO_SANS_ARABIC_NOTICE,
    },
    FontNotice {
        family: "Noto Sans Hebrew",
        version: NOTO_SANS_HEBREW_VERSION,
        directory: "fonts/noto-sans-hebrew-3.001",
        licence: NOTO_SANS_HEBREW_NOTICE,
    },
];

static REGULAR: &[u8] = include_bytes!("../fonts/noto-sans-2.015/NotoSans-Regular.ttf");
static BOLD: &[u8] = include_bytes!("../fonts/noto-sans-2.015/NotoSans-Bold.ttf");
static ARABIC_REGULAR: &[u8] =
    include_bytes!("../fonts/noto-sans-arabic-2.013/NotoSansArabic-Regular.ttf");
static ARABIC_BOLD: &[u8] =
    include_bytes!("../fonts/noto-sans-arabic-2.013/NotoSansArabic-Bold.ttf");
static HEBREW_REGULAR: &[u8] =
    include_bytes!("../fonts/noto-sans-hebrew-3.001/NotoSansHebrew-Regular.ttf");
static HEBREW_BOLD: &[u8] =
    include_bytes!("../fonts/noto-sans-hebrew-3.001/NotoSansHebrew-Bold.ttf");

/// The two weights the renderer uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Weight {
    Regular,
    Bold,
}

/// An embedded family, in the order a cluster falls back across them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Family {
    Latin,
    Arabic,
    Hebrew,
}

impl Family {
    pub(crate) const ALL: [Family; 3] = [Family::Latin, Family::Arabic, Family::Hebrew];
}

/// One embedded font file: a family in a weight.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Face {
    pub family: Family,
    pub weight: Weight,
}

impl Face {
    /// Noto Sans in `weight`, the renderer's own font.
    pub(crate) fn latin(weight: Weight) -> Self {
        Face {
            family: Family::Latin,
            weight,
        }
    }

    pub(crate) fn index(self) -> usize {
        let family = match self.family {
            Family::Latin => 0,
            Family::Arabic => 1,
            Family::Hebrew => 2,
        };
        family * 2 + usize::from(self.weight == Weight::Bold)
    }

    /// The font file, as embedded.
    pub(crate) fn data(self) -> &'static [u8] {
        [
            REGULAR,
            BOLD,
            ARABIC_REGULAR,
            ARABIC_BOLD,
            HEBREW_REGULAR,
            HEBREW_BOLD,
        ][self.index()]
    }
}

/// Why the fonts cannot be used. The host then draws the whole session
/// with the cells.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FontError {
    /// A font file is not a readable font, or lacks a required glyph.
    Unreadable,
}

/// The embedded fonts, each family in both weights.
#[derive(Clone, Copy)]
pub struct Fonts {
    faces: [FontRef<'static>; 6],
}

impl std::fmt::Debug for Fonts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Fonts(Noto Sans, Noto Sans Arabic, Noto Sans Hebrew)")
    }
}

/// Whether `c` needs no glyph of its own for a font to draw its cluster: a
/// joiner, a variation selector, the combining grapheme joiner or the soft
/// hyphen, which the shaper hides or applies.
fn needs_no_glyph(c: char) -> bool {
    matches!(
        u32::from(c),
        0xAD | 0x34F | 0x200C..=0x200D | 0xFE00..=0xFE0F | 0xE0100..=0xE01EF
    )
}

impl Fonts {
    /// The embedded fonts: Noto Sans Regular and Bold, checked to cover
    /// the required text (`required`), then Noto Sans Arabic and Hebrew,
    /// checked to cover their letters, marks and digits.
    pub fn noto_sans() -> Result<Self, FontError> {
        let mut faces = [FontRef::from_index(REGULAR, 0).ok_or(FontError::Unreadable)?; 6];
        for family in Family::ALL {
            for weight in [Weight::Regular, Weight::Bold] {
                let face = Face { family, weight };
                faces[face.index()] =
                    FontRef::from_index(face.data(), 0).ok_or(FontError::Unreadable)?;
            }
        }
        let fonts = Self { faces };
        for family in Family::ALL {
            for weight in [Weight::Regular, Weight::Bold] {
                let font = fonts.face(Face { family, weight });
                let mut required: Box<dyn Iterator<Item = char>> = match family {
                    Family::Latin => Box::new(required()),
                    Family::Arabic => Box::new(required_arabic()),
                    Family::Hebrew => Box::new(required_hebrew()),
                };
                if font.metrics(&[]).units_per_em == 0
                    || required.any(|c| font.charmap().map(c) == 0)
                {
                    return Err(FontError::Unreadable);
                }
            }
        }
        Ok(fonts)
    }

    /// Noto Sans in `weight`: the renderer's own font, whose metrics set
    /// the lines.
    pub(crate) fn get(&self, weight: Weight) -> FontRef<'static> {
        self.face(Face::latin(weight))
    }

    pub(crate) fn face(&self, face: Face) -> FontRef<'static> {
        self.faces[face.index()]
    }

    /// Whether `c` has a glyph in `weight`, in any embedded font.
    pub fn has_glyph(&self, c: char, weight: Weight) -> bool {
        Family::ALL.iter().any(|family| {
            self.face(Face {
                family: *family,
                weight,
            })
            .charmap()
            .map(c)
                != 0
        })
    }

    /// The font that draws the whole grapheme cluster `cluster` in
    /// `weight`: `prefer` first when given (the font of the run around it,
    /// so that spaces and digits between Arabic words stay in the Arabic
    /// font), then Noto Sans, Arabic and Hebrew. `None` when no embedded
    /// font has a glyph for each of its characters (UT-14).
    pub(crate) fn covering(
        &self,
        cluster: &str,
        weight: Weight,
        prefer: Option<Family>,
    ) -> Option<Face> {
        prefer
            .into_iter()
            .chain(Family::ALL)
            .map(|family| Face { family, weight })
            .find(|face| {
                let charmap = self.face(*face).charmap();
                cluster
                    .chars()
                    .filter(|c| !needs_no_glyph(*c))
                    .all(|c| charmap.map(c) != 0)
            })
    }
}

fn range(from: u32, to: u32) -> impl Iterator<Item = char> {
    (from..=to).filter_map(char::from_u32)
}

/// The text both weights must draw: ASCII, Latin-1 (but the soft hyphen,
/// which is never drawn), Latin Extended-A and French typography.
pub(crate) fn required() -> impl Iterator<Item = char> {
    range(0x20, 0x7E)
        .chain(range(0xA0, 0xFF).filter(|c| *c != '\u{AD}'))
        .chain(range(0x100, 0x17F))
        .chain("‘’‚“”„‹›‐‑–—…€\u{202F}\u{2009}−•·".chars())
}

/// What Noto Sans Arabic must draw in both weights: the letters, the
/// harakat, the Arabic-Indic digits and the Arabic comma, semicolon and
/// question mark.
pub(crate) fn required_arabic() -> impl Iterator<Item = char> {
    range(0x621, 0x63A)
        .chain(range(0x640, 0x652))
        .chain(range(0x660, 0x669))
        .chain("\u{60C}\u{61B}\u{61F}".chars())
}

/// What Noto Sans Hebrew must draw in both weights: the letters, the
/// points, maqaf, geresh and gershayim.
pub(crate) fn required_hebrew() -> impl Iterator<Item = char> {
    range(0x5D0, 0x5EA)
        .chain(range(0x5B0, 0x5BE))
        .chain("\u{5BF}\u{5C1}\u{5C2}\u{5C7}\u{5F3}\u{5F4}".chars())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_weights_load_and_cover_the_required_text() {
        let fonts = Fonts::noto_sans().unwrap();
        for weight in [Weight::Regular, Weight::Bold] {
            let missing: Vec<String> = required()
                .filter(|c| !fonts.has_glyph(*c, weight))
                .map(|c| format!("U+{:04X}", u32::from(c)))
                .collect();
            assert!(missing.is_empty(), "{weight:?}: {missing:?}");
        }
    }

    #[test]
    fn marks_are_not_glyphs_of_this_font() {
        // Drawn as shapes instead; text holding them is refused.
        let fonts = Fonts::noto_sans().unwrap();
        for c in "✓✗●←↑→↓⏎◀▶".chars() {
            assert!(
                !fonts.has_glyph(c, Weight::Regular),
                "U+{:04X}",
                u32::from(c)
            );
        }
    }

    #[test]
    fn the_arabic_and_hebrew_fonts_cover_their_scripts_in_both_weights() {
        let fonts = Fonts::noto_sans().unwrap();
        for weight in [Weight::Regular, Weight::Bold] {
            for (family, text) in [
                (Family::Arabic, required_arabic().collect::<Vec<_>>()),
                (Family::Hebrew, required_hebrew().collect::<Vec<_>>()),
            ] {
                let face = Face { family, weight };
                let missing: Vec<String> = text
                    .iter()
                    .filter(|c| fonts.face(face).charmap().map(**c) == 0)
                    .map(|c| format!("U+{:04X}", u32::from(*c)))
                    .collect();
                assert!(missing.is_empty(), "{face:?}: {missing:?}");
                // A character of the script is a glyph of the renderer.
                assert!(fonts.has_glyph(text[0], weight));
            }
        }
    }

    #[test]
    fn a_cluster_takes_the_first_face_that_covers_all_of_it() {
        let fonts = Fonts::noto_sans().unwrap();
        let face = |text: &str, prefer| fonts.covering(text, Weight::Regular, prefer);
        let latin = Some(Face {
            family: Family::Latin,
            weight: Weight::Regular,
        });
        let arabic = Some(Face {
            family: Family::Arabic,
            weight: Weight::Regular,
        });
        let hebrew = Some(Face {
            family: Family::Hebrew,
            weight: Weight::Regular,
        });
        assert_eq!(face("e\u{301}", None), latin);
        // A base and its marks stay in one font: shin with its dot and a
        // vowel, beh with a fatha.
        assert_eq!(face("\u{5E9}\u{5C1}\u{5B8}", None), hebrew);
        assert_eq!(face("\u{628}\u{64E}", None), arabic);
        // Common characters follow the preferred font when it has them.
        assert_eq!(face(" ", Some(Family::Arabic)), arabic);
        assert_eq!(face(" ", Some(Family::Hebrew)), hebrew);
        // Noto Sans Hebrew has no digits: they fall back to Noto Sans.
        assert_eq!(face("1", Some(Family::Hebrew)), latin);
        assert_eq!(face("\u{660}", Some(Family::Latin)), arabic);
        // Joiners and variation selectors need no glyph of their own.
        assert_eq!(face("\u{644}\u{200D}", None), arabic);
        // No embedded font draws CJK or emoji (UT-33 (C)).
        assert_eq!(face("\u{65E5}", None), None);
        assert_eq!(face("\u{1F600}", None), None);
    }

    #[test]
    fn the_fallback_notices_are_the_upstream_licences() {
        assert!(NOTO_SANS_ARABIC_NOTICE.starts_with(
            "Copyright 2022 The Noto Project Authors (https://github.com/notofonts/arabic)"
        ));
        assert!(NOTO_SANS_HEBREW_NOTICE.starts_with(
            "Copyright 2022 The Noto Project Authors (https://github.com/notofonts/hebrew)"
        ));
        for notice in [NOTO_SANS_ARABIC_NOTICE, NOTO_SANS_HEBREW_NOTICE] {
            assert!(notice.contains("SIL OPEN FONT LICENSE Version 1.1 - 26 February 2007"));
        }
        assert_eq!(NOTO_SANS_ARABIC_VERSION, "2.013");
        assert_eq!(NOTO_SANS_HEBREW_VERSION, "3.001");
    }

    #[test]
    fn each_listed_directory_holds_its_font_and_that_licence() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let families: Vec<&str> = FONT_NOTICES.iter().map(|notice| notice.family).collect();
        assert_eq!(
            families,
            ["Noto Sans", "Noto Sans Arabic", "Noto Sans Hebrew"]
        );
        for notice in FONT_NOTICES {
            let directory = root.join(notice.directory);
            assert!(directory.is_dir(), "{}", notice.directory);
            assert!(notice.directory.ends_with(&format!("-{}", notice.version)));
            let licence = std::fs::read_to_string(directory.join("OFL.txt")).unwrap();
            assert_eq!(licence, notice.licence, "{}", notice.directory);
            assert!(licence.contains("SIL OPEN FONT LICENSE Version 1.1 - 26 February 2007"));
            // The embedded font files are in that directory.
            let stem = notice.family.replace(' ', "");
            for weight in ["Regular", "Bold"] {
                assert!(directory.join(format!("{stem}-{weight}.ttf")).is_file());
            }
        }
        // Every embedded font is covered: the existing notices included.
        let licences: Vec<&str> = FONT_NOTICES.iter().map(|notice| notice.licence).collect();
        assert_eq!(
            licences,
            [
                NOTO_SANS_NOTICE,
                NOTO_SANS_ARABIC_NOTICE,
                NOTO_SANS_HEBREW_NOTICE
            ]
        );
    }

    #[test]
    fn the_notice_is_the_upstream_licence() {
        assert!(NOTO_SANS_NOTICE
            .starts_with("Copyright 2022 The Noto Project Authors (https://github.com/notofonts/latin-greek-cyrillic)"));
        assert!(NOTO_SANS_NOTICE.contains("SIL OPEN FONT LICENSE Version 1.1 - 26 February 2007"));
    }
}

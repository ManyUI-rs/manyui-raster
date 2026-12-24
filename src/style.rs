//! Colours, light and dark schemes, and the contrast check.

/// An sRGB colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Rgb(pub u8, pub u8, pub u8);

impl Rgb {
    /// As an XRGB8888 pixel value.
    pub const fn value(self) -> u32 {
        ((self.0 as u32) << 16) | ((self.1 as u32) << 8) | (self.2 as u32)
    }

    /// WCAG 2 relative luminance.
    pub fn luminance(self) -> f64 {
        fn channel(c: u8) -> f64 {
            let c = f64::from(c) / 255.0;
            if c <= 0.039_28 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        }
        0.2126 * channel(self.0) + 0.7152 * channel(self.1) + 0.0722 * channel(self.2)
    }

    /// WCAG 2 contrast ratio, from 1 to 21.
    pub fn contrast(self, other: Rgb) -> f64 {
        let (a, b) = (self.luminance(), other.luminance());
        let (light, dark) = if a > b { (a, b) } else { (b, a) };
        (light + 0.05) / (dark + 0.05)
    }
}

/// Least contrast of text with its background (WCAG 2, AA).
pub const TEXT_CONTRAST: f64 = 4.5;
/// Least contrast of the focus ring, borders and marks (WCAG 2, AA).
pub const MARK_CONTRAST: f64 = 3.0;

/// The colours of one scheme (UI-007..UI-010).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Scheme {
    pub background: Rgb,
    /// Header, footer, boxes and unfocused buttons.
    pub surface: Rgb,
    pub text: Rgb,
    pub muted: Rgb,
    /// Focused rows and buttons, selection marks, checks, progress: a
    /// colour for fills and marks, checked at [`MARK_CONTRAST`] against
    /// the background and the surface (WCAG 2, 1.4.11). Never text.
    pub accent: Rgb,
    /// Links: text, checked at [`TEXT_CONTRAST`] against the background
    /// and the surface.
    pub link: Rgb,
    /// Text on the accent.
    pub on_accent: Rgb,
    /// The focus ring.
    pub focus: Rgb,
    pub warning: Rgb,
    pub error: Rgb,
}

impl Scheme {
    /// The built-in light scheme; every pair passes.
    pub const fn light() -> Self {
        Self {
            background: Rgb(250, 250, 250),
            surface: Rgb(236, 238, 241),
            text: Rgb(28, 30, 33),
            muted: Rgb(84, 89, 95),
            accent: Rgb(0, 90, 158),
            link: Rgb(0, 90, 158),
            on_accent: Rgb(255, 255, 255),
            focus: Rgb(0, 90, 158),
            warning: Rgb(176, 80, 0),
            error: Rgb(180, 30, 30),
        }
    }

    /// The built-in dark scheme; every pair passes.
    pub const fn dark() -> Self {
        Self {
            background: Rgb(24, 26, 29),
            surface: Rgb(36, 39, 43),
            text: Rgb(236, 238, 241),
            muted: Rgb(170, 176, 184),
            accent: Rgb(110, 170, 240),
            link: Rgb(110, 170, 240),
            on_accent: Rgb(16, 20, 24),
            focus: Rgb(110, 170, 240),
            warning: Rgb(240, 170, 60),
            error: Rgb(240, 110, 110),
        }
    }

    /// Whether every pair the renderer draws passes its threshold.
    pub fn passes(&self) -> bool {
        self.failures() == 0
    }

    fn failures(&self) -> u32 {
        let text = |fg: Rgb, bg: Rgb| u32::from(fg.contrast(bg) < TEXT_CONTRAST);
        let mark = |fg: Rgb, bg: Rgb| u32::from(fg.contrast(bg) < MARK_CONTRAST);
        text(self.text, self.background)
            + text(self.text, self.surface)
            + text(self.muted, self.background)
            + text(self.muted, self.surface)
            + text(self.on_accent, self.accent)
            + text(self.link, self.background)
            + text(self.link, self.surface)
            + mark(self.focus, self.background)
            // Fills and marks, in the content and in the footer.
            + mark(self.accent, self.background)
            + mark(self.accent, self.surface)
            + mark(self.warning, self.background)
            + mark(self.warning, self.surface)
            + mark(self.error, self.background)
            + mark(self.error, self.surface)
            + mark(self.muted, self.background)
    }

    /// This scheme with every failing pair replaced by the built-in
    /// scheme's colours (light or dark, as the background): never a pair
    /// that fails. UI-008 makes the engine check the scheme already; this
    /// is a second line of defence.
    pub fn accessible(self) -> Self {
        let fallback = if self.background.luminance() > 0.18 {
            Self::light()
        } else {
            Self::dark()
        };
        let mut s = self;
        if s.text.contrast(s.background) < TEXT_CONTRAST
            || s.text.contrast(s.surface) < TEXT_CONTRAST
        {
            s.text = fallback.text;
            if s.text.contrast(s.background) < TEXT_CONTRAST
                || s.text.contrast(s.surface) < TEXT_CONTRAST
            {
                s.background = fallback.background;
                s.surface = fallback.surface;
            }
        }
        if s.muted.contrast(s.background) < TEXT_CONTRAST
            || s.muted.contrast(s.surface) < TEXT_CONTRAST
        {
            s.muted = fallback.muted;
            if s.muted.contrast(s.background) < TEXT_CONTRAST
                || s.muted.contrast(s.surface) < TEXT_CONTRAST
            {
                s.muted = s.text;
            }
        }
        if s.on_accent.contrast(s.accent) < TEXT_CONTRAST
            || s.accent.contrast(s.background) < MARK_CONTRAST
            || s.accent.contrast(s.surface) < MARK_CONTRAST
        {
            s.accent = fallback.accent;
            s.on_accent = fallback.on_accent;
        }
        if s.link.contrast(s.background) < TEXT_CONTRAST
            || s.link.contrast(s.surface) < TEXT_CONTRAST
        {
            s.link = fallback.link;
            if s.link.contrast(s.background) < TEXT_CONTRAST
                || s.link.contrast(s.surface) < TEXT_CONTRAST
            {
                s.link = s.text;
            }
        }
        if s.focus.contrast(s.background) < MARK_CONTRAST {
            s.focus = fallback.focus;
        }
        if s.warning.contrast(s.background) < MARK_CONTRAST
            || s.warning.contrast(s.surface) < MARK_CONTRAST
        {
            s.warning = fallback.warning;
        }
        if s.error.contrast(s.background) < MARK_CONTRAST
            || s.error.contrast(s.surface) < MARK_CONTRAST
        {
            s.error = fallback.error;
        }
        if s.passes() {
            s
        } else {
            fallback
        }
    }
}

/// The colours of the twelve tone categories (MUI-030), in both schemes.
/// Black text reads on each at more than 5:1. Chosen so that, with
/// [`NEUTRAL_TONE`], [`WARNING_TONE`] and both built-in backgrounds, any
/// two stay at least 14 apart (CIE76 ΔE) in normal vision and under
/// simulated protanopia, deuteranopia and tritanopia (Machado 2009,
/// severity 1): the indicative criterion of A11Y-003. A tone never carries
/// a meaning colour alone gives: labels, the selection's name and the
/// equivalent say it.
pub const TONE_COLOURS: [Rgb; manyui_core::TONE_CATEGORIES as usize] = [
    Rgb(24, 136, 255),
    Rgb(248, 224, 16),
    Rgb(104, 192, 136),
    Rgb(248, 40, 192),
    Rgb(152, 160, 240),
    Rgb(232, 160, 88),
    Rgb(152, 248, 160),
    Rgb(232, 176, 232),
    Rgb(104, 144, 112),
    Rgb(240, 40, 88),
    Rgb(152, 120, 32),
    Rgb(32, 255, 192),
];

/// The colour of [`manyui_core::Tone::Neutral`] files.
pub const NEUTRAL_TONE: Rgb = Rgb(168, 168, 168);

/// The colour of [`manyui_core::Tone::Warning`] files.
pub const WARNING_TONE: Rgb = Rgb(255, 140, 0);

/// A tone's colour (MUI-030); a category beyond the twelve, which
/// validation refuses, is drawn as the last one.
pub fn tone_colour(tone: manyui_core::Tone) -> Rgb {
    match tone {
        manyui_core::Tone::Category(n) => TONE_COLOURS[usize::from(n).min(TONE_COLOURS.len() - 1)],
        manyui_core::Tone::Neutral => NEUTRAL_TONE,
        manyui_core::Tone::Warning => WARNING_TONE,
    }
}

/// Black or white, whichever reads better on `background`.
// Ported from manyui-slint theme.rs (gui-slint c6f3072), relicensed under MIT by its sole author Sébastien Celles on 2026-12-24.
pub fn text_on(background: Rgb) -> Rgb {
    let (black, white) = (Rgb(0, 0, 0), Rgb(255, 255, 255));
    if black.contrast(background) >= white.contrast(background) {
        black
    } else {
        white
    }
}

/// What the renderer draws a document with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Style {
    /// The chosen scheme; failing pairs are replaced when the renderer is
    /// made ([`Scheme::accessible`]).
    pub scheme: Scheme,
    /// The product name shown in the header, if any. Public text.
    pub product: Option<String>,
    /// The product's logo as SVG, shown in the header, if any; at most
    /// [`crate::MAX_LOGO_BYTES`]. Nothing it refers to is loaded.
    pub logo_svg: Option<Vec<u8>>,
}

impl Style {
    pub fn light() -> Self {
        Self {
            scheme: Scheme::light(),
            product: None,
            logo_svg: None,
        }
    }

    pub fn dark() -> Self {
        Self {
            scheme: Scheme::dark(),
            product: None,
            logo_svg: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn built_in_schemes_pass() {
        assert!(Scheme::light().passes());
        assert!(Scheme::dark().passes());
        assert_eq!(Scheme::light().accessible(), Scheme::light());
        assert_eq!(Scheme::dark().accessible(), Scheme::dark());
    }

    #[test]
    fn failing_pairs_are_replaced_and_passing_ones_kept() {
        let mut scheme = Scheme::light();
        scheme.text = Rgb(200, 200, 200);
        scheme.accent = Rgb(120, 0, 120);
        let fixed = scheme.accessible();
        assert!(fixed.passes());
        assert_eq!(fixed.text, Scheme::light().text);
        // A brand accent that passes is kept.
        assert_eq!(fixed.accent, Rgb(120, 0, 120));
    }

    #[test]
    fn an_accent_is_a_mark_and_a_link_is_text() {
        // KmsConsole's dark scheme: the teal accent is 3.44:1 on the
        // background, enough for fills and marks, and is kept.
        let mut scheme = Scheme::dark();
        scheme.background = Rgb(0x0e, 0x1b, 0x1d);
        scheme.surface = Rgb(0x0e, 0x1b, 0x1d);
        scheme.accent = Rgb(0x06, 0x7b, 0x77);
        scheme.on_accent = Rgb(255, 255, 255);
        scheme.link = Rgb(0x6f, 0xd8, 0xcd);
        let contrast = scheme.accent.contrast(scheme.background);
        assert!(
            (MARK_CONTRAST..TEXT_CONTRAST).contains(&contrast),
            "{contrast}"
        );
        assert!(scheme.passes());
        assert_eq!(scheme.accessible(), scheme);
        // The same colour as a link is too light for text: only the link
        // is replaced.
        scheme.link = scheme.accent;
        assert!(!scheme.passes());
        let fixed = scheme.accessible();
        assert!(fixed.passes());
        assert_eq!(fixed.accent, Rgb(0x06, 0x7b, 0x77));
        assert_eq!(fixed.link, Scheme::dark().link);
    }

    #[test]
    fn an_accent_below_three_to_one_is_replaced() {
        let mut scheme = Scheme::light();
        scheme.accent = Rgb(150, 190, 230);
        scheme.on_accent = Rgb(0, 0, 0);
        assert!(scheme.accent.contrast(scheme.background) < MARK_CONTRAST);
        let fixed = scheme.accessible();
        assert!(fixed.passes());
        assert_eq!(fixed.accent, Scheme::light().accent);
        assert_eq!(fixed.link, Scheme::light().link);
    }

    #[test]
    fn a_scheme_failing_everywhere_becomes_the_built_in_one() {
        let grey = Rgb(128, 128, 128);
        let scheme = Scheme {
            background: grey,
            surface: grey,
            text: grey,
            muted: grey,
            accent: grey,
            link: grey,
            on_accent: grey,
            focus: grey,
            warning: grey,
            error: grey,
        };
        assert!(scheme.accessible().passes());
    }

    /// CIE L*a*b* (D65) of linear RGB.
    fn lab([r, g, b]: [f64; 3]) -> [f64; 3] {
        let x = (0.4124 * r + 0.3576 * g + 0.1805 * b) / 0.950_47;
        let y = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        let z = (0.0193 * r + 0.1192 * g + 0.9505 * b) / 1.088_83;
        let f = |t: f64| {
            if t > 0.008_856 {
                t.cbrt()
            } else {
                7.787 * t + 16.0 / 116.0
            }
        };
        let (fx, fy, fz) = (f(x), f(y), f(z));
        [116.0 * fy - 16.0, 500.0 * (fx - fy), 200.0 * (fy - fz)]
    }

    fn linear(colour: Rgb) -> [f64; 3] {
        let channel = |c: u8| {
            let c = f64::from(c) / 255.0;
            if c <= 0.040_45 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        [channel(colour.0), channel(colour.1), channel(colour.2)]
    }

    #[test]
    fn tile_tones_stay_apart_under_colour_vision_deficiencies() {
        // Machado, Oliveira and Fernandes (2009), severity 1.
        const NORMAL: [[f64; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        const PROTAN: [[f64; 3]; 3] = [
            [0.152_286, 1.052_583, -0.204_868],
            [0.114_503, 0.786_281, 0.099_216],
            [-0.003_882, -0.048_116, 1.051_998],
        ];
        const DEUTAN: [[f64; 3]; 3] = [
            [0.367_322, 0.860_646, -0.227_968],
            [0.280_085, 0.672_501, 0.047_413],
            [-0.011_820, 0.042_940, 0.968_881],
        ];
        const TRITAN: [[f64; 3]; 3] = [
            [1.255_528, -0.076_749, -0.178_779],
            [-0.078_411, 0.930_809, 0.147_602],
            [0.004_733, 0.691_367, 0.303_900],
        ];
        let mut colours = TONE_COLOURS.to_vec();
        colours.extend([
            NEUTRAL_TONE,
            WARNING_TONE,
            Scheme::light().background,
            Scheme::dark().background,
        ]);
        for matrix in [NORMAL, PROTAN, DEUTAN, TRITAN] {
            let seen: Vec<[f64; 3]> = colours
                .iter()
                .map(|colour| {
                    let c = linear(*colour);
                    let row =
                        |r: [f64; 3]| (r[0] * c[0] + r[1] * c[1] + r[2] * c[2]).clamp(0.0, 1.0);
                    lab([row(matrix[0]), row(matrix[1]), row(matrix[2])])
                })
                .collect();
            for (i, a) in seen.iter().enumerate() {
                for (j, b) in seen.iter().enumerate().skip(i + 1) {
                    let distance =
                        ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2))
                            .sqrt();
                    assert!(distance >= 14.0, "{i} and {j}: {distance:.1}");
                }
            }
        }
        // Labels are black on every tone, at more than the text contrast.
        for colour in TONE_COLOURS.iter().chain([&NEUTRAL_TONE, &WARNING_TONE]) {
            assert_eq!(text_on(*colour), Rgb(0, 0, 0));
            assert!(Rgb(0, 0, 0).contrast(*colour) >= 5.0, "{colour:?}");
        }
        assert_eq!(
            tone_colour(manyui_core::Tone::Category(11)),
            TONE_COLOURS[11]
        );
        assert_eq!(
            tone_colour(manyui_core::Tone::Category(200)),
            TONE_COLOURS[11]
        );
    }

    #[test]
    fn contrast_is_symmetric_and_bounded() {
        let black = Rgb(0, 0, 0);
        let white = Rgb(255, 255, 255);
        assert!((black.contrast(white) - 21.0).abs() < 1e-9);
        assert!((white.contrast(black) - 21.0).abs() < 1e-9);
        assert!((white.contrast(white) - 1.0).abs() < 1e-9);
    }
}

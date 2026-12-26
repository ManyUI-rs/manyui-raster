//! Instruments from anywidget-instruments (MUI-056, stage 1: display only).
//!
//! Each stage-1 kind is drawn natively from its traits, as shapes, in the
//! scheme's colours: never a colour from the traits, which a document does
//! not carry. Ranges are drawn by role, and by shape as well as colour: a
//! `Normal` range solid and thin, a `Warning` range dashed, an `Alarm`
//! range solid and thick. Limits (`lolo`, `lo`, `hi`, `hihi`) and markers
//! are marks across the scale; the renderer computes no alarm. The value
//! is always written as text too: the host's `display` when given, else
//! the value with as many decimals as `step` has (a sevensegment's
//! `decimals`), or at most three when `step` is 0, then the unit. The
//! host's text equivalent is written under the instrument, since it states
//! what the host derived (an alarm, a stale reading), unless, trimmed, it
//! only repeats the value written.
//!
//! An instrument whose kind this version does not draw, whose minimum box
//! is wider than the column, or a stack light with a tier that has no
//! label (a lamp's colour alone never says what it stands for; in the dark
//! scheme the accent and the focus colour are both blue), is drawn as its
//! text equivalent in a box instead, and reported ([`super::Plan::fallbacks`]); the frame is never
//! refused for it. A sparkline is never drawn, not even in a KPI tile: its
//! history is the browser's.
//!
//! In a right-to-left document, instruments stay physical (UT-20): a dial,
//! a bar or a bar graph is drawn as in a left-to-right one, filling from
//! left to right as on a real panel, with the labels beside its marks
//! where they are. Only the name, the value and the text written above and
//! under it, and the text equivalent drawn instead, follow the text
//! direction and end at the column's right edge.

use manyui_core::{
    instrument_text, InstrumentKind, NonFinite, Range, RangeRole, Stroke, StrokePoint, TraitValue,
};

use super::{Builder, Direction, MarkKind, Op};
use crate::font::Weight;
use crate::style::{Rgb, Scheme};
use crate::DrawError;

type Traits = [(String, TraitValue)];

/// Shown for a value that cannot be written: an en dash.
const NO_VALUE: &str = "\u{2013}";

fn trait_value<'t>(traits: &'t Traits, name: &str) -> Option<&'t TraitValue> {
    traits
        .iter()
        .find(|(trait_name, _)| trait_name == name)
        .map(|(_, value)| value)
}

fn number(traits: &Traits, name: &str) -> Option<f64> {
    match trait_value(traits, name) {
        Some(TraitValue::Number(value)) => Some(*value),
        _ => None,
    }
}

fn text_trait<'t>(traits: &'t Traits, name: &str) -> Option<&'t str> {
    match trait_value(traits, name) {
        Some(TraitValue::Text(text)) => Some(text.as_str()),
        _ => None,
    }
}

fn items<'t>(traits: &'t Traits, name: &str) -> &'t [TraitValue] {
    match trait_value(traits, name) {
        Some(TraitValue::Array(items)) => items,
        _ => &[],
    }
}

/// A stack light's tiers, top first: `tiers`, else red, amber, green.
fn tiers(traits: &Traits) -> Vec<&str> {
    match trait_value(traits, "tiers") {
        Some(TraitValue::Array(tiers)) => tiers
            .iter()
            .filter_map(|tier| match tier {
                TraitValue::Text(tier) => Some(tier.as_str()),
                _ => None,
            })
            .collect(),
        _ => vec!["red", "amber", "green"],
    }
}

/// The colour of a stack light's tier, by its name: red and amber are the
/// scheme's error and warning, green, blue and white signal colours of the
/// renderer's own, for a light or a dark background, so that no two named
/// tiers look alike (a scheme's accent and focus are often both blue). The
/// document names a tier, never a colour. An unknown tier is muted.
fn tier_colour(tier: &str, s: Scheme) -> Rgb {
    let light = s.background.luminance() >= 0.5;
    match (tier, light) {
        ("red", _) => s.error,
        ("amber", _) => s.warning,
        ("green", true) => Rgb(0, 128, 40),
        ("green", false) => Rgb(80, 200, 110),
        ("blue", true) => Rgb(0, 80, 200),
        ("blue", false) => Rgb(100, 160, 255),
        ("white", true) => Rgb(110, 116, 124),
        ("white", false) => Rgb(236, 238, 241),
        _ => s.muted,
    }
}

/// Whether every tier of a stack light has a non-empty label.
fn tiers_named(traits: &Traits) -> bool {
    let labels = items(traits, "labels");
    (0..tiers(traits).len()).all(|index| {
        matches!(labels.get(index), Some(TraitValue::Text(label)) if !label.trim().is_empty())
    })
}

/// A trait value as a number: finite, or an infinity; `None` for NaN, a
/// null or anything else.
fn reading(value: Option<&TraitValue>) -> Option<f64> {
    match value {
        Some(TraitValue::Number(value)) => Some(*value),
        Some(TraitValue::NonFinite(NonFinite::Inf)) => Some(f64::INFINITY),
        Some(TraitValue::NonFinite(NonFinite::NegInf)) => Some(f64::NEG_INFINITY),
        _ => None,
    }
}

/// The scale's bounds: `min` and `max`, or the contract's defaults.
fn bounds(kind: InstrumentKind, traits: &Traits) -> (f64, f64) {
    let (min, max) = match kind {
        InstrumentKind::Thermometer => (-20.0, 120.0),
        InstrumentKind::Sevensegment => (-1e9, 1e9),
        _ => (0.0, 100.0),
    };
    (
        number(traits, "min").unwrap_or(min),
        number(traits, "max").unwrap_or(max),
    )
}

/// Where `value` falls on the scale, from 0 to 1, clamped; `None` for NaN
/// or a scale that does not grow. A logarithmic scale needs a positive
/// minimum, else it is drawn linear.
pub(crate) fn fraction(value: f64, (min, max): (f64, f64), log: bool) -> Option<f32> {
    if value.is_nan() || max <= min {
        return None;
    }
    let t = if log && min > 0.0 {
        if value > 0.0 {
            (value.ln() - min.ln()) / (max.ln() - min.ln())
        } else {
            0.0
        }
    } else {
        (value - min) / (max - min)
    };
    Some(t.clamp(0.0, 1.0) as f32)
}

/// How many decimals `step` has, at most 6.
fn decimals_of(step: f64) -> usize {
    format!("{step}")
        .split_once('.')
        .map_or(0, |(_, decimals)| decimals.len())
        .min(6)
}

/// `value` with `decimals` decimals, or with at most three and no
/// trailing zero; an en dash when it is not finite.
pub(crate) fn format_number(value: f64, decimals: Option<usize>) -> String {
    if !value.is_finite() {
        return NO_VALUE.to_owned();
    }
    let text = match decimals {
        Some(decimals) => format!("{value:.decimals$}"),
        None => {
            let text = format!("{value:.3}");
            text.trim_end_matches('0').trim_end_matches('.').to_owned()
        }
    };
    if text
        .trim_start_matches('-')
        .chars()
        .all(|c| c == '0' || c == '.')
    {
        text.trim_start_matches('-').to_owned()
    } else {
        text
    }
}

fn decimals(kind: InstrumentKind, traits: &Traits) -> Option<usize> {
    match kind {
        InstrumentKind::Sevensegment => {
            Some(number(traits, "decimals").map_or(1, |decimals| decimals.clamp(0.0, 6.0) as usize))
        }
        _ => number(traits, "step")
            .filter(|step| *step > 0.0)
            .map(decimals_of),
    }
}

fn with_unit(number: String, kind: InstrumentKind, traits: &Traits) -> String {
    let default = if kind == InstrumentKind::Thermometer {
        "\u{B0}C"
    } else {
        ""
    };
    let unit = text_trait(traits, "unit").unwrap_or(default);
    if unit.is_empty() {
        number
    } else {
        format!("{number} {unit}")
    }
}

/// The value as text, for a kind with one numeric value: the host's
/// `display` when given. `None` for an LED, a stack light or a bar graph,
/// whose value is not one number.
pub(crate) fn value_text(
    kind: InstrumentKind,
    traits: &Traits,
    display: Option<&str>,
) -> Option<String> {
    if let Some(display) = display {
        return Some(display.to_owned());
    }
    match kind {
        InstrumentKind::Led | InstrumentKind::Stacklight | InstrumentKind::Bargraph => None,
        _ => {
            let number = reading(trait_value(traits, "value"))
                .map_or(NO_VALUE.to_owned(), |value| {
                    format_number(value, decimals(kind, traits))
                });
            Some(with_unit(number, kind, traits))
        }
    }
}

/// The text beside each bar of a bar graph, in order: `{name}{separator}`
/// then the value with its unit, or the value alone for a bar without a
/// name; an en dash for a value that cannot be written.
pub(crate) fn bar_texts(traits: &Traits, separator: &str) -> Vec<String> {
    let kind = InstrumentKind::Bargraph;
    let names = items(traits, "bars");
    items(traits, "value")
        .iter()
        .enumerate()
        .map(|(index, value)| {
            let number = reading(Some(value)).map_or(NO_VALUE.to_owned(), |value| {
                format_number(value, decimals(kind, traits))
            });
            let number = with_unit(number, kind, traits);
            match names.get(index) {
                Some(TraitValue::Text(name)) if !name.is_empty() => {
                    format!("{name}{separator}{number}")
                }
                _ => number,
            }
        })
        .collect()
}

/// A KPI tile's difference from its target: the value minus `target`,
/// when both are finite.
fn kpi_difference(traits: &Traits) -> Option<f64> {
    reading(trait_value(traits, "value"))
        .filter(|value| value.is_finite())
        .zip(number(traits, "target"))
        .map(|(value, target)| value - target)
        .filter(|difference| difference.is_finite())
}

/// A KPI tile's difference from its target as text: `+`, a minus sign
/// (U+2212) or nothing, the difference's magnitude and the unit.
pub(crate) fn kpi_difference_text(traits: &Traits) -> Option<String> {
    let difference = kpi_difference(traits)?;
    let kind = InstrumentKind::Kpitile;
    let number = format_number(difference.abs(), decimals(kind, traits));
    let sign = if difference > 0.0 {
        "+"
    } else if difference < 0.0 {
        "\u{2212}"
    } else {
        ""
    };
    Some(with_unit(format!("{sign}{number}"), kind, traits))
}

/// The narrowest column an instrument is drawn in, at scale 1.
fn minimum_width(kind: InstrumentKind) -> Option<f32> {
    Some(match kind {
        InstrumentKind::Gauge
        | InstrumentKind::Meter
        | InstrumentKind::Dial
        | InstrumentKind::Bargraph
        | InstrumentKind::Fillslide
        | InstrumentKind::Kpitile => 200.0,
        InstrumentKind::Sevensegment | InstrumentKind::Analogindicator => 160.0,
        InstrumentKind::Tank | InstrumentKind::Thermometer => 80.0,
        InstrumentKind::Led => 24.0,
        InstrumentKind::Stacklight => 48.0,
        _ => return None,
    })
}

fn at(x: f32, y: f32) -> StrokePoint {
    StrokePoint { x, y, width: 1.0 }
}

/// A point at `radius` and `degrees` (clockwise on screen, from +x) around
/// (`cx`, `cy`), in the area's own coordinates.
fn polar(cx: f32, cy: f32, radius: f32, degrees: f32) -> StrokePoint {
    let angle = degrees.to_radians();
    at(cx + radius * angle.cos(), cy + radius * angle.sin())
}

/// An arc from `from` to `to` degrees, a point every 3 degrees at most.
fn arc(cx: f32, cy: f32, radius: f32, from: f32, to: f32) -> Stroke {
    let steps = (((to - from).abs() / 3.0).ceil() as usize).max(1);
    Stroke {
        points: (0..=steps)
            .map(|step| {
                let degrees = from + (to - from) * step as f32 / steps as f32;
                polar(cx, cy, radius, degrees)
            })
            .collect(),
    }
}

/// An arc as dashes of 6 degrees with gaps of 4.
fn dashed_arc(cx: f32, cy: f32, radius: f32, from: f32, to: f32) -> Vec<Stroke> {
    let mut dashes = Vec::new();
    let mut start = from;
    while start < to {
        dashes.push(arc(cx, cy, radius, start, (start + 6.0).min(to)));
        start += 10.0;
    }
    dashes
}

/// A radial line at `degrees`, from `inner` to `outer` radius.
fn radial(cx: f32, cy: f32, (inner, outer): (f32, f32), degrees: f32) -> Stroke {
    Stroke {
        points: vec![polar(cx, cy, inner, degrees), polar(cx, cy, outer, degrees)],
    }
}

impl Builder<'_, '_> {
    fn px(&self, at_one: f32) -> i32 {
        (at_one * self.m.factor).round().max(1.0) as i32
    }

    fn role_ink(&self, role: RangeRole) -> Rgb {
        match role {
            RangeRole::Normal => self.s.accent,
            RangeRole::Warning => self.s.warning,
            RangeRole::Alarm => self.s.error,
        }
    }

    /// Strokes of one width in the area `(x, y, w, h)`.
    fn strokes(&mut self, area: (i32, i32, i32, i32), strokes: Vec<Stroke>, width: f32, ink: Rgb) {
        if strokes.is_empty() {
            return;
        }
        let (x, y, w, h) = area;
        self.ops.push(Op::Strokes {
            x,
            y,
            w,
            h,
            strokes,
            widths: (width, width),
            ink,
            id: None,
        });
    }

    /// A filled disc of `diameter` pixels centred in a square at `(x, y)`.
    fn disc(&mut self, x: i32, y: i32, diameter: i32, ink: Rgb) {
        let dot = Stroke {
            points: vec![at(0.5, 0.5)],
        };
        self.strokes((x, y, diameter, diameter), vec![dot], diameter as f32, ink);
    }

    /// An instrument (MUI-056): its name, the instrument drawn from its
    /// traits with its value as text, then the host's text equivalent.
    pub(super) fn instrument(
        &mut self,
        id: &str,
        kind: InstrumentKind,
        (name, text, display): (&str, &str, Option<&str>),
        ranges: &[Range],
        traits: &Traits,
    ) -> Result<(), DrawError> {
        let fits = minimum_width(kind).is_some_and(|width| self.px(width) <= self.w);
        // A stack light tier is never drawn without its name: a lamp's
        // colour alone does not say what it stands for.
        let named = kind != InstrumentKind::Stacklight || tiers_named(traits);
        if !fits || !named {
            let mark = self.mark();
            self.instrument_fallback(id, kind, name, text)?;
            self.mirror_since(mark);
            return Ok(());
        }
        let (m, s) = (self.m, self.s);
        self.text_block(name, Weight::Regular, m.body, s.muted)?;
        let value = value_text(kind, traits, display);
        match kind {
            InstrumentKind::Gauge | InstrumentKind::Meter | InstrumentKind::Dial => {
                self.dial(kind, ranges, traits);
            }
            InstrumentKind::Tank | InstrumentKind::Thermometer => {
                self.vertical(kind, ranges, traits);
            }
            InstrumentKind::Fillslide if text_trait(traits, "orientation") == Some("vertical") => {
                self.vertical(kind, ranges, traits);
            }
            InstrumentKind::Fillslide => {
                let t = self.fraction_of(kind, traits);
                let width = self.w.min(self.px(320.0));
                let (x, y, h) = (self.x, self.y, self.px(24.0));
                self.bar((x, y, width, h), t, kind, ranges, traits);
                self.y += h + self.px(8.0) + m.unit;
            }
            InstrumentKind::Bargraph => self.bargraph(kind, display, ranges, traits)?,
            InstrumentKind::Led => self.led(traits, display)?,
            InstrumentKind::Stacklight => self.stacklight(traits)?,
            InstrumentKind::Sevensegment | InstrumentKind::Analogindicator => {
                let digits = value.clone().unwrap_or_else(|| NO_VALUE.to_owned());
                self.digits(&digits)?;
                if kind == InstrumentKind::Analogindicator {
                    let t = self.fraction_of(kind, traits);
                    let width = self.w.min(self.px(320.0));
                    let (x, y, h) = (self.x, self.y, self.px(12.0));
                    self.bar((x, y, width, h), t, kind, ranges, traits);
                    self.y += h + self.px(8.0) + m.unit;
                }
            }
            InstrumentKind::Kpitile => {
                let shown = value.clone().unwrap_or_else(|| NO_VALUE.to_owned());
                self.kpi(&shown, traits)?;
            }
            _ => {}
        }
        // Kinds that already wrote their value (as digits, beside an LED,
        // above bars) do not write it again.
        let written = matches!(
            kind,
            InstrumentKind::Sevensegment
                | InstrumentKind::Analogindicator
                | InstrumentKind::Kpitile
                | InstrumentKind::Led
                | InstrumentKind::Bargraph
        );
        // The host's text is not written when it only repeats the value.
        let repeats = value.as_deref().map(str::trim) == Some(text.trim());
        if let Some(value) = value.filter(|_| !written) {
            self.text_block(&value, Weight::Bold, m.heading, s.text)?;
        }
        if repeats {
            return Ok(());
        }
        self.text_block(text, Weight::Regular, m.body, s.text)
    }

    fn fraction_of(&self, kind: InstrumentKind, traits: &Traits) -> Option<f32> {
        let log = text_trait(traits, "scale") == Some("log");
        reading(trait_value(traits, "value"))
            .and_then(|value| fraction(value, bounds(kind, traits), log))
    }

    /// The text equivalent in a box, for an instrument not drawn.
    fn instrument_fallback(
        &mut self,
        id: &str,
        kind: InstrumentKind,
        name: &str,
        text: &str,
    ) -> Result<(), DrawError> {
        let (m, s) = (self.m, self.s);
        let shown = instrument_text(self.labels, name, text);
        let lines = self.lines(Weight::Regular, m.body, &shown, self.w - 2 * m.unit)?;
        let height = lines.len() as i32 * m.body_line.height + 2 * m.unit;
        self.ops.push(Op::RoundRect {
            x: self.x,
            y: self.y,
            w: self.w,
            h: height,
            radius: m.radius,
            colour: s.surface,
        });
        let (x, y) = (self.x + m.unit, self.y + m.unit);
        self.emit(lines, x, y, Weight::Regular, m.body, s.text);
        self.y += height + m.unit;
        self.fallbacks.push((id.to_owned(), kind));
        Ok(())
    }

    /// A gauge, a meter or a dial: an arc scale with ticks, ranges and
    /// limit marks, and a needle.
    fn dial(&mut self, kind: InstrumentKind, ranges: &[Range], traits: &Traits) {
        let s = self.s;
        let side = self.px(160.0);
        let semicircular = text_trait(traits, "variant") == Some("semicircular");
        let (from, sweep, (cx, cy), radius) = match kind {
            InstrumentKind::Gauge if semicircular => (180.0, 180.0, (0.5, 0.7), 0.44),
            InstrumentKind::Meter => {
                let sweep = number(traits, "angle_range").unwrap_or(90.0) as f32;
                (270.0 - sweep / 2.0, sweep, (0.5, 0.8), 0.45)
            }
            _ => {
                let default = if kind == InstrumentKind::Dial {
                    300.0
                } else {
                    270.0
                };
                let sweep = number(traits, "angle_range").unwrap_or(default) as f32;
                (90.0 + (360.0 - sweep) / 2.0, sweep, (0.5, 0.5), 0.42)
            }
        };
        // The square's rows the arc and its outer marks use, so that a
        // half or narrow arc takes no room above or below it.
        let ys: Vec<f32> = arc(cx, cy, radius, from, from + sweep)
            .points
            .iter()
            .map(|point| point.y)
            .collect();
        let top = (ys.iter().copied().fold(cy, f32::min) - 0.08).max(0.0);
        let bottom = (ys.iter().copied().fold(cy + 0.03, f32::max) + 0.08).min(1.0);
        let shift = (top * side as f32).round() as i32;
        let area = (self.x, self.y - shift, side, side);
        let log = text_trait(traits, "scale") == Some("log");
        let scale = bounds(kind, traits);
        let angle = |value: f64| fraction(value, scale, log).map(|t| from + sweep * t);
        let unit = side as f32 / 100.0;
        // The track.
        let track = arc(cx, cy, radius, from, from + sweep);
        self.strokes(area, vec![track], (unit * 1.2).max(1.0), s.muted);
        // Ranges just inside the track, by role and by shape.
        for range in ranges {
            let (Some(start), Some(end)) = (angle(range.from), angle(range.to)) else {
                continue;
            };
            let r = radius - 0.06;
            let ink = self.role_ink(range.role);
            match range.role {
                RangeRole::Normal => {
                    self.strokes(area, vec![arc(cx, cy, r, start, end)], unit * 2.0, ink);
                }
                RangeRole::Warning => {
                    self.strokes(area, dashed_arc(cx, cy, r, start, end), unit * 4.0, ink);
                }
                RangeRole::Alarm => {
                    self.strokes(area, vec![arc(cx, cy, r, start, end)], unit * 5.0, ink);
                }
            }
        }
        // Ticks outside the track.
        let ticks = number(traits, "ticks").map_or(5, |ticks| ticks.clamp(1.0, 50.0) as usize);
        let marks: Vec<Stroke> = (0..=ticks)
            .map(|tick| {
                let degrees = from + sweep * tick as f32 / ticks as f32;
                radial(cx, cy, (radius, radius + 0.05), degrees)
            })
            .collect();
        self.strokes(area, marks, (unit * 0.8).max(1.0), s.muted);
        // Limits across the track: the outer ones longer.
        let mut limits = Vec::new();
        for (name, outer) in [("lolo", 0.06), ("lo", 0.03), ("hi", 0.03), ("hihi", 0.06)] {
            if let Some(degrees) = number(traits, name).and_then(angle) {
                limits.push(radial(cx, cy, (radius - 0.09, radius + outer), degrees));
            }
        }
        self.strokes(area, limits, (unit * 1.2).max(1.0), s.text);
        if let Some(degrees) = number(traits, "setpoint").and_then(angle) {
            let mark = radial(cx, cy, (radius + 0.01, radius + 0.07), degrees);
            self.strokes(area, vec![mark], unit * 3.0, s.accent);
        }
        // The needle and its hub.
        if let Some(degrees) = reading(trait_value(traits, "value")).and_then(angle) {
            let needle = Stroke {
                points: vec![at(cx, cy), polar(cx, cy, radius - 0.08, degrees)],
            };
            self.strokes(area, vec![needle], unit * 2.0, s.text);
        }
        let hub = (unit * 8.0).round() as i32;
        let hub_x = self.x + (cx * side as f32).round() as i32 - hub / 2;
        let hub_y = area.1 + (cy * side as f32).round() as i32 - hub / 2;
        self.disc(hub_x, hub_y, hub, s.text);
        let used = ((bottom - top) * side as f32).round() as i32;
        self.y += used + self.m.unit;
    }

    /// A tank, a thermometer or a vertical fill: a vertical body filled
    /// from the bottom, ranges in a band on its left, limits and markers
    /// across it, ticks on its right.
    fn vertical(&mut self, kind: InstrumentKind, ranges: &[Range], traits: &Traits) {
        let (m, s) = (self.m, self.s);
        let band = self.px(8.0);
        let gap = self.px(4.0);
        let height = self.px(200.0);
        let thermometer = kind == InstrumentKind::Thermometer;
        let body_w = if thermometer {
            self.px(16.0)
        } else {
            self.px(56.0)
        };
        let bulb = if thermometer { self.px(32.0) } else { 0 };
        let body_x = self.x + band + gap + (bulb - body_w).max(0) / 2;
        let top = self.y;
        let tube_h = height - bulb / 2;
        let b = m.border;
        self.ops.push(Op::RoundRect {
            x: body_x,
            y: top,
            w: body_w,
            h: tube_h,
            radius: m.radius.min(body_w as f32 / 2.0),
            colour: s.muted,
        });
        self.ops.push(Op::Rect {
            x: body_x + b,
            y: top + b,
            w: body_w - 2 * b,
            h: tube_h - 2 * b,
            colour: s.surface,
        });
        let log = text_trait(traits, "scale") == Some("log");
        let scale = bounds(kind, traits);
        let inner = tube_h - 2 * b;
        // Pixel row of a value, from the bottom of the inside.
        let row = |value: f64| {
            fraction(value, scale, log).map(|t| top + b + inner - (t * inner as f32).round() as i32)
        };
        if let Some(y) = reading(trait_value(traits, "value")).and_then(row) {
            self.ops.push(Op::Rect {
                x: body_x + b,
                y,
                w: body_w - 2 * b,
                h: top + b + inner - y,
                colour: s.accent,
            });
        }
        if thermometer {
            let bulb_x = self.x + band + gap;
            let bulb_y = top + height - bulb;
            self.disc(bulb_x, bulb_y, bulb, s.muted);
            self.disc(bulb_x + b, bulb_y + b, bulb - 2 * b, s.accent);
        }
        // Ranges in the band, by role and by shape.
        for range in ranges {
            let (Some(low), Some(high)) = (row(range.from), row(range.to)) else {
                continue;
            };
            let ink = self.role_ink(range.role);
            match range.role {
                RangeRole::Normal => self.ops.push(Op::Rect {
                    x: self.x + band - self.px(3.0),
                    y: high,
                    w: self.px(3.0),
                    h: (low - high).max(1),
                    colour: ink,
                }),
                RangeRole::Warning => {
                    let (dash, step) = (self.px(6.0), self.px(10.0));
                    let mut y = high;
                    while y < low {
                        self.ops.push(Op::Rect {
                            x: self.x,
                            y,
                            w: band,
                            h: dash.min(low - y),
                            colour: ink,
                        });
                        y += step;
                    }
                }
                RangeRole::Alarm => self.ops.push(Op::Rect {
                    x: self.x,
                    y: high,
                    w: band,
                    h: (low - high).max(1),
                    colour: ink,
                }),
            }
        }
        // Limits across the body, markers in the muted colour.
        let line = self.px(2.0);
        for name in ["lolo", "lo", "hi", "hihi"] {
            if let Some(y) = number(traits, name).and_then(row) {
                self.ops.push(Op::Rect {
                    x: body_x - gap,
                    y: y - line / 2,
                    w: body_w + 2 * gap,
                    h: line,
                    colour: s.text,
                });
            }
        }
        for marker in items(traits, "markers") {
            if let Some(y) = reading(Some(marker)).and_then(row) {
                self.ops.push(Op::Rect {
                    x: body_x,
                    y: y - line / 2,
                    w: body_w,
                    h: line,
                    colour: s.muted,
                });
            }
        }
        let ticks = number(traits, "ticks").map_or(5, |ticks| ticks.clamp(1.0, 50.0) as i32);
        let tick_x = body_x + body_w + gap;
        for tick in 0..=ticks {
            let y = top + b + inner - inner * tick / ticks;
            self.ops.push(Op::Rect {
                x: tick_x,
                y: y - b / 2,
                w: self.px(8.0),
                h: b,
                colour: s.muted,
            });
        }
        self.y += height + m.unit;
    }

    /// A horizontal bar filled from the left to `t`, ranges in a band
    /// under it, limits across it.
    fn bar(
        &mut self,
        (x, y, w, h): (i32, i32, i32, i32),
        t: Option<f32>,
        kind: InstrumentKind,
        ranges: &[Range],
        traits: &Traits,
    ) {
        let (m, s) = (self.m, self.s);
        let b = m.border;
        self.ops.push(Op::RoundRect {
            x,
            y,
            w,
            h,
            radius: h as f32 / 4.0,
            colour: s.muted,
        });
        self.ops.push(Op::Rect {
            x: x + b,
            y: y + b,
            w: w - 2 * b,
            h: h - 2 * b,
            colour: s.surface,
        });
        let inner = w - 2 * b;
        if let Some(t) = t {
            let filled = (t * inner as f32).round() as i32;
            if filled > 0 {
                self.ops.push(Op::Rect {
                    x: x + b,
                    y: y + b,
                    w: filled,
                    h: h - 2 * b,
                    colour: s.accent,
                });
            }
        }
        let log = text_trait(traits, "scale") == Some("log");
        let scale = bounds(kind, traits);
        let column = |value: f64| {
            fraction(value, scale, log).map(|t| x + b + (t * inner as f32).round() as i32)
        };
        let band = self.px(6.0);
        let band_y = y + h + self.px(2.0);
        for range in ranges {
            let (Some(start), Some(end)) = (column(range.from), column(range.to)) else {
                continue;
            };
            let ink = self.role_ink(range.role);
            match range.role {
                RangeRole::Normal => self.ops.push(Op::Rect {
                    x: start,
                    y: band_y,
                    w: (end - start).max(1),
                    h: self.px(2.0),
                    colour: ink,
                }),
                RangeRole::Warning => {
                    let (dash, step) = (self.px(6.0), self.px(10.0));
                    let mut left = start;
                    while left < end {
                        self.ops.push(Op::Rect {
                            x: left,
                            y: band_y,
                            w: dash.min(end - left),
                            h: band,
                            colour: ink,
                        });
                        left += step;
                    }
                }
                RangeRole::Alarm => self.ops.push(Op::Rect {
                    x: start,
                    y: band_y,
                    w: (end - start).max(1),
                    h: band,
                    colour: ink,
                }),
            }
        }
        let line = self.px(2.0);
        for name in ["lolo", "lo", "hi", "hihi"] {
            if let Some(left) = number(traits, name).and_then(column) {
                self.ops.push(Op::Rect {
                    x: left - line / 2,
                    y: y - self.px(3.0),
                    w: line,
                    h: h + 2 * self.px(3.0),
                    colour: s.text,
                });
            }
        }
    }

    /// A bar graph: one bar per value, each followed by its name and its
    /// value. The host's `display`, when given, is written above them.
    fn bargraph(
        &mut self,
        kind: InstrumentKind,
        display: Option<&str>,
        ranges: &[Range],
        traits: &Traits,
    ) -> Result<(), DrawError> {
        let (m, s) = (self.m, self.s);
        if let Some(display) = display {
            self.text_block(display, Weight::Bold, m.heading, s.text)?;
        }
        let log = text_trait(traits, "scale") == Some("log");
        let scale = bounds(kind, traits);
        let texts = bar_texts(traits, self.labels.separator);
        let width = (self.w * 3 / 5).min(self.px(320.0));
        let bar_h = self.px(16.0);
        let row_h = m.body_line.height.max(bar_h + self.px(8.0));
        for (value, label) in items(traits, "value").iter().zip(&texts) {
            let t = reading(Some(value)).and_then(|value| fraction(value, scale, log));
            let y = self.y + (m.body_line.height - bar_h).max(0) / 2;
            self.bar((self.x, y, width, bar_h), t, kind, ranges, traits);
            let text_x = self.x + width + m.unit;
            let lines = self.lines(Weight::Regular, m.body, label, self.x + self.w - text_x)?;
            let used = self.emit(lines, text_x, self.y, Weight::Regular, m.body, s.text);
            self.y += used.max(row_h) + m.unit / 2;
        }
        self.y += m.unit / 2;
        Ok(())
    }

    /// An LED: filled when on, a ring when off, round or square; the
    /// host's `display` beside it.
    fn led(&mut self, traits: &Traits, display: Option<&str>) -> Result<(), DrawError> {
        let (m, s) = (self.m, self.s);
        let on = matches!(trait_value(traits, "value"), Some(TraitValue::Bool(true)));
        let square = text_trait(traits, "shape") == Some("square");
        let size = self.px(24.0);
        let (x, y) = (self.x, self.y + (m.body_line.height - size).max(0) / 2);
        let ring = m.ring;
        let lamp = |builder: &mut Self, x: i32, y: i32, size: i32, colour: Rgb| {
            if square {
                builder.ops.push(Op::RoundRect {
                    x,
                    y,
                    w: size,
                    h: size,
                    radius: m.radius.min(size as f32 / 4.0),
                    colour,
                });
            } else {
                builder.disc(x, y, size, colour);
            }
        };
        if on {
            lamp(self, x, y, size, s.accent);
        } else {
            lamp(self, x, y, size, s.muted);
            lamp(self, x + ring, y + ring, size - 2 * ring, s.background);
        }
        let mut used = size;
        if let Some(display) = display {
            let text_x = self.x + size + m.unit;
            let lines = self.lines(Weight::Regular, m.body, display, self.x + self.w - text_x)?;
            used = used.max(self.emit(lines, text_x, self.y, Weight::Regular, m.body, s.text));
        }
        self.y += used.max(m.body_line.height) + m.unit;
        Ok(())
    }

    /// A stack light: one lamp per tier, top first, in its tier's colour
    /// ([`tier_colour`]); filled when on, hatched when blinking, an
    /// outline when off; each tier's label beside it.
    fn stacklight(&mut self, traits: &Traits) -> Result<(), DrawError> {
        let (m, s) = (self.m, self.s);
        let tiers = tiers(traits);
        let states = items(traits, "value");
        let labels = items(traits, "labels");
        let (w, h) = (self.px(48.0), self.px(24.0));
        let b = m.ring;
        for (index, tier) in tiers.iter().enumerate() {
            let colour = tier_colour(tier, s);
            let state = match states.get(index) {
                Some(TraitValue::Text(state)) => state.as_str(),
                _ => "off",
            };
            let (x, y) = (self.x, self.y + (m.body_line.height - h).max(0) / 2);
            let radius = m.radius.min(h as f32 / 2.0);
            self.ops.push(Op::RoundRect {
                x,
                y,
                w,
                h,
                radius,
                colour,
            });
            if state != "on" {
                self.ops.push(Op::RoundRect {
                    x: x + b,
                    y: y + b,
                    w: w - 2 * b,
                    h: h - 2 * b,
                    radius: (radius - b as f32).max(0.0),
                    colour: s.background,
                });
            }
            if state == "blink" {
                // Diagonal hatching inside the outline.
                let hatch: Vec<Stroke> = (0..6)
                    .map(|k| {
                        let left = k as f32 * 0.25 - 0.5;
                        Stroke {
                            points: vec![at(left, 1.0), at(left + 0.5, 0.0)],
                        }
                    })
                    .collect();
                let area = (x + b, y + b, w - 2 * b, h - 2 * b);
                self.strokes(area, hatch, self.px(3.0) as f32, colour);
            }
            let mut used = h;
            if let Some(TraitValue::Text(label)) = labels.get(index) {
                if !label.is_empty() {
                    let text_x = self.x + w + m.unit;
                    let lines =
                        self.lines(Weight::Regular, m.body, label, self.x + self.w - text_x)?;
                    used =
                        used.max(self.emit(lines, text_x, self.y, Weight::Regular, m.body, s.text));
                }
            }
            self.y += used.max(m.body_line.height) + m.unit / 2;
        }
        self.y += m.unit / 2;
        Ok(())
    }

    /// The value as large digits in a box.
    fn digits(&mut self, digits: &str) -> Result<(), DrawError> {
        let (m, s) = (self.m, self.s);
        let lines = self.lines(Weight::Bold, m.digits, digits, self.w - 2 * m.unit)?;
        let widest = lines
            .iter()
            .map(|line| line.width.ceil() as i32)
            .max()
            .unwrap_or(0);
        let w = (widest + 2 * m.unit).max(self.px(160.0)).min(self.w);
        let h = lines.len() as i32 * m.digits_line.height + m.unit;
        self.ops.push(Op::RoundRect {
            x: self.x,
            y: self.y,
            w,
            h,
            radius: m.radius,
            colour: s.surface,
        });
        let (x, y) = (self.x + m.unit, self.y + m.unit / 2);
        self.emit(lines, x, y, Weight::Bold, m.digits, s.text);
        self.y += h + m.unit;
        Ok(())
    }

    /// A KPI tile: the value, then a triangle pointing to where it stands
    /// against `target` and the signed difference. No sparkline.
    fn kpi(&mut self, shown: &str, traits: &Traits) -> Result<(), DrawError> {
        let (m, s) = (self.m, self.s);
        let w = self.w.min(self.px(320.0));
        let value_lines = self.lines(Weight::Bold, m.title, shown, w - 2 * m.unit)?;
        let difference = kpi_difference(traits);
        let mut h = value_lines.len() as i32 * m.title_line.height + 2 * m.unit;
        if difference.is_some() {
            h += m.body_line.height;
        }
        self.ops.push(Op::RoundRect {
            x: self.x,
            y: self.y,
            w,
            h,
            radius: m.radius,
            colour: s.surface,
        });
        let (x, mut y) = (self.x + m.unit, self.y + m.unit);
        y += self.emit(value_lines, x, y, Weight::Bold, m.title, s.text);
        if let Some(difference) = difference {
            let kind = if difference > 0.0 {
                MarkKind::Triangle(Direction::Up)
            } else if difference < 0.0 {
                MarkKind::Triangle(Direction::Down)
            } else {
                MarkKind::Dash
            };
            let size = m.body_line.height * 3 / 5;
            self.ops.push(Op::Mark {
                kind,
                x,
                y: y + (m.body_line.height - size) / 2,
                size,
                colour: s.muted,
                inner: s.surface,
            });
            let text = kpi_difference_text(traits).unwrap_or_default();
            let text_x = x + size + m.unit / 2;
            let lines = self.lines(Weight::Regular, m.body, &text, self.x + w - m.unit - text_x)?;
            self.emit(lines, text_x, y, Weight::Regular, m.body, s.muted);
        }
        self.y += h + m.unit;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn traits(pairs: &[(&str, TraitValue)]) -> Vec<(String, TraitValue)> {
        pairs
            .iter()
            .map(|(name, value)| ((*name).to_owned(), value.clone()))
            .collect()
    }

    /// The hue of `c`, in degrees.
    fn hue(c: Rgb) -> f64 {
        let (r, g, b) = (f64::from(c.0), f64::from(c.1), f64::from(c.2));
        let (max, min) = (r.max(g).max(b), r.min(g).min(b));
        if max == min {
            return 0.0;
        }
        let h = if max == r {
            (g - b) / (max - min)
        } else if max == g {
            2.0 + (b - r) / (max - min)
        } else {
            4.0 + (r - g) / (max - min)
        };
        (h * 60.0).rem_euclid(360.0)
    }

    #[test]
    fn the_five_stack_light_tiers_have_five_distinct_colours() {
        for s in [Scheme::light(), Scheme::dark()] {
            let colours: Vec<Rgb> = ["red", "amber", "green", "blue", "white"]
                .iter()
                .map(|tier| tier_colour(tier, s))
                .collect();
            for (i, a) in colours.iter().enumerate() {
                for b in &colours[i + 1..] {
                    assert_ne!(a, b, "{colours:?}");
                }
                // Each lamp's outline shows when it is off.
                assert!(a.contrast(s.background) >= crate::style::MARK_CONTRAST);
            }
            // Green is green, never the scheme's accent or focus.
            let green = colours[2];
            assert!((90.0..=160.0).contains(&hue(green)), "{green:?}");
            assert!(green.1 > green.0 && green.1 > green.2);
            assert_ne!(green, s.accent);
            assert_ne!(colours[3], green);
            assert_eq!(tier_colour("violet", s), s.muted);
        }
    }

    #[test]
    fn fractions_clamp_and_skip_what_cannot_be_placed() {
        assert_eq!(fraction(50.0, (0.0, 100.0), false), Some(0.5));
        assert_eq!(fraction(-5.0, (0.0, 100.0), false), Some(0.0));
        assert_eq!(fraction(f64::INFINITY, (0.0, 100.0), false), Some(1.0));
        assert_eq!(fraction(f64::NEG_INFINITY, (0.0, 100.0), false), Some(0.0));
        assert_eq!(fraction(f64::NAN, (0.0, 100.0), false), None);
        assert_eq!(fraction(1.0, (5.0, 5.0), false), None);
        assert_eq!(fraction(10.0, (1.0, 100.0), true), Some(0.5));
        assert_eq!(fraction(0.0, (1.0, 100.0), true), Some(0.0));
        // A log scale from 0 is drawn linear.
        assert_eq!(fraction(50.0, (0.0, 100.0), true), Some(0.5));
    }

    #[test]
    fn numbers_follow_the_step_or_three_decimals() {
        assert_eq!(format_number(4.2, Some(1)), "4.2");
        assert_eq!(format_number(4.0, Some(2)), "4.00");
        assert_eq!(format_number(4.25, None), "4.25");
        assert_eq!(format_number(4.0, None), "4");
        assert_eq!(format_number(1.0 / 3.0, None), "0.333");
        assert_eq!(format_number(-0.0001, None), "0");
        assert_eq!(format_number(f64::NAN, None), NO_VALUE);
        assert_eq!(decimals_of(0.05), 2);
        assert_eq!(decimals_of(1.0), 0);
    }

    #[test]
    fn the_value_text_is_the_display_or_the_formatted_value() {
        let gauge = traits(&[
            ("value", TraitValue::Number(4.25)),
            ("step", TraitValue::Number(0.1)),
            ("unit", TraitValue::Text("bar".into())),
        ]);
        assert_eq!(
            value_text(InstrumentKind::Gauge, &gauge, None).as_deref(),
            Some("4.2 bar")
        );
        assert_eq!(
            value_text(InstrumentKind::Gauge, &gauge, Some("4,25 bar")).as_deref(),
            Some("4,25 bar")
        );
        let thermometer = traits(&[("value", TraitValue::Number(21.5))]);
        assert_eq!(
            value_text(InstrumentKind::Thermometer, &thermometer, None).as_deref(),
            Some("21.5 \u{B0}C")
        );
        let segments = traits(&[
            ("value", TraitValue::Number(12.0)),
            ("decimals", TraitValue::Number(2.0)),
        ]);
        assert_eq!(
            value_text(InstrumentKind::Sevensegment, &segments, None).as_deref(),
            Some("12.00")
        );
        assert_eq!(value_text(InstrumentKind::Led, &[], None), None);
        assert_eq!(
            value_text(InstrumentKind::Kpitile, &[], None).as_deref(),
            Some(NO_VALUE)
        );
    }

    #[test]
    fn arcs_have_a_point_every_three_degrees_at_most() {
        let stroke = arc(0.5, 0.5, 0.4, 135.0, 405.0);
        assert_eq!(stroke.points.len(), 91);
        let first = stroke.points[0];
        let last = stroke.points[90];
        assert!((first.x - last.x - (-2.0 * 0.4 * 45f32.to_radians().cos())).abs() < 1e-5);
        assert!((first.y - last.y).abs() < 1e-5);
        assert_eq!(dashed_arc(0.5, 0.5, 0.4, 0.0, 30.0).len(), 3);
    }
}

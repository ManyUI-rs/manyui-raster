//! Drawing areas (MUI-055): strokes as antialiased lines of varying width,
//! and where each area was drawn, for pen input.
//!
//! The strokes are the host's: they reach the renderer in each document,
//! are copied into the frame's paint operations, painted, and dropped with
//! the plan. The renderer never keeps, saves or sends them.
//!
//! With the stroke cache on ([`StrokeCache`], opt-in), the renderer keeps,
//! for each drawing area, the pixels of its strokes but the last, as the
//! canvas keeps pixels, and a keyed fingerprint of those strokes to know
//! them again: never the strokes. A frame whose earlier strokes, place,
//! clip, widths, ink and background are those of the kept pixels starts
//! from them and paints only the strokes after them, the last being the
//! one the pen is drawing. Strokes are painted one after the other, each
//! over the pixels the earlier ones left, so the frame is byte-identical to
//! a full repaint.

use std::collections::hash_map::{DefaultHasher, RandomState};
use std::hash::{BuildHasher, Hasher};

use manyui_core::Stroke;
use zeno::{Command, PathBuilder};

use crate::canvas::{Canvas, Clip, PixelRect};
use crate::style::Rgb;

/// The most drawing areas whose stroke pixels a renderer keeps
/// ([`crate::GraphicalRenderer::set_stroke_cache`]).
pub const MAX_STROKE_CACHE_AREAS: usize = 8;

/// Bézier handle length for a quarter circle.
const KAPPA: f32 = 0.552_284_8;

/// A point of a stroke on the canvas: centre and radius, in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Disc {
    pub x: f32,
    pub y: f32,
    pub r: f32,
}

/// The discs of a stroke drawn in the area `(x, y, w, h)` (canvas pixels),
/// each point's width factor mapping linearly from `min_w` to `max_w`
/// pixels wide.
pub(crate) fn discs(
    points: &[manyui_core::StrokePoint],
    (x, y, w, h): (f32, f32, f32, f32),
    (min_w, max_w): (f32, f32),
) -> Vec<Disc> {
    points
        .iter()
        .map(|point| Disc {
            x: x + point.x * w,
            y: y + point.y * h,
            r: (min_w + point.width * (max_w - min_w)) / 2.0,
        })
        .collect()
}

/// The outline of a stroke through `discs`, to fill with the non-zero
/// rule: a disc at each point and, between two points, the quadrilateral
/// joining their discs' sides. Every part winds the same way, so the fill
/// is their union, without seams or doubled edges.
pub(crate) fn outline(discs: &[Disc]) -> Vec<Command> {
    let mut path: Vec<Command> = Vec::new();
    for disc in discs {
        circle(&mut path, *disc);
    }
    for pair in discs.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let length = (dx * dx + dy * dy).sqrt();
        if length <= f32::EPSILON {
            continue;
        }
        let (nx, ny) = (-dy / length, dx / length);
        let mut corners = [
            [a.x + nx * a.r, a.y + ny * a.r],
            [b.x + nx * b.r, b.y + ny * b.r],
            [b.x - nx * b.r, b.y - ny * b.r],
            [a.x - nx * a.r, a.y - ny * a.r],
        ];
        if signed_area(&corners) < 0.0 {
            corners.reverse();
        }
        path.move_to(corners[0])
            .line_to(corners[1])
            .line_to(corners[2])
            .line_to(corners[3])
            .close();
    }
    path
}

/// A circle wound clockwise on screen (y down): right, bottom, left, top.
fn circle(path: &mut Vec<Command>, Disc { x, y, r }: Disc) {
    let k = r * KAPPA;
    path.move_to([x + r, y])
        .curve_to([x + r, y + k], [x + k, y + r], [x, y + r])
        .curve_to([x - k, y + r], [x - r, y + k], [x - r, y])
        .curve_to([x - r, y - k], [x - k, y - r], [x, y - r])
        .curve_to([x + k, y - r], [x + r, y - k], [x + r, y])
        .close();
}

/// Twice the signed area (shoelace); positive when wound like [`circle`].
fn signed_area(corners: &[[f32; 2]]) -> f32 {
    corners
        .iter()
        .zip(corners.iter().cycle().skip(1))
        .map(|(p, q)| p[0] * q[1] - q[0] * p[1])
        .sum()
}

/// How a drawing area's strokes are painted: where, how wide, in what ink.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Pen {
    /// The whole area, in canvas pixels, where 0 and 1 of its coordinates
    /// fall.
    pub area: (i32, i32, i32, i32),
    /// Where the strokes may be painted: the area within its clip.
    pub inside: Clip,
    /// The narrowest and widest line, in pixels.
    pub widths: (f32, f32),
    pub ink: Rgb,
}

impl Pen {
    /// Paint `strokes` one after the other, each a non-zero fill blended
    /// over what the earlier ones left.
    pub fn paint(&self, canvas: &mut Canvas, strokes: &[Stroke]) {
        let (x, y, w, h) = self.area;
        let area = (x as f32, y as f32, w as f32, h as f32);
        for stroke in strokes {
            let discs = discs(&stroke.points, area, self.widths);
            canvas.fill_path(&outline(&discs), self.ink, self.inside);
        }
    }
}

/// How often the stroke cache was used since the renderer was made
/// ([`crate::GraphicalRenderer::stroke_cache_stats`]): a diagnostic, for a
/// host checking that its pen frames start from kept pixels. A frame
/// counts once per drawing area with at least two strokes.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StrokeCacheStats {
    /// Areas started from their kept pixels: only the strokes after them
    /// were painted.
    pub hits: u64,
    /// Areas painted whole, whose pixels were then kept.
    pub misses: u64,
}

/// Kept pixels are those of this area, painted over this background with
/// these widths and ink. Every input of [`Pen::paint`] but the strokes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Key {
    area: (i32, i32, i32, i32),
    /// The part of the canvas the strokes may change: their clip.
    rect: PixelRect,
    /// The widths' bits.
    widths: (u32, u32),
    ink: Rgb,
    /// The one colour under the strokes.
    background: u32,
}

/// One drawing area's kept pixels.
#[derive(Default)]
struct Entry {
    /// The drawing widget's ID: public.
    id: String,
    /// What the pixels were painted with; `None` while they hold nothing.
    key: Option<Key>,
    /// How many of the area's first strokes they hold.
    count: usize,
    /// The fingerprint of those strokes.
    print: (u64, u64),
    /// `key.rect`'s pixels, row by row, after those strokes.
    pixels: Vec<u32>,
    /// The last frame that painted the area.
    frame: u64,
}

/// The pixels of the strokes already drawn in each drawing area, kept from
/// one public frame to the next (MUI-055), so that a pen frame paints only
/// the stroke being drawn. Derived pixel data, as the canvas is: it never
/// holds a stroke, only a keyed fingerprint of those its pixels hold.
///
/// Kept pixels are used only when the area's ID, place, clip and scroll,
/// its widths (from the scale), its ink and the colour under its strokes
/// (from the scheme) and all its earlier strokes are those they were
/// painted with; otherwise the area is painted whole and kept again. The
/// whole cache is dropped on a new screen, when its limit is set and on a
/// private draw, of which nothing is kept; an area a frame does not paint
/// is dropped after that frame. A resize, a new theme or a new scale makes a
/// new renderer, with an empty cache. At most `limit` areas are kept, each
/// as large as its visible part, so all together never more than one
/// canvas.
#[derive(Default)]
pub(crate) struct StrokeCache {
    /// The most areas kept: 0, the default, keeps none.
    limit: usize,
    /// The fingerprints' key: random for each renderer, so that no
    /// document can be made to collide on purpose.
    key: RandomState,
    /// The screen the kept pixels are of.
    screen: String,
    /// The frame being painted, counted.
    frame: u64,
    entries: Vec<Entry>,
    stats: StrokeCacheStats,
}

impl StrokeCache {
    /// Keep up to `areas` drawing areas, at most [`MAX_STROKE_CACHE_AREAS`]
    /// (0 keeps none), from the next frame: what was kept is dropped.
    pub fn set_limit(&mut self, areas: usize) {
        self.limit = areas.min(MAX_STROKE_CACHE_AREAS);
        self.clear();
    }

    pub fn stats(&self) -> StrokeCacheStats {
        self.stats
    }

    /// Drop every kept pixel.
    pub fn clear(&mut self) {
        self.entries.clear();
        self.screen.clear();
    }

    /// A public frame of screen `screen` is about to be painted: another
    /// screen drops everything kept.
    pub fn begin(&mut self, screen: &str) {
        if self.screen != screen {
            self.entries.clear();
            self.screen = screen.to_owned();
        }
        self.frame = self.frame.wrapping_add(1);
    }

    /// The frame is painted: drop the areas it did not paint.
    pub fn end(&mut self) {
        let frame = self.frame;
        self.entries.retain(|entry| entry.frame == frame);
    }

    /// How many areas are kept.
    #[cfg(test)]
    pub fn areas(&self) -> usize {
        self.entries.len()
    }

    /// Paint `strokes` of drawing area `id` with `pen`, from the area's
    /// kept pixels when they hold its earlier strokes, then keep the
    /// pixels of all its strokes but the last. The pixels are exactly
    /// those of `pen.paint(canvas, strokes)`.
    pub fn paint(&mut self, canvas: &mut Canvas, id: &str, pen: Pen, strokes: &[Stroke]) {
        // The strokes kept: all but the last, the one being drawn.
        let last = strokes.len().saturating_sub(1);
        let keeping = self.limit > 0 && last > 0;
        let rect = pixel_rect(canvas, pen.inside).filter(|_| keeping);
        // Kept pixels replace the whole area: only over one colour, as a
        // drawing area's surface is, is what lies under the strokes known
        // to be the same in the next frame.
        let background = rect.and_then(|rect| uniform(canvas, rect));
        let (Some(rect), Some(background)) = (rect, background) else {
            return pen.paint(canvas, strokes);
        };
        let Some(index) = self.slot(id) else {
            return pen.paint(canvas, strokes);
        };
        let key = Key {
            area: pen.area,
            rect,
            widths: (pen.widths.0.to_bits(), pen.widths.1.to_bits()),
            ink: pen.ink,
            background,
        };
        let entry = &mut self.entries[index];
        entry.frame = self.frame;
        let mut print = Fingerprint::new(&self.key);
        // How many strokes the fingerprint has taken, and how many the
        // canvas holds from the kept pixels.
        let (mut taken, mut kept) = (0, 0);
        if entry.key == Some(key) && entry.count <= last {
            for stroke in &strokes[..entry.count] {
                print.take(stroke);
            }
            taken = entry.count;
            if print.value() == entry.print {
                canvas.write_rect(rect, &entry.pixels);
                kept = entry.count;
            }
        }
        if kept > 0 {
            self.stats.hits += 1;
        } else {
            self.stats.misses += 1;
        }
        pen.paint(canvas, &strokes[kept..last]);
        if kept < last {
            for stroke in &strokes[taken..last] {
                print.take(stroke);
            }
            entry.key = Some(key);
            entry.count = last;
            entry.print = print.value();
            copy_rect(canvas, rect, &mut entry.pixels);
        }
        pen.paint(canvas, &strokes[last..]);
    }

    /// Where `id`'s pixels are kept: its own place, else a free one or
    /// that of an area this frame has not painted; `None` when every place
    /// is taken.
    fn slot(&mut self, id: &str) -> Option<usize> {
        if let Some(index) = self.entries.iter().position(|entry| entry.id == id) {
            return Some(index);
        }
        let frame = self.frame;
        let index = if self.entries.len() < self.limit {
            self.entries.push(Entry::default());
            self.entries.len() - 1
        } else {
            self.entries.iter().position(|entry| entry.frame != frame)?
        };
        let entry = &mut self.entries[index];
        entry.id.clear();
        entry.id.push_str(id);
        entry.key = None;
        Some(index)
    }
}

/// A fingerprint of a sequence of strokes, 128 bits: two SipHash values of
/// it under the renderer's random key, apart. Each stroke is taken with its
/// number of points, so that two different sequences never give the same
/// input, and each value by its bits, as `StrokePoint`'s equality compares
/// them. Two different sequences give the same fingerprint about once in
/// 2^128, and only by chance.
struct Fingerprint([DefaultHasher; 2]);

impl Fingerprint {
    fn new(key: &RandomState) -> Self {
        let mut hashers = [key.build_hasher(), key.build_hasher()];
        hashers[0].write_u8(0);
        hashers[1].write_u8(1);
        Self(hashers)
    }

    fn take(&mut self, stroke: &Stroke) {
        for hasher in &mut self.0 {
            hasher.write_usize(stroke.points.len());
            for point in &stroke.points {
                let xy = u64::from(point.x.to_bits()) | (u64::from(point.y.to_bits()) << 32);
                hasher.write_u64(xy);
                hasher.write_u32(point.width.to_bits());
            }
        }
    }

    fn value(&self) -> (u64, u64) {
        (self.0[0].finish(), self.0[1].finish())
    }
}

/// `clip` within the canvas, when not empty.
fn pixel_rect(canvas: &Canvas, clip: Clip) -> Option<PixelRect> {
    let (x0, y0) = (clip.x0.max(0), clip.y0.max(0));
    let x1 = clip.x1.min(canvas.width() as i32);
    let y1 = clip.y1.min(canvas.height() as i32);
    (x0 < x1 && y0 < y1).then(|| PixelRect {
        x: x0 as u32,
        y: y0 as u32,
        width: (x1 - x0) as u32,
        height: (y1 - y0) as u32,
    })
}

/// The index ranges of `rect`'s rows in the pixels of a canvas `stride`
/// pixels wide.
fn rows(stride: usize, rect: PixelRect) -> impl Iterator<Item = std::ops::Range<usize>> {
    let (x, width) = (rect.x as usize, rect.width as usize);
    (rect.y as usize..(rect.y + rect.height) as usize).map(move |row| {
        let start = row * stride + x;
        start..start + width
    })
}

/// The colour of every pixel of `rect`, when they all have the same.
fn uniform(canvas: &Canvas, rect: PixelRect) -> Option<u32> {
    let (pixels, stride) = (canvas.pixels(), canvas.width() as usize);
    let first = *pixels.get(rows(stride, rect).next()?.start)?;
    rows(stride, rect)
        .all(|range| pixels[range].iter().all(|pixel| *pixel == first))
        .then_some(first)
}

/// `rect`'s pixels into `out`, row by row, as `Canvas::read_rect` gives
/// them, in `out`'s room.
fn copy_rect(canvas: &Canvas, rect: PixelRect, out: &mut Vec<u32>) {
    let (pixels, stride) = (canvas.pixels(), canvas.width() as usize);
    out.clear();
    for range in rows(stride, rect) {
        out.extend_from_slice(&pixels[range]);
    }
}

/// Where a drawing area was drawn in a frame, in canvas pixels, to turn a
/// pen position into the area's own coordinates (MUI-055).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DrawingArea {
    /// The drawing widget's ID: public.
    pub id: String,
    /// The whole area inside its frame, where 0 and 1 of its coordinates
    /// fall; part of it may be scrolled out of view.
    pub area: (i32, i32, i32, i32),
    /// The part of the area visible in the content area. Pen input counts
    /// only there.
    pub visible: PixelRect,
}

impl DrawingArea {
    /// The area's own coordinates of canvas position (`x`, `y`), each from
    /// 0 to 1, when the position is in the visible part; `None` otherwise.
    pub fn locate(&self, x: f64, y: f64) -> Option<(f64, f64)> {
        let v = self.visible;
        let inside = x >= f64::from(v.x)
            && x < f64::from(v.x) + f64::from(v.width)
            && y >= f64::from(v.y)
            && y < f64::from(v.y) + f64::from(v.height);
        let (ax, ay, aw, ah) = self.area;
        if !inside || aw <= 0 || ah <= 0 {
            return None;
        }
        let unit = |value: f64, origin: i32, size: i32| {
            ((value - f64::from(origin)) / f64::from(size)).clamp(0.0, 1.0)
        };
        Some((unit(x, ax, aw), unit(y, ay, ah)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use manyui_core::StrokePoint;

    #[test]
    fn discs_follow_the_area_and_the_width_factor() {
        let points = [
            StrokePoint {
                x: 0.0,
                y: 0.0,
                width: 0.0,
            },
            StrokePoint {
                x: 1.0,
                y: 0.5,
                width: 1.0,
            },
        ];
        let discs = discs(&points, (10.0, 20.0, 100.0, 50.0), (2.0, 10.0));
        assert_eq!(
            discs,
            [
                Disc {
                    x: 10.0,
                    y: 20.0,
                    r: 1.0
                },
                Disc {
                    x: 110.0,
                    y: 45.0,
                    r: 5.0
                }
            ]
        );
    }

    #[test]
    fn every_part_of_an_outline_winds_the_same_way() {
        let disc = |x, y, r| Disc { x, y, r };
        // Left to right, right to left, up and down: each quadrilateral
        // winds as the circles do.
        for discs in [
            [disc(0.0, 0.0, 2.0), disc(10.0, 0.0, 4.0)],
            [disc(10.0, 0.0, 4.0), disc(0.0, 0.0, 2.0)],
            [disc(0.0, 0.0, 2.0), disc(0.0, 10.0, 1.0)],
            [disc(0.0, 10.0, 1.0), disc(0.0, 0.0, 2.0)],
        ] {
            let path = outline(&discs);
            let mut polygons: Vec<Vec<[f32; 2]>> = Vec::new();
            for command in &path {
                match *command {
                    Command::MoveTo(p) => polygons.push(vec![[p.x, p.y]]),
                    Command::LineTo(p) => polygons.last_mut().unwrap().push([p.x, p.y]),
                    Command::CurveTo(_, _, p) => polygons.last_mut().unwrap().push([p.x, p.y]),
                    _ => {}
                }
            }
            assert_eq!(polygons.len(), 3);
            for polygon in &polygons {
                assert!(signed_area(polygon) > 0.0, "{polygon:?}");
            }
        }
        // A repeated point adds no quadrilateral.
        assert_eq!(
            outline(&[disc(1.0, 1.0, 1.0), disc(1.0, 1.0, 1.0)]).len(),
            2 * 6
        );
    }

    fn stroke(xs: &[f32]) -> Stroke {
        let point = |x, y, width| StrokePoint { x, y, width };
        Stroke {
            points: xs.iter().map(|&x| point(x, 0.5, 0.5)).collect(),
        }
    }

    fn print(key: &RandomState, strokes: &[Stroke]) -> (u64, u64) {
        let mut fingerprint = Fingerprint::new(key);
        for stroke in strokes {
            fingerprint.take(stroke);
        }
        fingerprint.value()
    }

    #[test]
    fn a_fingerprint_tells_strokes_apart_by_their_points_and_their_split() {
        let key = RandomState::new();
        let one = [stroke(&[0.1, 0.2])];
        assert_eq!(print(&key, &one), print(&key, &[stroke(&[0.1, 0.2])]));
        assert_ne!(
            print(&key, &one),
            print(&key, &[stroke(&[0.1]), stroke(&[0.2])])
        );
        assert_ne!(print(&key, &one), print(&key, &[stroke(&[0.2, 0.1])]));
        // Each value by its bits, as `StrokePoint`'s equality.
        assert_ne!(
            print(&key, &[stroke(&[0.0])]),
            print(&key, &[stroke(&[-0.0])])
        );
        // The two halves are apart.
        let (first, second) = print(&key, &one);
        assert_ne!(first, second);
    }

    #[test]
    fn a_position_is_located_only_in_the_visible_part() {
        let area = DrawingArea {
            id: "pad".into(),
            // Its top 50 pixels scrolled above the content area.
            area: (100, 50, 200, 100),
            visible: PixelRect {
                x: 100,
                y: 100,
                width: 200,
                height: 50,
            },
        };
        assert_eq!(area.locate(100.0, 100.0), Some((0.0, 0.5)));
        assert_eq!(area.locate(250.0, 149.5), Some((0.75, 0.995)));
        assert_eq!(area.locate(150.0, 75.0), None, "scrolled away");
        assert_eq!(area.locate(300.0, 120.0), None, "right edge excluded");
        assert_eq!(area.locate(99.9, 120.0), None);
    }
}

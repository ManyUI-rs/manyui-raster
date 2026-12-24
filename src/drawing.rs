//! Drawing areas (MUI-055): strokes as antialiased lines of varying width,
//! and where each area was drawn, for pen input.
//!
//! The strokes are the host's: they reach the renderer in each document,
//! are copied into the frame's paint operations, painted, and dropped with
//! the plan. The renderer never keeps, saves or sends them.

use zeno::{Command, PathBuilder};

use crate::canvas::PixelRect;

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

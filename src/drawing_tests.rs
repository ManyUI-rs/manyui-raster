//! Drawing areas (MUI-055): strokes painted inside their frame only, the
//! area's place for pen input, and its accessibility node.

use super::*;
use manyui_core::{Stroke, StrokePoint};

const WIDTH: u32 = 800;
const HEIGHT: u32 = 600;

fn renderer() -> GraphicalRenderer {
    GraphicalRenderer::new(
        Fonts::noto_sans().unwrap(),
        Style::light(),
        MissingGlyphs::Replace,
        WIDTH,
        HEIGHT,
        None,
    )
    .unwrap()
}

fn pad(strokes: Vec<Stroke>, before: usize) -> Document {
    let mut children: Vec<Widget> = (0..before)
        .map(|index| Widget::Text {
            id: format!("t{index}"),
            text: format!("Paragraph {index}"),
        })
        .collect();
    children.push(Widget::Drawing {
        id: "pad".into(),
        name: "Test area".into(),
        text: "2 strokes, pressure 0.2 to 1".into(),
        strokes,
    });
    Document::new(
        "pen".into(),
        "Pen".into(),
        Widget::Group {
            id: "root".into(),
            label: String::new(),
            children,
        },
    )
    .unwrap()
}

fn strokes() -> Vec<Stroke> {
    let point = |x, y, width| StrokePoint { x, y, width };
    vec![
        Stroke {
            points: vec![point(0.0, 0.0, 1.0), point(1.0, 1.0, 1.0)],
        },
        Stroke {
            points: vec![point(1.0, 0.0, 0.2), point(0.0, 1.0, 1.0)],
        },
    ]
}

fn drawn(renderer: &mut GraphicalRenderer, document: Document) -> Vec<u32> {
    let mut gate = ControllerGate::new(document).unwrap();
    let token = renderer.draw(&mut gate, &Labels::english()).unwrap();
    gate.presented(token).unwrap();
    renderer.pixels().to_vec()
}

#[test]
fn strokes_change_only_pixels_inside_the_area() {
    let mut renderer = renderer();
    let empty = drawn(&mut renderer, pad(Vec::new(), 0));
    let with = drawn(&mut renderer, pad(strokes(), 0));
    let area = renderer.targets().drawings()[0].clone();
    assert_eq!(area.id, "pad");
    let (x, y, w, h) = area.area;
    let mut changed = 0;
    for (index, (a, b)) in empty.iter().zip(&with).enumerate() {
        if a != b {
            let (px, py) = ((index as u32 % WIDTH) as i32, (index as u32 / WIDTH) as i32);
            assert!(
                px >= x && px < x + w && py >= y && py < y + h,
                "pixel {px},{py} outside the area {:?}",
                area.area
            );
            changed += 1;
        }
    }
    assert!(changed > 1000, "{changed}");
    // Corner to corner: the strokes reach the area's very corners.
    let at = |px: i32, py: i32| with[(py as u32 * WIDTH + px as u32) as usize];
    assert_eq!(at(x, y), Style::light().scheme.text.value());
    assert_eq!(at(x + w - 1, y + h - 1), Style::light().scheme.text.value());
}

#[test]
fn the_area_is_located_for_pen_input_and_is_no_pointer_target() {
    let mut renderer = renderer();
    drawn(&mut renderer, pad(strokes(), 0));
    let targets = renderer.targets();
    let area = &targets.drawings()[0];
    let (x, y, w, h) = area.area;
    assert_eq!(
        (
            area.visible.x,
            area.visible.y,
            area.visible.width,
            area.visible.height
        ),
        (x as u32, y as u32, w as u32, h as u32)
    );
    let centre = (
        f64::from(x) + f64::from(w) / 2.0,
        f64::from(y) + f64::from(h) / 2.0,
    );
    let (found, (u, v)) = targets.drawing_at(centre.0, centre.1).unwrap();
    assert_eq!(found.id, "pad");
    assert!((u - 0.5).abs() < 1e-9 && (v - 0.5).abs() < 1e-9);
    assert!(targets.drawing_at(f64::from(x) - 1.0, centre.1).is_none());
    assert_eq!(targets.hit(centre.0 as u32, centre.1 as u32), None);
    assert!(!targets.log_line().contains("pad"));
}

#[test]
fn only_the_visible_part_takes_pen_input() {
    let mut renderer = renderer();
    // Enough text before the area to push part of it below the content.
    drawn(&mut renderer, pad(strokes(), 14));
    let drawings = renderer.targets().drawings();
    let area = drawings.first().expect("partly visible");
    let (_, y, _, h) = area.area;
    assert!(area.visible.height < h as u32, "{area:?}");
    assert!(area.visible.y as i32 >= y);
    let below = f64::from(area.visible.y + area.visible.height) + 1.0;
    assert!(renderer
        .targets()
        .drawing_at(f64::from(area.visible.x) + 1.0, below)
        .is_none());
}

#[test]
fn the_accessibility_node_names_the_area_and_gives_its_equivalent() {
    let mut renderer = renderer();
    drawn(&mut renderer, pad(strokes(), 0));
    let tree = renderer.accessibility();
    let node = tree.get("widget:pad").unwrap();
    assert_eq!(node.role, Role::Drawing);
    assert_eq!(node.name, "Test area");
    assert_eq!(
        node.description.as_deref(),
        Some("2 strokes, pressure 0.2 to 1")
    );
    assert!(node.bounds.is_some() && !node.offscreen);
    assert!(!node.actions.focus && !node.actions.click && node.target.is_none());
}

/// A stroke of `points` points from the left edge, `y` down, its width
/// factor growing.
fn line(y: f32, points: usize) -> Stroke {
    let point = |x, y, width| StrokePoint { x, y, width };
    Stroke {
        points: (0..points)
            .map(|index| {
                let t = (index as f32 / 24.0).min(1.0);
                point(t, (y + t / 4.0).min(1.0), t)
            })
            .collect(),
    }
}

/// The same frames drawn without and with the stroke cache, as revisions
/// of one screen: every frame must be byte-identical.
struct Pair {
    /// Without the cache, then with it.
    renderers: [GraphicalRenderer; 2],
    gates: Vec<ControllerGate>,
    frames: usize,
}

impl Pair {
    fn new() -> Self {
        let mut cached = renderer();
        cached.set_stroke_cache(MAX_STROKE_CACHE_AREAS);
        Pair {
            renderers: [renderer(), cached],
            gates: Vec::new(),
            frames: 0,
        }
    }

    fn draw(&mut self, document: Document) {
        if self.gates.is_empty() {
            for _ in 0..2 {
                self.gates
                    .push(ControllerGate::new(document.clone()).unwrap());
            }
        } else {
            for gate in &mut self.gates {
                gate.replace_document(document.clone());
            }
        }
        for (renderer, gate) in self.renderers.iter_mut().zip(&mut self.gates) {
            let token = renderer.draw(gate, &Labels::english()).unwrap();
            gate.presented(token).unwrap();
        }
        self.frames += 1;
        let [plain, cached] = &self.renderers;
        assert!(
            plain.pixels() == cached.pixels(),
            "frame {} differs from a full repaint",
            self.frames
        );
    }

    fn key(&mut self, key: RasterKey) {
        for gate in &mut self.gates {
            gate.handle(key.clone()).unwrap();
        }
    }

    /// Change both renderers alike.
    fn each(&mut self, change: impl Fn(&mut GraphicalRenderer)) {
        for renderer in &mut self.renderers {
            change(renderer);
        }
    }

    fn cached(&self) -> &GraphicalRenderer {
        &self.renderers[1]
    }

    fn stats(&self) -> (u64, u64) {
        let stats = self.cached().stroke_cache_stats();
        (stats.hits, stats.misses)
    }

    /// The drawing area's place on the canvas.
    fn area(&self) -> (i32, i32, i32, i32) {
        self.cached().targets().drawings()[0].area
    }
}

#[test]
fn appended_and_growing_strokes_start_from_the_kept_pixels() {
    let mut pair = Pair::new();
    let (a, b, c) = (line(0.1, 30), line(0.4, 9), line(0.7, 2));
    let grown = |stroke: &Stroke, points: usize| line(stroke.points[0].y, points);
    // One stroke: nothing earlier to keep.
    pair.draw(pad(vec![a.clone()], 0));
    assert_eq!(pair.stats(), (0, 0));
    // A second stroke: the first is painted and kept.
    pair.draw(pad(vec![a.clone(), b.clone()], 0));
    assert_eq!(pair.stats(), (0, 1));
    assert_eq!(pair.cached().strokes.areas(), 1);
    // The stroke being drawn grows: only it is painted.
    pair.draw(pad(vec![a.clone(), grown(&b, 20)], 0));
    pair.draw(pad(vec![a.clone(), grown(&b, 30)], 0));
    assert_eq!(pair.stats(), (2, 1));
    // A stroke appended: the kept pixels, then the finished stroke, kept
    // in turn, then the new one.
    pair.draw(pad(vec![a.clone(), grown(&b, 30), c.clone()], 0));
    pair.draw(pad(vec![a.clone(), grown(&b, 30), grown(&c, 12)], 0));
    // Two at once.
    let d = line(0.9, 5);
    pair.draw(pad(vec![a, grown(&b, 30), grown(&c, 12), d.clone(), d], 0));
    assert_eq!(pair.stats(), (5, 1));
}

#[test]
fn a_changed_earlier_stroke_paints_the_area_whole() {
    let mut pair = Pair::new();
    let (a, b, c) = (line(0.1, 30), line(0.4, 9), line(0.7, 6));
    pair.draw(pad(vec![a.clone(), b.clone()], 0));
    assert_eq!(pair.stats(), (0, 1));
    // The first stroke's last point a little wider: a miss.
    let mut changed = a.clone();
    changed.points.last_mut().unwrap().width = 0.5;
    pair.draw(pad(vec![changed.clone(), b.clone()], 0));
    assert_eq!(pair.stats(), (0, 2));
    // The same, then another stroke: hits.
    pair.draw(pad(vec![changed.clone(), b.clone()], 0));
    pair.draw(pad(vec![changed.clone(), b.clone(), c.clone()], 0));
    assert_eq!(pair.stats(), (2, 2));
    // Undone: fewer strokes than kept, a miss.
    pair.draw(pad(vec![changed.clone(), b.clone()], 0));
    assert_eq!(pair.stats(), (2, 3));
    // The earlier strokes swapped: a miss.
    pair.draw(pad(vec![b.clone(), changed.clone(), c], 0));
    assert_eq!(pair.stats(), (2, 4));
    // One stroke left: nothing kept, and the area's pixels are dropped.
    pair.draw(pad(vec![changed], 0));
    assert_eq!(pair.stats(), (2, 4));
    assert_eq!(pair.cached().strokes.areas(), 0);
    pair.draw(pad(vec![a, b], 0));
    assert_eq!(pair.stats(), (2, 5));
}

#[test]
fn a_new_theme_or_scale_paints_the_area_whole() {
    let mut pair = Pair::new();
    let strokes = vec![line(0.1, 30), line(0.4, 9)];
    pair.draw(pad(strokes.clone(), 0));
    pair.draw(pad(strokes.clone(), 0));
    assert_eq!(pair.stats(), (1, 1));
    // Another ink and surface.
    let dark = Scheme::dark().accessible();
    pair.each(|renderer| renderer.look.scheme = dark);
    pair.draw(pad(strokes.clone(), 0));
    pair.draw(pad(strokes.clone(), 0));
    assert_eq!(pair.stats(), (2, 2));
    // Wider lines in a larger area.
    let scale = Scale::for_display(WIDTH, HEIGHT, Some((169, 127)));
    assert_eq!(scale.factor(), 1.25);
    pair.each(|renderer| {
        renderer.look.metrics = Metrics::new(&renderer.engine, scale);
    });
    pair.draw(pad(strokes.clone(), 0));
    pair.draw(pad(strokes, 0));
    assert_eq!(pair.stats(), (3, 3));
}

#[test]
fn a_moved_or_scrolled_area_is_painted_whole() {
    let mut pair = Pair::new();
    let strokes = vec![line(0.1, 30), line(0.4, 9)];
    pair.draw(pad(strokes.clone(), 0));
    pair.draw(pad(strokes.clone(), 0));
    assert_eq!(pair.stats(), (1, 1));
    // A paragraph before it moves it down.
    let before = pair.area();
    pair.draw(pad(strokes.clone(), 1));
    assert!(pair.area().1 > before.1);
    pair.draw(pad(strokes.clone(), 1));
    assert_eq!(pair.stats(), (2, 2));
    // Partly below the content area, then scrolled one line.
    pair.draw(pad(strokes.clone(), 14));
    let before = pair.area();
    pair.key(RasterKey::LineDown);
    pair.draw(pad(strokes.clone(), 14));
    assert!(pair.area().1 < before.1, "{before:?}");
    pair.draw(pad(strokes, 14));
    assert_eq!(pair.stats(), (3, 4));
}

#[test]
fn the_cache_is_off_by_default_and_a_new_screen_drops_it() {
    let strokes = vec![line(0.1, 30), line(0.4, 9)];
    let mut plain = renderer();
    drawn(&mut plain, pad(strokes.clone(), 0));
    drawn(&mut plain, pad(strokes.clone(), 0));
    assert_eq!(plain.stroke_cache_stats(), StrokeCacheStats::default());
    assert_eq!(plain.strokes.areas(), 0);
    let mut pair = Pair::new();
    pair.draw(pad(strokes.clone(), 0));
    assert_eq!(pair.cached().strokes.areas(), 1);
    // Another screen, without a drawing area: nothing kept.
    let other = Document::new(
        "other".into(),
        "Other".into(),
        Widget::Group {
            id: "root".into(),
            label: String::new(),
            children: vec![Widget::Text {
                id: "t".into(),
                text: "No area".into(),
            }],
        },
    )
    .unwrap();
    pair.draw(other);
    assert_eq!(pair.cached().strokes.areas(), 0);
    pair.draw(pad(strokes.clone(), 0));
    pair.draw(pad(strokes, 0));
    assert_eq!(pair.stats(), (1, 2));
    // Turned off: what was kept is freed.
    pair.each(|renderer| renderer.set_stroke_cache(0));
    assert_eq!(pair.cached().strokes.areas(), 0);
}

#[cfg(feature = "private")]
#[test]
fn a_private_frame_drops_the_kept_pixels() {
    use manyui_core::{Choice, OnScreen, PrivateView};

    let mut pair = Pair::new();
    let strokes = vec![line(0.1, 30), line(0.4, 9)];
    pair.draw(pad(strokes.clone(), 0));
    pair.draw(pad(strokes.clone(), 0));
    assert_eq!(pair.stats(), (1, 1));
    // A private notice of the same screen, drawn by the cached renderer.
    let document = Document::new(
        "pen".into(),
        "Pen".into(),
        Widget::Group {
            id: "root".into(),
            label: String::new(),
            children: vec![
                Widget::Slot {
                    id: "line-0".into(),
                },
                Widget::Choice(Choice {
                    id: "ack".into(),
                    label: "Noted".into(),
                    enabled: true,
                }),
            ],
        },
    )
    .unwrap()
    .with_action("ack")
    .unwrap();
    let slots = vec![("line-0".to_owned(), OnScreen::text("abcd-1234".into()))];
    let view = PrivateView::new(document, slots).unwrap();
    let mut gate = ControllerGate::new(view.document().clone()).unwrap();
    let mut frame = PrivateFrame::new(WIDTH, HEIGHT).unwrap();
    let renderer = &mut pair.renderers[1];
    let token = renderer
        .draw_private(&mut gate, &view, &Labels::english(), &mut frame)
        .unwrap();
    gate.presented(token).unwrap();
    assert_eq!(renderer.strokes.areas(), 0);
    // The next public frame paints the area whole, as a full repaint.
    pair.draw(pad(strokes, 0));
    assert_eq!(pair.stats(), (1, 2));
}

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

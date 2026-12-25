//! Instruments (MUI-056): drawn from their traits in the scheme's
//! colours, a fallback per instrument when the column is too narrow, and
//! their accessibility node.

use super::*;
use manyui_core::{InstrumentKind, Range, RangeRole, TraitValue};

fn renderer(width: u32, height: u32) -> GraphicalRenderer {
    GraphicalRenderer::new(
        Fonts::noto_sans().unwrap(),
        Style::light(),
        MissingGlyphs::Replace,
        width,
        height,
        None,
    )
    .unwrap()
}

fn instrument(kind: InstrumentKind, mut traits: Vec<(&str, TraitValue)>) -> Widget {
    // A stack light is drawn only with every tier named.
    if kind == InstrumentKind::Stacklight && traits.is_empty() {
        let labels = ["Fault", "Warning", "Running"];
        let labels = labels.map(|label| TraitValue::Text(label.into()));
        traits.push(("labels", TraitValue::Array(labels.to_vec())));
    }
    Widget::Instrument {
        id: "i".into(),
        kind,
        name: "Inlet pressure".into(),
        text: "4.2 bar, normal".into(),
        display: None,
        ranges: vec![Range {
            from: 8.0,
            to: 10.0,
            role: RangeRole::Alarm,
        }],
        traits: traits
            .into_iter()
            .map(|(name, value)| (name.to_owned(), value))
            .collect(),
    }
}

fn screen(widget: Widget) -> Document {
    Document::new("plant".into(), "Plant".into(), widget).unwrap()
}

fn drawn(renderer: &mut GraphicalRenderer, document: Document) -> Vec<u32> {
    let mut gate = ControllerGate::new(document).unwrap();
    let token = renderer.draw(&mut gate, &Labels::english()).unwrap();
    gate.presented(token).unwrap();
    renderer.pixels().to_vec()
}

fn gauge(value: f64) -> Widget {
    instrument(
        InstrumentKind::Gauge,
        vec![
            ("value", TraitValue::Number(value)),
            ("max", TraitValue::Number(10.0)),
            ("unit", TraitValue::Text("bar".into())),
        ],
    )
}

#[test]
fn every_kind_is_drawn_without_a_fallback() {
    let mut renderer = renderer(1024, 1400);
    for kind in InstrumentKind::ALL {
        drawn(&mut renderer, screen(instrument(kind, Vec::new())));
        assert!(
            renderer.targets().instrument_fallbacks().is_empty(),
            "{kind:?}"
        );
    }
}

#[test]
fn the_value_moves_the_drawing_and_the_alarm_range_is_drawn() {
    let mut renderer = renderer(800, 600);
    let low = drawn(&mut renderer, screen(gauge(1.0)));
    let high = drawn(&mut renderer, screen(gauge(9.0)));
    assert_ne!(low, high);
    // The alarm range is in the scheme's error colour, never another.
    let error = Style::light().scheme.error;
    let error = (u32::from(error.0) << 16) | (u32::from(error.1) << 8) | u32::from(error.2);
    assert!(low.contains(&error), "no pixel in the error colour");
}

#[test]
fn the_narrowest_column_still_draws_every_kind() {
    // The narrowest column the page allows (12 body ems) is wider than
    // every kind's minimum box, so no instrument falls back for its width.
    let mut renderer = renderer(250, 600);
    for kind in InstrumentKind::ALL {
        drawn(&mut renderer, screen(instrument(kind, Vec::new())));
        assert!(
            renderer.targets().instrument_fallbacks().is_empty(),
            "{kind:?}"
        );
    }
}

#[test]
fn the_accessibility_node_gives_the_value_and_the_equivalent() {
    let mut renderer = renderer(800, 600);
    let mut widget = gauge(4.2);
    if let Widget::Instrument { traits, .. } = &mut widget {
        traits.push(("step".into(), TraitValue::Number(0.1)));
    }
    drawn(&mut renderer, screen(widget));
    let tree = renderer.accessibility();
    let node = tree.get("widget:i").unwrap();
    assert_eq!(node.role, Role::Instrument);
    assert_eq!(node.name, "Inlet pressure");
    assert_eq!(node.value.as_deref(), Some("4.2 bar"));
    assert_eq!(node.description.as_deref(), Some("4.2 bar, normal"));
    assert!(node.bounds.is_some() && !node.offscreen);
    assert!(!node.actions.focus && !node.actions.click && node.target.is_none());
}

#[test]
fn a_stack_light_with_an_unnamed_tier_falls_back() {
    let mut renderer = renderer(800, 600);
    let text = |label: &str| TraitValue::Text(label.into());
    let labels = TraitValue::Array(vec![text("Fault"), text(" "), text("Running")]);
    let widget = instrument(InstrumentKind::Stacklight, vec![("labels", labels)]);
    drawn(&mut renderer, screen(widget));
    assert_eq!(renderer.targets().instrument_fallbacks().len(), 1);
    // Every tier named: drawn.
    let labels = TraitValue::Array(vec![text("Fault"), text("Warning"), text("Running")]);
    let widget = instrument(InstrumentKind::Stacklight, vec![("labels", labels)]);
    drawn(&mut renderer, screen(widget));
    assert!(renderer.targets().instrument_fallbacks().is_empty());
}

#[test]
fn the_texts_are_public_and_match_the_drawing() {
    let text = |text: &str| TraitValue::Text(text.into());
    let number = TraitValue::Number;
    let gauge = vec![
        ("value".to_owned(), number(4.2)),
        ("step".to_owned(), number(0.1)),
        ("unit".to_owned(), text("bar")),
    ];
    assert_eq!(
        instrument_value_text(InstrumentKind::Gauge, &gauge, None).as_deref(),
        Some("4.2 bar")
    );
    assert_eq!(
        instrument_value_text(InstrumentKind::Gauge, &gauge, Some("Fault")).as_deref(),
        Some("Fault")
    );
    assert_eq!(instrument_value_text(InstrumentKind::Led, &[], None), None);
    let bars = vec![
        (
            "value".to_owned(),
            TraitValue::Array(vec![number(40.0), number(75.0)]),
        ),
        ("bars".to_owned(), TraitValue::Array(vec![text("A")])),
        ("unit".to_owned(), text("%")),
    ];
    assert_eq!(
        bargraph_texts(&bars, &Labels::english()),
        vec!["A: 40 %".to_owned(), "75 %".to_owned()]
    );
    let kpi = |value: f64| {
        vec![
            ("value".to_owned(), number(value)),
            ("target".to_owned(), number(90.0)),
        ]
    };
    assert_eq!(kpi_difference_text(&kpi(92.0)).as_deref(), Some("+2"));
    assert_eq!(
        kpi_difference_text(&kpi(88.5)).as_deref(),
        Some("\u{2212}1.5")
    );
    assert_eq!(kpi_difference_text(&kpi(90.0)).as_deref(), Some("0"));
    assert_eq!(kpi_difference_text(&[]), None);
}

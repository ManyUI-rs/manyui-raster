//! What a drawn frame says to assistive technology: a tree of nodes with
//! a role, a name, a value or description, bounds on the canvas, states
//! and relations, built with each frame (MUI-053, stage 5 of the desktop
//! design).
//!
//! The tree belongs to the frame drawn, as its pointer targets do: a host
//! keeps it with the frame's token and publishes it only once that frame
//! is presented. It is toolkit-independent: a desktop host maps it to
//! AccessKit, another to what its platform speaks.
//!
//! # Public documents only
//!
//! It is built from a public [`Document`] only, never from a `PrivateView`;
//! a document with a slot is refused before anything is laid out. A
//! masked field is a [`Role::MaskedField`] named by its label, whose value
//! says it is masked and how many characters were typed: never its
//! content, which the renderer never has. A text entry (MUI-048) is a
//! [`Role::TextInput`] named by its label, whose value is the public value
//! and whose description is the host's error, with its caret.
//!
//! # What it holds
//!
//! The window (named by the title), the product name and the title, then
//! the body in document order: a labelled group is a [`Role::Group`]
//! holding its children, texts and statuses are [`Role::Text`] with the
//! text as drawn, choices drawn as rows are [`Role::ListItem`] and those
//! drawn as buttons, OK and Back are [`Role::Button`]. A tree is a
//! [`Role::Tree`] of [`Role::TreeItem`] rows named by their cells, with
//! their level, position, expanded state and selection; a table a
//! [`Role::Table`] of a header [`Role::Row`] of [`Role::ColumnHeader`] and
//! [`Role::Row`]s of [`Role::Cell`]s. Tiles are a [`Role::Tiles`] named by
//! their fallback, holding their selected tile, named with its label and
//! detail (size and share for a disk map), as the text console and the
//! drawing name it; the tree or table equivalent to them holds every
//! entry. The footer's widgets come last. The focused node is the
//! controller's focus as the frame drew it.
//!
//! # The row menu (MUI-068 CM-18)
//!
//! While a row menu is open, the window's last child is a [`Role::Menu`]
//! named by its target (CM-04), holding one [`Role::MenuItem`] per entry,
//! in the menu's order, named by its label, `disabled` when it cannot be
//! chosen (CM-07), with its [`AccessNode::keyboard_shortcut`] when one is
//! shown (MK-21), its position in the menu, and `offscreen` when the page
//! shown leaves it out (CM-16). The focus is on the focused entry, else on
//! the menu (CM-18), and the nodes under the menu have no action (CM-17).
//! When the menu closes, the focus is the row's again (CM-12). A frame
//! that says why a revision closed a menu holds a [`Role::Status`] with
//! that text (CM-13), once.

use manyui_core::{
    elapsed_text_with, escape_untrusted, filter_text_with, link_text, pager_text, progress_amount,
    status_text, CheckState, Column, Document, Labels, SecretRepeat, SortDirection, StepState,
    Widget,
};

use crate::controller::{collections, picks_cursor, text_entries, Target, Zone};
use crate::layout::{Plan, PlanBox, PlanTarget};
use crate::menu::MenuPlan;
use crate::RasterPage;

/// What a node is.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Role {
    /// The whole frame, named by the document's title.
    Window,
    /// The document's title.
    Heading,
    /// Text as drawn: a paragraph, a field, a check, a step, a status, a
    /// warning, a filter, a pager, an elapsed time, the product name.
    Text,
    /// A labelled group of widgets.
    Group,
    /// A link (MUI-046).
    Link,
    /// A choice drawn as a button, or OK, or Back.
    Button,
    /// A choice drawn as a list row: selectable, the list's cursor selected
    /// whenever Enter or OK would act on it, none otherwise.
    ListItem,
    /// A progress bar, with its amount as value.
    Progress,
    /// A masked field: its label and how many characters, never content.
    MaskedField,
    /// A tree of rows.
    Tree,
    /// A row of a tree.
    TreeItem,
    /// A table.
    Table,
    /// A row of a table, or its header row.
    Row,
    /// A cell of a table row.
    Cell,
    /// A column header of a tree or table.
    ColumnHeader,
    /// Tiles (a treemap): a list holding the selected tile.
    Tiles,
    /// The selected tile.
    Tile,
    /// A drawing area (MUI-055): named, described by the host's text
    /// equivalent. Pen input goes to the host; it has no action here.
    Drawing,
    /// An instrument (MUI-056): named, its value the host's `display` or
    /// the value as drawn, described by the host's text equivalent. It
    /// has no action.
    Instrument,
    /// A text entry (MUI-048): named by its label, its value the host's
    /// public value, described by the host's error when there is one, with
    /// its caret ([`AccessNode::caret`]). It takes the focus and a press
    /// ([`crate::Target::Entry`]) while it is enabled.
    TextInput,
    /// An open row menu (MUI-068 CM-18): named by its target, holding its
    /// entries. The focus is in it while it is open.
    Menu,
    /// An entry of the row menu: named by its label, disabled when it
    /// cannot be chosen, with its keyboard shortcut. A press
    /// ([`crate::Target::MenuItem`]) focuses it and its release chooses it.
    MenuItem,
    /// A notice said once, without moving the focus, such as why a
    /// revision closed the row menu (CM-13): a polite live region.
    Status,
}

/// A rectangle on the canvas, in pixels. It may lie outside the canvas, or
/// outside the content area, for content scrolled away.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AccessRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// What the person can do on a node, through the same keys and clicks as
/// with the keyboard and the pointer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Actions {
    /// The node can take the focus ([`crate::RasterKey::Point`]).
    pub focus: bool,
    /// The node can be pressed or activated ([`crate::RasterKey::Press`]).
    pub click: bool,
    /// The tree row can be expanded or collapsed through its expander.
    pub toggle: bool,
}

/// One node of the tree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccessNode {
    /// Stable across frames for the same widget, item or choice: `window`,
    /// `title`, `product`, `widget:<id>`, `choice:<id>`, `manyui.ok`,
    /// `manyui.back`, `item:<widget>/<item>`, `header:<widget>`,
    /// `header:<widget>/<column>`, `cell:<widget>/<item>/<column>`, and
    /// for the row menu `menu`, `menuitem:<widget>/<command>` (a standard
    /// command as `manyui.copy`, `manyui.cut`, `manyui.paste`) and
    /// `menu.closed`. IDs are the document's, public.
    pub key: String,
    pub role: Role,
    /// What the node is called: its text, label or cells.
    pub name: String,
    /// Its value: a field's value, a progress amount, a masked field's
    /// count.
    pub value: Option<String>,
    /// More about it: a column's sort, a tile's detail, a text entry's
    /// error.
    pub description: Option<String>,
    /// Where it is drawn; `None` for a node without a place of its own.
    pub bounds: Option<AccessRect>,
    /// Drawn outside the content area (scrolled away) or not drawn.
    pub offscreen: bool,
    /// The controller's focus as this frame drew it.
    pub focused: bool,
    /// The focused row of a tree or table, the selected tile, or the
    /// list's cursor whenever Enter or OK would act on it.
    pub selected: Option<bool>,
    /// An expandable tree row: whether it is expanded.
    pub expanded: Option<bool>,
    /// A choice that cannot be chosen, a text entry that cannot be edited.
    pub disabled: bool,
    /// A check: passed (`Some(true)`) or failed (`Some(false)`).
    pub checked: Option<bool>,
    /// Level of a tree row, from 1.
    pub level: Option<usize>,
    /// Position from 1 and size of the set it belongs to: rows of a tree or
    /// table (of the whole window when it holds part), tiles, choices.
    pub position: Option<(usize, usize)>,
    /// Rows (of the whole window) and columns of a tree or table.
    pub rows: Option<usize>,
    pub columns: Option<usize>,
    /// Column of a cell or column header, from 0.
    pub column: Option<usize>,
    /// A progress amount: done and total.
    pub numeric: Option<(u64, Option<u64>)>,
    /// A text entry's caret, in Unicode scalar values of its value, on a
    /// grapheme-cluster boundary (MUI-048).
    pub caret: Option<u32>,
    /// The pointer target that acts on it, as keys and clicks do.
    pub target: Option<Target>,
    /// A menu item's shortcut as the menu draws it (MUI-068 MK-21), such
    /// as `F2` or `Ctrl+Ins`: one the platform receives, else none.
    pub keyboard_shortcut: Option<String>,
    pub actions: Actions,
    /// Indices of the children, in reading order.
    pub children: Vec<usize>,
}

impl AccessNode {
    fn new(key: String, role: Role, name: String) -> Self {
        Self {
            key,
            role,
            name,
            value: None,
            description: None,
            bounds: None,
            offscreen: false,
            focused: false,
            selected: None,
            expanded: None,
            disabled: false,
            checked: None,
            level: None,
            position: None,
            rows: None,
            columns: None,
            column: None,
            numeric: None,
            caret: None,
            target: None,
            keyboard_shortcut: None,
            actions: Actions {
                focus: false,
                click: false,
                toggle: false,
            },
            children: Vec::new(),
        }
    }
}

/// The accessibility tree of one drawn frame. Node 0 is the window.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AccessTree {
    screen: String,
    revision: Option<u64>,
    nodes: Vec<AccessNode>,
    focus: usize,
}

impl AccessTree {
    /// Every node; the window first.
    pub fn nodes(&self) -> &[AccessNode] {
        &self.nodes
    }

    /// The window, root of the tree; `None` before any frame.
    pub fn root(&self) -> Option<&AccessNode> {
        self.nodes.first()
    }

    /// The focused node: the controller's focus as the frame drew it, or
    /// the window.
    pub fn focus(&self) -> Option<&AccessNode> {
        self.nodes.get(self.focus)
    }

    /// The node with `key`.
    pub fn get(&self, key: &str) -> Option<&AccessNode> {
        self.nodes.iter().find(|node| node.key == key)
    }

    /// The screen this frame drew.
    pub fn screen(&self) -> &str {
        &self.screen
    }

    /// The revision of the document this frame drew.
    pub fn revision(&self) -> Option<u64> {
        self.revision
    }
}

/// What the builder needs of the frame.
pub(crate) struct Frame<'a> {
    pub document: &'a Document,
    pub labels: &'a Labels<'a>,
    pub plan: &'a Plan,
    pub page: RasterPage,
    /// The controller's focus as drawn.
    pub focus: Option<Target>,
    /// The focused row or selected tile of each tree, table or tiles.
    pub items: Vec<Option<String>>,
    /// The selected choice: the list's cursor.
    pub selected: Option<String>,
    /// The zone with the focus: whether Enter or OK acts on the cursor.
    pub zone: Zone,
    /// A revision moved the cursor and no key of the person's has
    /// acknowledged it: Enter or OK does not act on it yet (KG-08d).
    pub cursor_moved: bool,
    pub canvas: (u32, u32),
    /// The product name in the header, if drawn.
    pub product: Option<&'a str>,
}

/// Build the tree of a laid-out frame.
pub(crate) fn build(frame: &Frame<'_>) -> AccessTree {
    let mut builder = TreeBuilder {
        frame,
        nodes: Vec::new(),
        choices: frame
            .document
            .choice_screen()
            .choices
            .iter()
            .map(|choice| choice.id.clone())
            .collect(),
        collections: collections(frame.document)
            .iter()
            .map(|widget| widget.id().to_owned())
            .collect(),
        entries: text_entries(frame.document)
            .iter()
            .map(|widget| widget.id().to_owned())
            .collect(),
    };
    let document = frame.document;
    let mut window = AccessNode::new("window".into(), Role::Window, document.title().into());
    window.bounds = Some(AccessRect {
        x: 0,
        y: 0,
        width: frame.canvas.0 as i32,
        height: frame.canvas.1 as i32,
    });
    builder.nodes.push(window);
    let mut top = Vec::new();
    if let (Some(product), Some(placed)) = (frame.product, builder.placed("manyui.product")) {
        let product = builder.push(
            AccessNode::new("product".into(), Role::Text, product.to_owned()),
            Some(placed),
        );
        top.push(product);
    }
    let title = builder.push(
        AccessNode::new("title".into(), Role::Heading, document.title().into()),
        builder.placed("manyui.title"),
    );
    top.push(title);
    top.extend(builder.widget(document.root()));
    for widget in document.footer() {
        top.extend(builder.widget(widget));
    }
    // Buttons drawn for choices, OK and Back, after the body.
    top.extend(builder.buttons());
    // The open row menu, over the rest, which it makes inert (CM-17).
    let menu = frame.plan.menu.as_ref().map(|menu| {
        for node in builder.nodes.iter_mut() {
            node.actions = Actions {
                focus: false,
                click: false,
                toggle: false,
            };
        }
        builder.menu(menu)
    });
    top.extend(menu.map(|(node, _)| node));
    if let Some(notice) = &frame.plan.notice {
        let mut node = AccessNode::new("menu.closed".into(), Role::Status, notice.text.clone());
        node.bounds = Some(rect(notice.rect));
        top.push(builder.nodes.len());
        builder.nodes.push(node);
    }
    builder.nodes[0].children = top;
    let focus = match menu {
        Some((_, focus)) => focus,
        None => builder.focus_index(),
    };
    if let Some(node) = builder.nodes.get_mut(focus) {
        if focus != 0 {
            node.focused = true;
        }
    }
    AccessTree {
        screen: document.screen_id().to_owned(),
        revision: document.revision(),
        nodes: builder.nodes,
        focus,
    }
}

/// A rectangle laid out on the canvas.
fn rect((x, y, width, height): (i32, i32, i32, i32)) -> AccessRect {
    AccessRect {
        x,
        y,
        width,
        height,
    }
}

/// A row of a tree or table: its ID, cells, and for a tree its depth,
/// whether it is expandable and whether it is expanded.
type HeldRow = (String, Vec<String>, Option<(usize, bool, bool)>);

struct TreeBuilder<'f, 'a> {
    frame: &'f Frame<'a>,
    nodes: Vec<AccessNode>,
    /// Choice IDs in the order of `Document::choice_screen`.
    choices: Vec<String>,
    /// Tree, table and tiles IDs in document order.
    collections: Vec<String>,
    /// Text entry IDs, body then footer, in document order.
    entries: Vec<String>,
}

impl TreeBuilder<'_, '_> {
    /// The canvas rectangle of a box or target laid out at `rect`.
    fn on_canvas(&self, rect: (i32, i32, i32, i32), content: bool) -> (AccessRect, bool) {
        let plan = self.frame.plan;
        let (x, y, w, h) = rect;
        let y = if content {
            y + plan.area.0 - self.frame.page.offset as i32
        } else {
            y
        };
        let offscreen = content && (y + h <= plan.area.0 || y >= plan.area.1);
        (
            AccessRect {
                x,
                y,
                width: w,
                height: h,
            },
            offscreen,
        )
    }

    fn placed(&self, id: &str) -> Option<(AccessRect, bool)> {
        self.frame
            .plan
            .boxes
            .iter()
            .rev()
            .find(|placed: &&PlanBox| placed.id == id)
            .map(|placed| self.on_canvas(placed.rect, placed.content))
    }

    fn target_rect(&self, target: Target) -> Option<(AccessRect, bool)> {
        self.frame
            .plan
            .targets
            .iter()
            .find(|placed: &&PlanTarget| placed.target == target)
            .map(|placed| self.on_canvas(placed.rect, placed.content))
    }

    fn push(&mut self, mut node: AccessNode, placed: Option<(AccessRect, bool)>) -> usize {
        match placed {
            Some((rect, offscreen)) => {
                node.bounds = Some(rect);
                node.offscreen = offscreen;
            }
            None => node.offscreen = true,
        }
        self.nodes.push(node);
        self.nodes.len() - 1
    }

    fn text(&mut self, id: &str, text: String) -> usize {
        let placed = self.placed(id);
        self.push(
            AccessNode::new(format!("widget:{id}"), Role::Text, text),
            placed,
        )
    }

    /// The nodes of `widget`, to add to its parent's children.
    fn widget(&mut self, widget: &Widget) -> Vec<usize> {
        let labels = self.frame.labels;
        let id = widget.id();
        let one = match widget {
            Widget::Group {
                label, children, ..
            } => {
                let kids: Vec<usize> = children.iter().flat_map(|c| self.widget(c)).collect();
                if label.is_empty() {
                    return kids;
                }
                let placed = self.placed(id);
                let group = self.push(
                    AccessNode::new(format!("widget:{id}"), Role::Group, label.clone()),
                    placed,
                );
                self.nodes[group].children = kids;
                group
            }
            Widget::Text { text, .. } | Widget::Muted { text, .. } => self.text(id, text.clone()),
            Widget::Warning { text, .. } => {
                let text = if labels.warning.is_empty() {
                    text.clone()
                } else {
                    format!("{}{}{text}", labels.warning, labels.separator)
                };
                self.text(id, text)
            }
            Widget::Field { label, value, .. } => {
                let node = self.text(
                    id,
                    format!("{label}{}{}", labels.separator, value.display(labels)),
                );
                self.nodes[node].value = Some(value.display(labels).to_owned());
                node
            }
            Widget::Check { label, state, .. } => {
                let node = self.text(
                    id,
                    format!("{label}{}{}", labels.separator, state.display(labels)),
                );
                self.nodes[node].checked = match state {
                    CheckState::Passed => Some(true),
                    CheckState::Failed => Some(false),
                    CheckState::Skipped | CheckState::Pending => None,
                };
                node
            }
            Widget::Step { label, state, .. } => {
                let text = match state {
                    StepState::Failed => format!("{}{}{label}", labels.warning, labels.separator),
                    StepState::Started | StepState::Done => label.clone(),
                };
                self.text(id, text)
            }
            Widget::Choice(choice) => {
                if self.is_button(&choice.id) {
                    // Drawn with the buttons, after the body.
                    return Vec::new();
                }
                self.choice(&choice.id, &choice.label, choice.enabled, false)
            }
            Widget::Slot { .. } => return Vec::new(),
            Widget::Drawing { name, text, .. } => {
                let placed = self.placed(id);
                let mut node = AccessNode::new(format!("widget:{id}"), Role::Drawing, name.clone());
                node.description = Some(text.clone());
                self.push(node, placed)
            }
            Widget::Instrument {
                kind,
                name,
                text,
                display,
                traits,
                ..
            } => {
                let placed = self.placed(id);
                let mut node =
                    AccessNode::new(format!("widget:{id}"), Role::Instrument, name.clone());
                node.value =
                    crate::layout::instruments::value_text(*kind, traits, display.as_deref());
                node.description = Some(text.clone());
                self.push(node, placed)
            }
            Widget::Progress {
                label,
                done,
                total,
                unit,
                ..
            } => {
                let placed = self.placed(id);
                let mut node =
                    AccessNode::new(format!("widget:{id}"), Role::Progress, label.clone());
                node.value = Some(progress_amount(*done, *total, unit.as_deref()));
                node.numeric = Some((*done, *total));
                self.push(node, placed)
            }
            Widget::Elapsed { label, seconds, .. } => {
                self.text(id, elapsed_text_with(labels, label, *seconds, false, 0))
            }
            Widget::SecretEntry {
                label,
                repeat,
                length,
                ..
            } => {
                let placed = self.placed(id);
                let which = match repeat {
                    None => String::new(),
                    Some(SecretRepeat::First) => format!(", {}", labels.first_of_two),
                    Some(SecretRepeat::Second) => format!(", {}", labels.confirmation),
                };
                let mut node = AccessNode::new(
                    format!("widget:{id}"),
                    Role::MaskedField,
                    format!("{label}{which}"),
                );
                // Only the count: the renderer never has the content.
                node.value = Some(if *length == 0 {
                    format!("{}, {}", labels.masked_field, labels.empty)
                } else {
                    let unit = if *length == 1 {
                        labels.character
                    } else {
                        labels.characters
                    };
                    format!("{}, {length} {unit}", labels.masked_field)
                });
                self.push(node, placed)
            }
            Widget::Link { label, target, .. } => {
                let placed = self.placed(id);
                let mut node = AccessNode::new(format!("widget:{id}"), Role::Link, label.clone());
                node.description = Some(link_text(label, target));
                self.push(node, placed)
            }
            Widget::Status {
                label, value, tone, ..
            } => self.text(id, status_text(label, value, *tone, labels)),
            Widget::Filter {
                label,
                options,
                selected,
                ..
            } => self.text(
                id,
                filter_text_with(labels, label, options, selected.as_deref()),
            ),
            Widget::Pager {
                label,
                previous,
                next,
                ..
            } => self.text(id, pager_text(label, *previous, *next)),
            Widget::Untrusted { label, lines, .. } => {
                let placed = self.placed(id);
                let group = self.push(
                    AccessNode::new(
                        format!("widget:{id}"),
                        Role::Group,
                        format!("{label} ({})", labels.untrusted),
                    ),
                    placed,
                );
                let kids = lines
                    .iter()
                    .enumerate()
                    .map(|(n, line)| {
                        let node = AccessNode::new(
                            format!("widget:{id}/{n}"),
                            Role::Text,
                            escape_untrusted(line),
                        );
                        self.push(node, placed)
                    })
                    .collect();
                self.nodes[group].children = kids;
                group
            }
            Widget::TextEntry {
                label,
                value,
                caret,
                enabled,
                error,
                ..
            } => {
                let index = self.entries.iter().position(|entry| entry == id);
                let target = index.filter(|_| *enabled).map(|entry| Target::Entry {
                    entry,
                    caret: *caret,
                });
                // The box when it is a target, else the whole widget.
                let placed = target
                    .and_then(|target| self.target_rect(target))
                    .or_else(|| self.placed(id));
                let mut node =
                    AccessNode::new(format!("widget:{id}"), Role::TextInput, label.clone());
                node.value = Some(value.clone());
                node.description = error.clone();
                node.disabled = !enabled;
                node.caret = Some(*caret);
                if target.is_some() {
                    node.target = target;
                    node.actions.focus = true;
                    node.actions.click = true;
                }
                self.push(node, placed)
            }
            Widget::Tree { .. } | Widget::Table { .. } => self.list(widget),
            Widget::Tiles { .. } => self.tiles(widget),
        };
        vec![one]
    }

    fn is_button(&self, id: &str) -> bool {
        self.frame
            .plan
            .targets
            .iter()
            .any(|placed| matches!(placed.target, Target::Button(_)) && placed.id == id)
    }

    fn choice(&mut self, id: &str, label: &str, enabled: bool, button: bool) -> usize {
        let index = self.choices.iter().position(|choice| choice == id);
        let target = index.map(|i| {
            if button {
                Target::Button(i)
            } else {
                Target::Row(i)
            }
        });
        let placed = target.and_then(|target| self.target_rect(target));
        let role = if button { Role::Button } else { Role::ListItem };
        let mut node = AccessNode::new(format!("choice:{id}"), role, label.to_owned());
        node.disabled = !enabled;
        if !button {
            // As drawn: the list's cursor is selected whenever Enter or OK
            // would act on it, so that a list nothing acts on from where the
            // focus is announces no option as chosen, nor a cursor a
            // revision moved before a press confirms it (KG-08d).
            let frame = self.frame;
            let marked = picks_cursor(frame.document, frame.zone, id, frame.cursor_moved);
            node.selected = Some(marked && self.frame.selected.as_deref() == Some(id));
            node.position = index.map(|i| (i + 1, self.choices.len()));
        }
        if enabled {
            node.target = target;
            node.actions.focus = true;
            node.actions.click = true;
        }
        self.push(node, placed)
    }

    /// Choices drawn as buttons, then OK and Back, in drawing order.
    fn buttons(&mut self) -> Vec<usize> {
        let choices = self.frame.document.choice_screen().choices;
        let drawn: Vec<(Target, String)> = self
            .frame
            .plan
            .targets
            .iter()
            .filter(|placed| matches!(placed.target, Target::Button(_) | Target::Ok | Target::Back))
            .map(|placed| (placed.target, placed.id.clone()))
            .collect();
        let mut out = Vec::new();
        for (target, id) in drawn {
            match target {
                Target::Button(index) => {
                    if let Some(choice) = choices.get(index) {
                        out.push(self.choice(&choice.id, &choice.label, choice.enabled, true));
                    }
                }
                _ => {
                    let name = if target == Target::Ok {
                        self.frame.labels.ok
                    } else {
                        self.frame.labels.back
                    };
                    let placed = self.target_rect(target);
                    let mut node = AccessNode::new(id, Role::Button, name.to_owned());
                    node.target = Some(target);
                    node.actions.focus = true;
                    node.actions.click = true;
                    out.push(self.push(node, placed));
                }
            }
        }
        out
    }

    fn collection(&self, id: &str) -> Option<usize> {
        self.collections.iter().position(|c| c == id)
    }

    /// The header row of a tree or table.
    fn header(
        &mut self,
        id: &str,
        columns: &[Column],
        sort: Option<(usize, SortDirection)>,
    ) -> usize {
        let placed = self.placed(id).map(|(rect, offscreen)| {
            // The first line of the widget.
            let line = self.frame.plan.row_height.unwrap_or(rect.height);
            (
                AccessRect {
                    height: line.min(rect.height),
                    ..rect
                },
                offscreen,
            )
        });
        let names: Vec<String> = columns.iter().map(|c| c.header.clone()).collect();
        let row = self.push(
            AccessNode::new(format!("header:{id}"), Role::Row, names.join(", ")),
            placed,
        );
        let cells = columns
            .iter()
            .enumerate()
            .map(|(n, column)| {
                let mut node = AccessNode::new(
                    format!("header:{id}/{n}"),
                    Role::ColumnHeader,
                    column.header.clone(),
                );
                node.column = Some(n);
                node.description = sort.filter(|(c, _)| *c == n).map(|(_, d)| {
                    match d {
                        SortDirection::Ascending => "ascending",
                        SortDirection::Descending => "descending",
                    }
                    .to_owned()
                });
                self.push(node, None)
            })
            .collect();
        self.nodes[row].children = cells;
        row
    }

    /// A row's name: the first cell, then each other cell after its
    /// column's header.
    fn row_name(&self, columns: &[Column], cells: &[String]) -> String {
        let separator = self.frame.labels.separator;
        cells
            .iter()
            .enumerate()
            .filter(|(_, cell)| !cell.is_empty())
            .map(|(n, cell)| match columns.get(n) {
                Some(column) if n > 0 && !column.header.is_empty() => {
                    format!("{}{separator}{cell}", column.header)
                }
                _ => cell.clone(),
            })
            .collect::<Vec<_>>()
            .join(", ")
    }

    fn list(&mut self, widget: &Widget) -> usize {
        let id = widget.id();
        let collection = self.collection(id);
        let focused_item = collection.and_then(|c| self.frame.items.get(c).cloned().flatten());
        let (tree, columns, window, sort, count) = match widget {
            Widget::Tree {
                columns,
                rows,
                window,
                ..
            } => (true, columns, *window, None, rows.len()),
            Widget::Table {
                columns,
                rows,
                window,
                sort,
                ..
            } => (
                false,
                columns,
                *window,
                sort.map(|s| (s.column, s.direction)),
                rows.len(),
            ),
            _ => return 0,
        };
        let (offset, total) = window.map_or((0, count), |w| (w.offset as usize, w.total as usize));
        let placed = self.placed(id);
        let mut node = AccessNode::new(
            format!("widget:{id}"),
            if tree { Role::Tree } else { Role::Table },
            String::new(),
        );
        node.rows = Some(total);
        node.columns = Some(columns.len());
        let list = self.push(node, placed);
        let mut kids = vec![self.header(id, columns, sort)];
        let rows: Vec<HeldRow> = match widget {
            Widget::Tree { rows, .. } => rows
                .iter()
                .map(|r| {
                    (
                        r.id.clone(),
                        r.cells.clone(),
                        Some((r.depth, r.expandable, r.expanded)),
                    )
                })
                .collect(),
            Widget::Table { rows, .. } => rows
                .iter()
                .map(|r| (r.id.clone(), r.cells.clone(), None))
                .collect(),
            _ => Vec::new(),
        };
        for (index, (item, cells, shape)) in rows.into_iter().enumerate() {
            let target = collection.map(|collection| Target::Item { collection, index });
            let placed = target.and_then(|t| self.target_rect(t));
            let role = if tree { Role::TreeItem } else { Role::Row };
            let mut node = AccessNode::new(
                format!("item:{id}/{item}"),
                role,
                self.row_name(columns, &cells),
            );
            node.selected = Some(focused_item.as_deref() == Some(item.as_str()));
            node.position = Some((offset + index + 1, total));
            node.target = target;
            node.actions.focus = target.is_some();
            node.actions.click = target.is_some();
            if let Some((depth, expandable, expanded)) = shape {
                node.level = Some(depth + 1);
                if expandable {
                    node.expanded = Some(expanded);
                    node.actions.toggle = true;
                }
            }
            let row = self.push(node, placed);
            if !tree {
                let cell_nodes = cells
                    .iter()
                    .enumerate()
                    .map(|(n, cell)| {
                        let mut node = AccessNode::new(
                            format!("cell:{id}/{item}/{n}"),
                            Role::Cell,
                            cell.clone(),
                        );
                        node.column = Some(n);
                        self.push(node, None)
                    })
                    .collect();
                self.nodes[row].children = cell_nodes;
            }
            kids.push(row);
        }
        self.nodes[list].children = kids;
        list
    }

    fn tiles(&mut self, widget: &Widget) -> usize {
        let Widget::Tiles {
            id,
            tiles,
            fallback,
            ..
        } = widget
        else {
            return 0;
        };
        let collection = self.collection(id);
        let selected = collection.and_then(|c| self.frame.items.get(c).cloned().flatten());
        let placed = self.placed(id);
        let mut node = AccessNode::new(format!("widget:{id}"), Role::Tiles, fallback.clone());
        node.rows = Some(tiles.len());
        let list = self.push(node, placed);
        let chosen = selected
            .as_deref()
            .and_then(|item| tiles.iter().position(|tile| tile.id == item));
        if let Some(index) = chosen {
            let tile = &tiles[index];
            let target = collection.map(|collection| Target::Item { collection, index });
            let placed = target.and_then(|t| self.target_rect(t));
            let name = [&tile.label, &tile.detail]
                .into_iter()
                .flatten()
                .filter(|text| !text.is_empty())
                .cloned()
                .collect::<Vec<_>>()
                .join(", ");
            let mut node = AccessNode::new(format!("item:{id}/{}", tile.id), Role::Tile, name);
            node.description = tile.detail.clone();
            node.selected = Some(true);
            node.position = Some((index + 1, tiles.len()));
            node.target = target;
            node.actions.focus = target.is_some();
            node.actions.click = target.is_some();
            let tile = self.push(node, placed);
            self.nodes[list].children = vec![tile];
        }
        list
    }

    /// The nodes of an open row menu: the menu's index, and the index of
    /// the focused node, its focused entry, else the menu.
    fn menu(&mut self, menu: &MenuPlan) -> (usize, usize) {
        let mut node = AccessNode::new("menu".into(), Role::Menu, menu.title.clone());
        node.bounds = Some(rect(menu.rect));
        let index = self.nodes.len();
        self.nodes.push(node);
        let count = menu.items.len();
        let mut focus = index;
        let mut children = Vec::with_capacity(count);
        for (n, item) in menu.items.iter().enumerate() {
            let mut node = AccessNode::new(item.key.clone(), Role::MenuItem, item.name.clone());
            match item.rect {
                Some(drawn) => node.bounds = Some(rect(drawn)),
                None => node.offscreen = true,
            }
            node.disabled = !item.enabled;
            node.position = Some((n + 1, count));
            node.keyboard_shortcut = item.hint.clone();
            node.target = Some(Target::MenuItem(n));
            node.actions.focus = item.enabled;
            node.actions.click = item.enabled;
            if menu.focused == Some(n) {
                focus = self.nodes.len();
            }
            children.push(self.nodes.len());
            self.nodes.push(node);
        }
        self.nodes[index].children = children;
        (index, focus)
    }

    /// The node of the controller's focus.
    fn focus_index(&self) -> usize {
        let Some(focus) = self.frame.focus else {
            return 0;
        };
        self.nodes
            .iter()
            .position(|node| match (node.target, focus) {
                // A choice is one focus, drawn as a row or a button.
                (Some(Target::Row(a) | Target::Button(a)), Target::Row(b)) => a == b,
                (Some(Target::Entry { entry: a, .. }), Target::Entry { entry: b, .. }) => a == b,
                (Some(target), focus) => target == focus,
                (None, _) => false,
            })
            .unwrap_or(0)
    }
}

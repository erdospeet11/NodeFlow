mod input;

use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2,
    pos2, vec2,
};

use crate::model::{CanvasNode, Edge, Genre, InputNodeState, NodeData, NodeKind, PortRef, WireDrag};
use crate::theme::{HAIRLINE, MUTED, TEXT};

pub use input::ensure_inputs_dir;

pub struct CatalogItem {
    pub kind: NodeKind,
    pub genre: Genre,
    pub label: &'static str,
    pub description: &'static str,
}

pub const CATALOG: &[CatalogItem] = &[
    CatalogItem {
        kind: NodeKind::Input,
        genre: Genre::Input,
        label: "Input",
        description: "Load a project input file",
    },
    CatalogItem {
        kind: NodeKind::Sum,
        genre: Genre::Process,
        label: "Sum",
        description: "Add the numbers together",
    },
    CatalogItem {
        kind: NodeKind::Mean,
        genre: Genre::Process,
        label: "Mean",
        description: "Average of the numbers",
    },
    CatalogItem {
        kind: NodeKind::Min,
        genre: Genre::Process,
        label: "Min",
        description: "Smallest number",
    },
    CatalogItem {
        kind: NodeKind::Max,
        genre: Genre::Process,
        label: "Max",
        description: "Largest number",
    },
    CatalogItem {
        kind: NodeKind::Map,
        genre: Genre::Process,
        label: "Map",
        description: "Apply an operation to each number",
    },
    CatalogItem {
        kind: NodeKind::Train,
        genre: Genre::Train,
        label: "Train",
        description: "Fit a local linear model",
    },
    CatalogItem {
        kind: NodeKind::Output,
        genre: Genre::Output,
        label: "Output",
        description: "Flow result or sink",
    },
];

pub fn catalog_item(kind: NodeKind) -> &'static CatalogItem {
    CATALOG
        .iter()
        .find(|item| item.kind == kind)
        .expect("catalog item")
}

pub fn filtered_catalog(query: &str) -> Vec<&'static CatalogItem> {
    let query = query.trim().to_lowercase();
    CATALOG
        .iter()
        .filter(|item| {
            query.is_empty()
                || item.label.to_lowercase().contains(&query)
                || item.description.to_lowercase().contains(&query)
                || item.genre.label().to_lowercase().contains(&query)
        })
        .collect()
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PortSide {
    Input,
    Output,
}

/// Data type carried by a port. Every port of a type uses that type's color.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ValueType {
    /// A file from the project inputs folder.
    File,
}

impl ValueType {
    pub fn label(self) -> &'static str {
        match self {
            Self::File => "File",
        }
    }

    pub fn color(self) -> Color32 {
        match self {
            Self::File => Color32::from_rgb(96, 165, 250),
        }
    }
}

#[derive(Clone, Copy)]
pub struct PortSpec {
    pub id: &'static str,
    #[allow(dead_code)]
    pub label: &'static str,
    #[allow(dead_code)]
    pub side: PortSide,
    pub ty: ValueType,
}

pub fn ports_for(kind: NodeKind) -> &'static [PortSpec] {
    match kind {
        NodeKind::Input => input::PORTS,
        _ => GENERIC_PORTS,
    }
}

const GENERIC_PORTS: &[PortSpec] = &[PortSpec {
    id: "in",
    label: "In",
    side: PortSide::Input,
    ty: ValueType::File,
}];

const NODE_FILL: Color32 = Color32::from_rgb(46, 46, 46);
const NODE_HEADER: Color32 = Color32::from_rgb(38, 38, 38);
const PORT_RADIUS: f32 = 5.5;

pub fn node_size(node: &CanvasNode) -> Vec2 {
    match node.kind {
        NodeKind::Input => input::node_size(node),
        _ => vec2(168.0, 56.0),
    }
}

pub fn node_rect(node: &CanvasNode) -> Rect {
    Rect::from_min_size(node.position, node_size(node))
}

pub fn port_center(node: &CanvasNode, port_id: &str) -> Option<Pos2> {
    let rect = node_rect(node);
    match node.kind {
        NodeKind::Input => input::port_center(rect, node, port_id),
        _ => {
            if port_id == "in" {
                Some(pos2(rect.left(), rect.center().y))
            } else {
                None
            }
        }
    }
}

pub struct CanvasInteraction {
    pub pan_locked: bool,
}

pub fn draw_canvas_nodes(
    ui: &mut Ui,
    nodes: &mut [CanvasNode],
    edges: &[Edge],
    wire: &mut Option<WireDrag>,
    inputs_dir: &std::path::Path,
) -> CanvasInteraction {
    let mut pan_locked = false;

    paint_edges(ui, nodes, edges);
    if let Some(drag) = wire.as_ref() {
        paint_wire_preview(ui, nodes, drag);
    }

    for node in nodes.iter_mut() {
        let interacted = match node.kind {
            NodeKind::Input => input::draw(ui, node, wire, inputs_dir),
            _ => draw_generic(ui, node, wire),
        };
        pan_locked |= interacted;
    }

    CanvasInteraction { pan_locked }
}

fn draw_generic(ui: &mut Ui, node: &mut CanvasNode, wire: &mut Option<WireDrag>) -> bool {
    let item = catalog_item(node.kind);
    let rect = node_rect(node);
    let response = ui.interact(
        rect,
        ui.scope_id().with(("canvas-node", node.id)),
        Sense::click_and_drag(),
    );
    let mut interacted = false;
    if response.dragged() {
        node.position += response.drag_delta();
        interacted = true;
    }

    let stroke = if response.dragged() || response.hovered() {
        Stroke::new(1.0, item.genre.color())
    } else {
        Stroke::new(1.0, HAIRLINE)
    };
    let painter = ui.painter();
    painter.rect(rect, 8.0, Color32::from_rgb(28, 28, 28), stroke, StrokeKind::Inside);
    let bar = Rect::from_min_size(rect.left_top() + vec2(8.0, 14.0), vec2(6.0, 28.0));
    painter.rect_filled(bar, 2.0, item.genre.color());
    painter.text(
        rect.left_top() + vec2(24.0, 10.0),
        Align2::LEFT_TOP,
        item.label,
        FontId::proportional(14.0),
        TEXT,
    );
    painter.text(
        rect.left_top() + vec2(24.0, 30.0),
        Align2::LEFT_TOP,
        item.genre.label(),
        FontId::proportional(12.0),
        MUTED,
    );

    let port = pos2(rect.left(), rect.center().y);
    interacted |= handle_input_port(ui, node.id, "in", port, GENERIC_PORTS[0].ty.color(), wire);

    if response.dragged() {
        response.on_hover_and_drag_cursor(egui::CursorIcon::Grabbing);
    } else {
        response.on_hover_cursor(egui::CursorIcon::Grab);
    }
    interacted
}

pub fn handle_output_port(
    ui: &mut Ui,
    node_id: u64,
    port_id: &'static str,
    center: Pos2,
    ty: ValueType,
    wire: &mut Option<WireDrag>,
) -> bool {
    let hit = Rect::from_center_size(center, Vec2::splat(16.0));
    let response = ui.interact(
        hit,
        ui.scope_id().with(("out-port", node_id, port_id)),
        Sense::drag(),
    );
    paint_port(ui, center, ty.color(), response.hovered() || response.dragged());
    response.clone().on_hover_text(ty.label());

    if response.drag_started() {
        *wire = Some(WireDrag {
            from: PortRef {
                node: node_id,
                port: port_id.to_owned(),
            },
            cursor: center,
        });
        return true;
    }
    if let Some(drag) = wire.as_mut()
        && drag.from.node == node_id
        && drag.from.port == port_id
    {
        if let Some(pos) = response
            .interact_pointer_pos()
            .or_else(|| ui.ctx().pointer_interact_pos())
        {
            drag.cursor = pos;
        }
        return true;
    }
    response.hovered() || response.dragged()
}

pub fn handle_input_port(
    ui: &mut Ui,
    node_id: u64,
    port_id: &'static str,
    center: Pos2,
    color: Color32,
    wire: &mut Option<WireDrag>,
) -> bool {
    let hit = Rect::from_center_size(center, Vec2::splat(16.0));
    let response = ui.interact(
        hit,
        ui.scope_id().with(("in-port", node_id, port_id)),
        Sense::hover(),
    );
    let hot = response.hovered()
        || wire
            .as_ref()
            .is_some_and(|drag| hit.contains(drag.cursor) && drag.from.node != node_id);
    paint_port(ui, center, color, hot);

    if response.hovered()
        && ui.input(|input| input.pointer.any_released())
        && let Some(drag) = wire.take()
        && drag.from.node != node_id
    {
        ui.ctx().data_mut(|data| {
            data.insert_temp(
                pending_edge_id(),
                Edge {
                    from: drag.from,
                    to: PortRef {
                        node: node_id,
                        port: port_id.to_owned(),
                    },
                },
            );
        });
        return true;
    }
    hot
}

fn pending_edge_id() -> egui::Id {
    egui::Id::NULL.with("pending_edge")
}

pub fn take_pending_edge(ctx: &egui::Context) -> Option<Edge> {
    ctx.data_mut(|data| data.remove_temp::<Edge>(pending_edge_id()))
}

fn paint_port(ui: &Ui, center: Pos2, color: Color32, hot: bool) {
    let radius = if hot { PORT_RADIUS + 1.0 } else { PORT_RADIUS };
    ui.painter().circle_filled(center, radius, color);
}

fn paint_edges(ui: &Ui, nodes: &[CanvasNode], edges: &[Edge]) {
    for edge in edges {
        let Some(from_node) = nodes.iter().find(|node| node.id == edge.from.node) else {
            continue;
        };
        let Some(to_node) = nodes.iter().find(|node| node.id == edge.to.node) else {
            continue;
        };
        let Some(start) = port_center(from_node, &edge.from.port) else {
            continue;
        };
        let Some(end) = port_center(to_node, &edge.to.port) else {
            continue;
        };
        let color = ports_for(from_node.kind)
            .iter()
            .find(|port| port.id == edge.from.port)
            .map(|port| port.ty.color())
            .unwrap_or(ValueType::File.color());
        paint_bezier(ui, start, end, color);
    }
}

fn paint_wire_preview(ui: &Ui, nodes: &[CanvasNode], drag: &WireDrag) {
    let Some(from_node) = nodes.iter().find(|node| node.id == drag.from.node) else {
        return;
    };
    let Some(start) = port_center(from_node, &drag.from.port) else {
        return;
    };
    let color = ports_for(from_node.kind)
        .iter()
        .find(|port| port.id == drag.from.port)
        .map(|port| port.ty.color())
        .unwrap_or(ValueType::File.color());
    paint_bezier(ui, start, drag.cursor, color);
}

fn paint_bezier(ui: &Ui, start: Pos2, end: Pos2, color: Color32) {
    let dx = (end.x - start.x).abs().max(40.0) * 0.5;
    let c1 = pos2(start.x + dx, start.y);
    let c2 = pos2(end.x - dx, end.y);
    ui.painter().add(egui::Shape::CubicBezier(egui::epaint::CubicBezierShape {
        points: [start, c1, c2, end],
        closed: false,
        fill: Color32::TRANSPARENT,
        stroke: Stroke::new(2.0, color).into(),
    }));
}

pub fn new_canvas_node(id: u64, kind: NodeKind, position: Pos2) -> CanvasNode {
    CanvasNode {
        id,
        kind,
        position,
        data: match kind {
            NodeKind::Input => NodeData::Input(InputNodeState::default()),
            _ => NodeData::None,
        },
    }
}

pub(crate) fn paint_node_chrome(ui: &Ui, rect: Rect, header_h: f32, active: bool, accent: Color32) {
    let painter = ui.painter();
    // Fill first, then stroke on top so the header never covers the outline.
    painter.rect_filled(rect, 6.0, NODE_FILL);
    let header = Rect::from_min_max(
        rect.min + vec2(1.0, 1.0),
        pos2(rect.right() - 1.0, rect.top() + header_h),
    );
    painter.rect_filled(
        header,
        CornerRadius {
            nw: 5,
            ne: 5,
            sw: 0,
            se: 0,
        },
        NODE_HEADER,
    );
    let stroke = if active {
        Stroke::new(1.5, accent)
    } else {
        Stroke::new(1.0, Color32::from_rgb(58, 58, 58))
    };
    painter.rect_stroke(rect, 6.0, stroke, StrokeKind::Inside);
}

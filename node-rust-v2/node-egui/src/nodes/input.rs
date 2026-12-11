//! Input node — project file source.
//!
//! - **Inputs:** none (source node)
//! - **Outputs:** `data` (`File`) — selected file from the project `inputs/` folder
//! - **UI:** Blender-style header, "Input" row, file dropdown, Upload button
//! - **Behavior:** lists `{env}/inputs/`, can upload files into that folder, remembers selection

use std::path::{Path, PathBuf};

use eframe::egui::{
    self, Align2, FontId, Pos2, Rect, Sense, Ui, Vec2, pos2, vec2,
};

use super::{PortSide, PortSpec, handle_output_port, paint_node_chrome};
use crate::model::{CanvasNode, Genre, InputNodeState, NodeData, WireDrag};
use crate::theme::{BUTTON, HOVER, MUTED, TEXT};

pub const INPUT_OUTPUT_PORT: &str = "data";

pub const PORTS: &[PortSpec] = &[PortSpec {
    id: INPUT_OUTPUT_PORT,
    label: "Input",
    side: PortSide::Output,
    ty: super::ValueType::File,
}];

const WIDTH: f32 = 220.0;
const HEADER_H: f32 = 28.0;
const ROW_H: f32 = 28.0;
const PAD_X: f32 = 12.0;

pub fn ensure_inputs_dir(env_path: &str) -> PathBuf {
    let path = PathBuf::from(env_path).join("inputs");
    let _ = std::fs::create_dir_all(&path);
    path
}

pub fn list_input_files(inputs_dir: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(inputs_dir) else {
        return Vec::new();
    };
    let mut names = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file()
            && let Some(name) = path.file_name().and_then(|name| name.to_str())
        {
            names.push(name.to_owned());
        }
    }
    names.sort_by_key(|name| name.to_lowercase());
    names
}

fn upload_into(inputs_dir: &Path) -> Option<String> {
    let start = inputs_dir
        .canonicalize()
        .unwrap_or_else(|_| inputs_dir.to_path_buf());
    let path = rfd::FileDialog::new()
        .set_title("Upload input file")
        .set_directory(&start)
        .pick_file()?;
    let name = path.file_name()?.to_str()?.to_owned();
    let dest = inputs_dir.join(&name);
    if path != dest {
        std::fs::copy(&path, &dest).ok()?;
    }
    Some(name)
}

pub fn node_size(node: &CanvasNode) -> Vec2 {
    let collapsed = match &node.data {
        NodeData::Input(state) => state.collapsed,
        _ => false,
    };
    if collapsed {
        vec2(WIDTH, HEADER_H)
    } else {
        vec2(WIDTH, HEADER_H + ROW_H + 34.0 + 32.0 + 10.0)
    }
}

pub fn port_center(rect: Rect, node: &CanvasNode, port_id: &str) -> Option<Pos2> {
    if port_id != INPUT_OUTPUT_PORT {
        return None;
    }
    let collapsed = match &node.data {
        NodeData::Input(state) => state.collapsed,
        _ => false,
    };
    let y = if collapsed {
        rect.center().y
    } else {
        rect.top() + HEADER_H + ROW_H * 0.5
    };
    Some(pos2(rect.right(), y))
}

pub fn draw(
    ui: &mut Ui,
    node: &mut CanvasNode,
    wire: &mut Option<WireDrag>,
    inputs_dir: &Path,
) -> bool {
    if !matches!(node.data, NodeData::Input(_)) {
        node.data = NodeData::Input(InputNodeState::default());
    }

    let mut interacted = false;
    let size = node_size(node);
    // Interact at the last committed position, then apply drag before painting so
    // chrome + title share one rect (avoids the header visually lagging the body).
    let header_hit = Rect::from_min_size(node.position, vec2(size.x, HEADER_H));
    let header_drag = ui.interact(
        header_hit,
        ui.scope_id().with(("input-header", node.id)),
        Sense::click_and_drag(),
    );

    if header_drag.dragged() {
        let next = node.position + header_drag.drag_delta();
        // Whole pixels so the fill and the outline stay on the same grid while dragging.
        node.position = pos2(next.x.round(), next.y.round());
        interacted = true;
    }

    let collapsed = match &node.data {
        NodeData::Input(state) => state.collapsed,
        _ => false,
    };
    if header_drag.clicked() {
        if let NodeData::Input(state) = &mut node.data {
            state.collapsed = !state.collapsed;
        }
        interacted = true;
    }

    let rect = Rect::from_min_size(node.position, node_size(node));
    let header = Rect::from_min_size(rect.min, vec2(rect.width(), HEADER_H));
    let outlined = header_drag.hovered() || header_drag.dragged();
    paint_node_chrome(ui, rect, HEADER_H, outlined, PORTS[0].ty.color());

    let bar = Rect::from_center_size(
        pos2(rect.left() + 10.0, header.center().y),
        vec2(4.0, 16.0),
    );
    ui.painter().rect_filled(bar, 2.0, Genre::Input.color());

    let chevron = if collapsed { "›" } else { "⌄" };
    let title_y = header.center().y;
    ui.painter().text(
        pos2(rect.left() + 20.0, title_y),
        Align2::LEFT_CENTER,
        chevron,
        FontId::proportional(14.0),
        TEXT,
    );
    ui.painter().text(
        pos2(rect.left() + 36.0, title_y),
        Align2::LEFT_CENTER,
        "Input",
        FontId::proportional(13.0),
        TEXT,
    );

    let port = port_center(rect, node, INPUT_OUTPUT_PORT).expect("input port");
    interacted |= handle_output_port(ui, node.id, INPUT_OUTPUT_PORT, port, PORTS[0].ty, wire);

    if collapsed {
        set_header_cursor(header_drag);
        return interacted;
    }

    let label_y = rect.top() + HEADER_H + ROW_H * 0.5;
    ui.painter().text(
        pos2(rect.left() + PAD_X, label_y),
        Align2::LEFT_CENTER,
        "Input",
        FontId::proportional(12.0),
        MUTED,
    );

    let files = list_input_files(inputs_dir);
    let selected = match &node.data {
        NodeData::Input(state) => state.selected_file.clone().unwrap_or_default(),
        _ => String::new(),
    };
    let selected_label = if selected.is_empty() {
        "Select file…".to_owned()
    } else {
        selected.clone()
    };

    let dropdown_rect = Rect::from_min_size(
        pos2(rect.left() + PAD_X, rect.top() + HEADER_H + ROW_H + 4.0),
        vec2(rect.width() - PAD_X * 2.0 - 8.0, 24.0),
    );
    let upload_rect = Rect::from_min_size(
        pos2(rect.left() + PAD_X, dropdown_rect.bottom() + 6.0),
        vec2(dropdown_rect.width(), 24.0),
    );

    let mut body = ui.new_child(
        egui::UiBuilder::new()
            .id_salt(("input-body", node.id))
            .max_rect(Rect::from_min_max(
                dropdown_rect.left_top(),
                upload_rect.right_bottom(),
            ))
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );

    let mut picked = selected.clone();
    egui::ComboBox::from_id_salt(("input-file", node.id))
        .width(dropdown_rect.width())
        .selected_text(selected_label)
        .show_ui(&mut body, |ui| {
            if files.is_empty() {
                ui.label(egui::RichText::new("No files in inputs/").color(MUTED));
            }
            for name in &files {
                if ui.selectable_label(picked == *name, name).clicked() {
                    picked = name.clone();
                }
            }
        });
    if picked != selected {
        if let NodeData::Input(state) = &mut node.data {
            state.selected_file = if picked.is_empty() {
                None
            } else {
                Some(picked)
            };
        }
        interacted = true;
    }

    body.add_space(6.0);
    let upload = body.add_sized(
        vec2(upload_rect.width(), 24.0),
        egui::Button::new("Upload…").fill(BUTTON),
    );
    if upload.hovered() {
        body.painter().rect_filled(upload.rect, 4.0, HOVER);
    }
    if upload.clicked()
        && let Some(name) = upload_into(inputs_dir)
        && let NodeData::Input(state) = &mut node.data
    {
        state.selected_file = Some(name);
        interacted = true;
    }

    set_header_cursor(header_drag);
    interacted || upload.hovered() || body.response().contains_pointer()
}

fn set_header_cursor(response: egui::Response) {
    if response.dragged() {
        response.on_hover_and_drag_cursor(egui::CursorIcon::Grabbing);
    } else {
        response.on_hover_cursor(egui::CursorIcon::PointingHand);
    }
}

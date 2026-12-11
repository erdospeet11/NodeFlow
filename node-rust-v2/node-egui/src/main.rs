use std::path::{Path, PathBuf};

use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontId, LayerId, Layout, Order, Pos2, Rect,
    Sense, Shape, Stroke, StrokeKind, Ui, UiBuilder, Vec2, pos2, vec2,
};
use serde::{Deserialize, Serialize};

mod model;
mod nodes;
mod theme;

use model::{EnvVar, Flow, FlowKind, NodeData, NodeKind, NodeMenu, Project};
use nodes::{
    CatalogItem, ensure_inputs_dir, filtered_catalog, new_canvas_node, take_pending_edge,
};
use theme::{
    APP_BG, BUTTON, CANVAS, CHROME, DEBUG_FILL, DEBUG_TEXT, DOT, HAIRLINE, HOVER, MUTED,
    SELECTED, START_FILL, START_TEXT, TEXT, apply_theme,
};

const MIN_ZOOM: f32 = 0.2;
const MAX_ZOOM: f32 = 2.5;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1200.0, 760.0]),
        ..Default::default()
    };
    eframe::run_native(
        "NodeFlow",
        options,
        Box::new(|_cc| Ok(Box::<NodeFlow>::default())),
    )
}

struct NodeFlow {
    name_input: String,
    name_error: String,
    focus_name: bool,
    projects: Vec<String>,
    project: Option<Project>,
    monitor: bool,
    environment: bool,
    debugging: bool,
    last_saved: Option<String>,
}

impl Default for NodeFlow {
    fn default() -> Self {
        Self {
            name_input: String::new(),
            name_error: String::new(),
            focus_name: true,
            projects: load_project_names(),
            project: None,
            monitor: false,
            environment: false,
            debugging: false,
            last_saved: None,
        }
    }
}

impl eframe::App for NodeFlow {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        apply_theme(ui);
        ui.painter().rect_filled(ui.max_rect(), 0.0, APP_BG);
        let title = self
            .project
            .as_ref()
            .map(|project| format!("{} — NodeFlow", project.name))
            .unwrap_or_else(|| "NodeFlow".to_owned());
        ui.ctx()
            .send_viewport_cmd(egui::ViewportCommand::Title(title));

        if self.project.is_none() {
            self.monitor = false;
            self.environment = false;
            project_gate(ui, self);
            return;
        }

        if self.monitor {
            if monitor_page(ui) {
                self.monitor = false;
            }
            self.persist_project();
            return;
        }

        if self.environment {
            let close = environment_page(ui, self.project.as_mut().expect("project is open"));
            if close {
                self.environment = false;
            }
            self.persist_project();
            return;
        }

        if sidebar(ui, self.project.as_mut().expect("project is open")) {
            self.persist_project();
            self.monitor = false;
            self.environment = false;
            self.debugging = false;
            self.project = None;
            self.projects = load_project_names();
            return;
        }

        let active = self.project.as_ref().and_then(|project| project.active);
        let env_path = self
            .project
            .as_ref()
            .map(|project| project.env_path.clone())
            .unwrap_or_default();
        if let Some(flow) = self
            .project
            .as_mut()
            .expect("project is open")
            .flows
            .iter_mut()
            .find(|flow| Some(flow.id) == active)
        {
            editor(
                ui,
                flow,
                &env_path,
                &mut self.debugging,
                &mut self.monitor,
                &mut self.environment,
            );
        } else if let Some(project) = self.project.as_mut() {
            empty_state(ui, project);
        }
        self.persist_project();
    }
}

fn sidebar(ui: &mut Ui, project: &mut Project) -> bool {
    let mut quit = false;
    egui::Panel::left("sidebar")
        .exact_size(260.0)
        .resizable(false)
        .frame(
            egui::Frame::new()
                .fill(CHROME)
                .inner_margin(egui::Margin::same(8)),
        )
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            if new_flow_button(ui).clicked() {
                add_flow(project);
            }
            ui.add_space(6.0);
            let footer = 84.0;
            egui::ScrollArea::vertical()
                .max_height((ui.available_height() - footer).max(0.0))
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    for flow in project.flows.iter() {
                        let selected = project.active == Some(flow.id);
                        if flow_row(ui, flow.id, &flow.name, selected).clicked() {
                            project.active = Some(flow.id);
                        }
                    }
                });
            ui.add_space(8.0);
            let _ = sidebar_button(ui, "Settings");
            ui.add_space(6.0);
            if sidebar_button(ui, "Quit project").clicked() {
                quit = true;
            }
        });
    quit
}

fn sidebar_button(ui: &mut Ui, label: &str) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::click());
    let fill = if response.hovered() { HOVER } else { BUTTON };
    ui.painter().rect_filled(rect, 6.0, fill);
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(13.0),
        TEXT,
    );
    response
}

fn project_gate(ui: &mut Ui, app: &mut NodeFlow) {
    let full = ui.max_rect();
    ui.painter().rect_filled(full, 0.0, APP_BG);
    let rect = Rect::from_center_size(full.center(), vec2(440.0, full.height().min(680.0)));
    let mut column = ui.new_child(
        UiBuilder::new()
            .id_salt("project_gate")
            .max_rect(rect)
            .layout(Layout::top_down(Align::Min)),
    );
    column.add_space(72.0);
    column.label(egui::RichText::new("NodeFlow").size(28.0).strong());
    column.add_space(6.0);
    column.label(
        egui::RichText::new("Name a project to open it, or create a new one.")
            .size(14.0)
            .color(MUTED),
    );
    column.label(
        egui::RichText::new("A project holds flows of different kinds.")
            .size(14.0)
            .color(MUTED),
    );
    column.add_space(18.0);
    let name = column.add(
        egui::TextEdit::singleline(&mut app.name_input)
            .hint_text("Project name")
            .desired_width(f32::INFINITY),
    );
    if app.focus_name {
        name.request_focus();
        app.focus_name = false;
    }
    let submit = name.lost_focus() && column.input(|input| input.key_pressed(egui::Key::Enter));
    column.add_space(10.0);
    let mut open = false;
    let mut create = false;
    column.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        open = gate_button(ui, "Open").clicked();
        create = gate_button(ui, "Create").clicked();
    });
    if submit {
        if project_exists(&app.name_input) {
            open = true;
        } else {
            create = true;
        }
    }
    if open {
        match open_project(&app.name_input) {
            Ok(project) => {
                app.last_saved = Some(content_stamp(&project));
                app.name_input = project.name.clone();
                app.name_error.clear();
                app.project = Some(project);
            }
            Err(error) => app.name_error = error,
        }
    } else if create {
        match create_project(&app.name_input) {
            Ok(project) => {
                app.last_saved = Some(content_stamp(&project));
                app.projects = load_project_names();
                app.name_input = project.name.clone();
                app.name_error.clear();
                app.project = Some(project);
            }
            Err(error) => app.name_error = error,
        }
    }
    if !app.name_error.is_empty() {
        column.add_space(8.0);
        column.label(
            egui::RichText::new(&app.name_error)
                .size(13.0)
                .color(Color32::from_rgb(251, 113, 133)),
        );
    }

    let names = app.projects.clone();
    if !names.is_empty() {
        column.add_space(22.0);
        column.label(egui::RichText::new("Projects").size(12.0).color(MUTED));
        column.add_space(4.0);
        egui::ScrollArea::vertical()
            .max_height(280.0)
            .show(&mut column, |ui| {
                for name in &names {
                    if text_row(ui, name, name, false).clicked() {
                        match open_project(name) {
                            Ok(project) => {
                                app.last_saved = Some(content_stamp(&project));
                                app.name_input = project.name.clone();
                                app.name_error.clear();
                                app.project = Some(project);
                            }
                            Err(error) => app.name_error = error,
                        }
                    }
                }
            });
    }
}

fn empty_state(ui: &mut Ui, project: &mut Project) {
    let rect = ui.available_rect_before_wrap();
    ui.painter().rect_filled(rect, 0.0, APP_BG);

    let card = Rect::from_center_size(rect.center(), vec2(360.0, 150.0));
    let mut column = ui.new_child(
        UiBuilder::new()
            .id_salt("empty")
            .max_rect(card)
            .layout(Layout::top_down(Align::Center)),
    );
    column.spacing_mut().item_spacing.y = 12.0;
    column.label(egui::RichText::new("NodeFlow").size(24.0).strong());
    column.label(
        egui::RichText::new("Create a flow to open the canvas.")
            .size(14.0)
            .color(MUTED),
    );
    if new_flow_button(&mut column).clicked() {
        add_flow(project);
    }
}

fn editor(
    ui: &mut Ui,
    flow: &mut Flow,
    env_path: &str,
    debugging: &mut bool,
    monitor: &mut bool,
    environment: &mut bool,
) {
    let header = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), 48.0));
    ui.allocate_exact_size(header.size(), Sense::hover());
    run_bar(ui, header, flow, env_path, monitor, environment);

    let canvas_rect = ui.available_rect_before_wrap();
    fit_scene_to_canvas(
        &mut flow.scene_rect,
        &mut flow.canvas_size,
        canvas_rect.size(),
    );
    let locked = flow.locked;
    let before_pan = flow.scene_rect;
    let node_drag = flow.wire.is_some() || flow.node_drag;
    let mut scene = egui::Scene::new()
        .zoom_range(MIN_ZOOM..=MAX_ZOOM)
        .scroll_zooms(true)
        .drag_pan_buttons(if node_drag {
            egui::DragPanButtons::MIDDLE
        } else {
            egui::DragPanButtons::PRIMARY | egui::DragPanButtons::MIDDLE
        });
    if locked {
        scene = scene.sense(Sense::hover());
    }
    let screen_size = canvas_rect.size();
    let inputs_dir = ensure_inputs_dir(env_path);
    let mut nodes = std::mem::take(&mut flow.nodes);
    let mut edges = std::mem::take(&mut flow.edges);
    let mut wire = flow.wire.take();
    let interaction = scene
        .show(ui, &mut flow.scene_rect, |ui| {
            paint_dots(ui, screen_size);
            nodes::draw_canvas_nodes(ui, &mut nodes, &edges, &mut wire, &inputs_dir)
        })
        .inner;
    if let Some(edge) = take_pending_edge(ui.ctx()) {
        edges.retain(|existing| {
            !(existing.to.node == edge.to.node && existing.to.port == edge.to.port)
        });
        edges.push(edge);
        wire = None;
    } else if wire.is_some() && ui.input(|input| input.pointer.any_released()) {
        wire = None;
    }
    flow.nodes = nodes;
    flow.edges = edges;
    flow.wire = wire;
    flow.node_drag = interaction.pan_locked;
    if locked || interaction.pan_locked {
        flow.scene_rect = before_pan;
    }

    canvas_controls(ui, canvas_rect, flow);
    run_island(ui, canvas_rect, flow, debugging);
    open_node_menu(ui, canvas_rect, flow);
    show_node_menu(ui, canvas_rect, flow);
}

fn run_bar(
    ui: &mut Ui,
    header: Rect,
    flow: &Flow,
    env_path: &str,
    monitor: &mut bool,
    environment: &mut bool,
) {
    let painter = ui.painter();
    painter.rect_filled(header, 0.0, CHROME);
    painter.hline(header.x_range(), header.bottom(), Stroke::new(1.0, HAIRLINE));

    let tools = [
        (Icon::Monitor, "Monitor"),
        (Icon::Deploy, "Deploy"),
        (Icon::Environment, "Environment"),
        (Icon::Files, "View files"),
    ];
    let style = header_button_style(ui, header, &tools);
    let tools_w = button_row_width(ui, &tools, &style);
    let tools_rect = Rect::from_min_size(
        pos2(header.right() - 12.0 - tools_w, header.center().y - style.height * 0.5),
        vec2(tools_w, style.height),
    );
    let name_rect = Rect::from_min_max(
        pos2(header.left() + 16.0, header.top()),
        pos2((tools_rect.left() - 8.0).max(header.left() + 16.0), header.bottom()),
    );
    ui.painter().with_clip_rect(name_rect).text(
        name_rect.left_center(),
        Align2::LEFT_CENTER,
        &flow.name,
        FontId::proportional(14.0),
        MUTED,
    );

    let mut tools_ui = ui.new_child(
        UiBuilder::new()
            .id_salt("header_tools")
            .max_rect(tools_rect)
            .layout(Layout::left_to_right(Align::Center)),
    );
    tools_ui.spacing_mut().item_spacing.x = style.gap;
    for (icon, label) in tools {
        if action_button(&mut tools_ui, icon, label, None, &style).clicked() {
            match label {
                "Monitor" => *monitor = true,
                "Environment" => *environment = true,
                "View files" => {
                    let _ = open_flow_folder(env_path, flow);
                }
                _ => {}
            }
        }
    }
}

fn monitor_page(ui: &mut Ui) -> bool {
    let full = ui.max_rect();
    ui.painter().rect_filled(full, 0.0, APP_BG);

    let header = Rect::from_min_size(full.min, vec2(full.width(), 48.0));
    ui.painter().rect_filled(header, 0.0, CHROME);
    ui.painter()
        .hline(header.x_range(), header.bottom(), Stroke::new(1.0, HAIRLINE));
    ui.painter().text(
        header.left_center() + vec2(20.0, 0.0),
        Align2::LEFT_CENTER,
        "Monitor",
        FontId::proportional(16.0),
        TEXT,
    );

    let close_rect = Rect::from_min_size(
        pos2(header.right() - 92.0, header.center().y - 16.0),
        vec2(76.0, 32.0),
    );
    ui.new_child(
        UiBuilder::new()
            .id_salt("monitor_close")
            .max_rect(close_rect),
    )
    .add_sized(close_rect.size(), egui::Button::new("Close"))
    .clicked()
}

fn environment_page(ui: &mut Ui, project: &mut Project) -> bool {
    let full = ui.max_rect();
    ui.painter().rect_filled(full, 0.0, APP_BG);

    let header = Rect::from_min_size(full.min, vec2(full.width(), 48.0));
    ui.painter().rect_filled(header, 0.0, CHROME);
    ui.painter()
        .hline(header.x_range(), header.bottom(), Stroke::new(1.0, HAIRLINE));
    ui.painter().text(
        header.left_center() + vec2(20.0, 0.0),
        Align2::LEFT_CENTER,
        "Environment",
        FontId::proportional(16.0),
        TEXT,
    );

    let close_rect = Rect::from_min_size(
        pos2(header.right() - 92.0, header.center().y - 16.0),
        vec2(76.0, 32.0),
    );
    let close = ui
        .new_child(
            UiBuilder::new()
                .id_salt("environment_close")
                .max_rect(close_rect),
        )
        .add_sized(close_rect.size(), egui::Button::new("Close"))
        .clicked();

    let body = Rect::from_min_max(
        pos2(full.left(), header.bottom()),
        full.right_bottom(),
    );
    let mut page = ui.new_child(
        UiBuilder::new()
            .id_salt("environment_page")
            .max_rect(body)
            .layout(Layout::top_down(Align::Min)),
    );
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(&mut page, |ui| {
            ui.add_space(28.0);
            ui.horizontal(|ui| {
                ui.add_space(48.0);
                ui.vertical(|ui| {
                    ui.set_width((ui.available_width() - 48.0).min(720.0));
                    detail_row(ui, "Project name", &project.name, false);
                    detail_row(ui, "Created", &format_timestamp(project.created_at), false);
                    detail_row(
                        ui,
                        "Last modified",
                        &format_timestamp(project.modified_at),
                        false,
                    );
                    detail_row(ui, "Environment path", &project.env_path, true);
                    ui.add_space(28.0);
                    ui.label(
                        egui::RichText::new("Environment variables")
                            .size(18.0)
                            .strong(),
                    );
                    ui.add_space(8.0);
                    if project.variables.is_empty() {
                        ui.label(
                            egui::RichText::new("No variables yet.")
                                .size(14.0)
                                .color(MUTED),
                        );
                    }
                    let mut remove = None;
                    for (index, variable) in project.variables.iter_mut().enumerate() {
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            ui.add(
                                egui::TextEdit::singleline(&mut variable.key)
                                    .hint_text("Name")
                                    .desired_width(200.0),
                            );
                            ui.add(
                                egui::TextEdit::singleline(&mut variable.value)
                                    .hint_text("Value")
                                    .desired_width(320.0),
                            );
                            if ui.button("Remove").clicked() {
                                remove = Some(index);
                            }
                        });
                    }
                    if let Some(index) = remove {
                        project.variables.remove(index);
                    }
                    ui.add_space(12.0);
                    if ui.button("Add variable").clicked() {
                        project.variables.push(EnvVar {
                            key: String::new(),
                            value: String::new(),
                        });
                    }
                    ui.add_space(32.0);
                });
            });
        });
    close
}

fn detail_row(ui: &mut Ui, label: &str, value: &str, monospace: bool) {
    ui.add_space(16.0);
    ui.label(egui::RichText::new(label).size(12.0).color(MUTED));
    ui.add_space(4.0);
    let font = if monospace {
        FontId::monospace(15.0)
    } else {
        FontId::proportional(16.0)
    };
    ui.label(egui::RichText::new(value).font(font).color(TEXT));
}

fn run_buttons() -> [(Icon, &'static str); 3] {
    [
        (Icon::Play, "Start"),
        (Icon::Stop, "Stop"),
        (Icon::Bug, "Debug"),
    ]
}

fn run_island_rect(ui: &Ui, canvas: Rect) -> Rect {
    let style = ButtonStyle::labeled(1.0);
    let buttons = run_buttons();
    let inner = button_row_width(ui, &buttons, &style);
    let pad = 6.0;
    let size = vec2(inner + pad * 2.0, style.height + pad * 2.0);
    Rect::from_center_size(
        pos2(canvas.center().x, canvas.top() + 16.0 + size.y * 0.5),
        size,
    )
}

fn run_island(ui: &mut Ui, canvas: Rect, flow: &mut Flow, debugging: &mut bool) {
    let rect = run_island_rect(ui, canvas);
    let style = ButtonStyle::labeled(1.0);
    let pad = 6.0;
    let content = Rect::from_min_size(
        rect.min + vec2(pad, pad),
        vec2(rect.width() - pad * 2.0, style.height),
    );
    let layer = LayerId::new(Order::Foreground, ui.scope_id().with("run_island"));
    ui.ctx().layer_painter(layer).rect(
        rect,
        12.0,
        Color32::from_rgb(28, 28, 28),
        Stroke::new(1.0, HAIRLINE),
        StrokeKind::Inside,
    );
    let mut island = ui.new_child(
        UiBuilder::new()
            .id_salt("run_island")
            .max_rect(content)
            .layer_id(layer)
            .layout(Layout::left_to_right(Align::Center)),
    );
    island.spacing_mut().item_spacing.x = style.gap;

    let start_tone = flow.running.then_some((START_FILL, START_TEXT));
    if action_button(&mut island, Icon::Play, "Start", start_tone, &style).clicked() && !flow.running
    {
        flow.running = true;
    }
    if action_button(&mut island, Icon::Stop, "Stop", None, &style).clicked() {
        flow.running = false;
    }
    let debug_tone = (*debugging).then_some((DEBUG_FILL, DEBUG_TEXT));
    if action_button(&mut island, Icon::Bug, "Debug", debug_tone, &style).clicked() {
        *debugging = !*debugging;
    }
}

struct ButtonStyle {
    font: f32,
    icon: f32,
    height: f32,
    pad: f32,
    icon_gap: f32,
    gap: f32,
    corner: f32,
    show_label: bool,
}

impl ButtonStyle {
    fn labeled(scale: f32) -> Self {
        let scale = scale.clamp(0.62, 1.0);
        Self {
            font: 14.0 * scale,
            icon: 14.0 * scale,
            height: (32.0 * scale).clamp(26.0, 32.0),
            pad: 12.0 * scale,
            icon_gap: 6.0 * scale,
            gap: (4.0 * scale).max(2.0),
            corner: 8.0 * scale,
            show_label: true,
        }
    }

    fn icons(scale: f32) -> Self {
        let scale = scale.clamp(0.8, 1.0);
        Self {
            font: 14.0,
            icon: 16.0 * scale,
            height: 32.0,
            pad: 8.0 * scale,
            icon_gap: 0.0,
            gap: 2.0,
            corner: 8.0,
            show_label: false,
        }
    }
}

fn header_button_style(ui: &Ui, header: Rect, tools: &[(Icon, &str)]) -> ButtonStyle {
    let labeled = ButtonStyle::labeled(1.0);
    let available = (header.width() - 16.0 - 88.0 - 12.0).max(1.0);
    let needed = button_row_width(ui, tools, &labeled);
    if needed <= available {
        return labeled;
    }

    let scale = available / needed;
    if scale >= 0.62 {
        return ButtonStyle::labeled(scale);
    }

    let icons = ButtonStyle::icons(1.0);
    let icon_needed = button_row_width(ui, tools, &icons);
    ButtonStyle::icons((available / icon_needed.max(1.0)).min(1.0))
}

fn button_row_width(ui: &Ui, buttons: &[(Icon, &str)], style: &ButtonStyle) -> f32 {
    if buttons.is_empty() {
        return 0.0;
    }
    buttons
        .iter()
        .map(|(_, label)| action_width(ui, label, style))
        .sum::<f32>()
        + style.gap * (buttons.len() - 1) as f32
}

fn controls_rect(canvas_rect: Rect) -> Rect {
    let cell = 28.0;
    let height = cell * 4.0;
    Rect::from_min_size(
        pos2(canvas_rect.left() + 12.0, canvas_rect.bottom() - 16.0 - height),
        vec2(cell, height),
    )
}

fn canvas_controls(ui: &mut Ui, canvas_rect: Rect, flow: &mut Flow) {
    let rect = controls_rect(canvas_rect);
    let mut controls = ui.new_child(
        UiBuilder::new()
            .id_salt("canvas_controls")
            .max_rect(rect)
            .layer_id(LayerId::new(
                Order::Foreground,
                ui.scope_id().with("canvas_controls"),
            ))
            .layout(Layout::top_down(Align::Center)),
    );
    controls.spacing_mut().item_spacing.y = 0.0;
    controls.painter().rect(
        rect,
        6.0,
        Color32::from_rgb(28, 28, 28),
        Stroke::new(1.0, HAIRLINE),
        StrokeKind::Inside,
    );

    let canvas_size = flow.canvas_size.unwrap_or(canvas_rect.size());
    if control_button(&mut controls, ControlIcon::Plus, false).clicked() {
        zoom_scene(&mut flow.scene_rect, canvas_size, 1.2);
    }
    if control_button(&mut controls, ControlIcon::Minus, false).clicked() {
        zoom_scene(&mut flow.scene_rect, canvas_size, 1.0 / 1.2);
    }
    if control_button(&mut controls, ControlIcon::Fit, false).clicked() {
        flow.scene_rect = Rect::from_center_size(Pos2::ZERO, canvas_size);
    }
    if control_button(&mut controls, ControlIcon::Lock, flow.locked).clicked() {
        flow.locked = !flow.locked;
    }
}

fn add_flow(project: &mut Project) {
    project.next_number = project.next_number.saturating_add(1);
    let flow = Flow {
        id: project.next_id,
        name: format!("Flow {}", project.next_number),
        ..Flow::default()
    };
    let _ = ensure_flow_folder(&project.env_path, &flow);
    project.next_id = project.next_id.saturating_add(1);
    project.active = Some(flow.id);
    project.flows.push(flow);
}

fn flow_folder(env_path: &str, flow: &Flow) -> PathBuf {
    let mut name = slug(&flow.name);
    if name.is_empty() {
        name = format!("flow-{}", flow.id);
    }
    PathBuf::from(env_path)
        .join("flows")
        .join(format!("{}-{}", flow.id, name))
}

fn ensure_flow_folder(env_path: &str, flow: &Flow) -> std::io::Result<PathBuf> {
    let path = flow_folder(env_path, flow);
    std::fs::create_dir_all(&path)?;
    Ok(path)
}

fn open_flow_folder(env_path: &str, flow: &Flow) -> std::io::Result<()> {
    let path = ensure_flow_folder(env_path, flow)?;
    open_in_file_manager(&path)
}

fn open_in_file_manager(path: &Path) -> std::io::Result<()> {
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open").arg(path).spawn()?;
    }
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("explorer").arg(path).spawn()?;
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        std::process::Command::new("xdg-open").arg(path).spawn()?;
    }
    Ok(())
}

fn new_flow_button(ui: &mut Ui) -> egui::Response {
    let width = ui.available_width().max(140.0);
    let (rect, response) = ui.allocate_exact_size(vec2(width, 40.0), Sense::click());
    let fill = if response.hovered() { HOVER } else { BUTTON };
    ui.painter().rect_filled(rect, 8.0, fill);
    let icon = Rect::from_center_size(pos2(rect.left() + 22.0, rect.center().y), vec2(14.0, 14.0));
    paint_plus(ui.painter(), icon, TEXT);
    ui.painter().text(
        pos2(rect.left() + 36.0, rect.center().y),
        Align2::LEFT_CENTER,
        "New Flow",
        FontId::proportional(14.0),
        TEXT,
    );
    response
}

fn text_row(ui: &mut Ui, id: &str, name: &str, selected: bool) -> egui::Response {
    flow_row(ui, id, name, selected)
}

fn gate_button(ui: &mut Ui, label: &str) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(120.0, 36.0), Sense::click());
    let fill = if response.hovered() { HOVER } else { BUTTON };
    ui.painter().rect_filled(rect, 8.0, fill);
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(14.0),
        TEXT,
    );
    response
}

fn flow_row(
    ui: &mut Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    name: &str,
    selected: bool,
) -> egui::Response {
    ui.push_id(id, |ui| {
        let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 36.0), Sense::click());
        let fill = if selected {
            SELECTED
        } else if response.hovered() {
            HOVER
        } else {
            Color32::TRANSPARENT
        };
        if fill != Color32::TRANSPARENT {
            ui.painter().rect_filled(rect, 8.0, fill);
        }
        ui.painter().text(
            pos2(rect.left() + 12.0, rect.center().y),
            Align2::LEFT_CENTER,
            name,
            FontId::proportional(14.0),
            TEXT,
        );
        response
    })
    .inner
}

#[derive(Clone, Copy)]
enum Icon {
    Play,
    Stop,
    Bug,
    Monitor,
    Deploy,
    Environment,
    Files,
}

fn action_width(ui: &Ui, label: &str, style: &ButtonStyle) -> f32 {
    if !style.show_label {
        return style.pad + style.icon + style.pad;
    }
    let galley = ui.painter().layout_no_wrap(
        label.to_owned(),
        FontId::proportional(style.font),
        TEXT,
    );
    style.pad + style.icon + style.icon_gap + galley.size().x + style.pad
}

fn action_button(
    ui: &mut Ui,
    icon: Icon,
    label: &str,
    tone: Option<(Color32, Color32)>,
    style: &ButtonStyle,
) -> egui::Response {
    let text_color = tone.map(|(_, text)| text).unwrap_or(TEXT);
    let width = action_width(ui, label, style);
    let (rect, response) = ui.allocate_exact_size(vec2(width, style.height), Sense::click());
    let fill = if let Some((fill, _)) = tone {
        fill
    } else if response.hovered() {
        HOVER
    } else {
        Color32::TRANSPARENT
    };
    if fill != Color32::TRANSPARENT {
        ui.painter().rect_filled(rect, style.corner, fill);
    }

    let icon_x = if style.show_label {
        rect.left() + style.pad + style.icon * 0.5
    } else {
        rect.center().x
    };
    let icon_rect = Rect::from_center_size(pos2(icon_x, rect.center().y), Vec2::splat(style.icon));
    paint_icon(ui.painter(), icon_rect, icon, text_color);
    if style.show_label {
        ui.painter().text(
            pos2(rect.left() + style.pad + style.icon + style.icon_gap, rect.center().y),
            Align2::LEFT_CENTER,
            label,
            FontId::proportional(style.font),
            text_color,
        );
        response
    } else {
        response.on_hover_text(label)
    }
}

#[derive(Clone, Copy)]
enum ControlIcon {
    Plus,
    Minus,
    Fit,
    Lock,
}

fn control_button(ui: &mut Ui, icon: ControlIcon, active: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::click());
    if active {
        ui.painter().rect_filled(rect, 0.0, SELECTED);
    } else if response.hovered() {
        ui.painter().rect_filled(rect, 0.0, HOVER);
    }
    let color = if active { START_TEXT } else { TEXT };
    match icon {
        ControlIcon::Plus => paint_plus(ui.painter(), rect.shrink(7.0), color),
        ControlIcon::Minus => paint_minus(ui.painter(), rect.shrink(7.0), color),
        ControlIcon::Fit => paint_fit(ui.painter(), rect, color),
        ControlIcon::Lock => paint_lock(ui.painter(), rect, color),
    }
    response
}

fn paint_icon(painter: &egui::Painter, rect: Rect, icon: Icon, color: Color32) {
    let s = rect.height() / 14.0;
    match icon {
        Icon::Play => {
            let play = Rect::from_center_size(rect.center(), vec2(8.0 * s, 10.0 * s));
            painter.add(Shape::rotated_triangle(
                play,
                -std::f32::consts::FRAC_PI_2,
                color,
            ));
        }
        Icon::Stop => {
            let stop = Rect::from_center_size(rect.center(), Vec2::splat(8.0 * s));
            painter.rect_filled(stop, 1.5 * s, color);
        }
        Icon::Bug => paint_bug(painter, rect, color),
        Icon::Monitor => paint_monitor(painter, rect, color),
        Icon::Deploy => paint_deploy(painter, rect, color),
        Icon::Environment => paint_sliders(painter, rect, color),
        Icon::Files => paint_folder(painter, rect, color),
    }
}

fn paint_monitor(painter: &egui::Painter, rect: Rect, color: Color32) {
    let s = rect.height() / 14.0;
    let stroke = Stroke::new((1.3 * s).max(1.0), color);
    let screen = Rect::from_center_size(rect.center() + vec2(0.0, -1.5 * s), vec2(12.0 * s, 8.0 * s));
    painter.rect_stroke(screen, 1.0 * s, stroke, StrokeKind::Middle);
    let foot = rect.center() + vec2(0.0, 5.5 * s);
    painter.line_segment([rect.center() + vec2(0.0, 2.5 * s), foot], stroke);
    painter.line_segment([foot + vec2(-3.5 * s, 0.0), foot + vec2(3.5 * s, 0.0)], stroke);
}

fn paint_deploy(painter: &egui::Painter, rect: Rect, color: Color32) {
    let s = rect.height() / 14.0;
    let stroke = Stroke::new((1.4 * s).max(1.0), color);
    let tip = rect.center() + vec2(0.0, -5.5 * s);
    painter.line_segment([rect.center() + vec2(0.0, 6.0 * s), tip], stroke);
    painter.line_segment([tip, tip + vec2(-4.0 * s, 4.0 * s)], stroke);
    painter.line_segment([tip, tip + vec2(4.0 * s, 4.0 * s)], stroke);
}

fn paint_sliders(painter: &egui::Painter, rect: Rect, color: Color32) {
    let s = rect.height() / 14.0;
    let stroke = Stroke::new((1.3 * s).max(1.0), color);
    let rows = [
        (rect.center().y - 4.0 * s, rect.center().x - 2.0 * s),
        (rect.center().y, rect.center().x + 2.5 * s),
        (rect.center().y + 4.0 * s, rect.center().x - 1.0 * s),
    ];
    for (y, knob) in rows {
        painter.line_segment(
            [pos2(rect.center().x - 6.0 * s, y), pos2(rect.center().x + 6.0 * s, y)],
            stroke,
        );
        painter.circle_filled(pos2(knob, y), 1.7 * s, color);
    }
}

fn paint_folder(painter: &egui::Painter, rect: Rect, color: Color32) {
    let s = rect.height() / 14.0;
    let stroke = Stroke::new((1.3 * s).max(1.0), color);
    let body = Rect::from_center_size(rect.center() + vec2(0.0, 1.5 * s), vec2(12.0 * s, 8.0 * s));
    painter.rect_stroke(body, 1.0 * s, stroke, StrokeKind::Middle);
    let tab = body.left_top();
    painter.line_segment([tab, tab + vec2(3.5 * s, -3.0 * s)], stroke);
    painter.line_segment([tab + vec2(3.5 * s, -3.0 * s), tab + vec2(7.0 * s, -3.0 * s)], stroke);
    painter.line_segment([tab + vec2(7.0 * s, -3.0 * s), tab + vec2(7.0 * s, 0.0)], stroke);
}

fn paint_plus(painter: &egui::Painter, rect: Rect, color: Color32) {
    let stroke = Stroke::new(1.6, color);
    painter.line_segment([rect.left_center(), rect.right_center()], stroke);
    painter.line_segment([rect.center_top(), rect.center_bottom()], stroke);
}

fn paint_minus(painter: &egui::Painter, rect: Rect, color: Color32) {
    painter.line_segment(
        [rect.left_center(), rect.right_center()],
        Stroke::new(1.6, color),
    );
}

fn paint_fit(painter: &egui::Painter, rect: Rect, color: Color32) {
    let stroke = Stroke::new(1.4, color);
    let frame = rect.shrink(8.0);
    let arm = 4.5;
    for corner in [
        frame.left_top(),
        frame.right_top(),
        frame.left_bottom(),
        frame.right_bottom(),
    ] {
        let dx = if corner.x < frame.center().x { arm } else { -arm };
        let dy = if corner.y < frame.center().y { arm } else { -arm };
        painter.line_segment([corner, corner + vec2(dx, 0.0)], stroke);
        painter.line_segment([corner, corner + vec2(0.0, dy)], stroke);
    }
}

fn paint_lock(painter: &egui::Painter, rect: Rect, color: Color32) {
    let stroke = Stroke::new(1.4, color);
    let body = Rect::from_center_size(rect.center() + vec2(0.0, 3.0), vec2(9.0, 7.0));
    painter.rect_stroke(body, CornerRadius::same(1), stroke, StrokeKind::Middle);
    let top = body.top();
    let mid = rect.center().x;
    painter.line_segment([pos2(mid - 3.0, top), pos2(mid - 3.0, top - 2.0)], stroke);
    painter.line_segment([pos2(mid + 3.0, top), pos2(mid + 3.0, top - 2.0)], stroke);
    painter.line_segment([pos2(mid - 3.0, top - 2.0), pos2(mid, top - 4.5)], stroke);
    painter.line_segment([pos2(mid + 3.0, top - 2.0), pos2(mid, top - 4.5)], stroke);
}

fn paint_bug(painter: &egui::Painter, rect: Rect, color: Color32) {
    let s = rect.height() / 14.0;
    let stroke = Stroke::new((1.3 * s).max(1.0), color);
    let center = rect.center();
    let at = |x: f32, y: f32| center + vec2(x, y) * s;
    painter.line_segment([at(-1.5, -5.0), at(-4.0, -7.0)], stroke);
    painter.line_segment([at(1.5, -5.0), at(4.0, -7.0)], stroke);
    painter.circle_stroke(at(0.0, -3.2), 2.1 * s, stroke);
    painter.circle_stroke(at(0.0, 1.6), 3.3 * s, stroke);
    painter.line_segment([at(-3.0, 0.0), at(-6.0, -1.5)], stroke);
    painter.line_segment([at(3.0, 0.0), at(6.0, -1.5)], stroke);
    painter.line_segment([at(-3.2, 2.4), at(-6.0, 4.0)], stroke);
    painter.line_segment([at(3.2, 2.4), at(6.0, 4.0)], stroke);
}

fn open_node_menu(ui: &Ui, canvas: Rect, flow: &mut Flow) {
    let click = ui.input(|input| {
        if !input.pointer.secondary_clicked() {
            return None;
        }
        input.pointer.interact_pos()
    });
    let Some(screen) = click else {
        return;
    };
    if !canvas.contains(screen)
        || controls_rect(canvas).contains(screen)
        || run_island_rect(ui, canvas).contains(screen)
    {
        return;
    }
    if flow.menu.as_ref().and_then(|menu| menu.rect).is_some_and(|rect| rect.contains(screen)) {
        return;
    }

    flow.menu = Some(NodeMenu {
        screen,
        scene: screen_to_scene(screen, canvas, flow.scene_rect),
        query: String::new(),
        focus_search: true,
        rect: None,
    });
}

fn show_node_menu(ui: &Ui, canvas: Rect, flow: &mut Flow) {
    let Some(mut menu) = flow.menu.take() else {
        return;
    };

    let mut picked = None;
    let response = egui::Area::new(ui.scope_id().with("node_menu"))
        .order(Order::Foreground)
        .fixed_pos(menu.screen)
        .constrain_to(canvas.shrink(8.0))
        .movable(false)
        .show(ui.ctx(), |ui| {
            picked = node_menu_contents(ui, &mut menu);
        });
    menu.rect = Some(response.response.rect);

    if picked.is_some() {
        if let Some(kind) = picked {
            let id = flow.next_node_id;
            flow.next_node_id = flow.next_node_id.saturating_add(1);
            flow.nodes.push(new_canvas_node(id, kind, menu.scene));
        }
        return;
    }

    let dismiss = ui.input(|input| {
        if input.key_pressed(egui::Key::Escape) {
            return true;
        }
        input.pointer.primary_clicked()
            && input
                .pointer
                .interact_pos()
                .is_some_and(|pos| !response.response.rect.contains(pos))
    });
    if !dismiss {
        flow.menu = Some(menu);
    }
}

fn node_menu_contents(ui: &mut Ui, menu: &mut NodeMenu) -> Option<NodeKind> {
    let frame = egui::Frame::new()
        .fill(Color32::from_rgb(26, 26, 26))
        .stroke(Stroke::new(1.0, HAIRLINE))
        .corner_radius(10.0)
        .inner_margin(egui::Margin::same(8));

    let mut picked = None;
    frame.show(ui, |ui| {
        ui.set_min_width(260.0);
        ui.set_max_width(280.0);
        let search = ui.add(
            egui::TextEdit::singleline(&mut menu.query)
                .hint_text("Search nodes")
                .desired_width(f32::INFINITY),
        );
        if menu.focus_search {
            search.request_focus();
            menu.focus_search = false;
        }

        ui.add_space(6.0);
        let matches = filtered_catalog(&menu.query);
        egui::ScrollArea::vertical()
            .max_height(320.0)
            .show(ui, |ui| {
                if matches.is_empty() {
                    ui.label(egui::RichText::new("No matching nodes").color(MUTED));
                    return;
                }
                let mut previous = None;
                for item in matches {
                    if previous != Some(item.genre) {
                        if previous.is_some() {
                            ui.add_space(6.0);
                        }
                        ui.label(
                            egui::RichText::new(item.genre.label())
                                .size(11.0)
                                .color(item.genre.color())
                                .strong(),
                        );
                        previous = Some(item.genre);
                    }
                    if catalog_row(ui, item).clicked() {
                        picked = Some(item.kind);
                    }
                }
            });
    });
    picked
}

fn catalog_row(ui: &mut Ui, item: &CatalogItem) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 46.0), Sense::click());
    if response.hovered() {
        ui.painter().rect_filled(rect, 6.0, HOVER);
    }
    let swatch = Rect::from_center_size(
        pos2(rect.left() + 14.0, rect.center().y),
        vec2(8.0, 28.0),
    );
    ui.painter().rect_filled(swatch, 2.0, item.genre.color());
    ui.painter().text(
        pos2(rect.left() + 30.0, rect.top() + 6.0),
        Align2::LEFT_TOP,
        item.label,
        FontId::proportional(14.0),
        TEXT,
    );
    ui.painter().text(
        pos2(rect.left() + 30.0, rect.top() + 24.0),
        Align2::LEFT_TOP,
        item.description,
        FontId::proportional(12.0),
        MUTED,
    );
    response
}

fn screen_to_scene(screen: Pos2, canvas: Rect, scene: Rect) -> Pos2 {
    if canvas.width() < 1.0 || canvas.height() < 1.0 {
        return scene.center();
    }
    let x = (screen.x - canvas.left()) / canvas.width();
    let y = (screen.y - canvas.top()) / canvas.height();
    pos2(
        scene.left() + x * scene.width(),
        scene.top() + y * scene.height(),
    )
}

fn paint_dots(ui: &mut Ui, screen_size: Vec2) {
    let view = ui.clip_rect();
    if view.width() < 1.0 || view.height() < 1.0 || screen_size.x < 1.0 {
        return;
    }

    let painter = ui.painter();
    painter.rect_filled(view, 0.0, CANVAS);

    let scale = screen_size.x / view.width();
    let mut spacing = 18.0;
    let columns = view.width() / spacing;
    if columns > 90.0 {
        spacing *= (columns / 90.0).ceil();
    }
    let radius = (1.15 / scale).clamp(0.4, 2.2);
    let mut x = (view.left() / spacing).floor() * spacing;
    while x <= view.right() {
        let mut y = (view.top() / spacing).floor() * spacing;
        while y <= view.bottom() {
            painter.circle_filled(pos2(x, y), radius, DOT);
            y += spacing;
        }
        x += spacing;
    }
}

fn fit_scene_to_canvas(scene_rect: &mut Rect, canvas_size: &mut Option<Vec2>, new_size: Vec2) {
    if new_size.x < 1.0 || new_size.y < 1.0 {
        return;
    }

    let Some(prev) = *canvas_size else {
        *scene_rect = Rect::from_center_size(scene_rect.center(), new_size);
        *canvas_size = Some(new_size);
        return;
    };

    if (prev.x - new_size.x).abs() < 0.5 && (prev.y - new_size.y).abs() < 0.5 {
        return;
    }

    let scale = prev.x / scene_rect.width().max(1.0);
    *scene_rect = Rect::from_center_size(scene_rect.center(), new_size / scale);
    *canvas_size = Some(new_size);
}

fn zoom_scene(scene_rect: &mut Rect, canvas_size: Vec2, factor: f32) {
    if canvas_size.x < 1.0 || scene_rect.width() < 1.0 {
        return;
    }
    let scale = (canvas_size.x / scene_rect.width() * factor).clamp(MIN_ZOOM, MAX_ZOOM);
    *scene_rect = Rect::from_center_size(scene_rect.center(), canvas_size / scale);
}

impl NodeFlow {
    fn persist_project(&mut self) {
        let Some(project) = &mut self.project else {
            return;
        };
        let stamp = content_stamp(project);
        if self.last_saved.as_ref() == Some(&stamp) {
            return;
        }
        project.modified_at = unix_now();
        let Ok(text) = serde_json::to_string_pretty(&StoredProject::from(&*project)) else {
            return;
        };
        if save_project_text(&project.name, &text).is_ok() {
            self.last_saved = Some(content_stamp(project));
        }
    }
}

fn content_stamp(project: &Project) -> String {
    let mut stored = StoredProject::from(project);
    stored.modified_at = 0;
    serde_json::to_string(&stored).unwrap_or_default()
}

#[derive(Serialize, Deserialize)]
struct StoredProject {
    name: String,
    next_id: u64,
    next_number: u32,
    flows: Vec<StoredFlow>,
    #[serde(default)]
    created_at: i64,
    #[serde(default)]
    modified_at: i64,
    #[serde(default)]
    env_path: String,
    #[serde(default)]
    variables: Vec<EnvVar>,
}

#[derive(Serialize, Deserialize)]
struct StoredFlow {
    id: u64,
    name: String,
    kind: FlowKind,
    nodes: Vec<StoredNode>,
    #[serde(default)]
    edges: Vec<StoredEdge>,
    #[serde(default = "default_next_node_id")]
    next_node_id: u64,
}

fn default_next_node_id() -> u64 {
    1
}

#[derive(Serialize, Deserialize)]
struct StoredNode {
    #[serde(default)]
    id: u64,
    kind: NodeKind,
    x: f32,
    y: f32,
    #[serde(default)]
    selected_file: Option<String>,
}

#[derive(Serialize, Deserialize)]
struct StoredEdge {
    from_node: u64,
    from_port: String,
    to_node: u64,
    to_port: String,
}

impl From<&Project> for StoredProject {
    fn from(project: &Project) -> Self {
        Self {
            name: project.name.clone(),
            next_id: project.next_id,
            next_number: project.next_number,
            flows: project.flows.iter().map(StoredFlow::from).collect(),
            created_at: project.created_at,
            modified_at: project.modified_at,
            env_path: project.env_path.clone(),
            variables: project.variables.clone(),
        }
    }
}

impl From<&Flow> for StoredFlow {
    fn from(flow: &Flow) -> Self {
        Self {
            id: flow.id,
            name: flow.name.clone(),
            kind: flow.kind,
            nodes: flow
                .nodes
                .iter()
                .map(|node| StoredNode {
                    id: node.id,
                    kind: node.kind,
                    x: node.position.x,
                    y: node.position.y,
                    selected_file: match &node.data {
                        NodeData::Input(state) => state.selected_file.clone(),
                        NodeData::None => None,
                    },
                })
                .collect(),
            edges: flow
                .edges
                .iter()
                .map(|edge| StoredEdge {
                    from_node: edge.from.node,
                    from_port: edge.from.port.clone(),
                    to_node: edge.to.node,
                    to_port: edge.to.port.clone(),
                })
                .collect(),
            next_node_id: flow.next_node_id,
        }
    }
}

impl StoredProject {
    fn into_project(self) -> Project {
        let env_path = if self.env_path.is_empty() {
            default_env_path(&self.name)
        } else {
            self.env_path
        };
        Project {
            name: self.name,
            active: self.flows.first().map(|flow| flow.id),
            next_id: self.next_id,
            next_number: self.next_number,
            flows: self.flows.into_iter().map(StoredFlow::into_flow).collect(),
            created_at: self.created_at,
            modified_at: self.modified_at,
            env_path,
            variables: self.variables,
        }
    }
}

impl StoredFlow {
    fn into_flow(self) -> Flow {
        let mut next_node_id = self.next_node_id.max(1);
        let nodes: Vec<_> = self
            .nodes
            .into_iter()
            .enumerate()
            .map(|(index, node)| {
                let id = if node.id == 0 {
                    let id = next_node_id;
                    next_node_id = next_node_id.saturating_add(1);
                    id
                } else {
                    next_node_id = next_node_id.max(node.id.saturating_add(1));
                    node.id
                };
                let _ = index;
                let mut canvas = new_canvas_node(id, node.kind, pos2(node.x, node.y));
                if let (NodeKind::Input, Some(file)) = (node.kind, node.selected_file) {
                    canvas.data = NodeData::Input(model::InputNodeState {
                        selected_file: Some(file),
                        collapsed: false,
                    });
                }
                canvas
            })
            .collect();
        Flow {
            id: self.id,
            name: self.name,
            kind: self.kind,
            nodes,
            edges: self
                .edges
                .into_iter()
                .map(|edge| model::Edge {
                    from: model::PortRef {
                        node: edge.from_node,
                        port: edge.from_port,
                    },
                    to: model::PortRef {
                        node: edge.to_node,
                        port: edge.to_port,
                    },
                })
                .collect(),
            next_node_id,
            ..Flow::default()
        }
    }
}

fn environments_dir() -> PathBuf {
    projects_dir()
        .parent()
        .map(|root| root.join("environments"))
        .unwrap_or_else(|| PathBuf::from("environments"))
}

fn default_env_path(name: &str) -> String {
    environments_dir().join(slug(name)).display().to_string()
}

fn unix_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or(0)
}

fn system_time_secs(time: std::time::SystemTime) -> Option<i64> {
    time.duration_since(std::time::UNIX_EPOCH)
        .ok()
        .map(|duration| duration.as_secs() as i64)
}

fn file_timestamp(path: &Path) -> Option<i64> {
    let meta = std::fs::metadata(path).ok()?;
    meta.created()
        .ok()
        .and_then(system_time_secs)
        .or_else(|| meta.modified().ok().and_then(system_time_secs))
}

fn format_timestamp(secs: i64) -> String {
    if secs <= 0 {
        return "—".to_owned();
    }
    let days = secs.div_euclid(86_400);
    let time = secs.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    let hour = time / 3600;
    let minute = (time % 3600) / 60;
    format!("{year:04}-{month:02}-{day:02} {hour:02}:{minute:02} UTC")
}

fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let year = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let month_part = (5 * doy + 2) / 153;
    let day = doy - (153 * month_part + 2) / 5 + 1;
    let month = if month_part < 10 {
        month_part + 3
    } else {
        month_part - 9
    };
    let year = if month <= 2 { year + 1 } else { year };
    (year, month as u32, day as u32)
}

fn projects_dir() -> PathBuf {
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local").join("share"))
        })
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("nodeflow").join("projects")
}

fn slug(name: &str) -> String {
    let mut slug = String::new();
    for character in name.chars() {
        if character.is_ascii_alphanumeric() {
            slug.push(character.to_ascii_lowercase());
        } else if !slug.ends_with('-') && !slug.is_empty() {
            slug.push('-');
        }
    }
    slug.trim_matches('-').to_owned()
}

fn clean_name(name: &str) -> Result<String, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("Name the project.".to_owned());
    }
    if slug(name).is_empty() {
        return Err("Use letters or numbers in the name.".to_owned());
    }
    Ok(name.to_owned())
}

fn project_path(name: &str) -> PathBuf {
    projects_dir().join(format!("{}.json", slug(name)))
}

fn read_stored(path: &Path) -> Option<StoredProject> {
    let text = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&text).ok()
}

fn find_project(name: &str) -> Option<StoredProject> {
    let wanted = name.trim();
    let direct = project_path(wanted);
    if let Some(stored) = read_stored(&direct)
        && stored.name.eq_ignore_ascii_case(wanted)
    {
        return Some(stored);
    }
    let dir = projects_dir();
    let entries = std::fs::read_dir(&dir).ok()?;
    for entry in entries.flatten() {
        let Some(stored) = read_stored(&entry.path()) else {
            continue;
        };
        if stored.name.eq_ignore_ascii_case(wanted) {
            return Some(stored);
        }
    }
    None
}

fn project_exists(name: &str) -> bool {
    clean_name(name).is_ok() && find_project(name).is_some()
}

fn load_project_names() -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(projects_dir()) else {
        return Vec::new();
    };
    let mut names = Vec::new();
    for entry in entries.flatten() {
        if let Some(stored) = read_stored(&entry.path()) {
            names.push(stored.name);
        }
    }
    names.sort_by(|left, right| left.to_lowercase().cmp(&right.to_lowercase()));
    names
}

fn save_project_text(name: &str, text: &str) -> std::io::Result<()> {
    let dir = projects_dir();
    std::fs::create_dir_all(&dir)?;
    std::fs::write(project_path(name), text)
}

fn open_project(name: &str) -> Result<Project, String> {
    let name = clean_name(name)?;
    let mut project = find_project(&name)
        .map(StoredProject::into_project)
        .ok_or_else(|| format!("No project named \"{name}\"."))?;
    let now = unix_now();
    if project.created_at <= 0 {
        project.created_at = file_timestamp(&project_path(&project.name)).unwrap_or(now);
    }
    if project.modified_at <= 0 {
        project.modified_at = project.created_at;
    }
    let _ = std::fs::create_dir_all(&project.env_path);
    let _ = ensure_inputs_dir(&project.env_path);
    Ok(project)
}

fn create_project(name: &str) -> Result<Project, String> {
    let name = clean_name(name)?;
    if find_project(&name).is_some() {
        return Err(format!("A project named \"{name}\" already exists."));
    }
    let now = unix_now();
    let env_path = default_env_path(&name);
    let _ = std::fs::create_dir_all(&env_path);
    let _ = ensure_inputs_dir(&env_path);
    let project = Project {
        name,
        flows: Vec::new(),
        active: None,
        next_id: 1,
        next_number: 0,
        created_at: now,
        modified_at: now,
        env_path,
        variables: Vec::new(),
    };
    let text = serde_json::to_string_pretty(&StoredProject::from(&project))
        .map_err(|_| "Could not save the project.".to_owned())?;
    save_project_text(&project.name, &text).map_err(|_| "Could not save the project.".to_owned())?;
    Ok(project)
}

use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontId, LayerId, Layout, Order, Pos2, Rect,
    Sense, Shape, Stroke, StrokeKind, Ui, UiBuilder, Vec2, pos2, vec2,
};

const APP_BG: Color32 = Color32::from_rgb(33, 33, 33);
const CHROME: Color32 = Color32::from_rgb(23, 23, 23);
const CANVAS: Color32 = Color32::from_rgb(16, 16, 16);
const TEXT: Color32 = Color32::from_rgb(236, 236, 236);
const MUTED: Color32 = Color32::from_rgb(180, 180, 180);
const DOT: Color32 = Color32::from_rgb(58, 58, 58);
const HAIRLINE: Color32 = Color32::from_rgba_premultiplied(26, 26, 26, 26);
const BUTTON: Color32 = Color32::from_rgba_premultiplied(15, 15, 15, 15);
const HOVER: Color32 = Color32::from_rgba_premultiplied(22, 22, 22, 22);
const SELECTED: Color32 = Color32::from_rgba_premultiplied(26, 26, 26, 26);
const START_FILL: Color32 = Color32::from_rgba_unmultiplied_const(16, 185, 129, 38);
const START_TEXT: Color32 = Color32::from_rgb(110, 231, 183);
const DEBUG_FILL: Color32 = Color32::from_rgba_unmultiplied_const(251, 191, 36, 38);
const DEBUG_TEXT: Color32 = Color32::from_rgb(253, 230, 138);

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

struct Flow {
    id: u64,
    name: String,
    scene_rect: Rect,
    canvas_size: Option<Vec2>,
    running: bool,
    locked: bool,
}

#[derive(Default)]
struct NodeFlow {
    flows: Vec<Flow>,
    active: Option<u64>,
    next_id: u64,
    next_number: u32,
    debugging: bool,
}

impl Default for Flow {
    fn default() -> Self {
        Self {
            id: 0,
            name: String::new(),
            scene_rect: Rect::from_center_size(Pos2::ZERO, Vec2::new(800.0, 600.0)),
            canvas_size: None,
            running: false,
            locked: false,
        }
    }
}

impl eframe::App for NodeFlow {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        apply_theme(ui);
        ui.painter().rect_filled(ui.max_rect(), 0.0, APP_BG);

        sidebar(
            ui,
            &mut self.flows,
            &mut self.active,
            &mut self.next_id,
            &mut self.next_number,
        );

        let active = self.active;
        if let Some(flow) = self
            .flows
            .iter_mut()
            .find(|flow| Some(flow.id) == active)
        {
            editor(ui, flow, &mut self.debugging);
        } else {
            empty_state(
                ui,
                &mut self.flows,
                &mut self.active,
                &mut self.next_id,
                &mut self.next_number,
            );
        }
    }
}

fn apply_theme(ui: &Ui) {
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = CHROME;
    visuals.extreme_bg_color = CANVAS;
    visuals.override_text_color = Some(TEXT);
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, HAIRLINE);
    ui.ctx().set_visuals(visuals);
}

fn sidebar(
    ui: &mut Ui,
    flows: &mut Vec<Flow>,
    active: &mut Option<u64>,
    next_id: &mut u64,
    next_number: &mut u32,
) {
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
                add_flow(flows, active, next_id, next_number);
            }
            ui.add_space(6.0);
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    for flow in flows.iter() {
                        let selected = *active == Some(flow.id);
                        if flow_row(ui, flow.id, &flow.name, selected).clicked() {
                            *active = Some(flow.id);
                        }
                    }
                });
        });
}

fn empty_state(
    ui: &mut Ui,
    flows: &mut Vec<Flow>,
    active: &mut Option<u64>,
    next_id: &mut u64,
    next_number: &mut u32,
) {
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
        add_flow(flows, active, next_id, next_number);
    }
}

fn editor(ui: &mut Ui, flow: &mut Flow, debugging: &mut bool) {
    let header = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), 48.0));
    ui.allocate_exact_size(header.size(), Sense::hover());
    run_bar(ui, header, flow, debugging);

    let canvas_rect = ui.available_rect_before_wrap();
    fit_scene_to_canvas(
        &mut flow.scene_rect,
        &mut flow.canvas_size,
        canvas_rect.size(),
    );
    let locked = flow.locked;
    let before_pan = flow.scene_rect;
    let mut scene = egui::Scene::new()
        .zoom_range(MIN_ZOOM..=MAX_ZOOM)
        .scroll_zooms(true);
    if locked {
        scene = scene.sense(Sense::hover());
    }
    let screen_size = canvas_rect.size();
    scene.show(ui, &mut flow.scene_rect, |ui| {
        paint_dots(ui, screen_size);
    });
    if locked {
        flow.scene_rect = before_pan;
    }

    canvas_controls(ui, canvas_rect, flow);
}

fn run_bar(ui: &mut Ui, header: Rect, flow: &mut Flow, debugging: &mut bool) {
    let painter = ui.painter();
    painter.rect_filled(header, 0.0, CHROME);
    painter.hline(header.x_range(), header.bottom(), Stroke::new(1.0, HAIRLINE));
    painter.text(
        header.left_center() + vec2(16.0, 0.0),
        Align2::LEFT_CENTER,
        &flow.name,
        FontId::proportional(14.0),
        MUTED,
    );

    let mut bar = ui.new_child(
        UiBuilder::new()
            .id_salt("run_bar")
            .max_rect(header)
            .layout(Layout::left_to_right(Align::Center)),
    );
    bar.spacing_mut().item_spacing.x = 4.0;

    let start = action_width(&bar, "Start");
    let stop = action_width(&bar, "Stop");
    let debug = action_width(&bar, "Debug");
    let total = start + stop + debug + 8.0;
    let buttons = Rect::from_center_size(header.center(), vec2(total, 32.0));
    let mut actions = bar.new_child(
        UiBuilder::new()
            .id_salt("run_actions")
            .max_rect(buttons)
            .layout(Layout::left_to_right(Align::Center)),
    );
    actions.spacing_mut().item_spacing.x = 4.0;

    let start_tone = flow.running.then_some((START_FILL, START_TEXT));
    if action_button(&mut actions, Icon::Play, "Start", start_tone).clicked() && !flow.running {
        flow.running = true;
    }
    if action_button(&mut actions, Icon::Stop, "Stop", None).clicked() {
        flow.running = false;
    }
    let debug_tone = (*debugging).then_some((DEBUG_FILL, DEBUG_TEXT));
    if action_button(&mut actions, Icon::Bug, "Debug", debug_tone).clicked() {
        *debugging = !*debugging;
    }
}

fn canvas_controls(ui: &mut Ui, canvas_rect: Rect, flow: &mut Flow) {
    let cell = 28.0;
    let height = cell * 4.0;
    let rect = Rect::from_min_size(
        pos2(canvas_rect.left() + 12.0, canvas_rect.bottom() - 16.0 - height),
        vec2(cell, height),
    );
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

fn add_flow(flows: &mut Vec<Flow>, active: &mut Option<u64>, next_id: &mut u64, next_number: &mut u32) {
    *next_number = next_number.saturating_add(1);
    let flow = Flow {
        id: *next_id,
        name: format!("Flow {}", *next_number),
        ..Flow::default()
    };
    *next_id = next_id.saturating_add(1);
    *active = Some(flow.id);
    flows.push(flow);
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

fn flow_row(ui: &mut Ui, id: u64, name: &str, selected: bool) -> egui::Response {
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
}

fn action_width(ui: &Ui, label: &str) -> f32 {
    let galley = ui.painter().layout_no_wrap(
        label.to_owned(),
        FontId::proportional(14.0),
        TEXT,
    );
    12.0 + 14.0 + 6.0 + galley.size().x + 12.0
}

fn action_button(ui: &mut Ui, icon: Icon, label: &str, tone: Option<(Color32, Color32)>) -> egui::Response {
    let text_color = tone.map(|(_, text)| text).unwrap_or(TEXT);
    let width = action_width(ui, label);
    let (rect, response) = ui.allocate_exact_size(vec2(width, 32.0), Sense::click());
    let fill = if let Some((fill, _)) = tone {
        fill
    } else if response.hovered() {
        HOVER
    } else {
        Color32::TRANSPARENT
    };
    if fill != Color32::TRANSPARENT {
        ui.painter().rect_filled(rect, 8.0, fill);
    }

    let icon_rect = Rect::from_center_size(pos2(rect.left() + 18.0, rect.center().y), vec2(14.0, 14.0));
    paint_icon(ui.painter(), icon_rect, icon, text_color);
    ui.painter().text(
        pos2(rect.left() + 32.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(14.0),
        text_color,
    );
    response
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
    match icon {
        Icon::Play => {
            let play = Rect::from_center_size(rect.center(), vec2(8.0, 10.0));
            painter.add(Shape::rotated_triangle(
                play,
                -std::f32::consts::FRAC_PI_2,
                color,
            ));
        }
        Icon::Stop => {
            let stop = Rect::from_center_size(rect.center(), vec2(8.0, 8.0));
            painter.rect_filled(stop, 1.5, color);
        }
        Icon::Bug => paint_bug(painter, rect, color),
    }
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
    let stroke = Stroke::new(1.3, color);
    let center = rect.center();
    painter.line_segment(
        [center + vec2(-1.5, -5.0), center + vec2(-4.0, -7.0)],
        stroke,
    );
    painter.line_segment(
        [center + vec2(1.5, -5.0), center + vec2(4.0, -7.0)],
        stroke,
    );
    painter.circle_stroke(center + vec2(0.0, -3.2), 2.1, stroke);
    painter.circle_stroke(center + vec2(0.0, 1.6), 3.3, stroke);
    painter.line_segment([center + vec2(-3.0, 0.0), center + vec2(-6.0, -1.5)], stroke);
    painter.line_segment([center + vec2(3.0, 0.0), center + vec2(6.0, -1.5)], stroke);
    painter.line_segment([center + vec2(-3.2, 2.4), center + vec2(-6.0, 4.0)], stroke);
    painter.line_segment([center + vec2(3.2, 2.4), center + vec2(6.0, 4.0)], stroke);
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

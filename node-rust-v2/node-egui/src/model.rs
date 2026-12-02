use eframe::egui::{Color32, Pos2, Rect, Vec2};
use serde::{Deserialize, Serialize};

pub struct Flow {
    pub id: u64,
    pub name: String,
    pub kind: FlowKind,
    pub scene_rect: Rect,
    pub canvas_size: Option<Vec2>,
    pub running: bool,
    pub locked: bool,
    pub nodes: Vec<CanvasNode>,
    pub menu: Option<NodeMenu>,
}

pub struct Project {
    pub name: String,
    pub flows: Vec<Flow>,
    pub active: Option<u64>,
    pub next_id: u64,
    pub next_number: u32,
    pub created_at: i64,
    pub modified_at: i64,
    pub env_path: String,
    pub variables: Vec<EnvVar>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct EnvVar {
    pub key: String,
    pub value: String,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FlowKind {
    Graph,
    Training,
    Deployment,
}

impl Default for Flow {
    fn default() -> Self {
        Self {
            id: 0,
            name: String::new(),
            kind: FlowKind::Graph,
            scene_rect: Rect::from_center_size(Pos2::ZERO, Vec2::new(800.0, 600.0)),
            canvas_size: None,
            running: false,
            locked: false,
            nodes: Vec::new(),
            menu: None,
        }
    }
}

#[derive(Clone, Copy)]
pub struct CanvasNode {
    pub kind: NodeKind,
    pub position: Pos2,
}

pub struct NodeMenu {
    pub screen: Pos2,
    pub scene: Pos2,
    pub query: String,
    pub focus_search: bool,
    pub rect: Option<Rect>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Genre {
    Input,
    Process,
    Train,
    Output,
}

impl Genre {
    pub fn label(self) -> &'static str {
        match self {
            Self::Input => "Input",
            Self::Process => "Process",
            Self::Train => "Train",
            Self::Output => "Output",
        }
    }

    pub fn color(self) -> Color32 {
        match self {
            Self::Input => Color32::from_rgb(96, 165, 250),
            Self::Process => Color32::from_rgb(251, 191, 36),
            Self::Train => Color32::from_rgb(52, 211, 153),
            Self::Output => Color32::from_rgb(251, 113, 133),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NodeKind {
    Input,
    Sum,
    Mean,
    Min,
    Max,
    Map,
    Train,
    Output,
}

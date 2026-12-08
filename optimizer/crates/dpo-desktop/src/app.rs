use crate::loader::{self, Input, Model};
use crate::renderer;
use crate::scene::Camera;
use dpo_core::LengthUnit;
use eframe::egui::{self, Color32, RichText};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

enum JobResult {
    Loaded(Box<Model>),
    PrinterProfile(dpo_io::LoadedPrinterProfile),
    ManualPlan(Arc<dpo_optimize::manual::Plan>),
    Exported(String),
    SavedManualResults(Vec<Option<dpo_optimize::manual_results::Observation>>),
    Optimized(Arc<dpo_optimize::SearchReport>),
    Stacked(Box<stack_panel::Completed>),
    SavedStack(String),
    ReviewedHistory(Box<stack_restore::Ready>),
    ReviewedParameters(Box<manual_restore::Ready>),
    Previewed(crate::optimization::Preview),
    Oriented(Box<orientation_panel::Ready>),
    Suggested(Box<suggest_panel::Ready>),
    Topology(Box<topology_panel::Ready>),
    TopologySurface(Box<topology_surface::SurfaceReady>),
    TopologyModel(Box<topology_surface::ModelReady>),
    SavedProject(
        dpo_core::Project,
        PathBuf,
        dpo_optimize::orientation::ManualOrientation,
        Box<workspace_persistence::Stamp>,
    ),
}
enum LeaveRequest {
    Load(Input),
    Close,
}

struct Pending {
    receiver: Receiver<Result<JobResult, String>>,
    cancel: Option<Arc<AtomicBool>>,
    label: &'static str,
}

#[path = "panels.rs"]
mod panels;
pub use panels::Panel;
#[path = "body_panel.rs"]
mod body_panel;
#[path = "brush_input.rs"]
mod brush_input;
#[path = "face_set_panel.rs"]
mod face_set_panel;
#[path = "file_menu.rs"]
mod file_menu;
#[path = "inspection_panel.rs"]
mod inspection_panel;
#[path = "load_panel.rs"]
mod load_panel;
#[path = "manual_export.rs"]
mod manual_export;
#[path = "manual_panel.rs"]
mod manual_panel;
#[path = "manual_restore.rs"]
mod manual_restore;
#[path = "manual_results.rs"]
mod manual_results;
#[path = "manual_settings.rs"]
mod manual_settings;
#[path = "menus.rs"]
mod menus;
#[path = "model_browser.rs"]
mod model_browser;
#[path = "orientation_panel.rs"]
mod orientation_panel;
#[path = "overhang_panel.rs"]
mod overhang_panel;
#[path = "printer_panel.rs"]
mod printer_panel;
#[path = "props_panel.rs"]
mod props_panel;
#[path = "region_panel.rs"]
mod region_panel;
#[path = "render_panel.rs"]
mod render_panel;
#[path = "render_views.rs"]
mod render_views;
#[path = "robot_lab.rs"]
mod robot_lab;
#[path = "section_panel.rs"]
mod section_panel;
#[path = "selection_panel.rs"]
mod selection_panel;
#[path = "sidebar.rs"]
mod sidebar;
#[path = "stack_edit.rs"]
mod stack_edit;
#[path = "stack_export.rs"]
mod stack_export;
#[path = "stack_panel.rs"]
mod stack_panel;
#[path = "stack_restore.rs"]
mod stack_restore;
#[path = "stack_undo.rs"]
mod stack_undo;
#[path = "suggest_panel.rs"]
mod suggest_panel;
#[path = "tool_rail.rs"]
pub(crate) mod tool_rail;
#[path = "topology_panel.rs"]
mod topology_panel;
#[path = "topology_surface.rs"]
mod topology_surface;
#[path = "viewport.rs"]
mod viewport;
#[path = "viewport_navigation.rs"]
mod viewport_navigation;
#[path = "workflow.rs"]
mod workflow;
#[path = "workspace_persistence.rs"]
mod workspace_persistence;

pub struct Viewer {
    logo: Option<egui::TextureHandle>,
    panel: Option<Panel>,
    optimizer: panels::Optimizer,
    stack: stack_panel::State,
    printer: printer_panel::State,
    manual: manual_panel::State,
    section: crate::section::SectionState,
    section_open: bool,
    robot_lab: robot_lab::RobotLab,
    symmetry: crate::symmetry_live::SymmetryState,
    showroom: crate::showroom::Showroom,
    props: crate::props::PropSet,
    overhang: crate::overhang_live::OverhangState,
    still: render_panel::StillRender,
    views: render_views::ViewBatch,
    file_dialog: Option<crate::file_dialog::FileDialog>,
    last_dir: PathBuf,
    inspect_tool: inspection_panel::InspectTool,
    orientation: orientation_panel::OrientationDraft,
    suggest: suggest_panel::SuggestState,
    /// Orientation last saved to or opened from a project; differences are unsaved work.
    saved_orientation: dpo_optimize::orientation::ManualOrientation,
    saved_workspace: workspace_persistence::Stamp,
    regions: crate::regions::Editor,
    face_selection: crate::selection::Selection,
    face_sets: crate::face_sets::Editor,
    loads: load_panel::LoadsState,
    bodies: body_panel::BodiesState,
    topology: topology_panel::TopologyState,
    rail: tool_rail::RailState,
    browser_open: bool,
    brush_path: Option<crate::brush_path::BrushPath>,
    project_out: String,
    leave_request: Option<LeaveRequest>,
    allow_close: bool,
    preview: Option<crate::optimization::Preview>,
    cached_preview: Option<crate::optimization::Preview>,
    model: Option<Model>,
    pending: Option<Pending>,
    path: String,
    units: Option<LengthUnit>,
    export_path: String,
    /// Export the Model-stage orientation instead of the source pose.
    export_oriented: bool,
    status: String,
    error: Option<String>,
    camera: Camera,
    fit_requested: bool,
    mode: u32,
    bounds: bool,
    selected: Option<usize>,
    screenshot: Option<PathBuf>,
    screenshot_requested: bool,
    loaded_frames: usize,
    started: Instant,
    failure: Arc<Mutex<Option<String>>>,
}

impl Viewer {
    /// Opens the topology study directly for startup navigation.
    pub(crate) fn open_topology(&mut self) {
        self.open_tool(tool_rail::Tool::Topology);
    }

    pub fn new(
        cc: &eframe::CreationContext<'_>,
        input: Option<PathBuf>,
        units: Option<LengthUnit>,
        demo: bool,
        screenshot: Option<PathBuf>,
        mode: u32,
        failure: Arc<Mutex<Option<String>>>,
    ) -> Self {
        renderer::initialize(
            cc.wgpu_render_state
                .as_ref()
                .expect("wgpu renderer selected"),
        );
        let mut style = (*cc.egui_ctx.style()).clone();
        style.visuals = egui::Visuals::dark();
        style.visuals.panel_fill = Color32::from_rgb(22, 29, 38);
        style.visuals.window_fill = Color32::from_rgb(22, 29, 38);
        style.visuals.selection.bg_fill = Color32::from_rgb(22, 104, 103);
        style.spacing.item_spacing = egui::vec2(8., 9.);
        cc.egui_ctx.set_style(style);
        let mut app = Self {
            logo: None,
            panel: Some(Panel::Model),
            optimizer: panels::Optimizer::default(),
            stack: stack_panel::State::default(),
            printer: printer_panel::State::default(),
            manual: manual_panel::State::default(),
            section: crate::section::SectionState::default(),
            section_open: false,
            robot_lab: robot_lab::RobotLab::default(),
            symmetry: crate::symmetry_live::SymmetryState::default(),
            showroom: crate::showroom::Showroom::default(),
            props: crate::props::PropSet::default(),
            overhang: crate::overhang_live::OverhangState::default(),
            still: render_panel::StillRender::default(),
            views: render_views::ViewBatch::default(),
            file_dialog: None,
            inspect_tool: inspection_panel::InspectTool::default(),
            orientation: orientation_panel::OrientationDraft::default(),
            suggest: suggest_panel::SuggestState::default(),
            saved_orientation: Default::default(),
            saved_workspace: Default::default(),
            last_dir: input
                .as_ref()
                .and_then(|p| p.parent())
                .map_or_else(PathBuf::new, std::path::Path::to_path_buf),
            regions: crate::regions::Editor::default(),
            face_selection: crate::selection::Selection::new(),
            face_sets: crate::face_sets::Editor::default(),
            loads: load_panel::LoadsState::default(),
            bodies: body_panel::BodiesState::default(),
            topology: topology_panel::TopologyState::default(),
            rail: tool_rail::RailState::default(),
            browser_open: true,
            brush_path: None,
            project_out: String::new(),
            leave_request: None,
            allow_close: false,
            preview: None,
            cached_preview: None,
            model: None,
            pending: None,
            path: input
                .as_ref()
                .map_or(String::new(), |p| p.display().to_string()),
            units,
            export_path: String::new(),
            export_oriented: true,
            status: "Ready to inspect a model".into(),
            error: None,
            camera: Camera::default(),
            fit_requested: true,
            mode,
            bounds: true,
            selected: None,
            screenshot,
            screenshot_requested: false,
            loaded_frames: 0,
            started: Instant::now(),
            failure,
        };
        if demo {
            app.start_load(Input::Demo, &cc.egui_ctx);
        } else if let Some(path) = input {
            if units.is_some() || crate::uses_embedded_units(&path) || crate::is_project(&path) {
                app.start_load(Input::File(path, units), &cc.egui_ctx);
            }
        }
        app
    }

    fn start_load(&mut self, input: Input, ctx: &egui::Context) {
        if self.pending.is_some() {
            return;
        }
        if self.has_unsaved_project_changes() {
            self.leave_request = Some(LeaveRequest::Load(input));
        } else {
            self.start_load_now(input, ctx);
        }
    }

    fn start_load_now(&mut self, input: Input, ctx: &egui::Context) {
        if self.pending.is_some() {
            return;
        }
        self.error = None;
        self.status = "Loading and inspecting…".into();
        let (tx, rx) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let flag = cancel.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = loader::load(input, &flag).map(|m| JobResult::Loaded(Box::new(m)));
            let _ = tx.send(result);
            ctx.request_repaint();
        });
        self.pending = Some(Pending {
            receiver: rx,
            cancel: Some(cancel),
            label: "load",
        });
    }

    fn poll_job(&mut self) {
        let Some(pending) = &self.pending else {
            return;
        };
        let result = match pending.receiver.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err("Background task ended unexpectedly".into()),
        };
        // Cancellation can arrive after the worker's final checkpoint.
        let label = pending.label;
        let cancelled = pending
            .cancel
            .as_ref()
            .is_some_and(|flag| flag.load(Ordering::Relaxed));
        self.pending = None;
        if cancelled {
            self.status = format!("{label} cancelled; previous model and results retained");
            return;
        }
        match result {
            Ok(JobResult::Loaded(model)) => {
                self.regions = crate::regions::Editor::new(&model.project);
                self.face_sets = crate::face_sets::Editor::new(&model.project);
                self.loads = load_panel::LoadsState::default();
                self.bodies = body_panel::BodiesState::default();
                self.topology = topology_panel::TopologyState::default();
                self.restore_workspace_controls(&model);
                self.project_out.clear();
                self.manual.plan = None;
                self.manual.restore = manual_restore::State::default();
                self.stack = stack_panel::State::default();
                self.manual.results = manual_results::State::default();
                self.manual.chosen = 0;
                self.symmetry.clear();
                self.orientation = orientation_panel::OrientationDraft {
                    degrees: model.base.orientation.rotation_deg,
                };
                self.saved_orientation = model.base.orientation;
                self.model = Some(*model);
                self.preview = None;
                self.cached_preview = None;
                self.optimizer.result = None;
                self.optimizer.chosen = None;
                self.camera = Camera::default();
                self.fit_requested = true;
                self.selected = None;
                self.face_selection = crate::selection::Selection::new();
                self.status = "Model loaded · source unchanged".into();
                self.loaded_frames = 0;
            }
            Ok(JobResult::ManualPlan(plan)) => {
                let same = self.manual.plan.as_ref().is_some_and(|old| {
                    old.request == plan.request
                        && old.input_project == plan.input_project
                        && old.source_geometry_sha256 == plan.source_geometry_sha256
                        && old.trials.len() == plan.trials.len()
                });
                if !same {
                    self.manual.results.reset(plan.trials.len());
                }
                self.manual.plan = Some(plan);
                self.manual.chosen = 0;
                self.status =
                    "Manual parameter list ready · no slicer run or measured savings".into();
            }
            Ok(JobResult::PrinterProfile(profile)) => {
                self.printer.loaded = Some(profile);
                self.error = None;
                self.status = "Printer constraints loaded · review and apply the envelope in Printer parameters".into();
            }
            Ok(JobResult::Exported(message)) => self.status = message,
            Ok(JobResult::SavedManualResults(records)) => {
                self.manual.results.mark_saved(records);
                self.status = "Parameter list and reported results exported · no slicer run".into();
            }
            Ok(JobResult::SavedProject(project, path, orientation, workspace)) => {
                if self.model.as_ref().is_some_and(|m| m.project == project) {
                    self.regions.mark_saved(&project);
                    self.face_sets.mark_saved(&project);
                    self.saved_orientation = orientation;
                    self.saved_workspace = *workspace;
                }
                self.status = format!(
                    "Project saved to {} · original source preserved",
                    path.display()
                );
            }
            Ok(JobResult::ReviewedParameters(ready)) => self.accept_manual_review(*ready),
            Ok(JobResult::ReviewedHistory(ready)) => self.accept_history_review(*ready),
            Ok(JobResult::Stacked(completed)) => self.accept_stack(*completed),
            Ok(JobResult::SavedStack(id)) => {
                if self.stack.result.as_ref().is_some_and(|r| r.id == id) {
                    self.stack.saved_id = Some(id);
                }
                self.status = "Optimization stack and history exported".into();
            }
            Ok(JobResult::Optimized(report)) => {
                self.stack.selected = None;
                self.status = format!(
                    "Orientation screening complete: {} candidates",
                    report.candidates.len()
                );
                self.optimizer.result = Some(report);
                self.optimizer.chosen = None;
                self.preview = None;
                self.cached_preview = None;
                self.selected = None;
                self.face_selection = crate::selection::Selection::new();
                self.fit_requested = true;
            }
            Ok(JobResult::Oriented(ready)) => self.accept_orientation(*ready),
            Ok(JobResult::Suggested(ready)) => self.accept_suggestions(*ready),
            Ok(JobResult::Topology(ready)) => self.accept_topology(*ready),
            Ok(JobResult::TopologySurface(ready)) => self.accept_topology_surface(*ready),
            Ok(JobResult::TopologyModel(ready)) => self.accept_topology_model(*ready),
            Ok(JobResult::Previewed(preview)) => {
                self.stack.selected = None;
                self.optimizer.chosen = Some(preview.index);
                self.status = format!(
                    "Previewing candidate {:02}; original source preserved",
                    preview.index + 1
                );
                self.cached_preview = None;
                self.preview = Some(preview);
                self.selected = None;
                self.face_selection = crate::selection::Selection::new();
                self.fit_requested = true;
            }
            Err(error) => {
                self.status = "Operation failed; previous model retained".into();
                self.error = Some(error);
            }
        }
    }

    fn export(&mut self, ctx: &egui::Context) {
        if self.pending.is_some() {
            return;
        }
        let Some(model) = &self.model else {
            return;
        };
        let path = PathBuf::from(self.export_path.trim());
        if !path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("obj"))
        {
            self.error = Some("Choose a new .obj file path for the geometry copy".into());
            return;
        }
        let mesh = if self.export_oriented {
            model.base.mesh.clone()
        } else {
            model.mesh.clone()
        };
        let ctx = ctx.clone();
        let (tx, rx) = mpsc::channel();
        self.error = None;
        self.status = "Exporting geometry copy…".into();
        std::thread::spawn(move || {
            let result = dpo_io::write_obj_new(&path, &mesh)
                .map(|output| {
                    JobResult::Exported(format!(
                        "Exported {} · SHA-256 {}",
                        path.display(),
                        output.sha256
                    ))
                })
                .map_err(|e| e.to_string());
            let _ = tx.send(result);
            ctx.request_repaint();
        });
        self.pending = Some(Pending {
            receiver: rx,
            cancel: None,
            label: "export",
        });
    }

    fn screenshot_tick(&mut self, ctx: &egui::Context) {
        let Some(path) = self.screenshot.clone() else {
            return;
        };
        let captured = ctx.input(|i| {
            i.events.iter().find_map(|event| match event {
                egui::Event::Screenshot { image, .. } => Some(image.clone()),
                _ => None,
            })
        });
        if let Some(image) = captured {
            let result = save_screenshot(&path, &image);
            if let Err(error) = result {
                *self.failure.lock().unwrap() = Some(error);
            }
            self.screenshot = None;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        let error = self.error.clone().or_else(|| self.props.error.clone());
        if error.is_some() || self.started.elapsed() > Duration::from_secs(60) {
            *self.failure.lock().unwrap() = Some(error.unwrap_or("Screenshot timed out".into()));
            self.screenshot = None;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        if self.model.is_some() && !self.props.loading() && !self.overhang.running() {
            self.loaded_frames += 1;
        }
        if self.loaded_frames >= 3 && !self.screenshot_requested {
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
            self.screenshot_requested = true;
        }
        ctx.request_repaint_after(Duration::from_millis(30));
    }
}

pub(crate) fn unit_label(unit: LengthUnit) -> &'static str {
    match unit {
        LengthUnit::Millimetres => "Millimetres (mm)",
        LengthUnit::Centimetres => "Centimetres (cm)",
        LengthUnit::Metres => "Metres (m)",
        LengthUnit::Inches => "Inches (in)",
        LengthUnit::Microns => "Microns (µm)",
        LengthUnit::Feet => "Feet (ft)",
    }
}

fn save_screenshot(path: &std::path::Path, image: &egui::ColorImage) -> Result<(), String> {
    use std::io::Write;
    let bytes: Vec<u8> = image.pixels.iter().flat_map(|p| p.to_array()).collect();
    let rgba = image::RgbaImage::from_raw(image.width() as u32, image.height() as u32, bytes)
        .ok_or("Invalid screenshot dimensions")?;
    let mut encoded = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(rgba)
        .write_to(&mut encoded, image::ImageFormat::Png)
        .map_err(|e| e.to_string())?;
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|e| e.to_string())?;
    file.write_all(encoded.get_ref())
        .map_err(|e| e.to_string())?;
    file.sync_all().map_err(|e| e.to_string())
}

impl Viewer {
    // The native adapter and headless event tests use the same UI frame.
    fn ui(&mut self, ctx: &egui::Context) {
        self.poll_job();
        if self.pending.is_some() {
            ctx.request_repaint_after(Duration::from_millis(50));
        }
        let dropped = ctx.input(|i| i.raw.dropped_files.iter().find_map(|f| f.path.clone()));
        if let Some(path) = dropped {
            self.path = path.display().to_string();
            self.units = None;
            self.set_panel(Panel::Model);
            self.status =
                "File selected. STL/OBJ require units; 3MF/.dpo use recorded units.".into();
        }
        self.file_menu(ctx);
        self.workspace_toolbar(ctx);
        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.horizontal(|ui| {
                let hint = if self.section_active() {
                    "Live section: drag to orbit · right-drag to pan · scroll to zoom · face picking paused"
                } else if self.panel == Some(Panel::Structure)
                    && self.preview.is_none()
                    && self.face_selection.tool == crate::selection::Tool::Brush
                {
                    "Face brush: left-drag paints · right-drag orbits · middle-drag pans · Escape cancels stroke"
                } else {
                    "Drag: orbit · right-drag: pan · scroll: zoom · click: inspect · F: fit"
                };
                ui.label(RichText::new("🖱").weak()).on_hover_text(hint);
                self.task_status(ui);
                ui.add(egui::Label::new(RichText::new(&self.status).small().weak()).truncate());
            });
        });
        self.stack_timeline(ctx);
        self.section_panel(ctx);
        self.robot_lab_panel(ctx);
        // The Robot lab replaces the print model's browser, tools and canvas
        // while open; the workflow stage itself does not change.
        if !self.robot_lab.open {
            self.model_browser(ctx);
            self.tool_panel(ctx);
        }
        self.live_section_tick(ctx);
        self.inspection_tick(ctx);
        self.overhang_tick(ctx);
        self.bodies_tick();
        self.topology_tick();
        self.still_render_tick(ctx);
        self.view_batch_tick(ctx);
        self.viewport(ctx);
        self.screenshot_tick(ctx);
        self.stack_edit_dialog(ctx);
        self.unsaved_dialog(ctx);
    }
}

impl eframe::App for Viewer {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        self.ui(ctx);
        // Offscreen still renders need the native GPU device, so they run here.
        if let Some(state) = frame.wgpu_render_state() {
            self.run_still_render(state, ctx);
            self.run_view_batch(state, ctx);
        }
    }
}

#[cfg(test)]
#[path = "interaction_tests.rs"]
mod interaction_tests;

#[cfg(test)]
mod tests {
    use super::*;
    pub(super) fn viewer() -> Viewer {
        let model = loader::load(Input::Demo, &AtomicBool::new(false)).unwrap();
        Viewer {
            logo: None,
            panel: Some(Panel::Model),
            optimizer: panels::Optimizer::default(),
            stack: stack_panel::State::default(),
            printer: printer_panel::State::default(),
            manual: manual_panel::State::default(),
            section: crate::section::SectionState::default(),
            section_open: false,
            robot_lab: robot_lab::RobotLab::default(),
            symmetry: crate::symmetry_live::SymmetryState::default(),
            showroom: crate::showroom::Showroom::default(),
            props: crate::props::PropSet::default(),
            overhang: crate::overhang_live::OverhangState::default(),
            still: render_panel::StillRender::default(),
            views: render_views::ViewBatch::default(),
            file_dialog: None,
            last_dir: PathBuf::new(),
            inspect_tool: inspection_panel::InspectTool::default(),
            orientation: orientation_panel::OrientationDraft::default(),
            suggest: suggest_panel::SuggestState::default(),
            saved_orientation: Default::default(),
            saved_workspace: Default::default(),
            regions: crate::regions::Editor::new(&model.project),
            face_selection: crate::selection::Selection::new(),
            face_sets: crate::face_sets::Editor::default(),
            loads: load_panel::LoadsState::default(),
            bodies: body_panel::BodiesState::default(),
            topology: topology_panel::TopologyState::default(),
            rail: tool_rail::RailState::default(),
            browser_open: true,
            brush_path: None,
            project_out: String::new(),
            leave_request: None,
            allow_close: false,
            preview: None,
            cached_preview: None,
            model: Some(model),
            pending: None,
            path: String::new(),
            units: None,
            export_path: String::new(),
            export_oriented: true,
            status: String::new(),
            error: None,
            camera: Camera::default(),
            fit_requested: false,
            mode: 1,
            bounds: true,
            selected: Some(4),
            screenshot: None,
            screenshot_requested: false,
            loaded_frames: 0,
            started: Instant::now(),
            failure: Arc::new(Mutex::new(None)),
        }
    }
    #[test]
    fn failed_loading_keeps_current_geometry_and_selection() {
        let mut app = viewer();
        let hash = app.model.as_ref().unwrap().source.sha256.clone();
        let (tx, rx) = mpsc::channel();
        tx.send(Err("Malformed input".into())).unwrap();
        app.pending = Some(Pending {
            receiver: rx,
            cancel: None,
            label: "load",
        });
        app.poll_job();
        assert_eq!(app.model.as_ref().unwrap().source.sha256, hash);
        assert_eq!(app.selected, Some(4));
        assert!(app.error.is_some());
        assert!(app.pending.is_none());
    }
    #[test]
    fn cancellation_after_worker_completion_cannot_replace_current_model() {
        let mut app = viewer();
        let mut replacement = loader::load(Input::Demo, &AtomicBool::new(false)).unwrap();
        replacement.source.original_name = "Replacement".into();
        let (tx, rx) = mpsc::channel();
        tx.send(Ok(JobResult::Loaded(Box::new(replacement))))
            .unwrap();
        app.pending = Some(Pending {
            receiver: rx,
            cancel: Some(Arc::new(AtomicBool::new(true))),
            label: "load",
        });
        app.poll_job();
        assert_eq!(
            app.model.as_ref().unwrap().source.original_name,
            "Synthetic overhang ledge"
        );
        assert_eq!(app.selected, Some(4));
        assert!(app.pending.is_none());
    }
}

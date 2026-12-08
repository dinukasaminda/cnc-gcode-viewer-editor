//! Robot lab: a separate workspace for robot kinematics, gaits, keyframe
//! motions, motor sizing, joint PID tuning and the Blender part round trip.
//!
//! Like Section analysis it opens from the ribbon without changing the active
//! workflow stage; while open, the canvas shows the robot instead of the print
//! model. Results are quasi-static simulations, labelled as such.
use super::Viewer;
use crate::robot_view::{self, Overlays, RobotCamera, Scene};
use dpo_io::robot_parts::{link_meshes, load_robot, RobotFolder};
use dpo_mesh::Mesh;
use dpo_robot::collision::Collider;
use dpo_robot::gait::{Constraints, GaitParams, GaitReport};
use dpo_robot::kinematics::{forward, forward_from, link_boxes, Frame, V3};
use dpo_robot::model::RobotModel;
use dpo_robot::motion::MotionReport;
use dpo_robot::optimize::Optimized;
use dpo_robot::settle::settle;
use dpo_robot::statics::analyze;
use eframe::egui::{self, Color32, RichText};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::Arc;

#[path = "robot_lab_cli.rs"]
mod cli;
#[path = "robot_lab_edit.rs"]
pub(super) mod edit;
#[path = "robot_lab_files.rs"]
pub(super) mod files;
#[path = "robot_lab_sim.rs"]
pub(super) mod sim;
#[path = "robot_lab_tools.rs"]
mod tools;
#[path = "robot_lab_watch.rs"]
pub(super) mod watch;
#[path = "robot_lab_world.rs"]
pub(super) mod world;

/// Top tabs of the panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Tab {
    Robot,
    Files,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Mode {
    Pose,
    Gait,
    Motion,
    Motors,
    Pid,
    Edit,
    Parts,
}

impl Mode {
    const ALL: [Self; 7] = [
        Self::Pose,
        Self::Gait,
        Self::Motion,
        Self::Motors,
        Self::Pid,
        Self::Edit,
        Self::Parts,
    ];
    fn label(self) -> &'static str {
        match self {
            Self::Pose => "Pose",
            Self::Gait => "Gait",
            Self::Motion => "Motion",
            Self::Motors => "Motors",
            Self::Pid => "PID",
            Self::Edit => "Edit",
            Self::Parts => "Parts",
        }
    }
}

pub(super) struct Loaded {
    pub folder: RobotFolder,
    pub meshes: Vec<Mesh>,
    /// Mesh collision geometry when the robot has imported meshes.
    pub collider: Option<Arc<Collider>>,
    pub label: String,
    /// Motions stored with a `.dhx` project.
    pub motions: Vec<dpo_robot::motion::Motion>,
    /// File order and components of a `.dhx` project.
    pub project: Option<files::ProjectView>,
    /// Per link: each triangle's material colour (`.dhx` projects).
    pub triangle_colors: Vec<Vec<[u8; 3]>>,
    /// The project's world (`dx.World`), ready to draw and query.
    pub world: Option<Arc<world::WorldView>>,
}

impl Loaded {
    /// Prepares display meshes and collision geometry (run off the UI thread
    /// for folders).
    pub fn new(folder: RobotFolder, label: String) -> Result<Self, String> {
        let meshes = link_meshes(&folder).map_err(|e| e.to_string())?;
        let collider = dpo_io::robot_parts::collider(&folder)
            .map_err(|e| e.to_string())?
            .map(Arc::new);
        Ok(Self {
            folder,
            meshes,
            collider,
            label,
            motions: Vec::new(),
            project: None,
            triangle_colors: Vec::new(),
            world: None,
        })
    }

    /// Loads a robot folder or a `.dhx` project (with its motions).
    pub fn from_path(path: &std::path::Path) -> Result<Self, String> {
        let label = path.display().to_string();
        if dpo_io::dhx::is_project(path) {
            let project = dpo_io::dhx::load(path).map_err(|e| e.to_string())?;
            let view = files::ProjectView {
                root: project.root.clone(),
                files: project.files.clone(),
                components: project.components.clone(),
                rebuilt: project.rebuilt,
            };
            let mut loaded = Self::new(project.folder, label)?;
            loaded.motions = project.motions;
            loaded.project = Some(view);
            loaded.triangle_colors = project.triangle_colors;
            loaded.world = world::view(project.world, &loaded.meshes);
            return Ok(loaded);
        }
        Self::new(load_robot(path).map_err(|e| e.to_string())?, label)
    }
}

pub(super) enum Job {
    Loaded(Box<Loaded>),
    /// The same robot read again after its files changed.
    Reloaded(Box<Loaded>),
    Optimized(Box<Optimized>),
    Gravity(Box<dpo_robot::gravity::Report>),
    Done(String),
}

/// A worker-thread task and how to cancel it.
pub(super) struct Running {
    receiver: Receiver<Result<Job, String>>,
    cancel: Arc<AtomicBool>,
    label: &'static str,
}

/// What the canvas plays back.
pub(super) enum Playback {
    Gait(Box<GaitReport>),
    Motion(Box<MotionReport>),
    /// A drop or a pose sequence simulated with gravity, in world coordinates.
    Gravity(Box<dpo_robot::gravity::Report>),
}

pub(super) struct RobotLab {
    pub open: bool,
    pub folder_path: String,
    pub robot: Option<Loaded>,
    pub mode: Mode,
    pub angles: Vec<f64>,
    pub gait: GaitParams,
    pub constraints: Constraints,
    pub budget: usize,
    pub seed: u64,
    pub preset: usize,
    pub playback: Option<Playback>,
    pub playing: bool,
    pub time_s: f64,
    pub camera: RobotCamera,
    pub job: Option<Running>,
    pub message: String,
    pub tools: tools::State,
    pub watch: watch::Watch,
    /// Where the default project is created and opened from.
    pub default_project: std::path::PathBuf,
    pub tab: Tab,
    pub draft: sim::Draft,
    pub edit: edit::State,
    pub world: world::State,
}

impl Default for RobotLab {
    fn default() -> Self {
        Self {
            open: false,
            folder_path: String::new(),
            robot: None,
            mode: Mode::Pose,
            angles: Vec::new(),
            gait: GaitParams::default(),
            constraints: Constraints::default(),
            budget: 150,
            seed: 7,
            preset: 0,
            playback: None,
            playing: false,
            time_s: 0.,
            camera: RobotCamera::default(),
            job: None,
            message: String::new(),
            tools: tools::State::default(),
            watch: watch::Watch::default(),
            default_project: default_project_path(),
            tab: Tab::Robot,
            draft: sim::Draft::default(),
            edit: edit::State::default(),
            world: world::State::default(),
        }
    }
}

/// Where the default project lives: `~/Documents/Dhorix/dhorix_skeleton.dhx`.
pub(super) fn default_project_path() -> std::path::PathBuf {
    let base = std::env::var_os("HOME")
        .map(|home| std::path::PathBuf::from(home).join("Documents"))
        .unwrap_or_else(std::env::temp_dir);
    base.join("Dhorix").join("dhorix_skeleton.dhx")
}

/// The default project at `path`, written from the app's copy if missing.
pub(super) fn ensure_project_at(path: &std::path::Path) -> Result<std::path::PathBuf, String> {
    let path = path.to_path_buf();
    if !path.join(dpo_io::dhx::PROJECT_FILE).is_file() {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        dpo_io::dhx::default_project::write_new(&path).map_err(|e| e.to_string())?;
    }
    Ok(path)
}

/// The default project in the user's Documents folder.
pub(super) fn ensure_default_project() -> Result<std::path::PathBuf, String> {
    ensure_project_at(&default_project_path())
}

impl RobotLab {
    pub(super) fn set_robot(&mut self, loaded: Loaded) {
        self.angles = vec![0.; loaded.folder.model.joints.len()];
        self.playback = None;
        self.playing = false;
        self.time_s = 0.;
        self.preset = 0;
        self.tools = tools::State::default();
        self.draft = sim::Draft::default();
        self.message = format!("Loaded {}", loaded.label);
        self.robot = Some(loaded);
    }

    /// Opens a project folder now (small projects load quickly) and watches it.
    pub(super) fn open_project(&mut self, path: &std::path::Path) -> Result<(), String> {
        let loaded = Loaded::from_path(path)?;
        self.folder_path = path.display().to_string();
        self.set_robot(loaded);
        self.watch.start(path);
        Ok(())
    }

    fn open_default(&mut self) {
        let target = self.default_project.clone();
        if let Err(e) = ensure_project_at(&target).and_then(|path| self.open_project(&path)) {
            self.message = format!("Default project: {e}");
        }
    }

    pub(super) fn busy(&self) -> bool {
        self.job.is_some()
    }

    /// Runs `work` on a worker thread; its result arrives in [`Self::poll`].
    pub(super) fn spawn(
        &mut self,
        label: &'static str,
        work: impl FnOnce(&AtomicBool) -> Result<Job, String> + Send + 'static,
    ) {
        let (sender, receiver) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let flag = cancel.clone();
        std::thread::spawn(move || {
            let _ = sender.send(work(&flag));
        });
        self.job = Some(Running {
            receiver,
            cancel,
            label,
        });
        self.message = format!("Working: {label}…");
    }

    fn poll(&mut self) {
        let Some(running) = &self.job else {
            return;
        };
        let label = running.label;
        let result = match running.receiver.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err(format!("{label} stopped unexpectedly")),
        };
        self.job = None;
        match result {
            Ok(Job::Loaded(loaded)) => {
                let path = std::path::PathBuf::from(self.folder_path.trim());
                self.watch.start(&path);
                self.set_robot(*loaded);
            }
            Ok(Job::Reloaded(loaded)) => self.reload_robot(*loaded),
            Ok(Job::Optimized(result)) => {
                self.gait = result.best.params;
                self.message = format!(
                    "Optimized in {} evaluations: {:.1} → {:.1} mm/s{}",
                    result.evaluations,
                    result.baseline.speed_mm_s,
                    result.best.speed_mm_s,
                    if result.best.feasible() {
                        ""
                    } else {
                        " (no feasible gait found)"
                    }
                );
                self.start_playback(Playback::Gait(Box::new(result.best)));
            }
            Ok(Job::Gravity(r)) => self.start_playback(Playback::Gravity(r)),
            Ok(Job::Done(message)) => self.message = message,
            Err(error) if label == "reloading robot" => {
                self.message = format!("Reload failed; showing the last good robot. {error}");
            }
            Err(error) => self.message = error,
        }
    }

    /// Takes an edited robot, keeping the tab and (when joints match) the pose.
    fn reload_robot(&mut self, loaded: Loaded) {
        let (mode, angles) = (self.mode, self.angles.clone());
        let same_joints = self.robot.as_ref().is_some_and(|r| {
            r.folder.model.joints.iter().map(|j| &j.name).eq(loaded
                .folder
                .model
                .joints
                .iter()
                .map(|j| &j.name))
        });
        let label = loaded.label.clone();
        self.set_robot(loaded);
        self.mode = mode;
        if same_joints {
            if let Some(robot) = &self.robot {
                for ((a, kept), joint) in self
                    .angles
                    .iter_mut()
                    .zip(angles)
                    .zip(&robot.folder.model.joints)
                {
                    *a = kept.clamp(joint.limits_deg[0], joint.limits_deg[1]);
                }
            }
        }
        self.message = format!("Reloaded {label} after a file change");
    }

    fn start_playback(&mut self, playback: Playback) {
        self.playback = Some(playback);
        self.time_s = 0.;
        self.playing = true;
    }

    fn duration(&self) -> f64 {
        match &self.playback {
            Some(Playback::Gait(r)) => r.params.period_s,
            Some(Playback::Motion(r)) => r.samples.last().map_or(0., |s| s.time_s),
            Some(Playback::Gravity(r)) => r.samples.last().map_or(0., |s| s.time_s),
            None => 0.,
        }
    }

    /// Joint angles and root frame shown now, and whether the robot falls.
    fn shown_pose(&self, model: &RobotModel) -> (Vec<f64>, Frame, bool) {
        let level = |origin: V3| Frame {
            rotation: dpo_robot::kinematics::IDENTITY,
            origin,
        };
        match &self.playback {
            Some(Playback::Gait(r)) if !r.samples.is_empty() => {
                let i = sample_index(r.samples.len(), self.time_s, r.params.period_s);
                let s = &r.samples[i];
                (s.angles_deg.clone(), level(s.base_mm), false)
            }
            Some(Playback::Motion(r)) if !r.samples.is_empty() => {
                let duration = r.samples.last().map_or(0., |s| s.time_s).max(1e-6);
                let i = sample_index(r.samples.len(), self.time_s, duration);
                let s = &r.samples[i];
                (s.angles_deg.clone(), s.base, s.fell)
            }
            Some(Playback::Gravity(r)) if !r.samples.is_empty() => {
                let s = &r.samples[sample_index(r.samples.len(), self.time_s, self.duration())];
                (s.angles_deg.clone(), s.base, false)
            }
            _ => {
                let rest = settle(model, &self.angles, self.constraints.contact_tolerance_mm);
                (self.angles.clone(), rest.base, rest.fell)
            }
        }
    }
}

fn sample_index(count: usize, time_s: f64, duration: f64) -> usize {
    let fraction = (time_s / duration.max(1e-9)).clamp(0., 1.);
    ((fraction * count as f64) as usize).min(count - 1)
}

/// Centre and radius of the robot at its zero pose (for the view).
fn extent(model: &RobotModel) -> (V3, f64) {
    let boxes = link_boxes(
        model,
        &forward(model, [0.; 3], &vec![0.; model.joints.len()]),
    );
    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    for corner in boxes.iter().flat_map(|b| b.corners()) {
        for i in 0..3 {
            lo[i] = lo[i].min(corner[i]);
            hi[i] = hi[i].max(corner[i]);
        }
    }
    let centre = std::array::from_fn(|i| (lo[i] + hi[i]) / 2.);
    let radius = (0..3).map(|i| (hi[i] - lo[i]).powi(2)).sum::<f64>().sqrt() / 2.;
    (centre, radius)
}

impl Viewer {
    pub(super) fn set_robot_lab_open(&mut self, open: bool) {
        self.robot_lab.open = open;
        if open && self.robot_lab.robot.is_none() {
            self.robot_lab.open_default();
        }
        self.status = if open {
            "Robot lab open · drag or middle-drag to orbit · Shift+drag or right-drag to pan · scroll to zoom · Home resets".into()
        } else {
            "Robot lab closed".into()
        };
    }

    /// Draws the robot on the canvas and handles orbit and zoom.
    pub(super) fn robot_canvas(
        &mut self,
        ui: &mut egui::Ui,
        rect: egui::Rect,
        response: &egui::Response,
    ) {
        let lab = &mut self.robot_lab;
        let radius = lab
            .robot
            .as_ref()
            .map_or(100., |r| extent(&r.folder.model).1);
        navigate(&mut lab.camera, ui, rect, response, radius);
        if lab.playing && lab.playback.is_some() {
            let dt = ui.input(|i| i.stable_dt).min(0.1) as f64;
            let duration = lab.duration().max(1e-6);
            lab.time_s = (lab.time_s + dt) % duration;
            ui.ctx().request_repaint();
        }
        let Some(robot) = &lab.robot else {
            return;
        };
        let model = &robot.folder.model;
        let (angles, base, fell) = lab.shown_pose(model);
        let (base, placed) = world::shown(lab, robot, model, base, &angles);
        let posed = forward_from(model, base, &angles);
        let statics = analyze(model, &posed, lab.constraints.contact_tolerance_mm);
        let overlays = Overlays {
            stable: statics.margin_mm >= 0.,
            ground_z: placed.as_ref().map_or(0., |p| p.ground_mm),
            support: statics.support.clone(),
            com: Some(statics.com_mm),
            contacts: statics.contacts.iter().map(|c| c.point).collect(),
        };
        let (centre, radius) = extent(model);
        let target = [
            base.origin[0] + centre[0],
            base.origin[1] + centre[1],
            base.origin[2] + centre[2],
        ];
        let scene = Scene {
            model,
            meshes: &robot.meshes,
            frames: &posed.links,
            target,
            radius,
            overlays: &overlays,
            triangle_colors: &robot.triangle_colors,
            world: robot
                .world
                .as_ref()
                .filter(|_| lab.world.show)
                .map(|w| &w.triangles[..]),
        };
        robot_view::paint(&ui.painter_at(rect), rect, &lab.camera, &scene);
        world::status(&ui.painter_at(rect), rect, lab, placed.as_ref());
        ui.painter().text(
            rect.left_top() + egui::vec2(8., 8.),
            egui::Align2::LEFT_TOP,
            format!(
                "{} · margin {:.1} mm · {} contacts",
                model.name,
                statics.margin_mm,
                statics.contacts.len()
            ),
            egui::FontId::proportional(13.),
            Color32::from_rgb(200, 210, 220),
        );
        if fell {
            ui.painter().text(
                rect.left_top() + egui::vec2(8., 28.),
                egui::Align2::LEFT_TOP,
                "Falls over in this pose (shown upright)",
                egui::FontId::proportional(14.),
                Color32::from_rgb(255, 130, 100),
            );
        }
    }

    pub(super) fn robot_lab_panel(&mut self, ctx: &egui::Context) {
        if !self.robot_lab.open {
            return;
        }
        self.robot_lab.poll();
        watch::tick(&mut self.robot_lab);
        if self.robot_lab.watch.watching() {
            ctx.request_repaint_after(std::time::Duration::from_secs(1));
        }
        if self.robot_lab.busy() {
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
        }
        egui::SidePanel::left("robot-lab")
            .default_width(320.)
            .min_width(260.)
            .resizable(true)
            .show(ctx, |ui| {
                ui.add_space(6.);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Robot lab").strong().size(16.));
                    super::tool_rail::help(ui, HELP);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .small_button("×")
                            .on_hover_text("Close the Robot lab")
                            .clicked()
                        {
                            self.set_robot_lab_open(false);
                        }
                    });
                });
                ui.separator();
                egui::ScrollArea::vertical()
                    .id_salt("robot-lab-scroll")
                    .show(ui, |ui| self.robot_lab_contents(ui));
            });
    }

    fn robot_lab_contents(&mut self, ui: &mut egui::Ui) {
        let lab = &mut self.robot_lab;
        ui.horizontal(|ui| {
            for (tab, label) in [(Tab::Robot, "Robot"), (Tab::Files, "Files")] {
                if ui
                    .selectable_label(lab.tab == tab, RichText::new(label).strong())
                    .clicked()
                {
                    lab.tab = tab;
                }
            }
        });
        ui.separator();
        if lab.tab == Tab::Files {
            if !lab.message.is_empty() {
                ui.label(RichText::new(&lab.message).small().weak());
            }
            files::files_tab(lab, ui);
            return;
        }
        ui.label(RichText::new("Project").strong());
        {
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut lab.folder_path)
                        .hint_text("robot folder or .dhx project")
                        .desired_width(180.),
                );
                let open = ui.add_enabled(!lab.busy(), egui::Button::new("Open folder"));
                let reload = ui
                    .add_enabled(
                        !lab.busy() && lab.robot.is_some(),
                        egui::Button::new("Reload"),
                    )
                    .on_hover_text("Read the files again after editing them");
                ui.checkbox(&mut lab.watch.auto, "Auto")
                    .on_hover_text("Reload when the folder's files change");
                world::controls(ui, lab);
                if ui
                    .add_enabled(!lab.busy(), egui::Button::new("Default"))
                    .on_hover_text("Open the default project (Documents/Dhorix/dhorix_skeleton.dhx; created if missing)")
                    .clicked()
                {
                    lab.open_default();
                }
                if open.clicked() || reload.clicked() {
                    let path = std::path::PathBuf::from(lab.folder_path.trim());
                    lab.spawn("loading robot", move |_| {
                        Ok(Job::Loaded(Box::new(Loaded::from_path(&path)?)))
                    });
                }
            });
        }
        world::gravity_controls(ui, lab);
        if let Some(robot) = &lab.robot {
            let model = &robot.folder.model;
            let meshes = model.links.iter().filter(|l| l.mesh.is_some()).count();
            ui.label(
                RichText::new(format!(
                    "{} · {} links ({} meshes) · {} joints · {:.3} kg",
                    model.name,
                    model.links.len(),
                    meshes,
                    model.joints.len(),
                    model.total_mass_kg()
                ))
                .small(),
            );
        }
        if lab.busy() {
            ui.horizontal(|ui| {
                ui.spinner();
                if ui.button("Cancel").clicked() {
                    if let Some(running) = &lab.job {
                        running.cancel.store(true, Ordering::Relaxed);
                    }
                }
            });
        }
        if !lab.message.is_empty() {
            ui.label(RichText::new(&lab.message).small().weak());
        }
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            for mode in Mode::ALL {
                if ui
                    .selectable_label(lab.mode == mode, mode.label())
                    .clicked()
                {
                    lab.mode = mode;
                }
            }
        });
        ui.separator();
        if lab.robot.is_none() {
            ui.label("Choose a robot.");
            return;
        }
        match lab.mode {
            Mode::Pose => pose_controls(lab, ui),
            Mode::Gait => sim::gait_controls(lab, ui),
            Mode::Motion => sim::motion_controls(lab, ui),
            Mode::Motors => tools::motor_controls(lab, ui),
            Mode::Pid => tools::pid_controls(lab, ui),
            Mode::Edit => edit::edit_controls(lab, ui),
            Mode::Parts => tools::parts_controls(lab, ui),
        }
        sim::playback_controls(lab, ui);
    }
}

const HELP: &str = "Simulate a robot made of rigid links and revolute joints: pose it, walk \
it with a crawl or trot gait, play keyframe motions, size servos and tune a joint's PID. \
Quasi-static model: gravity, ground contact and joint loads, without dynamics, friction or \
servo compliance. Verify on hardware. Edit link meshes in Blender under Parts.";

fn pose_controls(lab: &mut RobotLab, ui: &mut egui::Ui) {
    let Some(robot) = &lab.robot else {
        return;
    };
    let model = &robot.folder.model;
    if lab.playback.is_some() && ui.button("Back to manual pose").clicked() {
        lab.playback = None;
        lab.playing = false;
    }
    for (angle, joint) in lab.angles.iter_mut().zip(&model.joints) {
        ui.add(
            egui::Slider::new(angle, joint.limits_deg[0]..=joint.limits_deg[1])
                .text(&joint.name)
                .suffix("°"),
        );
    }
    if ui.button("Reset pose").clicked() {
        lab.angles.iter_mut().for_each(|a| *a = 0.);
    }
    let rest = settle(model, &lab.angles, lab.constraints.contact_tolerance_mm);
    let statics = analyze(
        model,
        &forward_from(model, rest.base, &lab.angles),
        lab.constraints.contact_tolerance_mm,
    );
    let color = if statics.margin_mm >= lab.constraints.min_margin_mm {
        Color32::from_rgb(120, 220, 150)
    } else {
        Color32::from_rgb(255, 160, 120)
    };
    ui.colored_label(
        color,
        format!(
            "Stability margin {:.1} mm · tilt {:.1}°{}",
            statics.margin_mm,
            rest.tilt_deg,
            if rest.fell { " · falls over" } else { "" }
        ),
    );
    ui.label(
        RichText::new("Holding torque (N·m, quasi-static)")
            .small()
            .strong(),
    );
    for (joint, torque) in model.joints.iter().zip(&statics.torques_nm) {
        ui.label(
            RichText::new(format!(
                "{}: {:.3} of {:.2}",
                joint.name,
                torque.abs(),
                joint.max_torque_nm
            ))
            .small(),
        );
    }
}

/// Blender-style navigation: left or middle drag orbits; Shift with either, or
/// a right drag, pans; the wheel zooms and Shift+wheel pans up/down; sideways
/// scrolling pans sideways; pinch or Ctrl+wheel zooms; Home resets the view.
fn navigate(
    camera: &mut RobotCamera,
    ui: &egui::Ui,
    rect: egui::Rect,
    response: &egui::Response,
    radius: f64,
) {
    let (shift, delta, scroll, pinch, home) = ui.input(|i| {
        (
            i.modifiers.shift,
            i.pointer.delta(),
            i.smooth_scroll_delta,
            i.zoom_delta(),
            i.key_pressed(egui::Key::Home),
        )
    });
    let orbit_button = response.dragged_by(egui::PointerButton::Primary)
        || response.dragged_by(egui::PointerButton::Middle);
    if response.dragged_by(egui::PointerButton::Secondary) || (orbit_button && shift) {
        camera.pan(delta, rect, radius);
    } else if orbit_button {
        camera.orbit(delta);
    }
    if !response.hovered() {
        return;
    }
    if home {
        *camera = RobotCamera::default();
    }
    if shift {
        // macOS turns Shift+wheel into a sideways scroll: either way pans up/down.
        camera.pan(egui::vec2(0., scroll.y + scroll.x), rect, radius);
    } else {
        if scroll.y != 0. {
            camera.zoom_by(scroll.y);
        }
        if scroll.x != 0. {
            camera.pan(egui::vec2(scroll.x, 0.), rect, radius);
        }
    }
    if pinch != 1. {
        camera.zoom = (camera.zoom * pinch).clamp(0.2, 8.);
    }
}

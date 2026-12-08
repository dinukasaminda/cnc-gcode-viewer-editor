//! Stage command ribbon and focused right-hand tool panel.
//!
//! Each workflow stage has labeled commands in the top ribbon.
//! The chosen tool's controls open in one right-hand panel, so only one tool's
//! options are visible at a time. Longer explanations live in the panel's "?"
//! help instead of the controls. Clicking the active tool hides its panel.
use super::inspection_panel::InspectTool;
use super::{Panel, Viewer};
use eframe::egui::{self, Align2, Color32, FontId, RichText, Sense};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Tool {
    Load,
    Orient,
    Bodies,
    Info,
    Screen,
    History,
    Suggest,
    Overhang,
    Inspect(InspectTool),
    Mesh,
    Select,
    FaceSets,
    Loads,
    Topology,
    Regions,
    Parameters,
    Setup,
    Files,
    Project,
    Lists,
}

impl Tool {
    pub fn stage(self) -> Panel {
        match self {
            Self::Load | Self::Orient | Self::Bodies | Self::Info => Panel::Model,
            Self::Screen | Self::History | Self::Suggest | Self::Overhang => Panel::Optimize,
            Self::Inspect(_) => Panel::Inspect,
            Self::Mesh
            | Self::Select
            | Self::FaceSets
            | Self::Loads
            | Self::Topology
            | Self::Regions => Panel::Structure,
            Self::Parameters | Self::Setup => Panel::Printer,
            Self::Files | Self::Project | Self::Lists => Panel::Export,
        }
    }

    /// Commands of a stage, left to right.
    pub fn of(stage: Panel) -> Vec<Self> {
        match stage {
            Panel::Model => vec![Self::Load, Self::Orient, Self::Bodies, Self::Info],
            Panel::Optimize => vec![Self::Screen, Self::History, Self::Suggest, Self::Overhang],
            Panel::Inspect => InspectTool::ALL.iter().map(|t| Self::Inspect(*t)).collect(),
            Panel::Structure => vec![
                Self::Mesh,
                Self::Select,
                Self::FaceSets,
                Self::Loads,
                Self::Topology,
                Self::Regions,
            ],
            Panel::Printer => vec![Self::Parameters, Self::Setup],
            Panel::Export => vec![Self::Files, Self::Project, Self::Lists],
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            Self::Load => "📂",
            Self::Orient => "🔄",
            Self::Bodies => "➕",
            Self::Info => "ℹ",
            Self::Screen => "📐",
            Self::History => "📚",
            Self::Suggest => "💡",
            Self::Overhang => "⛱",
            Self::Inspect(InspectTool::Symmetry) => "⚖",
            Self::Inspect(InspectTool::Turntable) => "🔁",
            Self::Inspect(InspectTool::Showroom) => "🎨",
            Self::Inspect(InspectTool::References) => "📦",
            Self::Inspect(InspectTool::Render) => "📷",
            Self::Mesh => "🔍",
            Self::Select => "👆",
            Self::FaceSets => "🏷",
            Self::Loads => "⚓",
            Self::Topology => "🌳",
            Self::Regions => "🔒",
            Self::Parameters => "📝",
            Self::Setup => "🖨",
            Self::Files => "💾",
            Self::Project => "📁",
            Self::Lists => "📋",
        }
    }

    /// Short ribbon label.
    pub fn label(self) -> &'static str {
        match self {
            Self::Load => "Load",
            Self::Orient => "Orient",
            Self::Bodies => "Bodies",
            Self::Info => "Info",
            Self::Screen => "Screen",
            Self::History => "History",
            Self::Suggest => "Suggest",
            Self::Overhang => "Overhang",
            Self::Inspect(tool) => tool.label(),
            Self::Mesh => "Mesh",
            Self::Select => "Select",
            Self::FaceSets => "Face sets",
            Self::Loads => "Loads",
            Self::Topology => "Topology",
            Self::Regions => "Regions",
            Self::Parameters => "Parameters",
            Self::Setup => "Setup",
            Self::Files => "Files",
            Self::Project => "Project",
            Self::Lists => "Lists",
        }
    }

    /// Panel title.
    pub fn title(self) -> &'static str {
        match self {
            Self::Load => "Open a model",
            Self::Orient => "Orientation",
            Self::Bodies => "Bodies (+ add / − cut)",
            Self::Info => "Model information",
            Self::Screen => "Orientation screening",
            Self::History => "Optimization stack",
            Self::Suggest => "Orientation suggestions",
            Self::Overhang => "Overhang map",
            Self::Inspect(InspectTool::Symmetry) => "Symmetry check",
            Self::Inspect(InspectTool::Turntable) => "Turntable",
            Self::Inspect(InspectTool::Showroom) => "Showroom",
            Self::Inspect(InspectTool::References) => "Reference models",
            Self::Inspect(InspectTool::Render) => "Render image",
            Self::Mesh => "Mesh and objects",
            Self::Select => "Face selection",
            Self::FaceSets => "Saved face sets",
            Self::Loads => "Load cases",
            Self::Topology => "Topology optimization",
            Self::Regions => "Region permissions",
            Self::Parameters => "Slicer parameter list",
            Self::Setup => "Printer setup",
            Self::Files => "Export files",
            Self::Project => "Save project",
            Self::Lists => "Parameter list files",
        }
    }

    /// Longer explanation shown on the ⓘ help.
    pub fn help(self) -> &'static str {
        match self {
            Self::Load => "Open STL, OBJ, 3MF or a .dpo project. STL/OBJ need units; 3MF and projects record theirs. The source file is never changed.",
            Self::Orient => "Rotate the part once; Optimization, Inspection, Section analysis, printer fit and exports start from this pose. Regions and named selections stay in source coordinates. Project copies store the pose.",
            Self::Bodies => "Add boxes, cylinders, spheres or tubes, or cut them away. Sizes and centres are millimetres in the source file's frame, so the original keeps its scale. Each body needs an editable region (cuts: where they meet the model). Face selections and load overlays pause while bodies are applied.",
            Self::Info => "Dimensions, mesh diagnostics, source hash and the clicked face. No slicing or structural analysis has run.",
            Self::Screen => "Tries right-angle print orientations without changing the shape and ranks overhang and height. Geometry estimates only: filament, print time and strength are not evaluated.",
            Self::History => "Ordered orientation objectives; each step uses the previous result. Later steps may undo earlier gains. Export saves a reopenable stack.json history.",
            Self::Suggest => "Tries laying each large flat face on the bed plus a sweep of tilted poses, beyond the 24 right-angle turns. Geometric proxy: overhang and height only.",
            Self::Overhang => "Colours faces that would need support, bridge candidates and where vertical support columns would land. Geometric proxy: no slicer supports, print time or material.",
            Self::Inspect(tool) => tool.help(),
            Self::Mesh => "Objects, edge diagnostics and the clicked face of the displayed geometry. Structural strength is not evaluated here.",
            Self::Select => "Pick or paint source faces. Selections do not change region permissions.",
            Self::FaceSets => "Name selections (mounting faces, load areas) for load cases and topology. They do not change permissions.",
            Self::Loads => "Fix mounting faces and load others using saved face sets. Results are rigid-body totals in the source frame: no stress, deflection or safety factor.",
            Self::Topology => "Finds where material carries the selected load case and removes the rest, using our own voxel SIMP solver. Linear-elastic estimates with the material you enter: not strength, a safety factor or validated results.",
            Self::Regions => "Axis-aligned boxes in original model coordinates (mm) that allow or forbid edits. They are not exact face masks.",
            Self::Parameters => "Prepare a list for manual entry in Bambu Studio or Creality Print. Starting values are examples to replace with your settings. No slicer is launched.",
            Self::Setup => "Load a Dhorix JSON printer constraint profile (user-declared, not a manufacturer-verified preset) and set the build envelope shared with screening. Enter the generated list in your slicer and check its preview; Dhorix does not launch slicers.",
            Self::Files => "Export the selected candidate, an OBJ copy or the optimization history. New destinations only: existing files are never replaced.",
            Self::Project => "Save a new .dpo project copy. It preserves the original source bytes, permissions, named face sets, orientation and the saved workspace (bodies, generated geometry, load cases, topology settings). Solver results, history, camera and printer settings are not included.",
            Self::Lists => "Save the manual parameter list and recorded slicer results as text.",
        }
    }
}

/// Remembered tool per stage and whether its panel is shown.
pub(super) struct RailState {
    by_stage: [Tool; 6],
    pub open: bool,
}

impl Default for RailState {
    fn default() -> Self {
        Self {
            by_stage: [
                Tool::Load,
                Tool::Screen,
                Tool::Inspect(InspectTool::Symmetry),
                Tool::Mesh,
                Tool::Parameters,
                Tool::Files,
            ],
            open: true,
        }
    }
}

fn stage_index(stage: Panel) -> usize {
    Panel::ORDER
        .iter()
        .position(|p| *p == stage)
        .expect("every stage is in the workflow order")
}

/// A small "?" that explains `text` on hover.
pub(super) fn help(ui: &mut egui::Ui, text: &str) {
    ui.label(
        RichText::new("?")
            .strong()
            .color(Color32::from_rgb(120, 170, 220)),
    )
    .on_hover_text(text);
}

/// A long explanation collapsed to one muted line; the full text shows on hover.
pub(super) fn note(ui: &mut egui::Ui, text: &str) {
    ui.add(egui::Label::new(RichText::new(text).small().weak()).truncate())
        .on_hover_text(text);
}

impl Viewer {
    /// The tool shown for the current stage.
    pub(super) fn active_tool(&self) -> Option<Tool> {
        let stage = self.panel?;
        Some(match stage {
            Panel::Inspect => Tool::Inspect(self.inspect_tool),
            other => self.rail.by_stage[stage_index(other)],
        })
    }

    /// Opens `tool` (and its stage) with its panel shown.
    pub(super) fn open_tool(&mut self, tool: Tool) {
        if self.panel != Some(tool.stage()) {
            self.set_panel(tool.stage());
        }
        match tool {
            Tool::Inspect(inspect) => self.inspect_tool = inspect,
            other => self.rail.by_stage[stage_index(other.stage())] = other,
        }
        self.rail.open = true;
    }

    pub(super) fn command_ribbon(&mut self, ui: &mut egui::Ui) {
        let tools = self.panel.map(Tool::of).unwrap_or_default();
        let active = self.active_tool();
        ui.horizontal_wrapped(|ui| {
            self.stage_picker(ui);
            for tool in tools {
                let selected = active == Some(tool) && self.rail.open;
                let (rect, response) = ui.allocate_exact_size(egui::vec2(76., 58.), Sense::click());
                let visuals = ui.style().interact_selectable(&response, selected);
                if selected || response.hovered() {
                    ui.painter().rect_filled(
                        rect.shrink(2.),
                        4.,
                        if selected {
                            Color32::from_rgb(28, 92, 88)
                        } else {
                            visuals.weak_bg_fill
                        },
                    );
                }
                let color = if selected {
                    Color32::WHITE
                } else {
                    visuals.text_color()
                };
                ui.painter().text(
                    rect.center_top() + egui::vec2(0., 20.),
                    Align2::CENTER_CENTER,
                    tool.icon(),
                    FontId::proportional(21.),
                    color,
                );
                ui.painter().text(
                    rect.center_bottom() - egui::vec2(0., 10.),
                    Align2::CENTER_CENTER,
                    tool.label(),
                    FontId::proportional(12.),
                    color,
                );
                let response = response.on_hover_text(tool.title());
                if response.clicked() {
                    if selected {
                        self.rail.open = false;
                    } else {
                        self.open_tool(tool);
                    }
                }
            }
            ui.separator();
            ui.vertical(|ui| {
                ui.small("INSPECT");
                if ui
                    .selectable_label(self.section_open, "Section analysis")
                    .on_hover_text("Independent section tool · available in every workspace")
                    .clicked()
                {
                    self.set_section_open(!self.section_open);
                }
                if ui
                    .selectable_label(self.robot_lab.open, "Robot lab")
                    .on_hover_text("Robot kinematics, gaits, motions, servos and PID · separate from the print workflow")
                    .clicked()
                {
                    self.set_robot_lab_open(!self.robot_lab.open);
                }
                if self.preview.is_some() {
                    if ui
                        .add_enabled(self.pending.is_none(), egui::Button::new("Show original"))
                        .clicked()
                    {
                        self.show_original();
                    }
                } else if ui
                    .add_enabled(
                        self.pending.is_none() && self.cached_preview_current(),
                        egui::Button::new("Show optimized"),
                    )
                    .clicked()
                {
                    self.show_optimized();
                }
            });
        });
    }

    pub(super) fn tool_panel(&mut self, ctx: &egui::Context) {
        let Some(tool) = self.active_tool().filter(|_| self.rail.open) else {
            return;
        };
        egui::SidePanel::right("tool-panel")
            .default_width(300.)
            .min_width(240.)
            .max_width(520.)
            .resizable(true)
            .show(ctx, |ui| {
                ui.add_space(6.);
                ui.horizontal(|ui| {
                    ui.label(RichText::new(tool.title()).strong().size(16.));
                    help(ui, tool.help());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .small_button("×")
                            .on_hover_text("Hide this panel")
                            .clicked()
                        {
                            self.rail.open = false;
                        }
                    });
                });
                ui.separator();
                self.task_feedback(ui);
                egui::ScrollArea::vertical()
                    .id_salt(("tool-scroll", tool.label()))
                    .show(ui, |ui| self.tool_contents(tool, ui, ctx));
            });
    }

    fn tool_contents(&mut self, tool: Tool, ui: &mut egui::Ui, ctx: &egui::Context) {
        let needs_model = !matches!(tool, Tool::Load | Tool::Setup);
        if needs_model && self.model.is_none() {
            ui.label("Load a model first (1 Model → Load, or File → Open).");
            return;
        }
        match tool {
            Tool::Load => self.model_load_controls(ui, ctx),
            Tool::Orient => self.orientation_controls(ui, ctx),
            Tool::Bodies => self.body_controls(ui, ctx),
            Tool::Info => self.model_info_controls(ui),
            Tool::Screen => self.screening_controls(ui, ctx),
            Tool::History => self.stack_controls(ui, ctx),
            Tool::Suggest => self.suggestion_controls(ui, ctx),
            Tool::Overhang => self.overhang_controls(ui),
            Tool::Inspect(_) => self.inspection_controls(ui, ctx),
            Tool::Mesh => self.mesh_controls(ui),
            Tool::Select => self.selection_controls(ui),
            Tool::FaceSets => self.face_set_controls(ui),
            Tool::Loads => self.load_case_controls(ui),
            Tool::Topology => self.topology_controls(ui, ctx),
            Tool::Regions => self.region_controls(ui),
            Tool::Parameters => self.manual_parameter_controls(ui, ctx),
            Tool::Setup => self.printer_setup_controls(ui, ctx),
            Tool::Files => self.export_files_controls(ui, ctx),
            Tool::Project => self.project_save_controls(ui, ctx),
            Tool::Lists => self.manual_export_controls(ui, ctx),
        }
    }
}

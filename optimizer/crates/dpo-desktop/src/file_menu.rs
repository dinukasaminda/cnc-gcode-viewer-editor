//! Menu bar: File → open, import, save, export and render through the in-app browser.
use super::inspection_panel::InspectTool;
use super::{Panel, Viewer};
use crate::file_dialog::{Choice, FileDialog, Purpose};
use crate::loader::Input;
use dpo_core::LengthUnit;
use eframe::egui::{self, Key, KeyboardShortcut, Modifiers};

const OPEN: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::O);
const SAVE_PROJECT: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::S);

impl Viewer {
    pub(super) fn open_file_dialog(&mut self, purpose: Purpose) {
        let units = match purpose {
            Purpose::OpenModel => self.units,
            Purpose::ImportReference => self.props.import_units,
            _ => None,
        };
        let mut dialog = FileDialog::new(purpose, &self.last_dir, units);
        if matches!(purpose, Purpose::RenderImage | Purpose::SaveViews) {
            dialog.file_name = crate::render_capture::image_stem(&self.still.settings.name);
        }
        self.file_dialog = Some(dialog);
    }

    fn can_save_project(&self) -> bool {
        self.pending.is_none()
            && self
                .model
                .as_ref()
                .is_some_and(|m| !self.regions.draft_changed(&m.project))
    }

    pub(super) fn file_menu(&mut self, ctx: &egui::Context) {
        if ctx.input_mut(|i| i.consume_shortcut(&OPEN)) {
            self.open_file_dialog(Purpose::OpenModel);
        }
        if self.can_save_project() && ctx.input_mut(|i| i.consume_shortcut(&SAVE_PROJECT)) {
            self.open_file_dialog(Purpose::SaveProject);
        }
        let shortcut = |s: &KeyboardShortcut| ctx.format_shortcut(s);
        egui::TopBottomPanel::top("menu-bar").show(ctx, |ui| {
            egui::MenuBar::new().ui(ui, |ui| {
                self.menu_brand(ui);
                ui.separator();
                ui.menu_button("File", |ui| {
                    let has_model = self.model.is_some();
                    let idle = self.pending.is_none();
                    let item =
                        |ui: &mut egui::Ui, enabled: bool, label: &str, hint: Option<String>| {
                            let mut button = egui::Button::new(label);
                            if let Some(hint) = hint {
                                button = button.shortcut_text(hint);
                            }
                            let clicked = ui.add_enabled(enabled, button).clicked();
                            if clicked {
                                ui.close();
                            }
                            clicked
                        };
                    if item(ui, idle, "Open model or project…", Some(shortcut(&OPEN))) {
                        self.open_file_dialog(Purpose::OpenModel);
                    }
                    if item(ui, idle, "Open sample model", None) {
                        self.start_load(Input::Demo, ctx);
                    }
                    ui.separator();
                    if item(
                        ui,
                        has_model && !self.props.loading(),
                        "Import reference model…",
                        None,
                    ) {
                        self.open_file_dialog(Purpose::ImportReference);
                    }
                    if item(
                        ui,
                        has_model && !self.showroom.loading_image(),
                        "Choose backdrop image…",
                        None,
                    ) {
                        self.open_file_dialog(Purpose::OpenBackdrop);
                    }
                    ui.separator();
                    if item(
                        ui,
                        self.can_save_project(),
                        "Save project copy…",
                        Some(shortcut(&SAVE_PROJECT)),
                    ) {
                        self.open_file_dialog(Purpose::SaveProject);
                    }
                    if item(
                        ui,
                        has_model && idle,
                        "Export original geometry (OBJ)…",
                        None,
                    ) {
                        self.open_file_dialog(Purpose::ExportObj);
                    }
                    let bodied = self.model.as_ref().is_some_and(|m| m.base.modified());
                    if item(ui, bodied && idle, "Export model with bodies (3MF)…", None) {
                        self.open_file_dialog(Purpose::Export3mf);
                    }
                    let candidate =
                        self.optimizer.chosen.is_some() && !self.search_settings_changed();
                    if item(ui, candidate && idle, "Export selected candidate…", None) {
                        self.open_file_dialog(Purpose::ExportCandidate);
                    }
                    if item(ui, has_model && !self.render_busy(), "Render image…", None) {
                        self.open_file_dialog(Purpose::RenderImage);
                    }
                    ui.separator();
                    if item(ui, true, "Quit", None) {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                });
                self.view_menu(ui);
                self.help_menu(ui);
                ui.separator();
                if ui
                    .add_enabled(self.pending.is_none(), egui::Button::new("Open…"))
                    .on_hover_text("Open model or project")
                    .clicked()
                {
                    self.open_file_dialog(Purpose::OpenModel);
                }
                if ui
                    .add_enabled(self.can_save_project(), egui::Button::new("Save…"))
                    .on_hover_text("Save a new project copy")
                    .clicked()
                {
                    self.open_file_dialog(Purpose::SaveProject);
                }
                ui.separator();
                let title = self
                    .model
                    .as_ref()
                    .map_or("Untitled model", |m| m.project.name.as_str());
                ui.add(egui::Label::new(egui::RichText::new(title).strong()).truncate());
            });
        });
        let mut open = true;
        let choice = self
            .file_dialog
            .as_mut()
            .and_then(|dialog| dialog.show(ctx, &mut open));
        if !open {
            self.file_dialog = None;
        }
        if let Some(choice) = choice {
            self.apply_file_choice(choice, ctx);
        }
    }

    /// Routes a confirmed path into the same actions the panels use.
    pub(super) fn apply_file_choice(&mut self, choice: Choice, ctx: &egui::Context) {
        if let Some(parent) = choice.path.parent() {
            self.last_dir = parent.to_path_buf();
        }
        let text = choice.path.display().to_string();
        match choice.purpose {
            Purpose::OpenModel => {
                self.path = text;
                self.units = choice.units;
                self.set_panel(Panel::Model);
                let units = if crate::uses_embedded_units(&choice.path)
                    || crate::is_project(&choice.path)
                {
                    None
                } else {
                    choice.units
                };
                self.start_load(Input::File(choice.path, units), ctx);
            }
            Purpose::ImportReference => {
                self.props.import_path = text;
                self.props.import_units = choice.units.or(Some(LengthUnit::Millimetres));
                self.set_panel(Panel::Inspect);
                self.inspect_tool = InspectTool::References;
                self.props.start_import(ctx);
            }
            Purpose::OpenBackdrop => {
                self.showroom.image_path = text;
                self.set_panel(Panel::Inspect);
                self.inspect_tool = InspectTool::Showroom;
                self.showroom.load_custom_image(ctx);
            }
            Purpose::SaveProject => {
                self.project_out = text;
                self.save_project(ctx);
            }
            Purpose::ExportObj => {
                self.export_path = text;
                self.export(ctx);
            }
            Purpose::Export3mf => self.export_bodies_3mf(choice.path, ctx),
            Purpose::ExportTopology => self.export_topology_3mf(choice.path, ctx),
            Purpose::ExportCandidate => {
                self.optimizer.out = text;
                self.export_candidate(ctx);
            }
            Purpose::SaveViews => {
                if let Some(stem) = choice.path.file_name() {
                    self.still.settings.name = stem.to_string_lossy().into_owned();
                }
                self.save_views(choice.path);
            }
            Purpose::RenderImage => {
                if let Some(stem) = choice.path.file_stem() {
                    self.still.settings.name = stem.to_string_lossy().into_owned();
                }
                self.still.settings.path = text;
                if self.panel == Some(Panel::Inspect) {
                    self.inspect_tool = InspectTool::Render;
                }
                if let Err(error) = self.queue_still_render() {
                    self.still.error = Some(error.clone());
                    self.error = Some(error);
                }
            }
        }
    }
}

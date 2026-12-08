//! In-app file browser for the File menu (no native dialog dependency).
//!
//! Lists one directory at a time, bounded to `MAX_ENTRIES`, with extension
//! filters. `.dpo` project folders are chosen like files. Save mode only
//! proposes new names; callers still refuse existing destinations.
use dpo_core::LengthUnit;
use eframe::egui;
use std::path::{Path, PathBuf};

const MAX_ENTRIES: usize = 5000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Purpose {
    OpenModel,
    ImportReference,
    OpenBackdrop,
    SaveProject,
    ExportObj,
    Export3mf,
    ExportTopology,
    ExportCandidate,
    RenderImage,
    SaveViews,
}

impl Purpose {
    pub fn title(self) -> &'static str {
        match self {
            Self::OpenModel => "Open model or project",
            Self::ImportReference => "Import reference model",
            Self::OpenBackdrop => "Choose backdrop image",
            Self::SaveProject => "Save project copy",
            Self::ExportObj => "Export original geometry (OBJ)",
            Self::Export3mf => "Export model with bodies (3MF)",
            Self::ExportTopology => "Export topology result (3MF)",
            Self::ExportCandidate => "Export selected candidate (new folder)",
            Self::RenderImage => "Render image (PNG)",
            Self::SaveViews => "Save six views (PNG)",
        }
    }

    pub fn saving(self) -> bool {
        matches!(
            self,
            Self::SaveProject
                | Self::ExportObj
                | Self::Export3mf
                | Self::ExportTopology
                | Self::ExportCandidate
                | Self::RenderImage
                | Self::SaveViews
        )
    }

    /// Visible extensions (lower case); empty means folders only.
    pub fn extensions(self) -> &'static [&'static str] {
        match self {
            Self::OpenModel => &["stl", "obj", "3mf", "dpo"],
            Self::ImportReference => &["glb", "gltf", "stl", "obj", "3mf"],
            Self::OpenBackdrop => &["png", "jpg", "jpeg"],
            Self::SaveProject => &["dpo"],
            Self::ExportObj => &["obj"],
            Self::Export3mf | Self::ExportTopology => &["3mf"],
            Self::ExportCandidate => &[],
            Self::RenderImage | Self::SaveViews => &["png"],
        }
    }

    /// Extension appended to typed save names that lack it.
    fn save_extension(self) -> Option<&'static str> {
        match self {
            Self::SaveProject => Some("dpo"),
            Self::ExportObj => Some("obj"),
            Self::Export3mf | Self::ExportTopology => Some("3mf"),
            Self::RenderImage => Some("png"),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub path: PathBuf,
    /// A folder to browse into (`.dpo` projects are chosen, not entered).
    pub folder: bool,
}

pub struct Choice {
    pub purpose: Purpose,
    pub path: PathBuf,
    pub units: Option<LengthUnit>,
}

pub struct FileDialog {
    pub purpose: Purpose,
    pub dir: PathBuf,
    pub location: String,
    pub entries: Vec<Entry>,
    pub truncated: bool,
    pub selected: Option<PathBuf>,
    pub file_name: String,
    pub units: Option<LengthUnit>,
    pub error: Option<String>,
}

fn has_extension(path: &Path, extensions: &[&str]) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| extensions.iter().any(|x| e.eq_ignore_ascii_case(x)))
}

/// STL and OBJ need explicit units; 3MF and projects record their own.
pub fn needs_units(purpose: Purpose, path: &Path) -> bool {
    matches!(purpose, Purpose::OpenModel | Purpose::ImportReference)
        && has_extension(path, &["stl", "obj"])
}

/// Sorted, bounded listing: folders first, hidden entries skipped.
pub fn list(dir: &Path, extensions: &[&str]) -> std::io::Result<(Vec<Entry>, bool)> {
    let mut entries = Vec::new();
    let mut truncated = false;
    for item in std::fs::read_dir(dir)? {
        let Ok(item) = item else { continue };
        let name = item.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }
        if entries.len() >= MAX_ENTRIES {
            truncated = true;
            break;
        }
        let path = item.path();
        let is_dir = item.file_type().map(|t| t.is_dir()).unwrap_or(false);
        let project = is_dir && has_extension(&path, &["dpo"]);
        let wanted = if is_dir && !project {
            true
        } else {
            has_extension(&path, extensions)
        };
        if wanted {
            entries.push(Entry {
                name,
                path,
                folder: is_dir && !project,
            });
        }
    }
    entries.sort_by(|a, b| {
        b.folder
            .cmp(&a.folder)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    Ok((entries, truncated))
}

fn home() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
}

impl FileDialog {
    pub fn new(purpose: Purpose, start: &Path, units: Option<LengthUnit>) -> Self {
        let mut dialog = Self {
            purpose,
            dir: PathBuf::new(),
            location: String::new(),
            entries: Vec::new(),
            truncated: false,
            selected: None,
            file_name: String::new(),
            units,
            error: None,
        };
        let start = if start.is_dir() {
            start.to_path_buf()
        } else {
            home().unwrap_or_else(|| PathBuf::from("."))
        };
        dialog.navigate(&start);
        dialog
    }

    pub fn navigate(&mut self, dir: &Path) {
        match list(dir, self.purpose.extensions()) {
            Ok((entries, truncated)) => {
                self.dir = dir.to_path_buf();
                self.location = dir.display().to_string();
                self.entries = entries;
                self.truncated = truncated;
                self.selected = None;
                self.error = None;
            }
            Err(error) => self.error = Some(format!("Cannot open {}: {error}", dir.display())),
        }
    }

    /// The path the confirm button would use, if any.
    pub fn target(&self) -> Option<PathBuf> {
        if self.purpose.saving() {
            let name = self.file_name.trim();
            if name.is_empty() || name.contains(['/', '\\']) {
                return None;
            }
            let mut path = self.dir.join(name);
            if let Some(extension) = self.purpose.save_extension() {
                if !has_extension(&path, &[extension]) {
                    path = self.dir.join(format!("{name}.{extension}"));
                }
            }
            Some(path)
        } else {
            self.selected.clone()
        }
    }

    /// Validates and returns the choice; existing save targets are refused here too.
    pub fn confirm(&mut self) -> Option<Choice> {
        let path = self.target()?;
        if self.purpose == Purpose::SaveViews {
            if let Some(taken) = crate::render_capture::view_paths(&path)
                .into_iter()
                .find(|p| std::fs::symlink_metadata(p).is_ok())
            {
                self.error = Some(format!(
                    "{} already exists; choose another name prefix",
                    taken.display()
                ));
                return None;
            }
        } else if self.purpose.saving() && std::fs::symlink_metadata(&path).is_ok() {
            self.error = Some(format!(
                "{} already exists; choose a new name",
                path.display()
            ));
            return None;
        }
        if needs_units(self.purpose, &path) && self.units.is_none() {
            self.error = Some("Choose the file's units first".into());
            return None;
        }
        Some(Choice {
            purpose: self.purpose,
            path,
            units: self.units,
        })
    }

    /// Draws the browser window. Returns a choice when confirmed; `open` is
    /// cleared on cancel or confirmation.
    pub fn show(&mut self, ctx: &egui::Context, open: &mut bool) -> Option<Choice> {
        let mut choice = None;
        let mut close = false;
        let mut go = None;
        let mut confirm_now = false;
        egui::Window::new(self.purpose.title())
            .collapsible(false)
            .resizable(true)
            .default_size([560., 420.])
            .anchor(egui::Align2::CENTER_CENTER, [0., 0.])
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if ui.button("Up").clicked() {
                        go = self.dir.parent().map(Path::to_path_buf);
                    }
                    let edit = ui.add(
                        egui::TextEdit::singleline(&mut self.location)
                            .desired_width(ui.available_width() - 40.),
                    );
                    if ui.button("Go").clicked()
                        || (edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)))
                    {
                        go = Some(PathBuf::from(self.location.trim()));
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    if let Some(home) = home() {
                        for (label, path) in [
                            ("Home", home.clone()),
                            ("Desktop", home.join("Desktop")),
                            ("Documents", home.join("Documents")),
                            ("Downloads", home.join("Downloads")),
                        ] {
                            if path.is_dir() && ui.small_button(label).clicked() {
                                go = Some(path);
                            }
                        }
                    }
                });
                ui.separator();
                // Leave room for the name, units, error and button rows below the list.
                let footer_rows = 2
                    + usize::from(self.purpose.saving())
                    + usize::from(self.target().is_some_and(|p| needs_units(self.purpose, &p)))
                    + usize::from(self.error.is_some());
                let row = ui.spacing().interact_size.y + ui.spacing().item_spacing.y;
                let list_height =
                    (ui.available_height() - footer_rows as f32 * row - 24.).max(120.);
                egui::ScrollArea::vertical()
                    .max_height(list_height)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for entry in &self.entries {
                            let label = if entry.folder {
                                format!("📁 {}", entry.name)
                            } else {
                                entry.name.clone()
                            };
                            let response = ui.selectable_label(
                                self.selected.as_ref() == Some(&entry.path),
                                label,
                            );
                            if response.double_clicked() {
                                if entry.folder {
                                    go = Some(entry.path.clone());
                                } else if !self.purpose.saving() {
                                    self.selected = Some(entry.path.clone());
                                    confirm_now = true;
                                }
                            } else if response.clicked() {
                                if entry.folder {
                                    go = Some(entry.path.clone());
                                } else if self.purpose.saving() {
                                    self.file_name = entry.name.clone();
                                } else {
                                    self.selected = Some(entry.path.clone());
                                }
                            }
                        }
                        if self.entries.is_empty() {
                            ui.weak("No matching files here");
                        }
                        if self.truncated {
                            ui.weak(format!("Showing the first {MAX_ENTRIES} entries"));
                        }
                    });
                ui.separator();
                if self.purpose.saving() {
                    ui.horizontal(|ui| {
                        ui.label(match self.purpose {
                            Purpose::ExportCandidate => "New folder",
                            Purpose::SaveViews => "Name prefix",
                            _ => "File name",
                        });
                        ui.add(
                            egui::TextEdit::singleline(&mut self.file_name)
                                .desired_width(f32::INFINITY),
                        );
                    });
                }
                if self.target().is_some_and(|p| needs_units(self.purpose, &p)) {
                    egui::ComboBox::from_id_salt("file-dialog-units")
                        .selected_text(
                            self.units
                                .map_or("Choose input units", crate::app::unit_label),
                        )
                        .show_ui(ui, |ui| {
                            for unit in [
                                LengthUnit::Millimetres,
                                LengthUnit::Centimetres,
                                LengthUnit::Metres,
                                LengthUnit::Inches,
                            ] {
                                ui.selectable_value(
                                    &mut self.units,
                                    Some(unit),
                                    crate::app::unit_label(unit),
                                );
                            }
                        });
                }
                if let Some(error) = &self.error {
                    ui.colored_label(egui::Color32::from_rgb(255, 150, 135), error);
                }
                ui.horizontal(|ui| {
                    let label = if self.purpose.saving() {
                        "Save"
                    } else {
                        "Open"
                    };
                    if ui
                        .add_enabled(self.target().is_some(), egui::Button::new(label))
                        .clicked()
                    {
                        choice = self.confirm();
                    }
                    if ui.button("Cancel").clicked() {
                        close = true;
                    }
                });
            });
        if confirm_now {
            choice = self.confirm();
        }
        if let Some(dir) = go {
            self.navigate(&dir);
        }
        if close || choice.is_some() {
            *open = false;
        }
        choice
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn listing_filters_sorts_bounds_and_treats_projects_as_files() {
        let dir = tempfile::tempdir().expect("temporary directory");
        for name in ["b.STL", "a.obj", "notes.txt", ".hidden.stl", "scene.glb"] {
            std::fs::write(dir.path().join(name), b"x").expect("file");
        }
        std::fs::create_dir(dir.path().join("Zeta folder")).expect("folder");
        std::fs::create_dir(dir.path().join("saved.dpo")).expect("project");
        let (entries, truncated) = list(dir.path(), Purpose::OpenModel.extensions()).expect("list");
        let names: Vec<_> = entries
            .iter()
            .map(|e| (e.name.as_str(), e.folder))
            .collect();
        assert_eq!(
            names,
            [
                ("Zeta folder", true),
                ("a.obj", false),
                ("b.STL", false),
                ("saved.dpo", false)
            ]
        );
        assert!(!truncated);
        let (references, _) =
            list(dir.path(), Purpose::ImportReference.extensions()).expect("list");
        assert!(references.iter().any(|e| e.name == "scene.glb"));
        assert!(list(&dir.path().join("missing"), &["stl"]).is_err());
    }

    #[test]
    fn save_targets_gain_extensions_and_never_reuse_existing_paths() {
        let dir = tempfile::tempdir().expect("temporary directory");
        std::fs::write(dir.path().join("taken.png"), b"x").expect("file");
        let mut dialog = FileDialog::new(Purpose::RenderImage, dir.path(), None);
        assert!(dialog.target().is_none());
        dialog.file_name = "shelf render".into();
        assert_eq!(dialog.target(), Some(dir.path().join("shelf render.png")));
        dialog.file_name = "nested/name".into();
        assert!(dialog.target().is_none());
        dialog.file_name = "taken".into();
        assert!(dialog.confirm().is_none() && dialog.error.is_some());
        let mut project = FileDialog::new(Purpose::SaveProject, dir.path(), None);
        project.file_name = "rack".into();
        assert_eq!(
            project.confirm().expect("new").path,
            dir.path().join("rack.dpo")
        );
    }

    #[test]
    fn opening_stl_requires_units_and_navigation_reports_errors() {
        let dir = tempfile::tempdir().expect("temporary directory");
        std::fs::write(dir.path().join("part.stl"), b"x").expect("file");
        let mut dialog = FileDialog::new(Purpose::OpenModel, dir.path(), None);
        dialog.selected = Some(dir.path().join("part.stl"));
        assert!(dialog.confirm().is_none(), "units missing");
        dialog.units = Some(LengthUnit::Millimetres);
        let choice = dialog.confirm().expect("units chosen");
        assert_eq!(choice.units, Some(LengthUnit::Millimetres));
        let before = dialog.dir.clone();
        dialog.navigate(&dir.path().join("nope"));
        assert!(dialog.error.is_some());
        assert_eq!(
            dialog.dir, before,
            "failed navigation keeps the current folder"
        );
    }
}

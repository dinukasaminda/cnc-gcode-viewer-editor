//! Robot lab → Files: a `.dhx` project's Python files in the order they ran,
//! updating live, and each component's parts with the line defining them.
use super::RobotLab;
use dpo_io::dhx::spec::ComponentSpec;
use eframe::egui::{self, Color32, RichText};
use std::path::PathBuf;
use std::time::{Duration, SystemTime};

/// What a `.dhx` project's Files tab needs.
#[derive(Clone, Debug)]
pub(in crate::app) struct ProjectView {
    pub root: PathBuf,
    pub files: Vec<String>,
    pub components: Vec<ComponentSpec>,
    /// Python ran for this load (false: the cached build was current).
    pub rebuilt: bool,
}

fn age(root: &std::path::Path, rel: &str) -> Option<Duration> {
    let modified = std::fs::metadata(root.join(rel)).ok()?.modified().ok()?;
    SystemTime::now().duration_since(modified).ok()
}

/// The Files tab.
pub(super) fn files_tab(lab: &mut RobotLab, ui: &mut egui::Ui) {
    let Some(view) = lab.robot.as_ref().and_then(|r| r.project.clone()) else {
        ui.label("Open a .dhx project (Robot → Project → Open folder) to see its files here.");
        return;
    };
    ui.label(
        RichText::new(if view.rebuilt {
            "Python files in the order project.py ran them (built just now). Edits reload live."
        } else {
            "Python files in the order project.py ran them (cached build: unchanged since it \
             last ran). Edits reload live."
        })
        .small(),
    );
    let failed = lab
        .message
        .starts_with("Reload failed")
        .then(|| lab.message.clone());
    egui::ScrollArea::vertical()
        .id_salt("robot-files")
        .max_height(ui.available_height().max(240.))
        .show(ui, |ui| {
            for (order, rel) in view.files.iter().enumerate() {
                let recent = age(&view.root, rel).is_some_and(|a| a < Duration::from_secs(10));
                let broken = failed
                    .as_ref()
                    .is_some_and(|m| m.contains(&format!("{rel}:")));
                let (mark, color) = if broken {
                    ("✗", Color32::from_rgb(255, 140, 120))
                } else if recent {
                    ("●", Color32::from_rgb(130, 230, 160))
                } else {
                    (" ", ui.visuals().text_color())
                };
                ui.label(
                    RichText::new(format!("{mark} {:>2} {rel}", order + 1))
                        .monospace()
                        .small()
                        .color(color),
                );
            }
            ui.separator();
            ui.label(RichText::new("Components and parts").strong());
            for c in &view.components {
                let mass = c
                    .mass_kg
                    .map_or("computed mass".to_string(), |m| format!("{m} kg"));
                let foot = if c.foot { " · foot" } else { "" };
                ui.label(
                    RichText::new(format!("{} · {mass}{foot} · {}", c.name, c.r#where))
                        .monospace()
                        .small(),
                );
                for part in &c.parts {
                    ui.label(
                        RichText::new(format!(
                            "    part {} · {} · {}",
                            part.name, part.material, part.r#where
                        ))
                        .monospace()
                        .small(),
                    );
                }
            }
        });
    // Keep the "edited" highlights current while the tab is open.
    ui.ctx().request_repaint_after(Duration::from_secs(1));
}

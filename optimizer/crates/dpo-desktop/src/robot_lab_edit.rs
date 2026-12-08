//! Robot lab: edit link masses, feet, joint limits and servo ratings, and save
//! the robot to a new folder.
use super::{Job, Loaded, RobotLab};
use dpo_io::robot_parts::{edit_folder, export_parts_new};
use dpo_robot::edit::RobotEdits;
use dpo_robot::joints::{check_joints, snap_target, JointCheck};
use eframe::egui::{self, Color32, RichText};

#[derive(Default)]
pub(in crate::app) struct State {
    save_path: String,
    pub joint: usize,
    pub pivot: [f64; 3],
    axis: [f64; 3],
    pub loaded_joint: Option<usize>,
    checks: Vec<JointCheck>,
}

/// Applies pivot/axis `edits` keeping every part in place, and reloads.
fn apply_joint_edits(lab: &mut RobotLab, edits: &RobotEdits, done: &str) {
    let Some(robot) = &lab.robot else {
        return;
    };
    let label = robot.label.clone();
    let result = edit_folder(&robot.folder, edits)
        .map_err(|e| e.to_string())
        .and_then(|folder| Loaded::new(folder, label));
    match result {
        Ok(loaded) => {
            let mode = lab.mode;
            lab.set_robot(loaded);
            lab.mode = mode;
            lab.message = done.into();
            lab.edit.loaded_joint = None;
            lab.edit.checks.clear();
        }
        Err(e) => lab.message = e,
    }
}

/// Pivot and axis of one joint, checks and snapping to contact rings.
fn joint_tools(lab: &mut RobotLab, ui: &mut egui::Ui) {
    let Some(robot) = &lab.robot else {
        return;
    };
    let model = robot.folder.model.clone();
    let collider = robot.collider.clone();
    if model.joints.is_empty() {
        return;
    }
    ui.label(RichText::new("Joint pivots").strong());
    let state = &mut lab.edit;
    state.joint = state.joint.min(model.joints.len() - 1);
    egui::ComboBox::from_label("Joint ")
        .selected_text(&model.joints[state.joint].name)
        .show_ui(ui, |ui| {
            for (i, joint) in model.joints.iter().enumerate() {
                ui.selectable_value(&mut state.joint, i, &joint.name);
            }
        });
    if state.loaded_joint != Some(state.joint) {
        state.pivot = model.joints[state.joint].origin_mm;
        state.axis = model.joints[state.joint].axis;
        state.loaded_joint = Some(state.joint);
    }
    for (label, values, speed) in [
        ("pivot mm", &mut state.pivot, 0.1),
        ("axis", &mut state.axis, 0.01),
    ] {
        ui.horizontal(|ui| {
            for v in values.iter_mut() {
                ui.add(egui::DragValue::new(v).speed(speed).max_decimals(3));
            }
            ui.label(label);
        });
    }
    let name = model.joints[state.joint].name.clone();
    let (pivot, axis) = (state.pivot, state.axis);
    if ui
        .button("Apply pivot and axis")
        .on_hover_text("The part stays where it is; only the joint moves")
        .clicked()
    {
        let mut edits = RobotEdits::default();
        edits.joint_origins_mm.insert(name.clone(), pivot);
        edits.joint_axes.insert(name.clone(), axis);
        apply_joint_edits(lab, &edits, &format!("Moved the {name} pivot"));
        return;
    }
    ui.horizontal(|ui| {
        if ui
            .button("Check joints")
            .on_hover_text(
                "Sweep each joint across its limits: does its part stay seated, what does it hit?",
            )
            .clicked()
        {
            lab.edit.checks = check_joints(&model, collider.as_deref(), 25);
        }
        if ui
            .add_enabled(
                collider.is_some(),
                egui::Button::new("Snap pivots to contact rings"),
            )
            .on_hover_text(
                "Place every joint on the ring where its part touches the parent (needs meshes)",
            )
            .clicked()
        {
            if let Some(collider) = &collider {
                let mut edits = RobotEdits::default();
                for (j, joint) in model.joints.iter().enumerate() {
                    if let Some((pivot, axis)) = snap_target(&model, collider, j) {
                        edits.joint_origins_mm.insert(joint.name.clone(), pivot);
                        edits.joint_axes.insert(joint.name.clone(), axis);
                    }
                }
                let count = edits.joint_origins_mm.len();
                apply_joint_edits(
                    lab,
                    &edits,
                    &format!("Snapped {count} joints to contact rings"),
                );
            }
        }
    });
    for check in &lab.edit.checks {
        let (mark, color) = match (check.drift_mm, check.attached) {
            (Some(_), true) if check.collisions.is_empty() => {
                ("✓", Color32::from_rgb(120, 220, 150))
            }
            (None, _) => ("–", Color32::GRAY),
            _ => ("✗", Color32::from_rgb(255, 160, 120)),
        };
        let hits = if check.collisions.is_empty() {
            String::new()
        } else {
            let pairs: Vec<String> = check
                .collisions
                .iter()
                .map(|(a, b)| format!("{a}–{b}"))
                .collect();
            format!(" · hits {}", pairs.join(", "))
        };
        ui.label(
            RichText::new(format!("{mark} {}: {}{hits}", check.joint, check.note))
                .small()
                .color(color),
        );
    }
}

pub(super) fn edit_controls(lab: &mut RobotLab, ui: &mut egui::Ui) {
    let Some(robot) = &mut lab.robot else {
        return;
    };
    let model = &mut robot.folder.model;
    let mut changed = false;
    ui.label(
        RichText::new(
            "Enter weighed masses and your servos' ratings; simulations use them at once.",
        )
        .small(),
    );
    ui.label(RichText::new("Links").strong());
    egui::Grid::new("robot-edit-links")
        .striped(true)
        .show(ui, |ui| {
            for header in ["Link", "Mass g", "Foot"] {
                ui.label(RichText::new(header).small().strong());
            }
            ui.end_row();
            for link in &mut model.links {
                ui.label(RichText::new(&link.name).small());
                let mut grams = link.mass_kg * 1000.;
                if ui
                    .add(
                        egui::DragValue::new(&mut grams)
                            .range(1.0..=100_000.)
                            .speed(0.5),
                    )
                    .changed()
                {
                    link.mass_kg = grams / 1000.;
                    changed = true;
                }
                changed |= ui.checkbox(&mut link.foot, "").changed();
                ui.end_row();
            }
        });
    ui.label(RichText::new("Joints").strong());
    egui::Grid::new("robot-edit-joints")
        .striped(true)
        .show(ui, |ui| {
            for header in ["Joint", "Min °", "Max °", "N·m", "°/s"] {
                ui.label(RichText::new(header).small().strong());
            }
            ui.end_row();
            for joint in &mut model.joints {
                ui.label(RichText::new(&joint.name).small());
                let [mut lo, mut hi] = joint.limits_deg;
                changed |= ui
                    .add(egui::DragValue::new(&mut lo).range(-360.0..=hi).speed(1.))
                    .changed();
                changed |= ui
                    .add(egui::DragValue::new(&mut hi).range(lo..=360.).speed(1.))
                    .changed();
                joint.limits_deg = [lo, hi];
                changed |= ui
                    .add(
                        egui::DragValue::new(&mut joint.max_torque_nm)
                            .range(0.001..=100.)
                            .speed(0.005),
                    )
                    .changed();
                changed |= ui
                    .add(
                        egui::DragValue::new(&mut joint.max_speed_dps)
                            .range(1.0..=10_000.)
                            .speed(5.),
                    )
                    .changed();
                ui.end_row();
            }
        });
    if changed {
        if let Err(e) = model.validate() {
            lab.message = e.to_string();
        }
        lab.playback = None;
        lab.playing = false;
        lab.tools = super::tools::State::default();
        // Keep pose sliders within the edited limits.
        if let Some(robot) = &lab.robot {
            for (angle, joint) in lab.angles.iter_mut().zip(&robot.folder.model.joints) {
                *angle = angle.clamp(joint.limits_deg[0], joint.limits_deg[1]);
            }
        }
    }
    ui.separator();
    joint_tools(lab, ui);
    ui.separator();
    ui.add(egui::TextEdit::singleline(&mut lab.edit.save_path).hint_text("new robot folder"));
    let ready = !lab.edit.save_path.trim().is_empty();
    if ui
        .add_enabled(
            ready && !lab.busy(),
            egui::Button::new("Save robot as new folder"),
        )
        .clicked()
    {
        if let Some(robot) = &lab.robot {
            let folder = robot.folder.clone();
            let path = std::path::PathBuf::from(lab.edit.save_path.trim());
            lab.spawn("saving robot", move |_| {
                folder.model.validate().map_err(|e| e.to_string())?;
                let export = export_parts_new(&folder, &path).map_err(|e| e.to_string())?;
                Ok(Job::Done(format!(
                    "Saved {} with {} parts and robot.urdf",
                    path.display(),
                    export.parts.len()
                )))
            });
        }
    }
}

//! Robot lab: motor sizing, joint PID tuning and Blender part folders.
use super::{Job, Loaded, Playback, RobotLab};
use dpo_io::robot_parts::{export_parts_new, import_parts_new, load_robot, MassMode};
use dpo_robot::motor::{default_catalog, size_from_peaks, Sizing};
use dpo_robot::pid::{self, Gains, StepResponse};
use eframe::egui::{self, Color32, RichText, Stroke};

pub(in crate::app) struct State {
    safety: f64,
    sizing: Vec<Sizing>,
    sized_for: String,
    pid_joint: usize,
    pid_target: f64,
    pid: Option<(Gains, StepResponse, StepResponse)>,
    export_path: String,
    dhx_path: String,
    edited_path: String,
    import_path: String,
    use_density: bool,
    density: f64,
}

impl Default for State {
    fn default() -> Self {
        Self {
            safety: 2.,
            sizing: Vec::new(),
            sized_for: String::new(),
            pid_joint: 0,
            pid_target: 30.,
            pid: None,
            export_path: String::new(),
            dhx_path: String::new(),
            edited_path: String::new(),
            import_path: String::new(),
            use_density: false,
            density: 0.6,
        }
    }
}

pub(super) fn motor_controls(lab: &mut RobotLab, ui: &mut egui::Ui) {
    let Some(robot) = &lab.robot else {
        return;
    };
    let model = &robot.folder.model;
    ui.horizontal(|ui| {
        ui.add(
            egui::DragValue::new(&mut lab.tools.safety)
                .range(1.0..=6.)
                .speed(0.05),
        );
        ui.label("torque safety factor");
    });
    let peaks = match &lab.playback {
        Some(Playback::Gait(r)) => Some((&r.peak_torque_nm, &r.peak_speed_dps, "gait".to_string())),
        Some(Playback::Motion(r)) => Some((
            &r.peak_torque_nm,
            &r.peak_speed_dps,
            format!("motion {}", r.name),
        )),
        Some(Playback::Gravity(_)) | None => None,
    };
    match peaks {
        None => {
            ui.label("Simulate a gait or a motion first; sizing uses its peak loads.");
        }
        Some((torque, speed, source)) => {
            if ui.button(format!("Size servos for {source}")).clicked() {
                lab.tools.sizing =
                    size_from_peaks(model, torque, speed, lab.tools.safety, &default_catalog());
                lab.tools.sized_for = source;
            }
        }
    }
    if lab.tools.sizing.is_empty() {
        return;
    }
    ui.label(
        RichText::new(format!(
            "Sized for {} · speed margin 1.2×",
            lab.tools.sized_for
        ))
        .small(),
    );
    egui::Grid::new("robot-motor-grid")
        .striped(true)
        .show(ui, |ui| {
            for header in ["Joint", "N·m", "°/s", "Suggested"] {
                ui.label(RichText::new(header).small().strong());
            }
            ui.end_row();
            for s in &lab.tools.sizing {
                ui.label(RichText::new(&s.joint).small());
                ui.label(RichText::new(format!("{:.3}", s.required_torque_nm)).small());
                ui.label(RichText::new(format!("{:.0}", s.required_speed_dps)).small());
                let (text, color) = match &s.choice {
                    Some(name) => (name.as_str(), Color32::from_rgb(170, 220, 190)),
                    None => ("none in catalog", Color32::from_rgb(255, 160, 120)),
                };
                ui.label(RichText::new(text).small().color(color));
                ui.end_row();
            }
        });
    ui.label(
        RichText::new("Catalog values are typical datasheet figures; verify with the supplier.")
            .small()
            .weak(),
    );
}

pub(super) fn pid_controls(lab: &mut RobotLab, ui: &mut egui::Ui) {
    let Some(robot) = &lab.robot else {
        return;
    };
    let model = &robot.folder.model;
    if model.joints.is_empty() {
        ui.label("This robot has no joints.");
        return;
    }
    let tools = &mut lab.tools;
    tools.pid_joint = tools.pid_joint.min(model.joints.len() - 1);
    egui::ComboBox::from_label("Joint")
        .selected_text(&model.joints[tools.pid_joint].name)
        .show_ui(ui, |ui| {
            for (i, joint) in model.joints.iter().enumerate() {
                ui.selectable_value(&mut tools.pid_joint, i, &joint.name);
            }
        });
    ui.horizontal(|ui| {
        ui.add(
            egui::DragValue::new(&mut tools.pid_target)
                .range(-180.0..=180.)
                .suffix("°"),
        );
        ui.label("step target from 0°");
    });
    if ui.button("Tune PID").clicked() {
        let joint = tools.pid_joint;
        let rating = model.joints[joint].max_torque_nm;
        let result =
            pid::plant(model, joint, &vec![0.; model.joints.len()], 0.001).and_then(|plant| {
                let initial = Gains {
                    kp: 4. * rating,
                    ki: 2. * rating,
                    kd: 0.2 * rating,
                };
                let before = pid::step(&plant, &initial, 0., tools.pid_target, 1.5)?;
                let (tuned, after) =
                    pid::autotune(&plant, &initial, 0., tools.pid_target, 1.5, 5., 60)?;
                Ok((tuned, before, after))
            });
        match result {
            Ok(result) => tools.pid = Some(result),
            Err(e) => lab.message = e.to_string(),
        }
    }
    let Some((gains, before, after)) = &lab.tools.pid else {
        return;
    };
    ui.label(
        RichText::new(format!(
            "Tuned kp {:.3} · ki {:.3} · kd {:.4} (N·m/rad)",
            gains.kp, gains.ki, gains.kd
        ))
        .small(),
    );
    for (name, r) in [("Start", before), ("Tuned", after)] {
        ui.label(
            RichText::new(format!(
                "{name}: overshoot {:.1}% · settle {} · error {:.2}° · ITAE {:.4}",
                r.overshoot_pct,
                r.settle_s.map_or("—".into(), |s| format!("{s:.2} s")),
                r.steady_error_deg,
                r.itae
            ))
            .small(),
        );
    }
    plot(ui, before, after);
    ui.label(RichText::new("Simulated single joint with gravity and damping; hobby servos run their own controller.").small().weak());
}

fn plot(ui: &mut egui::Ui, before: &StepResponse, after: &StepResponse) {
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 120.), egui::Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 3., Color32::from_rgb(20, 26, 34));
    let all = before.angle_deg.iter().chain(&after.angle_deg);
    let (lo, hi) = all.fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| {
        (a.min(*v), b.max(*v))
    });
    let span = (hi - lo).max(1.);
    for (r, color) in [
        (before, Color32::from_rgb(150, 150, 160)),
        (after, Color32::from_rgb(90, 210, 200)),
    ] {
        let end = r.time_s.last().copied().unwrap_or(1.).max(1e-6);
        let points: Vec<egui::Pos2> = r
            .time_s
            .iter()
            .zip(&r.angle_deg)
            .map(|(t, a)| {
                egui::pos2(
                    rect.left() + (t / end) as f32 * rect.width(),
                    rect.bottom() - ((a - lo) / span) as f32 * (rect.height() - 8.) - 4.,
                )
            })
            .collect();
        painter.add(egui::Shape::line(points, Stroke::new(1.5, color)));
    }
}

pub(super) fn parts_controls(lab: &mut RobotLab, ui: &mut egui::Ui) {
    ui.label(
        RichText::new(
            "Export writes robot.json, one OBJ per link and Blender scripts to a new folder. \
         In Blender run blender_import.py, edit, run blender_export.py, then import here.",
        )
        .small(),
    );
    ui.add(egui::TextEdit::singleline(&mut lab.tools.export_path).hint_text("new parts folder"));
    let Some(robot) = &lab.robot else {
        return;
    };
    if ui
        .add_enabled(
            !lab.busy() && !lab.tools.export_path.trim().is_empty(),
            egui::Button::new("Export parts"),
        )
        .clicked()
    {
        let folder = robot.folder.clone();
        let path = std::path::PathBuf::from(lab.tools.export_path.trim());
        lab.spawn("exporting parts", move |_| {
            let export = export_parts_new(&folder, &path).map_err(|e| e.to_string())?;
            Ok(Job::Done(format!(
                "Exported {} parts to {}",
                export.parts.len(),
                path.display()
            )))
        });
    }
    ui.separator();
    ui.label(
        RichText::new(
            "A .dhx project is the robot as editable JSON files (one per component, joint, \
             material, motion and PID) with schemas and a guide in docs/index.html. Edit, \
             then Open folder / Reload.",
        )
        .small(),
    );
    ui.add(
        egui::TextEdit::singleline(&mut lab.tools.dhx_path).hint_text("new .dhx project folder"),
    );
    if ui
        .add_enabled(
            !lab.busy() && !lab.tools.dhx_path.trim().is_empty(),
            egui::Button::new("Export .dhx project"),
        )
        .clicked()
    {
        if let Some(robot) = &lab.robot {
            let folder = robot.folder.clone();
            let path = std::path::PathBuf::from(lab.tools.dhx_path.trim());
            lab.spawn("exporting project", move |_| {
                let name = folder.model.name.clone();
                let files =
                    dpo_io::dhx::export_new(&folder, &path, &name).map_err(|e| e.to_string())?;
                Ok(Job::Done(format!(
                    "Wrote {files} files to {}",
                    path.display()
                )))
            });
        }
    }
    ui.separator();
    ui.add(egui::TextEdit::singleline(&mut lab.tools.edited_path).hint_text("edited parts folder"));
    ui.add(
        egui::TextEdit::singleline(&mut lab.tools.import_path)
            .hint_text("new folder for the updated robot"),
    );
    ui.horizontal(|ui| {
        ui.checkbox(&mut lab.tools.use_density, "Mass from volume");
        ui.add_enabled(
            lab.tools.use_density,
            egui::DragValue::new(&mut lab.tools.density)
                .range(0.05..=25.)
                .speed(0.01)
                .suffix(" g/cm³"),
        )
        .on_hover_text("Effective density: material density × fill fraction of the printed part");
    });
    let ready =
        !lab.tools.edited_path.trim().is_empty() && !lab.tools.import_path.trim().is_empty();
    if ui
        .add_enabled(
            !lab.busy() && ready,
            egui::Button::new("Import edited parts"),
        )
        .clicked()
    {
        let edited = std::path::PathBuf::from(lab.tools.edited_path.trim());
        let out = std::path::PathBuf::from(lab.tools.import_path.trim());
        let mass = if lab.tools.use_density {
            MassMode::Density {
                g_per_cm3: lab.tools.density,
            }
        } else {
            MassMode::Keep
        };
        lab.spawn("importing parts", move |_| {
            let result = import_parts_new(&edited, &out, mass).map_err(|e| e.to_string())?;
            let folder = load_robot(&out).map_err(|e| e.to_string())?;
            let label = format!("{} ({} changed parts)", out.display(), result.changed.len());
            Ok(Job::Loaded(Box::new(Loaded::new(folder, label)?)))
        });
    }
}

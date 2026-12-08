//! Robot lab: gait and keyframe motion controls, results and playback.
use super::{Job, Playback, RobotLab};
use dpo_robot::gait::{legs, simulate_with, GaitKind};
use dpo_robot::motion::{presets, simulate_motion_with, Keyframe, Motion};
use dpo_robot::motion_fit::fit_motion;
use dpo_robot::optimize;
use eframe::egui::{self, Color32, RichText};
use std::sync::atomic::Ordering;

fn number(
    ui: &mut egui::Ui,
    label: &str,
    value: &mut f64,
    range: std::ops::RangeInclusive<f64>,
    speed: f64,
) {
    ui.horizontal(|ui| {
        ui.add(egui::DragValue::new(value).range(range).speed(speed));
        ui.label(label);
    });
}

pub(super) fn gait_controls(lab: &mut RobotLab, ui: &mut egui::Ui) {
    let Some(robot) = &lab.robot else {
        return;
    };
    let model = robot.folder.model.clone();
    let collider = robot.collider.clone();
    if let Err(e) = legs(&model) {
        ui.label(format!(
            "Gaits need four two-joint legs: {e}. Use Motion instead."
        ));
        return;
    }
    let g = &mut lab.gait;
    egui::ComboBox::from_label("Gait")
        .selected_text(match g.kind {
            GaitKind::Crawl => "Crawl (one foot at a time)",
            GaitKind::Trot => "Trot (diagonal pairs)",
        })
        .show_ui(ui, |ui| {
            ui.selectable_value(&mut g.kind, GaitKind::Crawl, "Crawl (one foot at a time)");
            ui.selectable_value(&mut g.kind, GaitKind::Trot, "Trot (diagonal pairs)");
        });
    number(ui, "period s", &mut g.period_s, 0.2..=10., 0.02);
    number(ui, "step length mm", &mut g.step_length_mm, 0.0..=150., 0.5);
    number(ui, "step height mm", &mut g.step_height_mm, 0.0..=60., 0.5);
    number(ui, "stance knee °", &mut g.stance_knee_deg, 0.0..=90., 0.5);
    number(ui, "duty", &mut g.duty, 0.3..=0.98, 0.005);
    number(ui, "sway mm", &mut g.sway_mm, 0.0..=60., 0.5);
    number(ui, "sway phase °", &mut g.sway_phase_deg, 0.0..=360., 1.);
    if ui.button("Simulate gait").clicked() {
        match simulate_with(&model, &lab.gait, &lab.constraints, 96, collider.as_deref()) {
            Ok(report) => {
                lab.message = format!("Gait simulated: {:.1} mm/s", report.speed_mm_s);
                lab.start_playback(Playback::Gait(Box::new(report)));
            }
            Err(e) => lab.message = e.to_string(),
        }
    }
    ui.horizontal(|ui| {
        ui.add(egui::DragValue::new(&mut lab.budget).range(10..=1500));
        ui.label("evaluations");
        ui.add(egui::DragValue::new(&mut lab.seed));
        ui.label("seed");
    });
    if ui
        .add_enabled(!lab.busy(), egui::Button::new("Optimize gait"))
        .on_hover_text(
            "Fastest gait meeting stability, torque, speed, clearance and collision limits",
        )
        .clicked()
    {
        let (start, constraints) = (lab.gait, lab.constraints);
        let (budget, seed) = (lab.budget, lab.seed);
        lab.spawn("optimizing gait", move |cancel| {
            let bounds = optimize::Bounds::for_kind(start.kind);
            let search = optimize::Search {
                bounds: &bounds,
                constraints: &constraints,
                budget,
                seed,
                collider: collider.as_deref(),
            };
            optimize::optimize_with(&model, &start, &search, |_, _| {
                !cancel.load(Ordering::Relaxed)
            })
            .map(|r| Job::Optimized(Box::new(r)))
            .map_err(|e| e.to_string())
        });
    }
    if let Some(Playback::Gait(report)) = &lab.playback {
        report_lines(
            ui,
            report.feasible(),
            &report.violations,
            &[
                format!(
                    "Speed {:.1} mm/s · stride {:.1} mm",
                    report.speed_mm_s, report.stride_mm
                ),
                format!("Least stability margin {:.1} mm", report.min_margin_mm),
                format!("Swing clearance {:.1} mm", report.min_clearance_mm),
            ],
        );
    }
}

/// A motion built in the lab from posed keyframes, or the last fitted one.
pub(in crate::app) struct Draft {
    pub custom: Motion,
    pub key_time: f64,
    pub save_path: String,
}

impl Default for Draft {
    fn default() -> Self {
        Self {
            custom: Motion {
                name: "custom".into(),
                keyframes: Vec::new(),
            },
            key_time: 0.,
            save_path: String::new(),
        }
    }
}

pub(super) fn motion_controls(lab: &mut RobotLab, ui: &mut egui::Ui) {
    let Some(robot) = &lab.robot else {
        return;
    };
    let model = robot.folder.model.clone();
    let collider = robot.collider.clone();
    // Project motions first, then presets they do not replace.
    let mut motions: Vec<Motion> = robot.motions.clone();
    let names: Vec<String> = motions.iter().map(|m| m.name.clone()).collect();
    motions.extend(
        presets(&model)
            .into_iter()
            .filter(|m| !names.contains(&m.name)),
    );
    let custom = motions.len();
    motions.push(lab.draft.custom.clone());
    lab.preset = lab.preset.min(custom);
    let title = |m: &Motion, i: usize| {
        if i == custom {
            format!("{} ({} keyframes)", m.name, m.keyframes.len())
        } else {
            m.name.clone()
        }
    };
    egui::ComboBox::from_label("Motion")
        .selected_text(title(&motions[lab.preset], lab.preset))
        .show_ui(ui, |ui| {
            for (i, m) in motions.iter().enumerate() {
                ui.selectable_value(&mut lab.preset, i, title(m, i));
            }
        });
    if lab.preset == custom {
        keyframe_editor(lab, ui, &model);
    }
    let chosen = if lab.preset == custom {
        lab.draft.custom.clone()
    } else {
        motions[lab.preset].clone()
    };
    ui.horizontal(|ui| {
        if ui.button("Simulate motion").clicked() {
            match simulate_motion_with(&model, &chosen, &lab.constraints, 240, collider.as_deref())
            {
                Ok(report) => {
                    lab.message = format!("Motion {} simulated", report.name);
                    lab.start_playback(Playback::Motion(Box::new(report)));
                }
                Err(e) => lab.message = e.to_string(),
            }
        }
        if ui
            .button("Fit motion")
            .on_hover_text(
                "Largest safe fraction of the angles, then slower timing if a servo is too fast",
            )
            .clicked()
        {
            match fit_motion(
                &model,
                &chosen,
                &lab.constraints,
                160,
                collider.as_deref(),
                1.2,
                1.,
            ) {
                Ok(fit) => {
                    lab.message = format!(
                        "Kept {:.0}% of the angles{} · time ×{:.2}{}",
                        fit.amplitude * 100.,
                        fit.amplitude_limit
                            .map_or(String::new(), |l| format!(" (limit: {l})")),
                        fit.time_scale,
                        fit.timing_limit
                            .map_or(String::new(), |l| format!(" (limit: {l})")),
                    );
                    lab.draft.custom = fit.motion;
                    lab.preset = custom;
                    lab.start_playback(Playback::Motion(Box::new(fit.report)));
                }
                Err(e) => lab.message = e.to_string(),
            }
        }
    });
    if let Some(Playback::Motion(report)) = &lab.playback {
        report_lines(
            ui,
            report.feasible(),
            &report.violations,
            &[
                format!("Least stability margin {:.1} mm", report.min_margin_mm),
                format!(
                    "Rocks up to {:.1}°{}",
                    report.max_tilt_deg,
                    if report.fell { " · falls over" } else { "" }
                ),
                format!(
                    "Collisions checked with {}",
                    report.collision_geometry.label()
                ),
            ],
        );
    }
}

/// Keyframes from the Pose tab's sliders; save as JSON.
fn keyframe_editor(lab: &mut RobotLab, ui: &mut egui::Ui, model: &dpo_robot::model::RobotModel) {
    let draft = &mut lab.draft;
    ui.label(RichText::new("Set joints in Pose, then add them here as a keyframe.").small());
    ui.horizontal(|ui| {
        ui.add(
            egui::DragValue::new(&mut draft.key_time)
                .range(0.0..=600.)
                .speed(0.05)
                .suffix(" s"),
        );
        if ui.button("Add pose as keyframe").clicked() {
            let last = draft.custom.keyframes.last().map(|k| k.time_s);
            if last.is_some_and(|t| draft.key_time <= t) {
                lab.message = "Keyframe times must increase".into();
            } else {
                draft.custom.keyframes.push(Keyframe {
                    time_s: draft.key_time,
                    angles_deg: model
                        .joints
                        .iter()
                        .zip(&lab.angles)
                        .map(|(j, a)| (j.name.clone(), *a))
                        .collect(),
                });
                draft.key_time += 0.5;
            }
        }
    });
    let mut remove = None;
    for (i, k) in draft.custom.keyframes.iter().enumerate() {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!("{:.2} s · {} joints", k.time_s, k.angles_deg.len())).small(),
            );
            if ui.small_button("Remove").clicked() {
                remove = Some(i);
            }
        });
    }
    if let Some(i) = remove {
        draft.custom.keyframes.remove(i);
    }
    ui.horizontal(|ui| {
        ui.add(
            egui::TextEdit::singleline(&mut draft.save_path)
                .hint_text("new motion .json")
                .desired_width(150.),
        );
        let ready = !draft.custom.keyframes.is_empty() && !draft.save_path.trim().is_empty();
        if ui
            .add_enabled(ready, egui::Button::new("Save motion"))
            .clicked()
        {
            lab.message = match save_motion(&draft.custom, draft.save_path.trim()) {
                Ok(()) => format!("Saved {}", draft.save_path.trim()),
                Err(e) => e,
            };
        }
    });
}

fn save_motion(motion: &Motion, path: &str) -> Result<(), String> {
    use std::io::Write;
    let text = serde_json::to_string_pretty(motion).map_err(|e| e.to_string())?;
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|e| format!("{path}: {e} (choose a new file)"))?;
    file.write_all(text.as_bytes()).map_err(|e| e.to_string())
}

fn report_lines(ui: &mut egui::Ui, feasible: bool, violations: &[String], lines: &[String]) {
    if feasible {
        ui.colored_label(Color32::from_rgb(120, 220, 150), "Feasible (quasi-static)");
    } else {
        ui.colored_label(Color32::from_rgb(255, 160, 120), "Not feasible");
    }
    for line in lines {
        ui.label(RichText::new(line).small());
    }
    for violation in violations {
        ui.label(
            RichText::new(format!("• {violation}"))
                .small()
                .color(Color32::from_rgb(255, 175, 140)),
        );
    }
}

pub(super) fn playback_controls(lab: &mut RobotLab, ui: &mut egui::Ui) {
    if lab.playback.is_none() {
        return;
    }
    ui.separator();
    let duration = lab.duration().max(1e-6);
    ui.horizontal(|ui| {
        if ui
            .button(if lab.playing { "Pause" } else { "Play" })
            .clicked()
        {
            lab.playing = !lab.playing;
        }
        if ui
            .add(egui::Slider::new(&mut lab.time_s, 0.0..=duration).suffix(" s"))
            .dragged()
        {
            lab.playing = false;
        }
    });
}

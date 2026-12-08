//! The project's playground (`dx.World`) in the Robot lab: drawn around the
//! robot, which stands at the spawn point on the ground under its feet.
//!
//! Poses, gaits and motions are simulated on level ground and placed in the
//! world (see `dpo_robot::world`). **Gravity** lifts the robot and drops it, or
//! plays the current gait or motion with gravity, as one rigid body on the
//! world's surfaces (see `dpo_robot::gravity`).
use super::{Job, Loaded, Playback, RobotLab};
use crate::robot_view::WorldTriangle;
use dpo_mesh::Mesh;
use dpo_robot::kinematics::{Frame, V3};
use dpo_robot::model::RobotModel;
use dpo_robot::world::{Placement, World};
use eframe::egui::{self, Color32};
use std::cell::Cell;
use std::sync::Arc;

/// World triangles longer than this are split, so depth sorting stays right
/// around the robot.
const MAX_EDGE_MM: f64 = 40.;
/// Most world triangles drawn.
const MAX_DRAWN: usize = 300_000;
/// Mesh points per link tested against the world.
const POINTS_PER_LINK: usize = 400;

/// A world ready to draw and query.
pub(in crate::app) struct WorldView {
    pub world: World,
    pub triangles: Vec<WorldTriangle>,
    /// Each link's mesh points (link frame), thinned, for pass-through checks.
    pub link_points: Vec<Vec<V3>>,
}

/// Prepares `world` for the robot whose link meshes are `meshes`.
pub(super) fn view(world: Option<World>, meshes: &[Mesh]) -> Option<Arc<WorldView>> {
    let world = world?;
    let mut triangles = Vec::new();
    for item in &world.items {
        let mut stack: Vec<[V3; 3]> = item
            .triangles
            .iter()
            .map(|t| t.map(|v| item.vertices_mm[v]))
            .collect();
        while let Some(t) = stack.pop() {
            let edge = |i: usize| distance(t[i], t[(i + 1) % 3]);
            let longest = (0..3)
                .max_by(|&a, &b| edge(a).total_cmp(&edge(b)))
                .unwrap_or(0);
            if edge(longest) <= MAX_EDGE_MM || triangles.len() + stack.len() >= MAX_DRAWN {
                triangles.push(WorldTriangle {
                    points: t,
                    color: item.color_rgb,
                });
                continue;
            }
            let (a, b, c) = (t[longest], t[(longest + 1) % 3], t[(longest + 2) % 3]);
            let mid = std::array::from_fn(|k| (a[k] + b[k]) / 2.);
            stack.push([a, mid, c]);
            stack.push([mid, b, c]);
        }
    }
    Some(Arc::new(WorldView {
        world,
        triangles,
        link_points: thinned(meshes),
    }))
}

/// Each link's mesh points, thinned evenly to at most `POINTS_PER_LINK`.
fn thinned(meshes: &[Mesh]) -> Vec<Vec<V3>> {
    meshes
        .iter()
        .map(|m| {
            let step = m.vertices_mm.len().div_ceil(POINTS_PER_LINK).max(1);
            m.vertices_mm.iter().step_by(step).copied().collect()
        })
        .collect()
}

fn distance(a: V3, b: V3) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

/// Whether the world is shown, the ground level playback last reached, and
/// how high to lift the robot for a drop.
pub(in crate::app) struct State {
    pub show: bool,
    pub lift_mm: f64,
    pub friction: f64,
    ground: Cell<f64>,
    time: Cell<f64>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            show: true,
            lift_mm: 0.,
            friction: 0.6,
            ground: Cell::new(0.),
            time: Cell::new(0.),
        }
    }
}

/// The root frame and placement shown: a gravity result as simulated, else
/// the pose placed in the world (when shown) and lifted for a drop.
pub(super) fn shown(
    lab: &RobotLab,
    robot: &Loaded,
    model: &RobotModel,
    base: Frame,
    angles: &[f64],
) -> (Frame, Option<Placement>) {
    let view = robot.world.as_ref().filter(|_| lab.world.show);
    if matches!(lab.playback, Some(Playback::Gravity(_))) {
        let placed = view.map(|v| Placement {
            base,
            ground_mm: v
                .world
                .ground_at(base.origin[0], base.origin[1], base.origin[2])
                .unwrap_or(0.),
            uneven: false,
            unsupported: false,
            hits: v.world.hits(model, base, angles, &v.link_points),
        });
        return (base, placed);
    }
    let placed = place(lab, robot, model, base, angles);
    let mut base = placed.as_ref().map_or(base, |p| p.base);
    if lab.playback.is_none() {
        base.origin[2] += lab.world.lift_mm;
    }
    (base, placed)
}

/// Where the shown pose stands in the world, when one is shown.
fn place(
    lab: &RobotLab,
    robot: &Loaded,
    model: &RobotModel,
    base: Frame,
    angles: &[f64],
) -> Option<Placement> {
    let view = robot.world.as_ref().filter(|_| lab.world.show)?;
    // Playback climbs from the level it reached; a pose, or playback that
    // starts over, begins at the spawn point's level.
    let from = if lab.playback.is_some() && lab.time_s >= lab.world.time.get() {
        lab.world.ground.get()
    } else {
        0.
    };
    let placed = view.world.place(
        model,
        base,
        angles,
        from,
        lab.constraints.contact_tolerance_mm,
        &view.link_points,
    );
    lab.world.ground.set(placed.ground_mm);
    lab.world.time.set(lab.time_s);
    Some(placed)
}

/// The **World** switch, for projects that build one.
pub(super) fn controls(ui: &mut egui::Ui, lab: &mut RobotLab) {
    if let Some(view) = lab.robot.as_ref().and_then(|r| r.world.as_ref()) {
        let name = view.world.name.clone();
        ui.checkbox(&mut lab.world.show, "World")
            .on_hover_text(format!(
                "Show the project's world ({name}) and stand the robot in it at its spawn point"
            ));
    }
}

/// The **Gravity** row: lift height, **Drop**, and **Play with gravity**.
pub(super) fn gravity_controls(ui: &mut egui::Ui, lab: &mut RobotLab) {
    if lab.robot.is_none() {
        return;
    }
    ui.horizontal(|ui| {
        ui.label("Gravity");
        ui.add(
            egui::Slider::new(&mut lab.world.lift_mm, 0.0..=400.)
                .suffix(" mm")
                .text("lift"),
        )
        .on_hover_text("Lift the robot above the ground before a drop");
        ui.add(egui::DragValue::new(&mut lab.world.friction).range(0.0..=3.).speed(0.02).prefix("μ "))
            .on_hover_text("Friction coefficient between the robot and the ground");
        let idle = !lab.busy();
        if ui
            .add_enabled(idle, egui::Button::new("Drop"))
            .on_hover_text("Release the robot from the lift height in its current pose and simulate 3 s of gravity")
            .clicked()
        {
            run(lab, false);
        }
        let moving = matches!(lab.playback, Some(Playback::Gait(_) | Playback::Motion(_)));
        if ui
            .add_enabled(idle && moving, egui::Button::new("Play with gravity"))
            .on_hover_text("Play the current gait or motion with gravity: the feet push on the ground")
            .clicked()
        {
            run(lab, true);
        }
    });
}

/// Starts a gravity simulation of the current pose, or of the current gait
/// or motion when `sequence`, from the lift height.
fn run(lab: &mut RobotLab, sequence: bool) {
    let Some(robot) = &lab.robot else {
        return;
    };
    let model = robot.folder.model.clone();
    let (schedule, period, seconds) = match (&lab.playback, sequence) {
        (Some(Playback::Gait(r)), true) => (
            r.samples
                .iter()
                .map(|s| (s.time_s, s.angles_deg.clone()))
                .collect(),
            r.params.period_s,
            (4. * r.params.period_s).clamp(3., 12.),
        ),
        (Some(Playback::Motion(r)), true) => {
            let end = r.samples.last().map_or(0., |s| s.time_s);
            (
                r.samples
                    .iter()
                    .map(|s| (s.time_s, s.angles_deg.clone()))
                    .collect(),
                0.,
                (end + 1.5).clamp(3., 20.),
            )
        }
        _ => (vec![(0., lab.angles.clone())], 0., 3.),
    };
    let Some((_, first)) = schedule.first() else {
        return;
    };
    // Start from the first pose resting where it would stand, lifted.
    let rest = dpo_robot::settle::settle(&model, first, lab.constraints.contact_tolerance_mm);
    let view = robot.world.clone().filter(|_| lab.world.show);
    let mut start = match &view {
        Some(v) => v.world.place(&model, rest.base, first, 0., 1., &[]).base,
        None => rest.base,
    };
    start.origin[2] += lab.world.lift_mm;
    let points = view
        .as_ref()
        .map_or_else(|| thinned(&robot.meshes), |v| v.link_points.clone());
    let params = dpo_robot::gravity::Params {
        duration_s: seconds,
        friction: lab.world.friction,
        touch_mm: lab.constraints.contact_tolerance_mm,
    };
    lab.playback = None;
    lab.spawn("simulating gravity", move |cancel| {
        let world = view.as_ref().map(|v| &v.world);
        let schedule = dpo_robot::gravity::Schedule {
            poses: schedule,
            period_s: period,
        };
        dpo_robot::gravity::simulate(&model, world, start, &schedule, &points, &params, cancel)
            .map(|r| Job::Gravity(Box::new(r)))
            .map_err(|e| e.to_string())
    });
}

/// One line about the ground under the robot, what it passes into, and how a
/// gravity simulation ended.
pub(super) fn status(
    painter: &egui::Painter,
    rect: egui::Rect,
    lab: &RobotLab,
    placed: Option<&Placement>,
) {
    let mut parts = Vec::new();
    let mut warn = false;
    if let Some(Playback::Gravity(r)) = &lab.playback {
        parts.push(match r.landed_s {
            Some(t) => format!(
                "Gravity · landed at {t:.2} s at {:.2} m/s · peak load {:.0}× weight",
                r.impact_speed_mm_s / 1000.,
                r.peak_load_x_weight
            ),
            None => "Gravity · never touched the ground".into(),
        });
        let end = if r.lost {
            "fell off the world".to_string()
        } else if r.fell {
            format!("tipped over ({:.0}°)", r.final_tilt_deg)
        } else if r.at_rest {
            format!("came to rest upright ({:.0}°)", r.final_tilt_deg)
        } else {
            "still moving at the end".into()
        };
        warn |= r.fell;
        parts.push(end);
    }
    if let (Some(placed), Some(name)) = (
        placed,
        lab.robot
            .as_ref()
            .and_then(|r| r.world.as_ref())
            .map(|w| w.world.name.clone()),
    ) {
        parts.push(format!("{name} · ground {:.0} mm", placed.ground_mm));
        if placed.unsupported {
            parts.push("a foot has no ground under it (pit or edge)".into());
            warn = true;
        } else if placed.uneven {
            parts.push("feet on uneven ground (shown on the highest)".into());
            warn = true;
        }
        if !placed.hits.is_empty() {
            parts.push(format!("passes into {}", placed.hits.join(", ")));
            warn = true;
        }
    }
    if parts.is_empty() {
        return;
    }
    parts.push(if matches!(lab.playback, Some(Playback::Gravity(_))) {
        "simplified rigid-body simulation, joints held rigid".into()
    } else {
        "placement only: motions are simulated on level ground".into()
    });
    painter.text(
        rect.left_bottom() + egui::vec2(8., -8.),
        egui::Align2::LEFT_BOTTOM,
        parts.join(" · "),
        egui::FontId::proportional(13.),
        if warn {
            Color32::from_rgb(255, 170, 110)
        } else {
            Color32::from_rgb(170, 200, 220)
        },
    );
}

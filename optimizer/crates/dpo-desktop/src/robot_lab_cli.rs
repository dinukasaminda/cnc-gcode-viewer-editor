//! Robot lab start-up options: `--robot`, `--robot-play`, `--robot-pose` and
//! `--robot-view`.
use super::{Mode, Playback};
use crate::app::Viewer;
use dpo_robot::gait::simulate_with;
use dpo_robot::motion::{presets, simulate_motion_with};

impl Viewer {
    /// Opens the lab from the command line on `default` (the default project)
    /// or a robot folder / `.dhx` project, optionally playing `gait` or a
    /// motion. Failures are reported like other load errors.
    pub fn open_robot_lab_with(&mut self, robot: &str, play: Option<&str>) {
        let lab = &mut self.robot_lab;
        lab.open = true;
        let path = if robot == "default" {
            match super::ensure_default_project() {
                Ok(path) => path,
                Err(e) => {
                    self.error = Some(format!("Robot lab: {e}"));
                    return;
                }
            }
        } else {
            std::path::PathBuf::from(robot)
        };
        if let Err(e) = lab.open_project(&path) {
            self.error = Some(format!("Robot lab: {e}"));
            return;
        }
        let model = lab.robot.as_ref().map(|r| r.folder.model.clone());
        let (Some(play), Some(model)) = (play, model) else {
            return;
        };
        let playback = if play == "gait" {
            lab.mode = Mode::Gait;
            let collider = lab.robot.as_ref().and_then(|r| r.collider.clone());
            simulate_with(&model, &lab.gait, &lab.constraints, 96, collider.as_deref())
                .map(|r| Playback::Gait(Box::new(r)))
        } else {
            lab.mode = Mode::Motion;
            // Project motions first, then presets they do not replace.
            let mut motions = lab
                .robot
                .as_ref()
                .map(|r| r.motions.clone())
                .unwrap_or_default();
            let names: Vec<String> = motions.iter().map(|m| m.name.clone()).collect();
            motions.extend(
                presets(&model)
                    .into_iter()
                    .filter(|m| !names.contains(&m.name)),
            );
            match motions.iter().position(|m| m.name == play) {
                Some(i) => {
                    lab.preset = i;
                    let collider = lab.robot.as_ref().and_then(|r| r.collider.clone());
                    simulate_motion_with(
                        &model,
                        &motions[i],
                        &lab.constraints,
                        240,
                        collider.as_deref(),
                    )
                    .map(|r| Playback::Motion(Box::new(r)))
                }
                None => Err(dpo_robot::Error::Invalid(format!(
                    "no motion preset {play}"
                ))),
            }
        };
        match playback {
            Ok(playback) => {
                lab.start_playback(playback);
                // A still capture shows a repeatable moment mid-motion.
                if self.screenshot.is_some() {
                    self.robot_lab.playing = false;
                    self.robot_lab.time_s = self.robot_lab.duration() * 0.4;
                }
            }
            Err(e) => self.error = Some(format!("Robot lab: {e}")),
        }
    }

    /// Sets the robot camera from "yaw,pitch,zoom".
    pub fn set_robot_view(&mut self, spec: &str) {
        let values: Vec<f32> = spec
            .split(',')
            .filter_map(|v| v.trim().parse().ok())
            .collect();
        let [yaw, pitch, zoom] = values.as_slice() else {
            self.error = Some(format!(
                "Robot lab: view must be yaw,pitch,zoom, not {spec}"
            ));
            return;
        };
        let camera = &mut self.robot_lab.camera;
        camera.yaw_deg = *yaw;
        camera.pitch_deg = pitch.clamp(-10., 89.);
        camera.zoom = zoom.clamp(0.2, 8.);
    }

    /// Sets joint angles from `name=degrees` pairs separated by commas.
    pub fn set_robot_pose(&mut self, pose: &str) {
        let lab = &mut self.robot_lab;
        let Some(robot) = &lab.robot else {
            return;
        };
        for item in pose.split(',').filter(|s| !s.trim().is_empty()) {
            let parsed = item.split_once('=').and_then(|(name, value)| {
                let j = robot
                    .folder
                    .model
                    .joints
                    .iter()
                    .position(|j| j.name == name.trim())?;
                Some((j, value.trim().parse::<f64>().ok()?))
            });
            match parsed {
                Some((j, angle)) => {
                    let [lo, hi] = robot.folder.model.joints[j].limits_deg;
                    lab.angles[j] = angle.clamp(lo, hi);
                }
                None => {
                    self.error = Some(format!("Robot lab: cannot read pose item {item}"));
                    return;
                }
            }
        }
        lab.playback = None;
        lab.mode = Mode::Pose;
    }
}

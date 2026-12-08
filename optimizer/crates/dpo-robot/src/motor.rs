//! Motor sizing against a user-editable catalog.
//!
//! The required torque is a joint's peak quasi-static load torque times the
//! safety factor; the required speed is its peak angular speed times 1.2. The
//! lightest catalog motor meeting both is suggested. Catalog entries are typical
//! datasheet examples to verify with the supplier, not measured values.
use crate::gait::GaitReport;
use crate::model::RobotModel;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Motor {
    pub name: String,
    pub torque_nm: f64,
    pub speed_dps: f64,
    pub mass_g: f64,
}

/// Typical hobby-servo datasheet values (at about 5–6 V); verify before buying.
pub fn default_catalog() -> Vec<Motor> {
    let motor = |name: &str, torque_kgf_cm: f64, seconds_per_60: f64, mass_g: f64| Motor {
        name: name.into(),
        torque_nm: torque_kgf_cm * 0.0980665,
        speed_dps: 60. / seconds_per_60,
        mass_g,
    };
    vec![
        motor("SG90 micro servo", 1.8, 0.1, 9.),
        motor("MG90S metal-gear micro servo", 2.2, 0.1, 13.4),
        motor("MG996R standard servo", 10., 0.17, 55.),
        motor("DS3218 20 kg servo", 20., 0.16, 60.),
    ]
}

#[derive(Clone, Debug, PartialEq)]
pub struct Sizing {
    pub joint: String,
    pub peak_torque_nm: f64,
    pub required_torque_nm: f64,
    pub required_speed_dps: f64,
    /// Lightest suitable catalog motor, if any.
    pub choice: Option<String>,
    /// Required torque divided by the configured motor rating.
    pub rating_use: f64,
}

pub fn size_motors(
    model: &RobotModel,
    report: &GaitReport,
    safety: f64,
    catalog: &[Motor],
) -> Vec<Sizing> {
    size_from_peaks(
        model,
        &report.peak_torque_nm,
        &report.peak_speed_dps,
        safety,
        catalog,
    )
}

/// Sizing from per-joint peak load torques (N·m) and speeds (°/s), for gaits
/// and keyframe motions alike.
pub fn size_from_peaks(
    model: &RobotModel,
    peak_torque_nm: &[f64],
    peak_speed_dps: &[f64],
    safety: f64,
    catalog: &[Motor],
) -> Vec<Sizing> {
    model
        .joints
        .iter()
        .enumerate()
        .map(|(j, joint)| {
            let required_torque_nm = peak_torque_nm[j] * safety;
            let required_speed_dps = peak_speed_dps[j] * 1.2;
            let choice = catalog
                .iter()
                .filter(|m| m.torque_nm >= required_torque_nm && m.speed_dps >= required_speed_dps)
                .min_by(|a, b| a.mass_g.total_cmp(&b.mass_g))
                .map(|m| m.name.clone());
            Sizing {
                joint: joint.name.clone(),
                peak_torque_nm: peak_torque_nm[j],
                required_torque_nm,
                required_speed_dps,
                choice,
                rating_use: required_torque_nm / joint.max_torque_nm,
            }
        })
        .collect()
}

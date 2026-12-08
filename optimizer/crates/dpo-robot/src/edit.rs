//! Named edits to a robot: weighed masses, feet, joint limits and servo ratings.
use crate::model::RobotModel;
use crate::Error;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rating {
    pub torque_nm: f64,
    pub speed_dps: f64,
}

/// Changes by link or joint name; anything not named stays as it is.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RobotEdits {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub link_masses_kg: BTreeMap<String, f64>,
    #[serde(default)]
    pub feet: BTreeMap<String, bool>,
    #[serde(default)]
    pub joint_limits_deg: BTreeMap<String, [f64; 2]>,
    #[serde(default)]
    pub joint_ratings: BTreeMap<String, Rating>,
    /// New pivot (joint origin) in the parent frame, mm. The child part stays
    /// where it is; only its frame moves.
    #[serde(default)]
    pub joint_origins_mm: BTreeMap<String, [f64; 3]>,
    /// New rotation axis in the parent frame (normalized when used).
    #[serde(default)]
    pub joint_axes: BTreeMap<String, [f64; 3]>,
}

impl RobotEdits {
    pub fn is_empty(&self) -> bool {
        self.name.is_none()
            && self.link_masses_kg.is_empty()
            && self.feet.is_empty()
            && self.joint_limits_deg.is_empty()
            && self.joint_ratings.is_empty()
            && self.joint_origins_mm.is_empty()
            && self.joint_axes.is_empty()
    }
}

/// `model` with `edits` applied and validated.
pub fn apply_edits(model: &RobotModel, edits: &RobotEdits) -> Result<RobotModel, Error> {
    apply_edits_moving(model, edits).map(|edited| edited.model)
}

/// An edited robot and the links whose frames moved.
#[derive(Clone, Debug, PartialEq)]
pub struct Edited {
    pub model: RobotModel,
    /// (link index, frame shift in mm); the link's geometry must shift back.
    pub moved: Vec<(usize, [f64; 3])>,
}

/// Like [`apply_edits`], also returning each link whose frame moved and by how
/// much (mm, in that link's frame): its own geometry must shift by the
/// opposite amount, as the shape offset and mesh centroid already do here.
pub fn apply_edits_moving(model: &RobotModel, edits: &RobotEdits) -> Result<Edited, Error> {
    let mut edited = model.clone();
    let mut moved = Vec::new();
    let link = |m: &mut RobotModel, name: &str| -> Result<usize, Error> {
        m.link_index(name)
            .ok_or_else(|| Error::Invalid(format!("no link named {name}")))
    };
    let joint = |m: &RobotModel, name: &str| -> Result<usize, Error> {
        m.joints
            .iter()
            .position(|j| j.name == name)
            .ok_or_else(|| Error::Invalid(format!("no joint named {name}")))
    };
    if let Some(name) = &edits.name {
        if name.trim().is_empty() || name.len() > 200 {
            return Err(Error::Invalid("robot name must be 1–200 characters".into()));
        }
        edited.name = name.clone();
    }
    for (name, mass) in &edits.link_masses_kg {
        let i = link(&mut edited, name)?;
        edited.links[i].mass_kg = *mass;
    }
    for (name, foot) in &edits.feet {
        let i = link(&mut edited, name)?;
        edited.links[i].foot = *foot;
    }
    for (name, limits) in &edits.joint_limits_deg {
        let i = joint(&edited, name)?;
        edited.joints[i].limits_deg = *limits;
    }
    for (name, rating) in &edits.joint_ratings {
        let i = joint(&edited, name)?;
        edited.joints[i].max_torque_nm = rating.torque_nm;
        edited.joints[i].max_speed_dps = rating.speed_dps;
    }
    for (name, origin) in &edits.joint_origins_mm {
        let i = joint(&edited, name)?;
        if !origin.iter().all(|v| v.is_finite() && v.abs() < 1e5) {
            return Err(Error::Invalid(format!("pivot of {name} is out of range")));
        }
        let shift: [f64; 3] = std::array::from_fn(|k| origin[k] - edited.joints[i].origin_mm[k]);
        // At zero angle the child frame is the parent frame moved to the pivot,
        // so the child's own data shifts back by the same amount.
        let child_name = edited.joints[i].child.clone();
        let child = link(&mut edited, &child_name)?;
        let back = |v: &mut [f64; 3]| (0..3).for_each(|k| v[k] -= shift[k]);
        back(&mut edited.links[child].offset_mm);
        if let Some(mesh) = &mut edited.links[child].mesh {
            back(&mut mesh.centroid_mm);
        }
        for grandchild in edited.joints.iter_mut().filter(|j| j.parent == child_name) {
            back(&mut grandchild.origin_mm);
        }
        edited.joints[i].origin_mm = *origin;
        moved.push((child, shift));
    }
    for (name, axis) in &edits.joint_axes {
        let i = joint(&edited, name)?;
        edited.joints[i].axis = *axis;
    }
    edited.validate()?;
    Ok(Edited {
        model: edited,
        moved,
    })
}

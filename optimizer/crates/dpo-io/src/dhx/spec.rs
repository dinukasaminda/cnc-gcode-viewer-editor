//! What a project's `project.py` describes, as the runner returns it (and the
//! build cache stores it). Every item carries `where`, the `file:line` that
//! defined it, so errors point at the Python source.
use dpo_robot::motion::Keyframe;
use serde::{Deserialize, Serialize};

/// The runner's output for one project.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Build {
    pub api_version: u32,
    pub robot: RobotSpec,
    /// The playground, when `project.py` builds a `dx.World`.
    #[serde(default)]
    pub world: Option<WorldSpec>,
    /// One per part, then one per world item, in order.
    pub meshes: Vec<MeshSpec>,
    /// Project Python files in the order they ran (`project.py` first).
    pub files: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RobotSpec {
    pub name: String,
    pub root: String,
    pub origin_mm: [f64; 3],
    #[serde(default)]
    pub description: String,
    pub materials: Vec<Material>,
    pub components: Vec<ComponentSpec>,
    pub joints: Vec<JointSpec>,
    pub servos: Vec<Servo>,
    pub motions: Vec<MotionSpec>,
    pub pid: Vec<PidSetting>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Finish {
    Gloss,
    Satin,
    Matte,
}

/// Appearance and the density used for computed masses.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Material {
    pub name: String,
    pub color_rgb: [u8; 3],
    pub finish: Finish,
    pub density_g_cm3: f64,
    pub fill_fraction: f64,
    #[serde(default)]
    pub description: String,
    pub r#where: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ComponentSpec {
    pub name: String,
    pub foot: bool,
    pub mass_kg: Option<f64>,
    #[serde(default)]
    pub description: String,
    pub parts: Vec<PartSpec>,
    pub r#where: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PartSpec {
    pub name: String,
    pub material: String,
    /// Index into [`Build::meshes`].
    pub mesh: usize,
    pub origin_mm: [f64; 3],
    /// About X, then Y, then Z, applied before `origin_mm`.
    pub rotation_deg: [f64; 3],
    pub r#where: String,
}

/// A tessellated shape, or an OBJ file in the project.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
pub enum MeshSpec {
    Triangles {
        vertices_mm: Vec<[f64; 3]>,
        triangles: Vec<[usize; 3]>,
    },
    File {
        file: String,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JointMotion {
    /// Turns about its contact ring's axis (a shoulder).
    Turn,
    /// Bends across the ring (a wrist).
    Hinge,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JointSpec {
    pub name: String,
    pub parent: String,
    pub child: String,
    /// In the parent component's frame; the child's frame origin.
    pub pivot_mm: [f64; 3],
    pub axis: [f64; 3],
    pub limits_deg: [f64; 2],
    pub motion: JointMotion,
    #[serde(default)]
    pub description: String,
    pub r#where: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Servo {
    pub joint: String,
    pub model: String,
    pub torque_nm: f64,
    pub speed_dps: f64,
    pub mass_g: f64,
    pub r#where: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MotionSpec {
    pub name: String,
    pub keyframes: Vec<Keyframe>,
    #[serde(default)]
    pub description: String,
    pub r#where: String,
}

/// PID gains and the step test used to tune one joint.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PidSetting {
    pub joint: String,
    pub kp: f64,
    pub ki: f64,
    pub kd: f64,
    pub start_deg: f64,
    pub target_deg: f64,
    pub duration_s: f64,
    pub max_overshoot_pct: f64,
    pub r#where: String,
}

/// The playground around the robot (`dx.World`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorldSpec {
    pub name: String,
    /// Where the robot starts (x, y), millimetres.
    pub spawn_mm: [f64; 2],
    /// The robot's heading at the start, degrees about Z from +X.
    pub spawn_yaw_deg: f64,
    #[serde(default)]
    pub description: String,
    pub items: Vec<WorldItemSpec>,
    pub r#where: String,
}

/// One solid of the world, placed in world millimetres.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorldItemSpec {
    pub name: String,
    pub color_rgb: [u8; 3],
    /// Index into [`Build::meshes`].
    pub mesh: usize,
    pub origin_mm: [f64; 3],
    /// About X, then Y, then Z, applied before `origin_mm`.
    pub rotation_deg: [f64; 3],
    pub r#where: String,
}

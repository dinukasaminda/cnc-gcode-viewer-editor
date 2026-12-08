//! Robot description: rigid links connected by revolute joints in a tree.
//!
//! Lengths are millimetres, masses kilograms, angles degrees, torque N·m.
//! Each link's mass sits at its shape centre (uniform density). A joint places
//! its child's frame at `origin_mm` in the parent frame and rotates it about
//! `axis` by the joint angle.
use crate::Error;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

pub const FORMAT: &str = "dhorix-robot";
pub const VERSION: u32 = 1;
pub const MAX_LINKS: usize = 64;
pub const MAX_BYTES: usize = 1 << 20;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Shape {
    Box {
        size_mm: [f64; 3],
    },
    /// Axis along the link's local Z.
    Cylinder {
        diameter_mm: f64,
        length_mm: f64,
    },
    Sphere {
        diameter_mm: f64,
    },
}

impl Shape {
    /// Half extents of the shape's bounding box in the link frame.
    pub fn half_extents(&self) -> [f64; 3] {
        match *self {
            Self::Box { size_mm } => size_mm.map(|v| v / 2.),
            Self::Cylinder {
                diameter_mm,
                length_mm,
            } => [diameter_mm / 2., diameter_mm / 2., length_mm / 2.],
            Self::Sphere { diameter_mm } => [diameter_mm / 2.; 3],
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Link {
    pub name: String,
    pub mass_kg: f64,
    pub shape: Shape,
    /// Shape centre (and centre of mass) in the link frame.
    pub offset_mm: [f64; 3],
    /// The bottom of this link can touch the ground.
    #[serde(default)]
    pub foot: bool,
    #[serde(default)]
    pub color: Option<[u8; 3]>,
    /// Edited mesh for this link, if imported; physics then uses its bounds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mesh: Option<LinkMesh>,
    /// A foot's ground-contact outline in the link frame (its sole); empty: the
    /// link box's corners or rounded tip.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sole_mm: Vec<[f64; 3]>,
}

/// A link mesh stored beside the robot file, in the link frame (mm).
///
/// Collision and contact keep using [`Link::shape`] and [`Link::offset_mm`],
/// which an import sets to the mesh's bounding box; the mesh's volume centroid
/// becomes the link's centre of mass.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LinkMesh {
    /// Path relative to the robot folder: `parts/<name>.obj`.
    pub file: String,
    pub sha256: String,
    pub volume_mm3: f64,
    /// Volume centroid in the link frame; the link's centre of mass.
    pub centroid_mm: [f64; 3],
    pub triangles: usize,
}

impl LinkMesh {
    fn is_valid(&self) -> bool {
        let name = self.file.strip_prefix("parts/").unwrap_or("");
        !name.is_empty()
            && name.ends_with(".obj")
            && name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
            && !name.starts_with('.')
            && self.sha256.len() == 64
            && self.sha256.chars().all(|c| c.is_ascii_hexdigit())
            && self.volume_mm3.is_finite()
            && self.volume_mm3 >= 0.
            && finite(&self.centroid_mm)
            && self.triangles > 0
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Joint {
    pub name: String,
    pub parent: String,
    pub child: String,
    /// Child frame origin in the parent frame, at zero angle.
    pub origin_mm: [f64; 3],
    /// Rotation axis in the parent frame (normalized when used).
    pub axis: [f64; 3],
    pub limits_deg: [f64; 2],
    /// Motor rating used for checks and sizing.
    pub max_torque_nm: f64,
    pub max_speed_dps: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RobotModel {
    pub format: String,
    pub version: u32,
    pub name: String,
    pub links: Vec<Link>,
    pub joints: Vec<Joint>,
}

fn finite(values: &[f64]) -> bool {
    values.iter().all(|v| v.is_finite())
}

impl Link {
    /// Centre of mass in the link frame: the mesh centroid if a mesh was
    /// imported, otherwise the shape centre.
    pub fn mass_center_mm(&self) -> [f64; 3] {
        self.mesh.as_ref().map_or(self.offset_mm, |m| m.centroid_mm)
    }
}

impl RobotModel {
    pub fn from_json(bytes: &[u8]) -> Result<Self, Error> {
        if bytes.len() > MAX_BYTES {
            return Err(Error::Invalid("robot file exceeds 1 MiB".into()));
        }
        let model: Self =
            serde_json::from_slice(bytes).map_err(|e| Error::Invalid(e.to_string()))?;
        model.validate()?;
        Ok(model)
    }

    pub fn to_json(&self) -> Result<String, Error> {
        self.validate()?;
        serde_json::to_string_pretty(self).map_err(|e| Error::Invalid(e.to_string()))
    }

    pub fn link_index(&self, name: &str) -> Option<usize> {
        self.links.iter().position(|l| l.name == name)
    }

    /// Index of the link that no joint moves.
    pub fn root(&self) -> usize {
        let children: HashSet<&str> = self.joints.iter().map(|j| j.child.as_str()).collect();
        self.links
            .iter()
            .position(|l| !children.contains(l.name.as_str()))
            .unwrap_or(0)
    }

    /// Joints ordered parent before child (valid models only).
    pub fn joint_order(&self) -> Vec<usize> {
        let mut placed: HashSet<&str> = HashSet::from([self.links[self.root()].name.as_str()]);
        let mut order = Vec::with_capacity(self.joints.len());
        while order.len() < self.joints.len() {
            let before = order.len();
            for (index, joint) in self.joints.iter().enumerate() {
                if !order.contains(&index) && placed.contains(joint.parent.as_str()) {
                    placed.insert(joint.child.as_str());
                    order.push(index);
                }
            }
            if order.len() == before {
                break;
            }
        }
        order
    }

    /// Links moved by `joint` (its child and everything below it).
    pub fn subtree(&self, joint: usize) -> Vec<usize> {
        let mut stack = vec![self.joints[joint].child.as_str()];
        let mut links = Vec::new();
        while let Some(name) = stack.pop() {
            if let Some(index) = self.link_index(name) {
                links.push(index);
            }
            stack.extend(
                self.joints
                    .iter()
                    .filter(|j| j.parent == name)
                    .map(|j| j.child.as_str()),
            );
        }
        links
    }

    pub fn total_mass_kg(&self) -> f64 {
        self.links.iter().map(|l| l.mass_kg).sum()
    }

    pub fn validate(&self) -> Result<(), Error> {
        let bad = |message: String| Err(Error::Invalid(message));
        if self.format != FORMAT || self.version != VERSION {
            return bad(format!("expected format {FORMAT} version {VERSION}"));
        }
        if self.links.is_empty()
            || self.links.len() > MAX_LINKS
            || self.joints.len() + 1 > self.links.len()
        {
            return bad(format!(
                "a robot needs 1–{MAX_LINKS} links and fewer joints than links"
            ));
        }
        let mut names = HashSet::new();
        for link in &self.links {
            let size_ok = match link.shape {
                Shape::Box { size_mm } => size_mm.iter().all(|v| *v > 0.),
                Shape::Cylinder {
                    diameter_mm,
                    length_mm,
                } => diameter_mm > 0. && length_mm > 0.,
                Shape::Sphere { diameter_mm } => diameter_mm > 0.,
            };
            let extents = link.shape.half_extents();
            let valid = !link.name.trim().is_empty()
                && names.insert(link.name.as_str())
                && link.mass_kg.is_finite()
                && link.mass_kg > 0.
                && link.mass_kg < 1000.
                && size_ok
                && finite(&extents)
                && finite(&link.offset_mm)
                && link.mesh.as_ref().is_none_or(LinkMesh::is_valid)
                && link.sole_mm.len() <= 256
                && link.sole_mm.iter().all(|p| finite(p));
            if !valid {
                return bad(format!(
                    "link '{}' needs a unique name, positive mass and size, and a mesh only under parts/",
                    link.name
                ));
            }
        }
        let mut parents: HashMap<&str, &str> = HashMap::new();
        let mut joint_names = HashSet::new();
        for joint in &self.joints {
            let axis_length = joint.axis.iter().map(|v| v * v).sum::<f64>().sqrt();
            if !joint_names.insert(joint.name.as_str())
                || self.link_index(&joint.parent).is_none()
                || self.link_index(&joint.child).is_none()
                || joint.parent == joint.child
                || parents
                    .insert(joint.child.as_str(), joint.parent.as_str())
                    .is_some()
                || !finite(&joint.origin_mm)
                || !(axis_length.is_finite() && axis_length > 1e-9)
                || !finite(&joint.limits_deg)
                || joint.limits_deg[0] > joint.limits_deg[1]
                || !(joint.max_torque_nm.is_finite() && joint.max_torque_nm > 0.)
                || !(joint.max_speed_dps.is_finite() && joint.max_speed_dps > 0.)
            {
                return bad(format!(
                    "joint '{}' needs a unique name, known parent and child links (each child once), a nonzero axis, ordered limits and positive ratings",
                    joint.name
                ));
            }
        }
        if self.joint_order().len() != self.joints.len() {
            return bad("joints must form a tree from one root link".into());
        }
        let root_count = self
            .links
            .iter()
            .filter(|l| !parents.contains_key(l.name.as_str()))
            .count();
        if root_count != 1 {
            return bad("exactly one link must be the root (moved by no joint)".into());
        }
        Ok(())
    }
}

/// A small four-legged walker inspired by the Axoten Wave proposal: body,
/// head (yaw), tail (yaw) and four legs with hip/shoulder pitch and knee
/// joints, rated like metal-gear micro servos.
pub fn demo_walker() -> RobotModel {
    let mut links = vec![
        Link {
            name: "body".into(),
            mass_kg: 0.45,
            shape: Shape::Box {
                size_mm: [160., 90., 50.],
            },
            offset_mm: [0.; 3],
            foot: false,
            color: Some([40, 160, 150]),
            mesh: None,
            sole_mm: Vec::new(),
        },
        Link {
            name: "head".into(),
            mass_kg: 0.08,
            shape: Shape::Box {
                size_mm: [50., 60., 50.],
            },
            offset_mm: [25., 0., 0.],
            foot: false,
            color: Some([60, 190, 175]),
            mesh: None,
            sole_mm: Vec::new(),
        },
        Link {
            name: "tail".into(),
            mass_kg: 0.02,
            shape: Shape::Box {
                size_mm: [70., 12., 12.],
            },
            offset_mm: [-35., 0., 0.],
            foot: false,
            color: Some([60, 190, 175]),
            mesh: None,
            sole_mm: Vec::new(),
        },
    ];
    let servo = |name: &str,
                 parent: &str,
                 child: &str,
                 origin: [f64; 3],
                 axis: [f64; 3],
                 limits: [f64; 2]| Joint {
        name: name.into(),
        parent: parent.into(),
        child: child.into(),
        origin_mm: origin,
        axis,
        limits_deg: limits,
        max_torque_nm: 0.22,
        max_speed_dps: 600.,
    };
    let mut joints = vec![
        servo(
            "head_yaw",
            "body",
            "head",
            [80., 0., 15.],
            [0., 0., 1.],
            [-60., 60.],
        ),
        servo(
            "tail_yaw",
            "body",
            "tail",
            [-80., 0., 10.],
            [0., 0., 1.],
            [-30., 30.],
        ),
    ];
    for (leg, x, y, limit) in [
        ("front_left", 60., 50., 90.),
        ("front_right", 60., -50., 90.),
        ("hind_left", -60., 50., 45.),
        ("hind_right", -60., -50., 45.),
    ] {
        let (upper, lower) = (format!("{leg}_upper"), format!("{leg}_lower"));
        links.push(Link {
            name: upper.clone(),
            mass_kg: 0.04,
            shape: Shape::Box {
                size_mm: [16., 16., 55.],
            },
            offset_mm: [0., 0., -27.5],
            foot: false,
            color: Some([230, 160, 60]),
            mesh: None,
            sole_mm: Vec::new(),
        });
        links.push(Link {
            name: lower.clone(),
            mass_kg: 0.025,
            shape: Shape::Box {
                size_mm: [14., 14., 55.],
            },
            offset_mm: [0., 0., -27.5],
            foot: true,
            color: Some([235, 120, 60]),
            mesh: None,
            sole_mm: Vec::new(),
        });
        let hip = if leg.starts_with("front") {
            "shoulder"
        } else {
            "hip"
        };
        joints.push(servo(
            &format!("{leg}_{hip}"),
            "body",
            &upper,
            [x, y, -20.],
            [0., 1., 0.],
            [-limit, limit],
        ));
        joints.push(servo(
            &format!("{leg}_knee"),
            &upper,
            &lower,
            [0., 0., -55.],
            [0., 1., 0.],
            [0., 100.],
        ));
    }
    RobotModel {
        format: FORMAT.into(),
        version: VERSION,
        name: "Dhorix demo walker".into(),
        links,
        joints,
    }
}

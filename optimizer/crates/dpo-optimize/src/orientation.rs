//! Manual whole-part orientation chosen before screening.
//!
//! The source mesh is never edited. An oriented copy is rotated about X, then Y,
//! then Z and translated so its minimum X/Y/Z is zero (resting on the bed), the
//! same placement convention as screening candidates. Rigid rotation keeps
//! triangle order, so source-bound face sets can be rebound for validation.
use crate::Error;
use dpo_core::Project;
use dpo_mesh::Mesh;
use serde::{Deserialize, Serialize};

/// Largest tolerated edge-length change from floating-point rotation.
const PRESERVATION_RELATIVE: f64 = 1e-9;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManualOrientation {
    /// Degrees about X, then Y, then Z, in the source frame.
    pub rotation_deg: [f64; 3],
}

/// Exact sine/cosine for multiples of 90° so axis-aligned turns stay exact.
fn sin_cos(degrees: f64) -> (f64, f64) {
    let quarter = degrees / 90.;
    if quarter == quarter.round() {
        match (quarter.round() as i64).rem_euclid(4) {
            0 => (0., 1.),
            1 => (1., 0.),
            2 => (0., -1.),
            _ => (-1., 0.),
        }
    } else {
        degrees.to_radians().sin_cos()
    }
}

fn multiply(a: &[[f64; 3]; 3], b: &[[f64; 3]; 3]) -> [[f64; 3]; 3] {
    std::array::from_fn(|i| std::array::from_fn(|j| (0..3).map(|k| a[i][k] * b[k][j]).sum()))
}

impl ManualOrientation {
    pub fn is_identity(&self) -> bool {
        self.rotation_deg.iter().all(|d| d.rem_euclid(360.) == 0.)
    }

    /// Wraps each angle into (-180, 180].
    pub fn normalized(self) -> Self {
        Self {
            rotation_deg: self.rotation_deg.map(|d| {
                let wrapped = (d + 180.).rem_euclid(360.) - 180.;
                if wrapped == -180. {
                    180.
                } else {
                    wrapped
                }
            }),
        }
    }

    pub fn validate(&self) -> Result<(), Error> {
        if self
            .rotation_deg
            .iter()
            .any(|d| !d.is_finite() || d.abs() > 3600.)
        {
            return Err(Error::Request(
                "orientation angles must be finite degrees".into(),
            ));
        }
        Ok(())
    }

    /// Row-major rotation Rz · Ry · Rx.
    pub fn matrix(&self) -> [[f64; 3]; 3] {
        let [x, y, z] = self.rotation_deg.map(sin_cos);
        let rx = [[1., 0., 0.], [0., x.1, -x.0], [0., x.0, x.1]];
        let ry = [[y.1, 0., y.0], [0., 1., 0.], [-y.0, 0., y.1]];
        let rz = [[z.1, -z.0, 0.], [z.0, z.1, 0.], [0., 0., 1.]];
        multiply(&rz, &multiply(&ry, &rx))
    }

    /// Applies a further rotation of `degrees` about a world axis (0 = X, 1 = Y, 2 = Z).
    pub fn turned(self, axis: usize, degrees: f64) -> Self {
        let mut extra = [0.; 3];
        extra[axis] = degrees;
        let turn = Self {
            rotation_deg: extra,
        }
        .matrix();
        from_matrix(&multiply(&turn, &self.matrix())).normalized()
    }

    /// Orientation whose rotation sends the source-frame `normal` straight down.
    pub fn lay_flat(normal: [f64; 3]) -> Result<Self, Error> {
        let length = normal.iter().map(|v| v * v).sum::<f64>().sqrt();
        if !(length.is_finite() && length > 1e-12) {
            return Err(Error::Request("face has no defined normal".into()));
        }
        let n = normal.map(|v| v / length);
        // Rodrigues rotation taking n onto -Z about the axis n × (-Z).
        let axis = [-n[1], n[0], 0.];
        let s = axis[0].hypot(axis[1]);
        let c = -n[2];
        let matrix = if s < 1e-12 {
            if c > 0. {
                [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]]
            } else {
                [[1., 0., 0.], [0., -1., 0.], [0., 0., -1.]]
            }
        } else {
            let [kx, ky, kz] = axis.map(|v| v / s);
            let k = [[0., -kz, ky], [kz, 0., -kx], [-ky, kx, 0.]];
            let k2 = multiply(&k, &k);
            std::array::from_fn(|i| {
                std::array::from_fn(|j| {
                    f64::from(u8::from(i == j)) + s * k[i][j] + (1. - c) * k2[i][j]
                })
            })
        };
        Ok(from_matrix(&matrix).normalized())
    }
}

/// X-Y-Z Euler angles (degrees) of a proper rotation R = Rz · Ry · Rx.
pub fn from_matrix(r: &[[f64; 3]; 3]) -> ManualOrientation {
    let clean = |v: f64| {
        let rounded = (v * 1e9).round() / 1e9;
        if rounded == 0. {
            0.
        } else {
            rounded
        }
    };
    let sy = (-r[2][0]).clamp(-1., 1.);
    let (x, y, z) = if sy.abs() < 1. - 1e-12 {
        (r[2][1].atan2(r[2][2]), sy.asin(), r[1][0].atan2(r[0][0]))
    } else {
        // Gimbal lock: fold the X angle into Z.
        (0., sy.asin(), (-r[0][1]).atan2(r[1][1]))
    };
    ManualOrientation {
        rotation_deg: [x, y, z].map(|a| clean(a.to_degrees())),
    }
}

pub struct Oriented {
    pub orientation: ManualOrientation,
    pub rotation: [[f64; 3]; 3],
    /// oriented = rotation · source + translation_mm
    pub translation_mm: [f64; 3],
    pub mesh: Mesh,
}

impl Oriented {
    pub fn point(&self, p: [f64; 3]) -> [f64; 3] {
        std::array::from_fn(|i| {
            let value =
                (0..3).map(|k| self.rotation[i][k] * p[k]).sum::<f64>() + self.translation_mm[i];
            if value == 0. {
                0.
            } else {
                value
            }
        })
    }
}

/// Rotates `source` and rests it on the bed; the source is only read.
pub fn orient(source: &Mesh, orientation: ManualOrientation) -> Result<Oriented, Error> {
    orientation.validate()?;
    source.validate()?;
    let rotation = orientation.matrix();
    let rotated: Vec<[f64; 3]> = source
        .vertices_mm
        .iter()
        .map(|p| std::array::from_fn(|i| (0..3).map(|k| rotation[i][k] * p[k]).sum()))
        .collect();
    let minimum = source
        .triangles
        .iter()
        .flatten()
        .map(|v| rotated[*v])
        .fold([f64::INFINITY; 3], |m, p| {
            std::array::from_fn(|i| m[i].min(p[i]))
        });
    let mut oriented = Oriented {
        orientation,
        rotation,
        translation_mm: minimum.map(|v| -v),
        mesh: source.clone(),
    };
    let placed: Vec<[f64; 3]> = source
        .vertices_mm
        .iter()
        .map(|p| oriented.point(*p))
        .collect();
    oriented.mesh.vertices_mm = placed;
    oriented.mesh.validate()?;
    let length =
        |a: [f64; 3], b: [f64; 3]| (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f64>().sqrt();
    for [a, b, c] in &source.triangles {
        for (u, v) in [(*a, *b), (*b, *c), (*c, *a)] {
            let before = length(source.vertices_mm[u], source.vertices_mm[v]);
            let after = length(oriented.mesh.vertices_mm[u], oriented.mesh.vertices_mm[v]);
            if (before - after).abs() > PRESERVATION_RELATIVE * before.max(1.) {
                return Err(Error::Request(
                    "orientation changed edge lengths beyond tolerance".into(),
                ));
            }
        }
    }
    Ok(oriented)
}

/// Validation copy of `project` whose face sets are bound to `oriented`.
/// The face sets must match `source`; their faces and permissions are unchanged.
pub fn frame_project(project: &Project, source: &Mesh, oriented: &Mesh) -> Result<Project, Error> {
    dpo_mesh::validate_face_sets(source, &project.face_sets)?;
    if oriented.triangles != source.triangles {
        return Err(Error::Request(
            "oriented geometry must keep the source triangle order".into(),
        ));
    }
    let hash = crate::geometry_sha256(oriented);
    let mut frame = project.clone();
    for set in &mut frame.face_sets {
        set.geometry_sha256.clone_from(&hash);
    }
    Ok(frame)
}

/// Whether `recorded` is `project` as passed to the engine for `oriented` geometry:
/// identical except face-set bindings, which must name the oriented geometry.
pub fn matches_frame(recorded: &Project, project: &Project, oriented_sha256: &str) -> bool {
    recorded.schema_version == project.schema_version
        && recorded.name == project.name
        && recorded.source == project.source
        && recorded.regions == project.regions
        && recorded.face_sets.len() == project.face_sets.len()
        && recorded
            .face_sets
            .iter()
            .zip(&project.face_sets)
            .all(|(r, p)| {
                r.geometry_sha256 == oriented_sha256
                    && r.name == p.name
                    && r.triangle_count == p.triangle_count
                    && r.faces == p.faces
            })
}

#[cfg(test)]
#[path = "orientation_tests.rs"]
mod tests;

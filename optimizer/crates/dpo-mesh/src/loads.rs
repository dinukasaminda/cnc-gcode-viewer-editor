//! Rigid-body resultants of a load case over named source-face selections.
//!
//! Each load is spread over its faces (mass and force by area share, pressure
//! along each face's normal) and summed with its moment about the area centroid
//! of the fixed faces. The fixed faces must supply the opposite force and moment
//! for static equilibrium. These are exact totals for a rigid part; how the
//! reaction is distributed, stresses, deflection and part self-weight are not
//! computed.
use crate::{validate_face_sets, Mesh};
use dpo_core::{FaceSet, LoadCase, LoadKind, ValidationError, STANDARD_GRAVITY};
use serde::Serialize;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct AppliedLoad {
    pub face_set: String,
    pub area_mm2: f64,
    pub centroid_mm: [f64; 3],
    pub force_n: [f64; 3],
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Resultants {
    pub applied: Vec<AppliedLoad>,
    pub total_force_n: [f64; 3],
    pub support_area_mm2: f64,
    pub support_centroid_mm: [f64; 3],
    /// Force the fixed faces must supply: the negated total applied force.
    pub reaction_force_n: [f64; 3],
    /// Moment the fixed faces must supply about their centroid, in N·m.
    pub reaction_moment_n_m: [f64; 3],
}

struct Face {
    area: f64,
    centroid: [f64; 3],
    unit_normal: [f64; 3],
}

fn face(mesh: &Mesh, index: u32) -> Face {
    let [a, b, c] = mesh.triangles[index as usize].map(|v| mesh.vertices_mm[v]);
    let u: [f64; 3] = std::array::from_fn(|i| b[i] - a[i]);
    let v: [f64; 3] = std::array::from_fn(|i| c[i] - a[i]);
    let n = cross(u, v);
    let length = n.iter().map(|x| x * x).sum::<f64>().sqrt();
    Face {
        area: length / 2.,
        centroid: std::array::from_fn(|i| (a[i] + b[i] + c[i]) / 3.),
        unit_normal: if length > 0. {
            n.map(|x| x / length)
        } else {
            [0.; 3]
        },
    }
}

fn cross(u: [f64; 3], v: [f64; 3]) -> [f64; 3] {
    [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ]
}

/// Area and area-weighted centroid of a face set.
fn area_centroid(mesh: &Mesh, set: &FaceSet) -> (f64, [f64; 3]) {
    let mut area = 0.;
    let mut moment = [0.; 3];
    for &index in &set.faces {
        let f = face(mesh, index);
        area += f.area;
        for (m, c) in moment.iter_mut().zip(f.centroid) {
            *m += f.area * c;
        }
    }
    let centroid = if area > 0. {
        moment.map(|m| m / area)
    } else {
        [0.; 3]
    };
    (area, centroid)
}

/// Computes applied loads and the reactions the fixed faces must supply.
/// `mesh` must be the indexed source geometry the face sets are bound to.
pub fn resultants(
    mesh: &Mesh,
    sets: &[FaceSet],
    case: &LoadCase,
) -> Result<Resultants, ValidationError> {
    validate_face_sets(mesh, sets)?;
    let names: Vec<&str> = sets.iter().map(|s| s.name.as_str()).collect();
    case.validate(&names)?;
    let gravity = case.gravity_unit()?;
    let set = |name: &str| {
        sets.iter()
            .find(|s| s.name == name)
            .ok_or_else(|| ValidationError(format!("missing face set '{name}'")))
    };
    let mut support_area = 0.;
    let mut support_moment = [0.; 3];
    for name in &case.fixed {
        let (area, centroid) = area_centroid(mesh, set(name)?);
        support_area += area;
        for (m, c) in support_moment.iter_mut().zip(centroid) {
            *m += area * c;
        }
    }
    if support_area <= 0. {
        return Err(ValidationError("fixed faces have no area".into()));
    }
    let support_centroid = support_moment.map(|m| m / support_area);
    let mut applied = Vec::with_capacity(case.loads.len());
    let mut total = [0.; 3];
    let mut moment_n_mm = [0.; 3];
    for load in &case.loads {
        let faces = set(&load.face_set)?;
        let (area, centroid) = area_centroid(mesh, faces);
        if area <= 0. {
            return Err(ValidationError(format!(
                "loaded face set '{}' has no area",
                load.face_set
            )));
        }
        let mut force = [0.; 3];
        for &index in &faces.faces {
            let f = face(mesh, index);
            let share = f.area / area;
            let face_force: [f64; 3] = match load.applied {
                LoadKind::Mass { kilograms } => {
                    gravity.map(|g| kilograms * STANDARD_GRAVITY * g * share)
                }
                LoadKind::Force { newtons } => newtons.map(|n| n * share),
                // kPa = 1e-3 N/mm²; pressure pushes into the surface.
                LoadKind::Pressure { kilopascals } => {
                    f.unit_normal.map(|n| -kilopascals * 1e-3 * f.area * n)
                }
            };
            let arm: [f64; 3] = std::array::from_fn(|i| f.centroid[i] - support_centroid[i]);
            let turning = cross(arm, face_force);
            for i in 0..3 {
                force[i] += face_force[i];
                moment_n_mm[i] += turning[i];
            }
        }
        for (t, f) in total.iter_mut().zip(force) {
            *t += f;
        }
        applied.push(AppliedLoad {
            face_set: load.face_set.clone(),
            area_mm2: area,
            centroid_mm: centroid,
            force_n: force,
        });
    }
    Ok(Resultants {
        applied,
        total_force_n: total,
        support_area_mm2: support_area,
        support_centroid_mm: support_centroid,
        reaction_force_n: total.map(|f| -f),
        reaction_moment_n_m: moment_n_mm.map(|m| -m / 1000.),
    })
}

#[cfg(test)]
#[path = "loads_tests.rs"]
mod tests;

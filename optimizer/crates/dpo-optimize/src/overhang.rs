//! Per-face overhang classification shared by screening proxies and overhang maps.
//!
//! A face is bed contact when all its corners lie on the bed plane, an overhang
//! when it faces downward more steeply than the angle threshold, and otherwise
//! self-supporting. No occlusion, bridging, existing support, material or
//! toolpath analysis is performed: these are geometric proxies, not slicer supports.
use crate::{Error, CONTACT_TOLERANCE_MM, MAX_TRIANGLES};
use dpo_mesh::Mesh;
use serde::Serialize;

const CHECKPOINT_INTERVAL: usize = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FaceClass {
    BedContact,
    Overhang,
    SelfSupporting,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct FaceSupport {
    pub class: FaceClass,
    pub area_mm2: f64,
    /// 0 at the threshold rising to 1 for a face pointing straight down; 0 otherwise.
    pub severity: f64,
}

#[derive(Clone, Debug, Serialize)]
pub struct OverhangMap {
    /// Lowest referenced vertex; the map assumes the part rests on this plane.
    pub bed_z_mm: f64,
    pub overhang_angle_from_vertical_deg: f64,
    pub overhang_area_mm2: f64,
    pub bed_contact_area_mm2: f64,
    pub surface_area_mm2: f64,
    pub overhang_faces: usize,
    /// One entry per mesh triangle, in mesh order.
    #[serde(skip)]
    pub faces: Vec<FaceSupport>,
}

/// Same range rule as `SearchOptions`: greater than 0 and below 90 degrees.
pub fn validate_angle(angle_from_vertical_deg: f64) -> Result<(), Error> {
    if !angle_from_vertical_deg.is_finite()
        || !(0.0..90.0).contains(&angle_from_vertical_deg)
        || angle_from_vertical_deg == 0.0
    {
        return Err(Error::Request(
            "overhang angle must be greater than 0 and less than 90 degrees from vertical".into(),
        ));
    }
    Ok(())
}

/// Classifies one triangle against a bed plane and `sin(threshold angle)`.
pub(crate) fn classify(corners: [[f64; 3]; 3], bed_z: f64, threshold_sin: f64) -> FaceSupport {
    let [a, b, c] = corners;
    let u: [f64; 3] = std::array::from_fn(|i| b[i] - a[i]);
    let v: [f64; 3] = std::array::from_fn(|i| c[i] - a[i]);
    let n = [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ];
    let norm = n.iter().map(|v| v * v).sum::<f64>().sqrt();
    let area_mm2 = norm / 2.0;
    if corners
        .iter()
        .all(|p| (p[2] - bed_z).abs() <= CONTACT_TOLERANCE_MM)
    {
        return FaceSupport {
            class: FaceClass::BedContact,
            area_mm2,
            severity: 0.,
        };
    }
    // Degenerate faces have a NaN direction and never count as overhangs.
    let downward = -n[2] / norm;
    if downward > threshold_sin {
        FaceSupport {
            class: FaceClass::Overhang,
            area_mm2,
            severity: ((downward - threshold_sin) / (1. - threshold_sin)).clamp(0., 1.),
        }
    } else {
        FaceSupport {
            class: FaceClass::SelfSupporting,
            area_mm2,
            severity: 0.,
        }
    }
}

/// Maps every face of `mesh` resting on its lowest vertex. The mesh is only read.
pub fn overhang_map(
    mesh: &Mesh,
    overhang_angle_from_vertical_deg: f64,
    mut cancelled: impl FnMut() -> bool,
) -> Result<OverhangMap, Error> {
    validate_angle(overhang_angle_from_vertical_deg)?;
    mesh.validate()?;
    if mesh.triangles.len() > MAX_TRIANGLES {
        return Err(Error::Request(format!(
            "overhang maps are limited to {MAX_TRIANGLES} triangles"
        )));
    }
    let bed_z_mm = mesh
        .triangles
        .iter()
        .flatten()
        .map(|v| mesh.vertices_mm[*v][2])
        .fold(f64::INFINITY, f64::min);
    let threshold_sin = overhang_angle_from_vertical_deg.to_radians().sin();
    let mut faces = Vec::with_capacity(mesh.triangles.len());
    for (index, triangle) in mesh.triangles.iter().enumerate() {
        if index % CHECKPOINT_INTERVAL == 0 && cancelled() {
            return Err(Error::Cancelled);
        }
        faces.push(classify(
            triangle.map(|v| mesh.vertices_mm[v]),
            bed_z_mm,
            threshold_sin,
        ));
    }
    let area = |class: FaceClass| -> f64 {
        faces
            .iter()
            .filter(|f| f.class == class)
            .map(|f| f.area_mm2)
            .sum()
    };
    Ok(OverhangMap {
        bed_z_mm,
        overhang_angle_from_vertical_deg,
        overhang_area_mm2: area(FaceClass::Overhang),
        bed_contact_area_mm2: area(FaceClass::BedContact),
        surface_area_mm2: faces.iter().map(|f| f.area_mm2).sum(),
        overhang_faces: faces
            .iter()
            .filter(|f| f.class == FaceClass::Overhang)
            .count(),
        faces,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ledge() -> Mesh {
        let bytes = include_bytes!("../../../tests/fixtures/synthetic/overhang_ledge.obj");
        dpo_io::import_bytes(
            bytes,
            dpo_core::MeshFormat::Obj,
            dpo_core::LengthUnit::Millimetres,
            dpo_io::ImportLimits::default(),
        )
        .expect("ledge fixture")
    }

    #[test]
    fn ledge_map_matches_the_documented_proxy_and_localises_its_overhang() {
        let mesh = ledge();
        let map = overhang_map(&mesh, 45., || false).expect("valid ledge");
        assert_eq!(map.overhang_area_mm2, 200., "documented baseline proxy");
        assert_eq!(map.surface_area_mm2, 2600.);
        assert_eq!(map.faces.len(), mesh.triangles.len());
        for (face, support) in mesh.triangles.iter().zip(&map.faces) {
            if support.class == FaceClass::Overhang {
                assert!(face.iter().all(|v| mesh.vertices_mm[*v][2] > map.bed_z_mm));
                assert!((support.severity - 1.).abs() < 1e-12, "flat underside");
            }
        }
        assert!(map.bed_contact_area_mm2 > 0.);
    }

    #[test]
    fn floating_parts_use_their_lowest_vertex_as_bed_and_angles_are_validated() {
        let mut mesh = ledge();
        let resting = overhang_map(&mesh, 45., || false).expect("resting");
        for vertex in &mut mesh.vertices_mm {
            vertex[2] += 37.5;
        }
        let lifted = overhang_map(&mesh, 45., || false).expect("lifted");
        assert_eq!(lifted.bed_z_mm, resting.bed_z_mm + 37.5);
        assert_eq!(lifted.overhang_area_mm2, resting.overhang_area_mm2);
        assert_eq!(lifted.bed_contact_area_mm2, resting.bed_contact_area_mm2);
        for angle in [0., 90., -1., f64::NAN] {
            assert!(overhang_map(&mesh, angle, || false).is_err());
        }
        assert!(matches!(
            overhang_map(&mesh, 45., || true),
            Err(Error::Cancelled)
        ));
    }

    #[test]
    fn severity_grows_from_threshold_to_straight_down() {
        let steep = classify([[0., 0., 1.], [0., 10., 1.], [10., 0., 1.]], 0., 0.5);
        assert_eq!(steep.class, FaceClass::Overhang);
        assert!((steep.severity - 1.).abs() < 1e-12);
        // The normal is 60° from straight down, so −n_z = cos 60° = 0.5.
        let tilted = classify(
            [
                [0., 0., 1.],
                [0., 10., 1.],
                [10., 0., 1. + 10. * 3_f64.sqrt()],
            ],
            0.,
            0.25,
        );
        assert_eq!(tilted.class, FaceClass::Overhang);
        assert!((tilted.severity - (0.5 - 0.25) / 0.75).abs() < 1e-9);
        let wall = classify([[0., 0., 1.], [0., 10., 1.], [0., 0., 11.]], 0., 0.5);
        assert_eq!(wall.class, FaceClass::SelfSupporting);
        let degenerate = classify([[0., 0., 1.]; 3], 0., 0.5);
        assert_eq!(degenerate.class, FaceClass::SelfSupporting);
    }
}

//! Sampled mirror-symmetry deviation about an axis-aligned plane.
//!
//! Every referenced vertex and every face centroid is reflected through the
//! plane and measured against the original surface. Because reflection is an
//! involution and the samples cover the whole surface, this estimates both
//! directions of the symmetric surface distance. It is a geometric review aid:
//! it is not a full Hausdorff distance, a tolerance certification or a
//! structural deformation measurement.
use crate::nearest::{Cancelled, TriangleTree};
use crate::{cross, sub, Mesh};
use dpo_core::ValidationError;
use serde::Serialize;
use std::fmt;

/// Upper bound on analysed triangles; the desktop display limit is lower.
pub const MAX_SYMMETRY_TRIANGLES: usize = 1_000_000;
const CHECKPOINT_INTERVAL: usize = 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Axis {
    X,
    Y,
    Z,
}

impl Axis {
    pub const ALL: [Self; 3] = [Self::X, Self::Y, Self::Z];

    pub fn index(self) -> usize {
        match self {
            Self::X => 0,
            Self::Y => 1,
            Self::Z => 2,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::X => "X",
            Self::Y => "Y",
            Self::Z => "Z",
        }
    }
}

/// The plane `coordinate[axis] == offset_mm` in the analysed mesh frame.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct MirrorPlane {
    pub axis: Axis,
    pub offset_mm: f64,
}

impl MirrorPlane {
    pub fn reflect(&self, p: [f64; 3]) -> [f64; 3] {
        let mut q = p;
        let i = self.axis.index();
        q[i] = 2. * self.offset_mm - p[i];
        q
    }
}

#[derive(Debug)]
pub enum SymmetryError {
    InvalidMesh(ValidationError),
    TooLarge { triangles: usize, limit: usize },
    InvalidPlane,
    Cancelled,
}

impl fmt::Display for SymmetryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidMesh(error) => write!(f, "symmetry check rejected the mesh: {error}"),
            Self::TooLarge { triangles, limit } => write!(
                f,
                "symmetry check limit is {limit} triangles; this mesh has {triangles}"
            ),
            Self::InvalidPlane => write!(f, "mirror plane offset must be finite"),
            Self::Cancelled => write!(f, "symmetry check cancelled"),
        }
    }
}

impl std::error::Error for SymmetryError {}

impl From<Cancelled> for SymmetryError {
    fn from(_: Cancelled) -> Self {
        Self::Cancelled
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct SymmetryReport {
    pub plane: MirrorPlane,
    /// Referenced vertices plus one centroid per triangle.
    pub sample_count: usize,
    pub max_deviation_mm: f64,
    pub mean_deviation_mm: f64,
    pub rms_deviation_mm: f64,
    /// 95th percentile of per-face deviation.
    pub p95_face_deviation_mm: f64,
    /// Face with the largest deviation; ties keep the lowest index.
    pub worst_face: usize,
    /// Largest of each face's corner and centroid deviations, in mesh face order.
    #[serde(skip)]
    pub face_deviation_mm: Vec<f32>,
    #[serde(skip)]
    face_area_mm2: Vec<f64>,
}

impl SymmetryReport {
    /// Area-weighted share of faces whose deviation is within `tolerance_mm`.
    pub fn area_fraction_within(&self, tolerance_mm: f64) -> f64 {
        let total: f64 = self.face_area_mm2.iter().sum();
        if total <= 0. {
            return 0.;
        }
        self.face_area_mm2
            .iter()
            .zip(&self.face_deviation_mm)
            .filter(|(_, d)| f64::from(**d) <= tolerance_mm)
            .map(|(area, _)| area)
            .sum::<f64>()
            / total
    }
}

/// Midpoint of the referenced geometry's extent along `axis`.
pub fn bounds_center_mm(mesh: &Mesh, axis: Axis) -> Result<f64, ValidationError> {
    mesh.validate()?;
    let i = axis.index();
    let (min, max) = mesh
        .triangles
        .iter()
        .flatten()
        .map(|v| mesh.vertices_mm[*v][i])
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| {
            (lo.min(v), hi.max(v))
        });
    Ok((min + max) / 2.)
}

/// Area-weighted surface centroid along `axis`; a zero-area mesh uses bounds.
pub fn surface_centroid_mm(mesh: &Mesh, axis: Axis) -> Result<f64, ValidationError> {
    mesh.validate()?;
    let i = axis.index();
    let (mut weighted, mut total) = (0., 0.);
    for triangle in &mesh.triangles {
        let [a, b, c] = triangle.map(|v| mesh.vertices_mm[v]);
        let area = triangle_area(a, b, c);
        weighted += area * (a[i] + b[i] + c[i]) / 3.;
        total += area;
    }
    if total > 0. {
        Ok(weighted / total)
    } else {
        bounds_center_mm(mesh, axis)
    }
}

fn triangle_area(a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> f64 {
    let n = cross(sub(b, a), sub(c, a));
    (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt() / 2.
}

/// Measures reflected samples against the unmodified surface. The mesh is only read.
pub fn mirror_deviation(
    mesh: &Mesh,
    plane: MirrorPlane,
    mut cancelled: impl FnMut() -> bool,
) -> Result<SymmetryReport, SymmetryError> {
    mesh.validate().map_err(SymmetryError::InvalidMesh)?;
    if mesh.triangles.len() > MAX_SYMMETRY_TRIANGLES {
        return Err(SymmetryError::TooLarge {
            triangles: mesh.triangles.len(),
            limit: MAX_SYMMETRY_TRIANGLES,
        });
    }
    if !plane.offset_mm.is_finite() {
        return Err(SymmetryError::InvalidPlane);
    }
    let tree = TriangleTree::build(&mesh.vertices_mm, &mesh.triangles, &mut cancelled)?;
    let mut vertex_deviation = vec![f64::NAN; mesh.vertices_mm.len()];
    let (mut sum, mut sum_sq, mut max, mut samples) = (0., 0., 0_f64, 0usize);
    let mut record = |d: f64| {
        sum += d;
        sum_sq += d * d;
        max = max.max(d);
        samples += 1;
    };
    for (index, vertex) in mesh.triangles.iter().flatten().enumerate() {
        if index.is_multiple_of(CHECKPOINT_INTERVAL) && cancelled() {
            return Err(SymmetryError::Cancelled);
        }
        if vertex_deviation[*vertex].is_nan() {
            let d = tree
                .distance_sq(plane.reflect(mesh.vertices_mm[*vertex]))
                .sqrt();
            vertex_deviation[*vertex] = d;
            record(d);
        }
    }
    let mut face_deviation = Vec::with_capacity(mesh.triangles.len());
    let mut face_area = Vec::with_capacity(mesh.triangles.len());
    for (face, triangle) in mesh.triangles.iter().enumerate() {
        if face.is_multiple_of(CHECKPOINT_INTERVAL) && cancelled() {
            return Err(SymmetryError::Cancelled);
        }
        let [a, b, c] = triangle.map(|v| mesh.vertices_mm[v]);
        let centroid = std::array::from_fn(|i| (a[i] + b[i] + c[i]) / 3.);
        let d = tree.distance_sq(plane.reflect(centroid)).sqrt();
        record(d);
        let corners = triangle
            .iter()
            .map(|v| vertex_deviation[*v])
            .fold(d, f64::max);
        face_deviation.push(corners);
        face_area.push(triangle_area(a, b, c));
    }
    let worst_face =
        face_deviation.iter().enumerate().fold(
            0,
            |best, (i, d)| if *d > face_deviation[best] { i } else { best },
        );
    let mut sorted = face_deviation.clone();
    sorted.sort_by(f64::total_cmp);
    let p95 = sorted[((sorted.len() - 1) as f64 * 0.95).round() as usize];
    Ok(SymmetryReport {
        plane,
        sample_count: samples,
        max_deviation_mm: max,
        mean_deviation_mm: sum / samples as f64,
        rms_deviation_mm: (sum_sq / samples as f64).sqrt(),
        p95_face_deviation_mm: p95,
        worst_face,
        face_deviation_mm: face_deviation.iter().map(|d| *d as f32).collect(),
        face_area_mm2: face_area,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Closed axis-aligned box from `min` to `max`.
    fn cuboid(min: [f64; 3], max: [f64; 3]) -> Mesh {
        let vertices = (0..8)
            .map(|bits| std::array::from_fn(|i| if bits & (1 << i) == 0 { min[i] } else { max[i] }))
            .collect();
        let quads = [
            [0, 2, 3, 1],
            [4, 5, 7, 6],
            [0, 1, 5, 4],
            [2, 6, 7, 3],
            [0, 4, 6, 2],
            [1, 3, 7, 5],
        ];
        let triangles = quads
            .iter()
            .flat_map(|[a, b, c, d]| [[*a, *b, *c], [*a, *c, *d]])
            .collect();
        Mesh::single_object(vertices, triangles)
    }

    #[test]
    fn centred_box_is_symmetric_on_every_axis_and_source_is_unchanged() {
        let mesh = cuboid([0., 0., 0.], [20., 10., 6.]);
        let before = mesh.vertices_mm.clone();
        for axis in Axis::ALL {
            let offset = bounds_center_mm(&mesh, axis).expect("valid box");
            let centroid = surface_centroid_mm(&mesh, axis).expect("valid box");
            assert!((offset - centroid).abs() < 1e-12);
            let report = mirror_deviation(
                &mesh,
                MirrorPlane {
                    axis,
                    offset_mm: offset,
                },
                || false,
            )
            .expect("analysis completes");
            assert!(
                report.max_deviation_mm < 1e-9,
                "{axis:?}: {}",
                report.max_deviation_mm
            );
            assert_eq!(report.sample_count, 8 + 12);
            assert_eq!(report.face_deviation_mm.len(), 12);
            assert_eq!(report.area_fraction_within(1e-9), 1.);
        }
        assert_eq!(mesh.vertices_mm, before);
    }

    #[test]
    fn offset_plane_reports_known_deviation_and_localises_worst_faces() {
        let mesh = cuboid([0., 0., 0.], [20., 10., 6.]);
        // Reflecting about x = 12 moves the box to [4, 24]; the x = 0 face lands 4 mm out.
        let plane = MirrorPlane {
            axis: Axis::X,
            offset_mm: 12.,
        };
        let report = mirror_deviation(&mesh, plane, || false).expect("analysis completes");
        assert!((report.max_deviation_mm - 4.).abs() < 1e-9);
        let worst = mesh.triangles[report.worst_face].map(|v| mesh.vertices_mm[v][0]);
        assert!(worst.contains(&0.) || worst.contains(&20.));
        assert!(report.area_fraction_within(4.) == 1.);
        assert!(report.area_fraction_within(0.5) < 1.);
        assert!(
            report.mean_deviation_mm > 0. && report.rms_deviation_mm >= report.mean_deviation_mm
        );
    }

    #[test]
    fn asymmetric_ledge_differs_by_axis() {
        let mut mesh = cuboid([0., 0., 0.], [10., 10., 10.]);
        // Pulling one top corner outward breaks the X mirror symmetry.
        mesh.vertices_mm[7] = [14., 13., 10.];
        let x = mirror_deviation(
            &mesh,
            MirrorPlane {
                axis: Axis::X,
                offset_mm: surface_centroid_mm(&mesh, Axis::X).unwrap(),
            },
            || false,
        )
        .expect("x analysis");
        assert!(x.max_deviation_mm > 1.);
        assert!(x.p95_face_deviation_mm <= x.max_deviation_mm);
    }

    #[test]
    fn invalid_inputs_and_cancellation_fail_with_typed_errors() {
        let mesh = cuboid([0., 0., 0.], [1., 1., 1.]);
        let nan = MirrorPlane {
            axis: Axis::Y,
            offset_mm: f64::NAN,
        };
        assert!(matches!(
            mirror_deviation(&mesh, nan, || false),
            Err(SymmetryError::InvalidPlane)
        ));
        let plane = MirrorPlane {
            axis: Axis::Y,
            offset_mm: 0.5,
        };
        for stop_at in [1, 2, 3] {
            let mut calls = 0;
            let result = mirror_deviation(&mesh, plane, || {
                calls += 1;
                calls == stop_at
            });
            assert!(matches!(result, Err(SymmetryError::Cancelled)));
        }
        let empty = Mesh::single_object(vec![[0.; 3]], Vec::new());
        assert!(matches!(
            mirror_deviation(&empty, plane, || false),
            Err(SymmetryError::InvalidMesh(_))
        ));
    }
}

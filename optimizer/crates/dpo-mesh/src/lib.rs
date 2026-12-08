//! Non-destructive topology inspection. No welding tolerance or repairs are applied.
pub mod bodies;
pub mod boolean;
mod identity;
pub mod loads;
mod nearest;
pub mod primitives;
pub mod symmetry;
use dpo_core::{Bounds, ValidationError, MAX_COORDINATE_MM};
pub use identity::{geometry_sha256, validate_face_sets};
use serde::Serialize;
use std::collections::{BTreeMap, HashMap, HashSet};

#[derive(Clone, Debug, Serialize)]
pub struct ObjectGroup {
    pub name: String,
    pub first_triangle: usize,
    pub triangle_count: usize,
}

#[derive(Clone, Debug)]
pub struct Mesh {
    pub vertices_mm: Vec<[f64; 3]>,
    pub triangles: Vec<[usize; 3]>,
    pub objects: Vec<ObjectGroup>,
}

impl Mesh {
    pub fn single_object(vertices_mm: Vec<[f64; 3]>, triangles: Vec<[usize; 3]>) -> Self {
        let triangle_count = triangles.len();
        Self {
            vertices_mm,
            triangles,
            objects: vec![ObjectGroup {
                name: "model".into(),
                first_triangle: 0,
                triangle_count,
            }],
        }
    }

    pub fn validate(&self) -> Result<(), ValidationError> {
        if self.vertices_mm.is_empty() || self.triangles.is_empty() {
            return Err(ValidationError("mesh has no triangles".into()));
        }
        if self
            .vertices_mm
            .iter()
            .flatten()
            .any(|v| !v.is_finite() || v.abs() > MAX_COORDINATE_MM)
        {
            return Err(ValidationError(
                "mesh coordinates are non-finite or out of range".into(),
            ));
        }
        if self
            .triangles
            .iter()
            .flatten()
            .any(|i| *i >= self.vertices_mm.len())
        {
            return Err(ValidationError(
                "triangle references an invalid vertex".into(),
            ));
        }
        let mut offset = 0usize;
        for object in &self.objects {
            if object.first_triangle != offset {
                return Err(ValidationError("invalid object triangle range".into()));
            }
            offset = offset
                .checked_add(object.triangle_count)
                .ok_or_else(|| ValidationError("object range overflow".into()))?;
        }
        if offset != self.triangles.len() {
            return Err(ValidationError(
                "object ranges do not cover the mesh".into(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Serialize)]
pub struct ComponentReport {
    pub triangle_count: usize,
    pub closed_and_consistently_oriented: bool,
    pub inward_winding: bool,
    pub signed_volume_mm3: Option<f64>,
}

#[derive(Debug, Serialize)]
pub struct MeshReport {
    pub vertex_count: usize,
    pub triangle_count: usize,
    pub objects: Vec<ObjectGroup>,
    pub bounds_mm: Bounds,
    pub dimensions_mm: [f64; 3],
    pub surface_area_mm2: f64,
    /// Oriented-shell volume only; nesting and intersections are not checked.
    pub volume_mm3: Option<f64>,
    pub boundary_edges: usize,
    pub non_manifold_edges: usize,
    pub inconsistent_winding_edges: usize,
    pub degenerate_triangles: usize,
    pub duplicate_triangles: usize,
    pub components: Vec<ComponentReport>,
    pub warnings: Vec<String>,
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    std::array::from_fn(|i| a[i] - b[i])
}
fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a.iter().zip(b).map(|(a, b)| a * b).sum()
}

struct DisjointSet(Vec<usize>);
impl DisjointSet {
    fn root(&mut self, mut i: usize) -> usize {
        while self.0[i] != i {
            self.0[i] = self.0[self.0[i]];
            i = self.0[i];
        }
        i
    }
    fn join(&mut self, a: usize, b: usize) {
        let (a, b) = (self.root(a), self.root(b));
        self.0[a.max(b)] = a.min(b);
    }
}

pub fn inspect(mesh: &Mesh) -> Result<MeshReport, ValidationError> {
    mesh.validate()?;
    // Ignore unused OBJ vertices when computing the actual surface envelope.
    let first = mesh.vertices_mm[mesh.triangles[0][0]];
    let mut bounds = Bounds {
        min: first,
        max: first,
    };
    let mut edges: HashMap<(usize, usize), Vec<(usize, bool)>> = HashMap::new();
    let mut faces = HashSet::new();
    let mut invalid_faces = HashSet::new();
    let mut area = 0.0;
    let mut degenerate = 0;
    let mut duplicates = 0;
    for (index, triangle) in mesh.triangles.iter().enumerate() {
        let [a, b, c] = triangle.map(|i| mesh.vertices_mm[i]);
        for vertex in [a, b, c] {
            for (i, coordinate) in vertex.iter().enumerate() {
                bounds.min[i] = bounds.min[i].min(*coordinate);
                bounds.max[i] = bounds.max[i].max(*coordinate);
            }
        }
        let normal = cross(sub(b, a), sub(c, a));
        let face_area = dot(normal, normal).sqrt() / 2.0;
        area += face_area;
        if face_area <= 1e-12 {
            degenerate += 1;
            invalid_faces.insert(index);
        }
        let mut key = *triangle;
        key.sort();
        if !faces.insert(key) {
            duplicates += 1;
            invalid_faces.insert(index);
        }
        for (a, b) in [
            (triangle[0], triangle[1]),
            (triangle[1], triangle[2]),
            (triangle[2], triangle[0]),
        ] {
            edges
                .entry((a.min(b), a.max(b)))
                .or_default()
                .push((index, a < b));
        }
    }
    let mut sets = DisjointSet((0..mesh.triangles.len()).collect());
    let mut boundary_edges = 0;
    let mut non_manifold_edges = 0;
    let mut inconsistent_winding_edges = 0;
    for adjacent in edges.values() {
        for &(index, _) in &adjacent[1..] {
            sets.join(adjacent[0].0, index);
        }
        let bad = match adjacent.len() {
            1 => {
                boundary_edges += 1;
                true
            }
            2 if adjacent[0].1 == adjacent[1].1 => {
                inconsistent_winding_edges += 1;
                true
            }
            2 => false,
            _ => {
                non_manifold_edges += 1;
                true
            }
        };
        if bad {
            invalid_faces.extend(adjacent.iter().map(|(index, _)| *index));
        }
    }
    let mut groups: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for i in 0..mesh.triangles.len() {
        groups.entry(sets.root(i)).or_default().push(i);
    }
    let mut components = Vec::new();
    for indices in groups.values() {
        let valid = indices.iter().all(|i| !invalid_faces.contains(i));
        let origin = mesh.vertices_mm[mesh.triangles[indices[0]][0]];
        let signed_volume = if valid {
            Some(
                indices
                    .iter()
                    .map(|i| {
                        let [a, b, c] =
                            mesh.triangles[*i].map(|j| sub(mesh.vertices_mm[j], origin));
                        dot(a, cross(b, c)) / 6.0
                    })
                    .sum::<f64>(),
            )
        } else {
            None
        };
        components.push(ComponentReport {
            triangle_count: indices.len(),
            closed_and_consistently_oriented: valid,
            inward_winding: signed_volume.is_some_and(|v| v < -1e-12),
            signed_volume_mm3: signed_volume,
        });
    }
    let volume_mm3 = components
        .iter()
        .map(|c| c.signed_volume_mm3.filter(|v| *v > 1e-12))
        .sum::<Option<f64>>();
    let mut warnings = vec!["Self-intersections, shell nesting and vertex manifoldness are not checked; this report does not certify printability.".into()];
    if boundary_edges > 0 {
        warnings.push("Open boundaries detected; no reliable solid volume is available.".into());
    }
    if non_manifold_edges > 0 {
        warnings.push("Non-manifold edges detected.".into());
    }
    if inconsistent_winding_edges > 0 {
        warnings.push("Adjacent triangle winding is inconsistent.".into());
    }
    if degenerate > 0 {
        warnings.push("Zero-area or near-zero-area triangles detected (area <= 1e-12 mm²).".into());
    }
    if duplicates > 0 {
        warnings.push("Duplicate triangles detected.".into());
    }
    if components.iter().any(|c| c.inward_winding) {
        warnings
            .push("An inward-oriented closed shell was detected; no repair was applied.".into());
    }
    if components.len() > 1 {
        warnings.push("Multiple edge-connected components detected; assembly/nesting semantics require review.".into());
    }
    Ok(MeshReport {
        vertex_count: mesh.vertices_mm.len(),
        triangle_count: mesh.triangles.len(),
        objects: mesh.objects.clone(),
        bounds_mm: bounds,
        dimensions_mm: bounds.size(),
        surface_area_mm2: area,
        volume_mm3,
        boundary_edges,
        non_manifold_edges,
        inconsistent_winding_edges,
        degenerate_triangles: degenerate,
        duplicate_triangles: duplicates,
        components,
        warnings,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn tetra() -> Mesh {
        Mesh::single_object(
            vec![[0., 0., 0.], [1., 0., 0.], [0., 1., 0.], [0., 0., 1.]],
            vec![[0, 2, 1], [0, 1, 3], [0, 3, 2], [1, 2, 3]],
        )
    }
    fn sync_count(m: &mut Mesh) {
        m.objects[0].triangle_count = m.triangles.len();
    }

    #[test]
    fn st01_u01_u06_volume_scales_and_is_translation_invariant() {
        for scale in [0.001, 1., 10., 25.4, 1000.] {
            let mut mesh = tetra();
            for vertex in &mut mesh.vertices_mm {
                for value in vertex {
                    *value = *value * scale + 1234.;
                }
            }
            let report = inspect(&mesh).unwrap();
            assert!((report.volume_mm3.unwrap() / (scale.powi(3) / 6.) - 1.).abs() < 1e-8);
            assert_eq!(report.boundary_edges, 0);
        }
    }
    #[test]
    fn st01_u02_inconsistent_and_inward_normals() {
        let mut mesh = tetra();
        mesh.triangles[0].swap(0, 1);
        let report = inspect(&mesh).unwrap();
        assert_eq!(report.inconsistent_winding_edges, 3);
        assert!(report.volume_mm3.is_none());
        mesh.triangles[0].swap(0, 1);
        for triangle in &mut mesh.triangles {
            triangle.swap(0, 1);
        }
        let report = inspect(&mesh).unwrap();
        assert!(report.components[0].inward_winding);
        assert!(report.volume_mm3.is_none());
    }
    #[test]
    fn st01_u03_u05_open_duplicate_and_non_manifold_meshes_have_no_volume() {
        let mut mesh = tetra();
        mesh.triangles.pop();
        sync_count(&mut mesh);
        let report = inspect(&mesh).unwrap();
        assert_eq!(report.boundary_edges, 3);
        assert!(report.volume_mm3.is_none());
        mesh.triangles.push(mesh.triangles[0]);
        sync_count(&mut mesh);
        let report = inspect(&mesh).unwrap();
        assert_eq!(report.duplicate_triangles, 1);
        assert!(report.non_manifold_edges > 0);
        assert!(report.volume_mm3.is_none());
        mesh.triangles.push([0, 0, 1]);
        sync_count(&mut mesh);
        assert_eq!(inspect(&mesh).unwrap().degenerate_triangles, 1);
    }
    #[test]
    fn st01_u04_disconnected_shells() {
        let mut mesh = tetra();
        mesh.vertices_mm
            .extend(tetra().vertices_mm.iter().map(|v| [v[0] + 5., v[1], v[2]]));
        mesh.triangles
            .extend(tetra().triangles.iter().map(|t| t.map(|i| i + 4)));
        sync_count(&mut mesh);
        let report = inspect(&mesh).unwrap();
        assert_eq!(report.components.len(), 2);
        assert!((report.volume_mm3.unwrap() - 1. / 3.).abs() < 1e-12);
    }
    #[test]
    fn invalid_indices_and_coordinates_return_errors() {
        let mut mesh = tetra();
        mesh.triangles[0][0] = usize::MAX;
        assert!(inspect(&mesh).is_err());
        let mut mesh = tetra();
        mesh.vertices_mm[0][0] = f64::NAN;
        assert!(inspect(&mesh).is_err());
    }
}

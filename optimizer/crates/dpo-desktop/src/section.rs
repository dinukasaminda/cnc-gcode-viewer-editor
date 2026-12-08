//! Read-only triangle/plane intersections in the displayed mesh's millimetre frame.
use dpo_mesh::Mesh;

pub use crate::section_live::SectionState;

pub struct Section {
    pub axis: usize,
    pub offset_mm: f64,
    pub geometry: String,
    pub segments: Vec<[[f64; 2]; 2]>,
    pub plot_bounds: Option<[[f64; 2]; 2]>,
    pub coplanar_faces: usize,
    pub cap: crate::section_cap::Cap,
}

#[cfg(test)]
pub fn intersect(
    mesh: &Mesh,
    axis: usize,
    fraction: f64,
    geometry: String,
) -> Result<Section, String> {
    intersect_with_control(mesh, axis, fraction, geometry, || false)
}

pub fn intersect_with_control(
    mesh: &Mesh,
    axis: usize,
    fraction: f64,
    geometry: String,
    mut cancelled: impl FnMut() -> bool,
) -> Result<Section, String> {
    if cancelled() {
        return Err("Section cancelled".into());
    }
    if axis > 2 || !fraction.is_finite() || !(0.0..=1.0).contains(&fraction) {
        return Err("Choose a valid section axis and position".into());
    }
    mesh.validate().map_err(|e| e.to_string())?;
    if mesh.triangles.len() > crate::scene::MAX_DISPLAY_TRIANGLES {
        return Err("Section exceeds the desktop triangle limit".into());
    }
    let mut bounds = [[f64::INFINITY; 3], [f64::NEG_INFINITY; 3]];
    for (index, point) in mesh.vertices_mm.iter().enumerate() {
        if index % 1024 == 0 && cancelled() {
            return Err("Section cancelled".into());
        }
        for a in 0..3 {
            bounds[0][a] = bounds[0][a].min(point[a]);
            bounds[1][a] = bounds[1][a].max(point[a]);
        }
    }
    let offset_mm = bounds[0][axis] + (bounds[1][axis] - bounds[0][axis]) * fraction;
    let mut result = Section {
        axis,
        offset_mm,
        geometry,
        segments: Vec::new(),
        plot_bounds: None,
        coplanar_faces: 0,
        cap: crate::section_cap::Cap::Empty,
    };
    let axes = plane_axes(axis);
    // Absolute coordinate tolerance; these are display intersections, not a solid-section kernel.
    const EPS: f64 = 1e-7;
    for (index, triangle) in mesh.triangles.iter().enumerate() {
        if index % 1024 == 0 && cancelled() {
            return Err("Section cancelled".into());
        }
        let points = triangle.map(|i| mesh.vertices_mm[i]);
        let distances = points.map(|p| p[axis] - offset_mm);
        if distances.iter().all(|d| d.abs() <= EPS) {
            result.coplanar_faces += 1;
            continue;
        }
        let mut hits: Vec<[f64; 2]> = Vec::with_capacity(3);
        let mut add = |p: [f64; 3]| {
            let p = [p[axes[0]], p[axes[1]]];
            if !hits
                .iter()
                .any(|q| (p[0] - q[0]).abs() <= EPS && (p[1] - q[1]).abs() <= EPS)
            {
                hits.push(p);
            }
        };
        for i in 0..3 {
            let j = (i + 1) % 3;
            if distances[i].abs() <= EPS {
                add(points[i]);
            }
            if (distances[i] > EPS && distances[j] < -EPS)
                || (distances[i] < -EPS && distances[j] > EPS)
            {
                let t = distances[i] / (distances[i] - distances[j]);
                add(std::array::from_fn(|a| {
                    points[i][a] + t * (points[j][a] - points[i][a])
                }));
            }
        }
        if hits.len() == 2 {
            let bounds = result.plot_bounds.get_or_insert([hits[0]; 2]);
            for point in &hits {
                for axis in 0..2 {
                    bounds[0][axis] = bounds[0][axis].min(point[axis]);
                    bounds[1][axis] = bounds[1][axis].max(point[axis]);
                }
            }
            result.segments.push([hits[0], hits[1]]);
        }
    }
    result.cap = crate::section_cap::build(&result, bounds, &mut cancelled)?;
    Ok(result)
}

pub fn plane_axes(axis: usize) -> [usize; 2] {
    match axis {
        0 => [1, 2],
        1 => [0, 2],
        _ => [0, 1],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn cube() -> Mesh {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/fixtures/synthetic/cube_20mm.obj");
        dpo_io::import_file(
            &path,
            dpo_core::LengthUnit::Millimetres,
            dpo_io::ImportLimits::default(),
        )
        .unwrap()
        .mesh
    }
    #[test]
    fn cube_sections_have_known_extents_and_perimeter_on_all_axes() {
        let mesh = cube();
        let hash = dpo_optimize::geometry_sha256(&mesh);
        for axis in 0..3 {
            let s = intersect(&mesh, axis, 0.5, "Original".into()).unwrap();
            assert_eq!(s.segments.len(), 8);
            assert_eq!(s.coplanar_faces, 0);
            let length: f64 = s
                .segments
                .iter()
                .map(|[a, b]| (a[0] - b[0]).hypot(a[1] - b[1]))
                .sum();
            assert!((length - 80.).abs() < 1e-9);
            for component in 0..2 {
                let min = s
                    .segments
                    .iter()
                    .flatten()
                    .map(|p| p[component])
                    .fold(f64::INFINITY, f64::min);
                let max = s
                    .segments
                    .iter()
                    .flatten()
                    .map(|p| p[component])
                    .fold(f64::NEG_INFINITY, f64::max);
                assert_eq!(max - min, 20.);
                let bounds = s.plot_bounds.expect("plot bounds");
                assert_eq!([bounds[0][component], bounds[1][component]], [min, max]);
            }
        }
        assert_eq!(dpo_optimize::geometry_sha256(&mesh), hash);
    }
    #[test]
    fn superseded_intersection_stops_without_publishing_partial_segments() {
        let cube = cube();
        let mesh = Mesh::single_object(cube.vertices_mm, cube.triangles.repeat(200));
        let mut checkpoints = 0;
        let result = intersect_with_control(&mesh, 2, 0.5, "cancelled".into(), || {
            checkpoints += 1;
            checkpoints >= 4
        });
        assert_eq!(result.err().as_deref(), Some("Section cancelled"));
        assert_eq!(checkpoints, 4, "cancel during intersection batches");
    }

    #[test]
    fn boundary_planes_report_coplanar_faces_and_invalid_input_is_rejected() {
        let mesh = cube();
        for fraction in [0., 1.] {
            let s = intersect(&mesh, 2, fraction, "Original".into()).unwrap();
            assert_eq!(s.coplanar_faces, 2);
            assert_eq!(s.segments.len(), 4);
            assert!(s.segments.iter().flatten().flatten().all(|v| v.is_finite()));
        }
        for fraction in [f64::NAN, -0.1, 1.1] {
            assert!(intersect(&mesh, 2, fraction, String::new()).is_err());
        }
        assert!(intersect(&mesh, 3, 0.5, String::new()).is_err());
    }
}

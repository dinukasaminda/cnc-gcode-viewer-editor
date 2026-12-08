use crate::extraction;
use crate::{ElementKind, Error, Grid};

fn cube(n: usize) -> Grid {
    Grid {
        origin: [11., -7., 3.],
        voxel_mm: 1.,
        cells: [n; 3],
        kinds: vec![ElementKind::Design; n * n * n],
    }
}

#[test]
fn density_surface_is_closed_manifold_deterministic_and_near_voxel_volume() {
    let grid = cube(12);
    let density = vec![1.; grid.kinds.len()];
    let surface = extraction::smooth_surface(&grid, &density, &|| false).expect("cube surface");
    let report = dpo_mesh::inspect(&surface.mesh).expect("inspection");
    assert_eq!(report.boundary_edges, 0);
    assert_eq!(report.non_manifold_edges, 0);
    assert_eq!(report.inconsistent_winding_edges, 0);
    assert_eq!(report.degenerate_triangles, 0);
    assert!(surface.relative_volume_change.abs() < 0.03);
    assert_eq!(surface.voxel_volume_mm3, 1728.);
    assert_eq!(report.bounds_mm.min, grid.origin);
    assert_eq!(report.bounds_mm.max, grid.origin.map(|v| v + 12.));
    let again = extraction::smooth_surface(&grid, &density, &|| false).expect("repeat");
    assert_eq!(
        dpo_mesh::geometry_sha256(&surface.mesh),
        dpo_mesh::geometry_sha256(&again.mesh)
    );
    assert!(density.iter().all(|d| *d == 1.));
}

#[test]
fn void_and_solid_classes_override_density_and_cavities_stay_open_inside() {
    let mut grid = cube(12);
    let density = vec![1.; grid.kinds.len()];
    for z in 4..8 {
        for y in 4..8 {
            for x in 4..8 {
                let e = grid.element(x, y, z);
                grid.kinds[e] = ElementKind::Void;
            }
        }
    }
    let surface = extraction::smooth_surface(&grid, &density, &|| false).expect("cavity");
    assert_eq!(surface.voxel_volume_mm3, 1728. - 64.);
    let report = dpo_mesh::inspect(&surface.mesh).expect("report");
    assert_eq!(report.components.len(), 2);
    assert!(report.components.iter().any(|c| c.inward_winding));
    let mut grid = cube(8);
    grid.kinds.fill(ElementKind::Solid);
    let solid = extraction::smooth_surface(&grid, &vec![0.; grid.kinds.len()], &|| false)
        .expect("solid override");
    assert_eq!(solid.voxel_volume_mm3, 512.);
}

#[test]
fn malformed_density_budget_empty_and_excessive_volume_change_are_rejected() {
    let grid = cube(4);
    for density in [
        vec![],
        vec![f32::NAN; 64],
        vec![-1.; 64],
        vec![2.; 64],
        vec![0.; 64],
    ] {
        assert!(extraction::smooth_surface(&grid, &density, &|| false).is_err());
    }
    let tiny = cube(1);
    assert!(
        extraction::smooth_surface(&tiny, &[1.], &|| false).is_err(),
        "large rounding loss must be rejected"
    );
    let mut invalid = cube(2);
    invalid.cells[0] = usize::MAX;
    assert!(extraction::smooth_surface(&invalid, &[1.; 8], &|| false).is_err());
    let mut invalid = cube(2);
    invalid.voxel_mm = f64::NAN;
    assert!(extraction::smooth_surface(&invalid, &[1.; 8], &|| false).is_err());
}

#[test]
fn cancellation_during_extraction_discards_output_and_allows_retry() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let grid = cube(8);
    let density = vec![1.; 512];
    for stop in [0, 3, 60] {
        let polls = AtomicUsize::new(0);
        assert!(matches!(
            extraction::smooth_surface(&grid, &density, &|| polls.fetch_add(1, Ordering::Relaxed)
                >= stop),
            Err(Error::Cancelled)
        ));
    }
    extraction::smooth_surface(&grid, &density, &|| false).expect("retry");
}

#[test]
fn highly_fragmented_density_is_bounded_by_the_triangle_budget() {
    let grid = cube(48);
    let density: Vec<_> = (0..grid.kinds.len())
        .map(|e| {
            let p = grid.ijk(e);
            if (p[0] + p[1] + p[2]).is_multiple_of(2) {
                1.
            } else {
                0.
            }
        })
        .collect();
    let error = extraction::smooth_surface(&grid, &density, &|| false)
        .err()
        .expect("bounded extraction");
    assert!(error.to_string().contains("250000"), "{error}");
}

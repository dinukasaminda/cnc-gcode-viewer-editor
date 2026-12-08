//! Solver checks against analytic beams, and SIMP invariants on a cantilever.
use super::*;
use crate::element::unit_stiffness;
use crate::grid::{ElementKind, Grid, Loads};
use crate::solver::{dof_table, solve, Operator};
use dpo_core::{BodyOperation, BodyShape, Load, LoadKind};

const NEVER: &(dyn Fn() -> bool + Sync) = &|| false;

/// A solid bar grid fixed at x = 0 with consistent nodal loads on the x = L face.
pub(crate) fn bar(cells: [usize; 3], h: f64, total: [f64; 3]) -> (Grid, Loads) {
    let grid = Grid {
        origin: [0.; 3],
        voxel_mm: h,
        cells,
        kinds: vec![ElementKind::Solid; cells.iter().product()],
    };
    let nodes = grid.node_count();
    let mut loads = Loads {
        forces: vec![0.; 3 * nodes],
        fixed: vec![false; 3 * nodes],
    };
    // Bilinear consistent weights: ends of each edge carry half a cell's share.
    let weight = |c: usize, n: usize| {
        if c == 0 || c == n {
            0.5 / n as f64
        } else {
            1. / n as f64
        }
    };
    for n in 0..nodes {
        let [i, j, k] = grid.node_ijk(n);
        if i == 0 {
            loads.fixed[3 * n..3 * n + 3].fill(true);
        }
        if i == cells[0] {
            let w = weight(j, cells[1]) * weight(k, cells[2]);
            for (force, t) in loads.forces[3 * n..3 * n + 3].iter_mut().zip(total) {
                *force = t * w;
            }
        }
    }
    (grid, loads)
}

/// Mean displacement of the loaded end along `axis`.
fn tip(cells: [usize; 3], h: f64, total: [f64; 3], nu: f64, e: f64, axis: usize) -> f64 {
    let (grid, loads) = bar(cells, h, total);
    let ke = unit_stiffness(nu);
    let scale = vec![e * h; grid.kinds.len()];
    let dofs = dof_table(&grid);
    let op = Operator {
        grid: &grid,
        ke: &ke,
        dofs: &dofs,
        scale: &scale,
        mask: &loads.fixed,
    };
    let mut u = vec![0.; loads.forces.len()];
    solve(&op, &loads.forces, &mut u, 1e-10, 20_000, NEVER).expect("solve");
    let end: Vec<f64> = (0..grid.node_count())
        .filter(|n| grid.node_ijk(*n)[0] == cells[0])
        .map(|n| u[3 * n + axis])
        .collect();
    end.iter().sum::<f64>() / end.len() as f64
}

#[test]
fn axial_bar_matches_p_l_over_e_a() {
    // 20 mm long, 2 × 2 mm section, E = 1000 MPa, ν = 0: uniform stress is exact.
    let stretch = tip([20, 2, 2], 1., [10., 0., 0.], 0., 1000., 0);
    assert!(
        (stretch - 10. * 20. / (1000. * 4.)).abs() < 1e-6,
        "{stretch}"
    );
}

#[test]
fn cantilever_bending_approaches_euler_bernoulli_with_refinement() {
    // 40 mm cantilever, 4 × 4 mm section, 1 N tip load: P L³ / (3 E I) = 1 mm.
    let fine = -tip([40, 4, 4], 1., [0., 0., -1.], 0.3, 1000., 2);
    let coarse = -tip([20, 2, 2], 2., [0., 0., -1.], 0.3, 1000., 2);
    assert!(fine > 0.75 && fine < 1.05, "fine {fine}");
    assert!(
        coarse < fine,
        "linear hexahedra stiffen when coarse: {coarse} vs {fine}"
    );
}

fn moved(shape: BodyShape, centre: [f64; 3]) -> dpo_mesh::Mesh {
    let mut mesh = dpo_mesh::primitives::shape_mesh(&shape).expect("shape");
    for p in &mut mesh.vertices_mm {
        *p = std::array::from_fn(|i| p[i] + centre[i]);
    }
    mesh
}

/// Faces of `mesh` whose vertices all have coordinate `axis` equal to `value`.
fn face_set(mesh: &dpo_mesh::Mesh, name: &str, axis: usize, value: f64) -> dpo_core::FaceSet {
    dpo_core::FaceSet {
        name: name.into(),
        geometry_sha256: dpo_mesh::geometry_sha256(mesh),
        triangle_count: mesh.triangles.len() as u32,
        faces: (0..mesh.triangles.len() as u32)
            .filter(|f| {
                mesh.triangles[*f as usize]
                    .iter()
                    .all(|v| mesh.vertices_mm[*v][axis] == value)
            })
            .collect(),
    }
}

/// A 30 × 10 × 4 mm plate fixed at x = 0 with 10 N down on its x = 30 face.
pub(crate) fn plate() -> (dpo_mesh::Mesh, Vec<dpo_core::FaceSet>, LoadCase) {
    let mesh = moved(
        BodyShape::Box {
            size_mm: [30., 10., 4.],
        },
        [15., 5., 2.],
    );
    let sets = vec![
        face_set(&mesh, "Wall", 0, 0.),
        face_set(&mesh, "Tip", 0, 30.),
    ];
    let case = LoadCase {
        fixed: vec!["Wall".into()],
        loads: vec![Load {
            face_set: "Tip".into(),
            applied: LoadKind::Force {
                newtons: [0., 0., -10.],
            },
        }],
        ..LoadCase::new("Tip load")
    };
    (mesh, sets, case)
}

fn settings() -> Settings {
    Settings {
        volume_fraction: 0.4,
        voxel_mm: 1.,
        min_member_mm: 1.5,
        max_iterations: 25,
        ..Settings::default()
    }
}

#[test]
fn simp_meets_the_volume_target_lowers_compliance_and_stays_symmetric() {
    let (mesh, sets, case) = plate();
    let problem = Problem {
        mesh: &mesh,
        face_sets: &sets,
        load_case: &case,
        regions: &[],
        settings: settings(),
    };
    let mut reports = Vec::new();
    let outcome = optimize(
        &problem,
        |p| {
            reports.push(p);
            true
        },
        NEVER,
    )
    .expect("optimize");
    assert_eq!(outcome.grid.cells, [30, 10, 4]);
    assert!(
        (outcome.volume_fraction - 0.4).abs() < 0.01,
        "{}",
        outcome.volume_fraction
    );
    assert!(
        outcome.history.last().expect("history") < &outcome.history[0],
        "{:?}",
        outcome.history
    );
    assert_eq!(reports.len(), outcome.iterations);
    assert!(outcome.compliance_nmm > 0. && outcome.max_displacement_mm > 0.);
    // Supports and loaded faces keep a solid skin.
    let g = &outcome.grid;
    for j in 0..10 {
        for k in 0..4 {
            assert_eq!(g.kinds[g.element(0, j, k)], ElementKind::Solid);
            assert_eq!(g.kinds[g.element(29, j, k)], ElementKind::Solid);
        }
    }
    // Mirror symmetry about y = 5 mm.
    for e in 0..g.kinds.len() {
        let [i, j, k] = g.ijk(e);
        let mirror = g.element(i, 9 - j, k);
        assert!(
            (outcome.density[e] - outcome.density[mirror]).abs() < 1e-3,
            "{e}"
        );
    }
    let report = dpo_mesh::inspect(&outcome.mesh).expect("surface");
    assert_eq!(report.boundary_edges, 0, "closed voxel surface");
    assert!(outcome.solid_volume_mm3 > 0. && outcome.solid_volume_mm3 < 1200.);
}

#[test]
fn keep_regions_bounding_boxes_and_bad_requests() {
    let (mesh, sets, case) = plate();
    let hole = Region {
        role: RegionRole::KeepEmpty,
        body: dpo_core::BodyFeature {
            name: "Bolt access".into(),
            shape: BodyShape::Cylinder {
                diameter_mm: 4.,
                height_mm: 10.,
            },
            operation: BodyOperation::Subtract,
            center_mm: [15., 5., 2.],
            rotation_deg: [0.; 3],
        },
    };
    let regions = [hole];
    let problem = Problem {
        mesh: &mesh,
        face_sets: &sets,
        load_case: &case,
        regions: &regions,
        settings: Settings {
            max_iterations: 3,
            ..settings()
        },
    };
    let outcome = optimize(&problem, |_| true, NEVER).expect("optimize");
    let g = &outcome.grid;
    let centre = g.element(15, 5, 2);
    assert_eq!(g.kinds[centre], ElementKind::Void);
    assert_eq!(outcome.density[centre], 0.);

    let boxed = Problem {
        settings: Settings {
            design_space: DesignSpace::BoundingBox { margin_mm: 2. },
            max_iterations: 2,
            ..settings()
        },
        ..problem
    };
    let outcome = optimize(&boxed, |_| true, NEVER).expect("block");
    assert_eq!(
        outcome.grid.cells,
        [34, 14, 8],
        "a 2 mm margin on every side"
    );

    let bad = Problem {
        settings: Settings {
            volume_fraction: 1.5,
            ..settings()
        },
        ..boxed
    };
    assert!(matches!(
        optimize(&bad, |_| true, NEVER),
        Err(Error::Request(_))
    ));
    let stop = Problem {
        settings: settings(),
        ..bad
    };
    assert_eq!(
        optimize(&stop, |_| false, NEVER).err(),
        Some(Error::Cancelled)
    );
    assert_eq!(
        optimize(&stop, |_| true, &|| true).err(),
        Some(Error::Cancelled)
    );
}

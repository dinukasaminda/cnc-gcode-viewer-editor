//! Density isosurface using six consistently split tetrahedra per padded cell.
//! Independently implemented from the linear-cell contouring method described in
//! https://book.vtk.org/en/latest/VTKBook/06Chapter6.html (no copied case table).
use crate::{ElementKind, Error, Grid, MAX_CELLS_PER_AXIS, MAX_ELEMENTS};
use dpo_mesh::{boolean, Mesh};
use std::collections::HashMap;

pub const MAX_SURFACE_TRIANGLES: usize = 250_000;
/// Reject large reconstruction changes; refine the optimization grid instead.
pub const MAX_VOLUME_CHANGE: f64 = 0.20;
const CORNERS: [[usize; 3]; 8] = [
    [0, 0, 0],
    [1, 0, 0],
    [0, 1, 0],
    [1, 1, 0],
    [0, 0, 1],
    [1, 0, 1],
    [0, 1, 1],
    [1, 1, 1],
];
const TETS: [[usize; 4]; 6] = [
    [0, 1, 3, 7],
    [0, 3, 2, 7],
    [0, 2, 6, 7],
    [0, 6, 4, 7],
    [0, 4, 5, 7],
    [0, 5, 1, 7],
];

pub struct Surface {
    pub mesh: Mesh,
    pub volume_mm3: f64,
    pub voxel_volume_mm3: f64,
    pub relative_volume_change: f64,
}

#[derive(Clone, Copy)]
struct Sample {
    id: usize,
    point: [f64; 3],
    density: f64,
}

struct Builder {
    vertices: Vec<[f64; 3]>,
    triangles: Vec<[usize; 3]>,
    edges: HashMap<(usize, usize), usize>,
}

impl Builder {
    fn crossing(&mut self, a: Sample, b: Sample) -> usize {
        let (a, b) = if a.id < b.id { (a, b) } else { (b, a) };
        *self.edges.entry((a.id, b.id)).or_insert_with(|| {
            let t = (0.5 - a.density) / (b.density - a.density);
            self.vertices.push(std::array::from_fn(|i| {
                a.point[i] + t * (b.point[i] - a.point[i])
            }));
            self.vertices.len() - 1
        })
    }

    fn tetrahedron(&mut self, samples: [Sample; 4]) -> Result<(), Error> {
        let inside: Vec<_> = samples
            .iter()
            .copied()
            .filter(|s| s.density > 0.5)
            .collect();
        let outside: Vec<_> = samples
            .iter()
            .copied()
            .filter(|s| s.density < 0.5)
            .collect();
        if inside.is_empty() || outside.is_empty() {
            return Ok(());
        }
        let outward: [f64; 3] = std::array::from_fn(|i| {
            outside.iter().map(|s| s.point[i]).sum::<f64>() / outside.len() as f64
                - inside.iter().map(|s| s.point[i]).sum::<f64>() / inside.len() as f64
        });
        let polygon = if inside.len() == 2 {
            vec![
                self.crossing(inside[0], outside[0]),
                self.crossing(inside[0], outside[1]),
                self.crossing(inside[1], outside[1]),
                self.crossing(inside[1], outside[0]),
            ]
        } else {
            let (single, others) = if inside.len() == 1 {
                (inside[0], &outside)
            } else {
                (outside[0], &inside)
            };
            others
                .iter()
                .map(|other| self.crossing(single, *other))
                .collect()
        };
        for i in 1..polygon.len() - 1 {
            if self.triangles.len() >= MAX_SURFACE_TRIANGLES {
                return Err(Error::Request(
                    "smooth surface exceeds 250000 triangles; use a coarser grid".into(),
                ));
            }
            let mut face = [polygon[0], polygon[i], polygon[i + 1]];
            let [a, b, c] = face.map(|index| self.vertices[index]);
            let u: [f64; 3] = std::array::from_fn(|axis| b[axis] - a[axis]);
            let v: [f64; 3] = std::array::from_fn(|axis| c[axis] - a[axis]);
            let n = [
                u[1] * v[2] - u[2] * v[1],
                u[2] * v[0] - u[0] * v[2],
                u[0] * v[1] - u[1] * v[0],
            ];
            if n.iter().zip(outward).map(|(n, d)| n * d).sum::<f64>() < 0. {
                face.swap(1, 2);
            }
            self.triangles.push(face);
        }
        Ok(())
    }
}

/// Reconstruct density 0.5 with a zero-density exterior collar. Solid and void
/// classes override supplied densities. Exactly 0.5 follows the voxel rule (solid)
/// with a small scalar bias to avoid collapsed contours at lattice vertices.
/// This changes the voxel boundary, including support skins; voxel solver results
/// do not validate the extracted surface. Region permission checks are a caller duty.
/// Returns only closed edge/vertex-manifold output within 20% of thresholded volume.
pub fn smooth_surface(
    grid: &Grid,
    density: &[f32],
    cancelled: &(dyn Fn() -> bool + Sync),
) -> Result<Surface, Error> {
    let check = || {
        if cancelled() {
            Err(Error::Cancelled)
        } else {
            Ok(())
        }
    };
    check()?;
    if grid
        .cells
        .iter()
        .any(|n| *n == 0 || *n > MAX_CELLS_PER_AXIS)
        || grid.cells.iter().product::<usize>() > 4 * MAX_ELEMENTS
        || !grid.voxel_mm.is_finite()
        || !(0.05..=100.).contains(&grid.voxel_mm)
        || grid.origin.iter().any(|v| !v.is_finite())
    {
        return Err(Error::Request("invalid extraction grid".into()));
    }
    let count = grid.cells.iter().product::<usize>();
    if grid.kinds.len() != count
        || density.len() != count
        || density
            .iter()
            .any(|v| !v.is_finite() || !(0.0..=1.0).contains(v))
    {
        return Err(Error::Request(
            "density array does not match the grid or contains invalid values".into(),
        ));
    }
    let values: Vec<_> = grid
        .kinds
        .iter()
        .zip(density)
        .map(|(kind, value)| match kind {
            ElementKind::Void => 0.,
            ElementKind::Solid => 1.,
            ElementKind::Design => f64::from(*value),
        })
        .collect();
    let voxel_volume_mm3 =
        values.iter().filter(|v| **v >= 0.5).count() as f64 * grid.voxel_mm.powi(3);
    if voxel_volume_mm3 == 0. {
        return Err(Error::Request("no solid voxels to extract".into()));
    }
    let dimensions = grid.cells.map(|v| v + 2);
    let sample = |p: [usize; 3]| {
        let d = if (0..3).all(|a| p[a] > 0 && p[a] <= grid.cells[a]) {
            values[grid.element(p[0] - 1, p[1] - 1, p[2] - 1)]
        } else {
            0.
        };
        Sample {
            id: p[0] + dimensions[0] * (p[1] + dimensions[1] * p[2]),
            point: std::array::from_fn(|a| grid.origin[a] + (p[a] as f64 - 0.5) * grid.voxel_mm),
            density: if (d - 0.5).abs() < 1e-6 {
                if d >= 0.5 {
                    0.500001
                } else {
                    0.499999
                }
            } else {
                d
            },
        }
    };
    let mut builder = Builder {
        vertices: Vec::new(),
        triangles: Vec::new(),
        edges: HashMap::new(),
    };
    for z in 0..=grid.cells[2] {
        for y in 0..=grid.cells[1] {
            check()?;
            for x in 0..=grid.cells[0] {
                let samples =
                    CORNERS.map(|offset| sample([x + offset[0], y + offset[1], z + offset[2]]));
                if samples.iter().all(|s| s.density < 0.5)
                    || samples.iter().all(|s| s.density > 0.5)
                {
                    continue;
                }
                for tet in TETS {
                    builder.tetrahedron(tet.map(|i| samples[i]))?;
                }
            }
        }
    }
    check()?;
    let mesh = Mesh::single_object(builder.vertices, builder.triangles);
    validate_surface(&mesh, cancelled)?;
    let volume_mm3 = boolean::signed_volume(&mesh);
    let relative_volume_change = (volume_mm3 - voxel_volume_mm3) / voxel_volume_mm3;
    if relative_volume_change.abs() > MAX_VOLUME_CHANGE {
        return Err(Error::Request(format!(
            "surface volume differs from voxels by {:.1}%; refine the grid (limit 20%)",
            relative_volume_change * 100.
        )));
    }
    check()?;
    Ok(Surface {
        mesh,
        volume_mm3,
        voxel_volume_mm3,
        relative_volume_change,
    })
}

/// Validate extracted or restored indexed geometry without claiming physical validity.
pub fn validate_surface(mesh: &Mesh, cancelled: &(dyn Fn() -> bool + Sync)) -> Result<(), Error> {
    if cancelled() {
        return Err(Error::Cancelled);
    }
    if mesh.triangles.len() > MAX_SURFACE_TRIANGLES
        || mesh.vertices_mm.len() > 3 * MAX_SURFACE_TRIANGLES
    {
        return Err(Error::Request("surface exceeds geometry budget".into()));
    }
    mesh.validate()?;
    boolean::check_solid(mesh, "extracted surface")?;
    vertex_manifold(mesh, cancelled)
}

/// Each vertex's link must be a single cycle; edge checks alone miss point contacts.
fn vertex_manifold(mesh: &Mesh, cancelled: &(dyn Fn() -> bool + Sync)) -> Result<(), Error> {
    let mut links = vec![Vec::new(); mesh.vertices_mm.len()];
    for [a, b, c] in &mesh.triangles {
        links[*a].push((*b, *c));
        links[*b].push((*c, *a));
        links[*c].push((*a, *b));
    }
    for (index, edges) in links.iter().enumerate() {
        if index % 1024 == 0 && cancelled() {
            return Err(Error::Cancelled);
        }
        let mut adjacent: HashMap<usize, Vec<usize>> = HashMap::new();
        for (a, b) in edges {
            adjacent.entry(*a).or_default().push(*b);
            adjacent.entry(*b).or_default().push(*a);
        }
        if adjacent.is_empty() || adjacent.values().any(|v| v.len() != 2) {
            return Err(Error::Request(
                "extraction has a non-manifold vertex".into(),
            ));
        }
        let start = edges[0].0;
        let (mut previous, mut current, mut visited) = (start, adjacent[&start][0], 1);
        while current != start && visited <= adjacent.len() {
            let next = &adjacent[&current];
            let following = if next[0] == previous {
                next[1]
            } else {
                next[0]
            };
            previous = current;
            current = following;
            visited += 1;
        }
        if visited != adjacent.len() {
            return Err(Error::Request(
                "extraction has touching surface fans".into(),
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_closed_fans_sharing_only_one_vertex_are_rejected() {
        let mesh = Mesh::single_object(
            vec![[0.; 3]; 7],
            vec![
                [0, 1, 2],
                [0, 3, 1],
                [0, 2, 3],
                [1, 3, 2],
                [0, 4, 5],
                [0, 6, 4],
                [0, 5, 6],
                [4, 6, 5],
            ],
        );
        assert!(vertex_manifold(&mesh, &|| false).is_err());
    }
}

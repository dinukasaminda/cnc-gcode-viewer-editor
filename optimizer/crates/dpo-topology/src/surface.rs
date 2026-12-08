//! Closed voxel boundary surface of solid elements.
//!
//! Every solid face next to a non-solid neighbour (or the grid edge) becomes two
//! outward triangles on shared grid nodes. The result encloses exactly the solid
//! voxels; voxels touching only along an edge or corner share those vertices.
use crate::grid::Grid;
use dpo_mesh::Mesh;
use std::collections::HashMap;

/// (axis, side, four node offsets counter-clockwise seen from outside).
const FACES: [(usize, usize, [[usize; 3]; 4]); 6] = [
    (0, 0, [[0, 0, 0], [0, 0, 1], [0, 1, 1], [0, 1, 0]]),
    (0, 1, [[1, 0, 0], [1, 1, 0], [1, 1, 1], [1, 0, 1]]),
    (1, 0, [[0, 0, 0], [1, 0, 0], [1, 0, 1], [0, 0, 1]]),
    (1, 1, [[0, 1, 0], [0, 1, 1], [1, 1, 1], [1, 1, 0]]),
    (2, 0, [[0, 0, 0], [0, 1, 0], [1, 1, 0], [1, 0, 0]]),
    (2, 1, [[0, 0, 1], [1, 0, 1], [1, 1, 1], [0, 1, 1]]),
];

pub(crate) fn voxel_surface(grid: &Grid, solid: &[bool]) -> Mesh {
    let mut index: HashMap<usize, usize> = HashMap::new();
    let mut vertices = Vec::new();
    let mut triangles = Vec::new();
    let solid_at = |c: [isize; 3]| {
        (0..3).all(|a| c[a] >= 0 && (c[a] as usize) < grid.cells[a])
            && solid[grid.element(c[0] as usize, c[1] as usize, c[2] as usize)]
    };
    for (e, is_solid) in solid.iter().enumerate() {
        if !is_solid {
            continue;
        }
        let c = grid.ijk(e);
        for (axis, side, corners) in FACES {
            let mut neighbour = c.map(|v| v as isize);
            neighbour[axis] += if side == 1 { 1 } else { -1 };
            if solid_at(neighbour) {
                continue;
            }
            let ids = corners.map(|o| {
                let node = grid.node(c[0] + o[0], c[1] + o[1], c[2] + o[2]);
                *index.entry(node).or_insert_with(|| {
                    vertices.push(grid.node_position(node));
                    vertices.len() - 1
                })
            });
            triangles.push([ids[0], ids[1], ids[2]]);
            triangles.push([ids[0], ids[2], ids[3]]);
        }
    }
    let mut mesh = Mesh::single_object(vertices, triangles);
    mesh.objects[0].name = "Topology result".into();
    mesh
}

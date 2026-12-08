//! Closed, outward-wound primitive meshes for body features.
//!
//! Shapes are built centred on the origin with their axis along Z, then rotated
//! about X, Y and Z and moved to the feature centre. Round shapes use chords of
//! about 1 mm (24–96 segments, a multiple of four so the extremes lie on axes).
use crate::Mesh;
use dpo_core::{BodyFeature, BodyShape, ValidationError};
use std::f64::consts::PI;

/// Segments used around a circle of `diameter_mm`.
pub fn circle_segments(diameter_mm: f64) -> usize {
    let chords = (PI * diameter_mm).ceil().clamp(24., 96.) as usize;
    chords.div_ceil(4) * 4
}

fn ring(radius: f64, segments: usize, z: f64) -> Vec<[f64; 3]> {
    (0..segments)
        .map(|i| {
            let angle = 2. * PI * i as f64 / segments as f64;
            [radius * angle.cos(), radius * angle.sin(), z]
        })
        .collect()
}

fn square(half: [f64; 2], z: f64) -> Vec<[f64; 3]> {
    vec![
        [-half[0], -half[1], z],
        [half[0], -half[1], z],
        [half[0], half[1], z],
        [-half[0], half[1], z],
    ]
}

/// A prism over a convex ring (counter-clockwise from +Z) with fan caps.
fn prism(ring: &[[f64; 3]], height: f64) -> Mesh {
    let n = ring.len();
    let mut vertices = Vec::with_capacity(2 * n + 2);
    vertices.extend(ring.iter().map(|p| [p[0], p[1], -height / 2.]));
    vertices.extend(ring.iter().map(|p| [p[0], p[1], height / 2.]));
    let (bottom, top) = (2 * n, 2 * n + 1);
    vertices.push([0., 0., -height / 2.]);
    vertices.push([0., 0., height / 2.]);
    let mut triangles = Vec::with_capacity(4 * n);
    for i in 0..n {
        let j = (i + 1) % n;
        triangles.push([bottom, j, i]);
        triangles.push([top, n + i, n + j]);
        triangles.push([i, j, n + j]);
        triangles.push([i, n + j, n + i]);
    }
    Mesh::single_object(vertices, triangles)
}

/// A tube between an outer and inner ring with matching angular order.
fn tube(outer: &[[f64; 3]], inner: &[[f64; 3]], height: f64) -> Mesh {
    let n = outer.len();
    let mut vertices = Vec::with_capacity(4 * n);
    for (ring, z) in [
        (outer, -height / 2.),
        (outer, height / 2.),
        (inner, -height / 2.),
        (inner, height / 2.),
    ] {
        vertices.extend(ring.iter().map(|p| [p[0], p[1], z]));
    }
    let (ob, ot, ib, it) = (0, n, 2 * n, 3 * n);
    let mut triangles = Vec::with_capacity(8 * n);
    for i in 0..n {
        let j = (i + 1) % n;
        // Outer wall faces out, inner wall faces the axis.
        triangles.push([ob + i, ob + j, ot + j]);
        triangles.push([ob + i, ot + j, ot + i]);
        triangles.push([ib + i, it + j, ib + j]);
        triangles.push([ib + i, it + i, it + j]);
        // Top annulus faces +Z, bottom annulus −Z.
        triangles.push([ot + i, ot + j, it + j]);
        triangles.push([ot + i, it + j, it + i]);
        triangles.push([ob + i, ib + j, ob + j]);
        triangles.push([ob + i, ib + i, ib + j]);
    }
    Mesh::single_object(vertices, triangles)
}

fn sphere(radius: f64) -> Mesh {
    let n = circle_segments(2. * radius);
    let bands = n / 2;
    let mut vertices = vec![[0., 0., radius], [0., 0., -radius]];
    for k in 1..bands {
        let polar = PI * k as f64 / bands as f64;
        vertices.extend(ring(radius * polar.sin(), n, radius * polar.cos()));
    }
    let at = |band: usize, i: usize| 2 + (band - 1) * n + i % n;
    let mut triangles = Vec::with_capacity(2 * n * bands);
    for i in 0..n {
        triangles.push([0, at(1, i), at(1, i + 1)]);
        triangles.push([1, at(bands - 1, i + 1), at(bands - 1, i)]);
        for band in 1..bands - 1 {
            let (upper, lower) = (band, band + 1);
            triangles.push([at(upper, i), at(lower, i), at(lower, i + 1)]);
            triangles.push([at(upper, i), at(lower, i + 1), at(upper, i + 1)]);
        }
    }
    Mesh::single_object(vertices, triangles)
}

/// The shape centred on the origin, axis along Z.
pub fn shape_mesh(shape: &BodyShape) -> Result<Mesh, ValidationError> {
    shape.validate()?;
    Ok(match *shape {
        BodyShape::Box { size_mm } => {
            prism(&square([size_mm[0] / 2., size_mm[1] / 2.], 0.), size_mm[2])
        }
        BodyShape::Cylinder {
            diameter_mm,
            height_mm,
        } => prism(
            &ring(diameter_mm / 2., circle_segments(diameter_mm), 0.),
            height_mm,
        ),
        BodyShape::Sphere { diameter_mm } => sphere(diameter_mm / 2.),
        BodyShape::HollowBox { size_mm, wall_mm } => {
            let half = [size_mm[0] / 2., size_mm[1] / 2.];
            let inner = [half[0] - wall_mm, half[1] - wall_mm];
            tube(&square(half, 0.), &square(inner, 0.), size_mm[2])
        }
        BodyShape::HollowCylinder {
            outer_diameter_mm,
            inner_diameter_mm,
            height_mm,
        } => {
            let n = circle_segments(outer_diameter_mm);
            tube(
                &ring(outer_diameter_mm / 2., n, 0.),
                &ring(inner_diameter_mm / 2., n, 0.),
                height_mm,
            )
        }
    })
}

/// Exact sine and cosine for multiples of 90° so axis-aligned turns stay exact.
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

/// Rotation about X, then Y, then Z, as a row-major matrix.
pub fn rotation_matrix(rotation_deg: [f64; 3]) -> [[f64; 3]; 3] {
    let (sx, cx) = sin_cos(rotation_deg[0]);
    let (sy, cy) = sin_cos(rotation_deg[1]);
    let (sz, cz) = sin_cos(rotation_deg[2]);
    let rx = [[1., 0., 0.], [0., cx, -sx], [0., sx, cx]];
    let ry = [[cy, 0., sy], [0., 1., 0.], [-sy, 0., cy]];
    let rz = [[cz, -sz, 0.], [sz, cz, 0.], [0., 0., 1.]];
    let mul = |a: [[f64; 3]; 3], b: [[f64; 3]; 3]| -> [[f64; 3]; 3] {
        std::array::from_fn(|i| std::array::from_fn(|j| (0..3).map(|k| a[i][k] * b[k][j]).sum()))
    };
    mul(rz, mul(ry, rx))
}

/// The feature's body placed in the source frame, named after the feature.
pub fn body_mesh(feature: &BodyFeature) -> Result<Mesh, ValidationError> {
    feature.validate()?;
    let mut mesh = shape_mesh(&feature.shape)?;
    let r = rotation_matrix(feature.rotation_deg);
    for p in &mut mesh.vertices_mm {
        let q = *p;
        *p = std::array::from_fn(|i| {
            (0..3).map(|k| r[i][k] * q[k]).sum::<f64>() + feature.center_mm[i]
        });
    }
    mesh.objects[0].name.clone_from(&feature.name);
    Ok(mesh)
}

#[cfg(test)]
#[path = "primitives_tests.rs"]
mod tests;

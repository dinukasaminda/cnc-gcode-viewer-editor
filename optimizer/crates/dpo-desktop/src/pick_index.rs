//! Immutable median-split bounding-volume hierarchy over display triangles.
//!
//! Face IDs remain source-order indices. Only the private traversal order changes.
use crate::scene;
use dpo_core::ValidationError;

const LEAF_SIZE: usize = 8;

pub(crate) struct PickIndex {
    nodes: Vec<Node>,
    faces: Vec<usize>,
}

struct Node {
    bounds: Bounds,
    kind: Kind,
}

enum Kind {
    Leaf { start: usize, length: usize },
    Branch { children: [usize; 2] },
}

#[derive(Clone, Copy)]
struct Bounds {
    min: [f64; 3],
    max: [f64; 3],
}

impl Bounds {
    fn triangle(points: [[f64; 3]; 3]) -> Self {
        Self {
            min: std::array::from_fn(|i| points.iter().map(|p| p[i]).fold(f64::INFINITY, f64::min)),
            max: std::array::from_fn(|i| {
                points
                    .iter()
                    .map(|p| p[i])
                    .fold(f64::NEG_INFINITY, f64::max)
            }),
        }
    }

    fn union(self, other: Self) -> Self {
        Self {
            min: std::array::from_fn(|i| self.min[i].min(other.min[i])),
            max: std::array::from_fn(|i| self.max[i].max(other.max[i])),
        }
    }

    fn entry(self, ray: &Ray, limit: f64) -> Option<f64> {
        let mut near: f64 = 0.;
        let mut far = limit;
        for axis in 0..3 {
            // Broad-phase padding only: the triangle test remains unchanged.
            // It also keeps zero-width planar bounds and shared edges conservative.
            let padding = 1e-12 * self.min[axis].abs().max(self.max[axis].abs()).max(1.);
            let min = self.min[axis] - padding;
            let max = self.max[axis] + padding;
            if ray.direction[axis] == 0. {
                if ray.origin[axis] < min || ray.origin[axis] > max {
                    return None;
                }
                continue;
            }
            let a = (min - ray.origin[axis]) / ray.direction[axis];
            let b = (max - ray.origin[axis]) / ray.direction[axis];
            near = near.max(a.min(b));
            far = far.min(a.max(b));
            if near > far {
                return None;
            }
        }
        Some(near)
    }
}

pub(crate) struct Ray {
    pub origin: [f64; 3],
    pub direction: [f64; 3],
}

pub(crate) struct Pick {
    pub face: Option<usize>,
    pub distance: f64,
    #[cfg(test)]
    pub triangle_tests: usize,
    #[cfg(test)]
    pub bounds_tests: usize,
}

impl PickIndex {
    /// Inputs are the finite positions and valid indices already checked by Scene.
    /// Cancellation is observed before allocation, between bounds batches and at
    /// every tree node. Median partitions keep stack depth logarithmic even when
    /// every centroid coincides; no partial index is returned after cancellation.
    pub(crate) fn build(
        positions: &[[f32; 3]],
        triangles: &[[usize; 3]],
        cancelled: &mut impl FnMut() -> bool,
    ) -> Result<Self, ValidationError> {
        checkpoint(cancelled)?;
        let mut bounds = Vec::with_capacity(triangles.len());
        for (index, triangle) in triangles.iter().enumerate() {
            if index % 1024 == 0 {
                checkpoint(cancelled)?;
            }
            bounds.push(Bounds::triangle(
                triangle.map(|i| positions[i].map(f64::from)),
            ));
        }
        let mut index = Self {
            nodes: Vec::new(),
            faces: (0..triangles.len()).collect(),
        };
        if !triangles.is_empty() {
            Self::build_node(&mut index.nodes, &mut index.faces, &bounds, 0, cancelled)?;
        }
        checkpoint(cancelled)?;
        Ok(index)
    }

    fn build_node(
        nodes: &mut Vec<Node>,
        faces: &mut [usize],
        bounds: &[Bounds],
        start: usize,
        cancelled: &mut impl FnMut() -> bool,
    ) -> Result<usize, ValidationError> {
        checkpoint(cancelled)?;
        let combined = faces
            .iter()
            .skip(1)
            .fold(bounds[faces[0]], |b, f| b.union(bounds[*f]));
        let node = nodes.len();
        nodes.push(Node {
            bounds: combined,
            kind: Kind::Leaf {
                start,
                length: faces.len(),
            },
        });
        if faces.len() > LEAF_SIZE {
            let axis = (0..3)
                .max_by(|a, b| {
                    (combined.max[*a] - combined.min[*a])
                        .total_cmp(&(combined.max[*b] - combined.min[*b]))
                })
                .expect("three axes are available");
            let mid = faces.len() / 2;
            faces.select_nth_unstable_by(mid, |a, b| {
                let center = |face: usize| bounds[face].min[axis] + bounds[face].max[axis];
                center(*a).total_cmp(&center(*b)).then_with(|| a.cmp(b))
            });
            let (left, right) = faces.split_at_mut(mid);
            let left = Self::build_node(nodes, left, bounds, start, cancelled)?;
            let right = Self::build_node(nodes, right, bounds, start + mid, cancelled)?;
            nodes[node].kind = Kind::Branch {
                children: [left, right],
            };
        }
        Ok(node)
    }

    pub(crate) fn pick(&self, positions: &[[f32; 3]], triangles: &[[usize; 3]], ray: &Ray) -> Pick {
        let mut result = Pick {
            face: None,
            distance: f64::INFINITY,
            #[cfg(test)]
            triangle_tests: 0,
            #[cfg(test)]
            bounds_tests: 0,
        };
        if self.nodes.is_empty()
            || ray
                .origin
                .iter()
                .chain(&ray.direction)
                .any(|v| !v.is_finite())
            || ray.direction == [0.; 3]
        {
            return result;
        }
        if let Some(entry) = self.entry(0, ray, &mut result) {
            self.visit(0, entry, positions, triangles, ray, &mut result);
        }
        result
    }

    fn entry(&self, node: usize, ray: &Ray, result: &mut Pick) -> Option<f64> {
        #[cfg(test)]
        {
            result.bounds_tests += 1;
        }
        self.nodes[node].bounds.entry(ray, result.distance)
    }

    fn visit(
        &self,
        node: usize,
        entry: f64,
        positions: &[[f32; 3]],
        triangles: &[[usize; 3]],
        ray: &Ray,
        result: &mut Pick,
    ) {
        if entry > result.distance {
            return;
        }
        match self.nodes[node].kind {
            Kind::Leaf { start, length } => {
                for face in &self.faces[start..start + length] {
                    #[cfg(test)]
                    {
                        result.triangle_tests += 1;
                    }
                    let points = triangles[*face].map(|i| positions[i].map(f64::from));
                    if let Some(distance) = triangle_distance(points, ray) {
                        if distance < result.distance
                            || (distance == result.distance
                                && result.face.is_none_or(|old| *face < old))
                        {
                            result.face = Some(*face);
                            result.distance = distance;
                        }
                    }
                }
            }
            Kind::Branch {
                children: [left, right],
            } => {
                let a = self.entry(left, ray, result);
                let b = self.entry(right, ray, result);
                match (a, b) {
                    (Some(a), Some(b)) => {
                        let ordered = if a <= b {
                            [(left, a), (right, b)]
                        } else {
                            [(right, b), (left, a)]
                        };
                        for (child, entry) in ordered {
                            self.visit(child, entry, positions, triangles, ray, result);
                        }
                    }
                    (Some(entry), None) => {
                        self.visit(left, entry, positions, triangles, ray, result)
                    }
                    (None, Some(entry)) => {
                        self.visit(right, entry, positions, triangles, ray, result)
                    }
                    (None, None) => {}
                }
            }
        }
    }
}

fn checkpoint(cancelled: &mut impl FnMut() -> bool) -> Result<(), ValidationError> {
    if cancelled() {
        Err(ValidationError("Scene preparation cancelled".into()))
    } else {
        Ok(())
    }
}

/// Original two-sided triangle test, shared with the linear reference in tests.
pub(crate) fn triangle_distance([a, b, c]: [[f64; 3]; 3], ray: &Ray) -> Option<f64> {
    let edge1 = scene::sub(b, a);
    let edge2 = scene::sub(c, a);
    let h = scene::cross(ray.direction, edge2);
    let determinant = scene::dot(edge1, h);
    if determinant.abs() < 1e-12 {
        return None;
    }
    let offset = scene::sub(ray.origin, a);
    let u = scene::dot(offset, h) / determinant;
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let q = scene::cross(offset, edge1);
    let v = scene::dot(ray.direction, q) / determinant;
    if v < 0. || u + v > 1. {
        return None;
    }
    let distance = scene::dot(edge2, q) / determinant;
    (distance >= 0.).then_some(distance)
}

/// Test-only reference traversal; production picking always uses the index.
#[cfg(test)]
pub(crate) fn linear_pick(
    positions: &[[f32; 3]],
    triangles: &[[usize; 3]],
    ray: &Ray,
) -> Option<usize> {
    let mut nearest = f64::INFINITY;
    let mut selected = None;
    for (face, triangle) in triangles.iter().enumerate() {
        let points = triangle.map(|i| positions[i].map(f64::from));
        if let Some(distance) = triangle_distance(points, ray) {
            if distance < nearest {
                nearest = distance;
                selected = Some(face);
            }
        }
    }
    selected
}

#[cfg(test)]
#[path = "pick_index_tests.rs"]
mod tests;

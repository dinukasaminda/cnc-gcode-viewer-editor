//! Generated reference shapes (boxes and cylinders) sized in millimetres.
use crate::props_gltf::ImportedPart;

/// Shape sizes are bounded like placements so generated geometry stays finite.
pub const MAX_SHAPE_MM: f64 = 10_000.;
pub const MIN_SHAPE_MM: f64 = 0.1;
const CYLINDER_SEGMENTS: usize = 48;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShapeKind {
    Box,
    Cylinder,
}

impl ShapeKind {
    pub const ALL: [Self; 2] = [Self::Box, Self::Cylinder];

    pub fn label(self) -> &'static str {
        match self {
            Self::Box => "Box / cube",
            Self::Cylinder => "Cylinder",
        }
    }
}

/// Box: width (X) × depth (Y) × height (Z). Cylinder: diameter (X = Y) × height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShapeSpec {
    pub kind: ShapeKind,
    pub size_mm: [f64; 3],
}

impl ShapeSpec {
    pub fn clamped(self) -> Self {
        let mut size_mm = self.size_mm.map(|v| {
            if v.is_finite() {
                v.clamp(MIN_SHAPE_MM, MAX_SHAPE_MM)
            } else {
                MIN_SHAPE_MM
            }
        });
        if self.kind == ShapeKind::Cylinder {
            size_mm[1] = size_mm[0];
        }
        Self {
            kind: self.kind,
            size_mm,
        }
    }

    pub fn name(self) -> String {
        let [w, d, h] = self.size_mm;
        match self.kind {
            ShapeKind::Box => format!("Box {w:.0}×{d:.0}×{h:.0} mm"),
            ShapeKind::Cylinder => format!("Cylinder Ø{w:.0}×{h:.0} mm"),
        }
    }

    /// One part resting on z = 0, centred on X/Y, with outward winding.
    pub fn part(self) -> ImportedPart {
        let spec = self.clamped();
        match spec.kind {
            ShapeKind::Box => cuboid(spec.size_mm),
            ShapeKind::Cylinder => cylinder(spec.size_mm[0] / 2., spec.size_mm[2]),
        }
    }
}

fn part(
    positions_mm: Vec<[f64; 3]>,
    normals: Vec<[f32; 3]>,
    triangles: Vec<[usize; 3]>,
) -> ImportedPart {
    ImportedPart {
        uvs: Some(vec![[0.; 2]; positions_mm.len()]),
        positions_mm,
        normals: Some(normals),
        triangles,
        base_color: [1.; 4],
        texture: None,
    }
}

fn cuboid([w, d, h]: [f64; 3]) -> ImportedPart {
    let (x, y) = (w / 2., d / 2.);
    // Each face has its own corners so flat normals stay sharp at the edges.
    let faces: [([f64; 3], [[f64; 3]; 4]); 6] = [
        (
            [0., 0., -1.],
            [[-x, -y, 0.], [-x, y, 0.], [x, y, 0.], [x, -y, 0.]],
        ),
        (
            [0., 0., 1.],
            [[-x, -y, h], [x, -y, h], [x, y, h], [-x, y, h]],
        ),
        (
            [0., -1., 0.],
            [[-x, -y, 0.], [x, -y, 0.], [x, -y, h], [-x, -y, h]],
        ),
        (
            [0., 1., 0.],
            [[x, y, 0.], [-x, y, 0.], [-x, y, h], [x, y, h]],
        ),
        (
            [-1., 0., 0.],
            [[-x, y, 0.], [-x, -y, 0.], [-x, -y, h], [-x, y, h]],
        ),
        (
            [1., 0., 0.],
            [[x, -y, 0.], [x, y, 0.], [x, y, h], [x, -y, h]],
        ),
    ];
    let (mut positions, mut normals, mut triangles) = (Vec::new(), Vec::new(), Vec::new());
    for (normal, corners) in faces {
        let base = positions.len();
        positions.extend(corners);
        normals.extend([normal.map(|v| v as f32); 4]);
        triangles.extend([[base, base + 1, base + 2], [base, base + 2, base + 3]]);
    }
    part(positions, normals, triangles)
}

fn cylinder(radius: f64, height: f64) -> ImportedPart {
    let (mut positions, mut normals, mut triangles) = (Vec::new(), Vec::new(), Vec::new());
    let ring = |i: usize| {
        let a = i as f64 * std::f64::consts::TAU / CYLINDER_SEGMENTS as f64;
        (a.cos(), a.sin())
    };
    // Side: shared radial normals give smooth shading around the circumference.
    for i in 0..=CYLINDER_SEGMENTS {
        let (c, s) = ring(i);
        positions.extend([
            [radius * c, radius * s, 0.],
            [radius * c, radius * s, height],
        ]);
        normals.extend([[c as f32, s as f32, 0.]; 2]);
    }
    for i in 0..CYLINDER_SEGMENTS {
        let (a, b) = (2 * i, 2 * i + 2);
        triangles.extend([[a, b, b + 1], [a, b + 1, a + 1]]);
    }
    for (z, normal) in [(0., -1_f32), (height, 1.)] {
        let centre = positions.len();
        positions.push([0., 0., z]);
        normals.push([0., 0., normal]);
        for i in 0..CYLINDER_SEGMENTS {
            let (c, s) = ring(i);
            positions.push([radius * c, radius * s, z]);
            normals.push([0., 0., normal]);
        }
        for i in 0..CYLINDER_SEGMENTS {
            let (a, b) = (centre + 1 + i, centre + 1 + (i + 1) % CYLINDER_SEGMENTS);
            triangles.push(if normal > 0. {
                [centre, a, b]
            } else {
                [centre, b, a]
            });
        }
    }
    part(positions, normals, triangles)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn signed_volume(part: &ImportedPart) -> f64 {
        part.triangles
            .iter()
            .map(|t| {
                let [a, b, c] = t.map(|i| part.positions_mm[i]);
                crate::scene::dot(a, crate::scene::cross(b, c)) / 6.
            })
            .sum()
    }

    #[test]
    fn shapes_are_closed_outward_and_sized_in_millimetres() {
        let cube = ShapeSpec {
            kind: ShapeKind::Box,
            size_mm: [20., 10., 30.],
        }
        .part();
        assert_eq!(cube.triangles.len(), 12);
        assert!(
            (signed_volume(&cube) - 6000.).abs() < 1e-9,
            "outward winding"
        );
        let z: Vec<f64> = cube.positions_mm.iter().map(|p| p[2]).collect();
        assert_eq!(
            z.iter().copied().fold(f64::MAX, f64::min),
            0.,
            "rests on z = 0"
        );
        let cylinder = ShapeSpec {
            kind: ShapeKind::Cylinder,
            size_mm: [20., 99., 10.],
        }
        .part();
        let exact = std::f64::consts::PI * 100. * 10.;
        let volume = signed_volume(&cylinder);
        assert!(
            volume > 0. && (volume - exact).abs() / exact < 0.01,
            "{volume} vs {exact}"
        );
        assert!(
            cylinder
                .positions_mm
                .iter()
                .all(|p| p[0].hypot(p[1]) <= 10. + 1e-9),
            "diameter wins over depth"
        );
    }

    #[test]
    fn sizes_are_clamped_and_named() {
        let spec = ShapeSpec {
            kind: ShapeKind::Box,
            size_mm: [f64::NAN, -5., 1e9],
        }
        .clamped();
        assert_eq!(spec.size_mm, [MIN_SHAPE_MM, MIN_SHAPE_MM, MAX_SHAPE_MM]);
        assert_eq!(
            ShapeSpec {
                kind: ShapeKind::Cylinder,
                size_mm: [25., 1., 40.]
            }
            .clamped()
            .name(),
            "Cylinder Ø25×40 mm"
        );
    }
}

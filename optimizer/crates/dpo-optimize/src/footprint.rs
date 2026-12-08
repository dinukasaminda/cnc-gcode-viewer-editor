//! Rotation about Z that squares a part's footprint to the X/Y axes.
//!
//! The minimum-area enclosing rectangle of a convex polygon has a side on one of
//! its edges, so trying every hull edge (rotating calipers) finds it exactly.
use crate::orientation::ManualOrientation;
use crate::Error;
use dpo_mesh::Mesh;

/// Yaws smaller than this are treated as already aligned.
const ALIGNED_DEGREES: f64 = 1e-9;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Footprint {
    /// Turn about +Z, in (-45°, 45°], that aligns the rectangle with X/Y.
    pub yaw_deg: f64,
    /// Rectangle extent along X and Y after that turn, in millimetres.
    pub size_mm: [f64; 2],
}

fn cross(o: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
}

/// Counter-clockwise convex hull (Andrew's monotone chain) without collinear points.
pub fn convex_hull(points: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let mut sorted: Vec<[f64; 2]> = points
        .iter()
        .copied()
        .filter(|p| p.iter().all(|v| v.is_finite()))
        .collect();
    sorted.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    sorted.dedup();
    if sorted.len() < 3 {
        return sorted;
    }
    let mut hull: Vec<[f64; 2]> = Vec::with_capacity(sorted.len() * 2);
    for pass in [false, true] {
        let start = hull.len();
        let iter: Box<dyn Iterator<Item = &[f64; 2]>> = if pass {
            Box::new(sorted.iter().rev())
        } else {
            Box::new(sorted.iter())
        };
        for p in iter {
            while hull.len() >= start + 2
                && cross(hull[hull.len() - 2], hull[hull.len() - 1], *p) <= 0.
            {
                hull.pop();
            }
            hull.push(*p);
        }
        hull.pop();
    }
    hull
}

fn extents(points: &[[f64; 2]], angle: f64) -> [f64; 2] {
    let (s, c) = angle.sin_cos();
    let (lo, hi) = points.iter().fold(
        ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]),
        |(lo, hi), p| {
            let q = [c * p[0] - s * p[1], s * p[0] + c * p[1]];
            (
                [lo[0].min(q[0]), lo[1].min(q[1])],
                [hi[0].max(q[0]), hi[1].max(q[1])],
            )
        },
    );
    [hi[0] - lo[0], hi[1] - lo[1]]
}

/// Smallest-area footprint and the turn about Z that aligns it with X/Y.
pub fn min_area_footprint(points: &[[f64; 2]]) -> Footprint {
    let hull = convex_hull(points);
    if hull.len() < 3 {
        return Footprint {
            yaw_deg: 0.,
            size_mm: extents(&hull, 0.),
        };
    }
    let mut best = (f64::INFINITY, 0_f64);
    for (i, a) in hull.iter().enumerate() {
        let b = hull[(i + 1) % hull.len()];
        // Turning by -edge angle lays this edge along +X.
        let mut turn = -(b[1] - a[1]).atan2(b[0] - a[0]).to_degrees();
        turn = turn.rem_euclid(90.);
        if turn > 45. {
            turn -= 90.;
        }
        if turn.abs() < ALIGNED_DEGREES {
            turn = 0.;
        }
        let [w, d] = extents(&hull, turn.to_radians());
        let area = w * d;
        // Prefer the smaller turn among (numerically) equal areas.
        if area < best.0 * (1. - 1e-12)
            || (area <= best.0 * (1. + 1e-12) && turn.abs() < best.1.abs())
        {
            best = (area, turn);
        }
    }
    Footprint {
        yaw_deg: best.1,
        size_mm: extents(&hull, best.1.to_radians()),
    }
}

/// `orientation` followed by the turn about Z that squares the footprint to X/Y.
pub fn square_to_axes(
    source: &Mesh,
    orientation: ManualOrientation,
) -> Result<ManualOrientation, Error> {
    orientation.validate()?;
    source.validate()?;
    let r = orientation.matrix();
    let projected: Vec<[f64; 2]> = source
        .triangles
        .iter()
        .flatten()
        .map(|v| {
            let p = source.vertices_mm[*v];
            let row = |i: usize| (0..3).map(|k| r[i][k] * p[k]).sum::<f64>();
            [row(0), row(1)]
        })
        .collect();
    let footprint = min_area_footprint(&projected);
    Ok(if footprint.yaw_deg == 0. {
        orientation.normalized()
    } else {
        orientation.turned(2, footprint.yaw_deg)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rectangle(w: f64, d: f64, degrees: f64, offset: [f64; 2]) -> Vec<[f64; 2]> {
        let (s, c) = degrees.to_radians().sin_cos();
        let mut points = Vec::new();
        for (x, y) in [
            (0., 0.),
            (w, 0.),
            (w, d),
            (0., d),
            (w / 2., d / 2.),
            (w / 3., 0.),
        ] {
            points.push([c * x - s * y + offset[0], s * x + c * y + offset[1]]);
        }
        points
    }

    #[test]
    fn hull_drops_interior_duplicate_and_collinear_points() {
        let hull = convex_hull(&rectangle(4., 2., 0., [1., 1.]));
        assert_eq!(hull.len(), 4);
        assert!(convex_hull(&[[0., 0.], [0., 0.]]).len() == 1);
        assert!(convex_hull(&[[f64::NAN, 0.], [1., 1.]]).len() == 1);
    }

    #[test]
    fn rotated_rectangles_are_squared_with_the_smallest_turn() {
        for (degrees, expected) in [
            (30., -30.),
            (-20., 20.),
            (60., 30.),
            (100., -10.),
            (0., 0.),
            (90., 0.),
        ] {
            let footprint = min_area_footprint(&rectangle(40., 10., degrees, [5., -3.]));
            assert!(
                (footprint.yaw_deg - expected).abs() < 1e-9,
                "{degrees}: {footprint:?}"
            );
            let mut size = footprint.size_mm;
            size.sort_by(f64::total_cmp);
            assert!(
                (size[0] - 10.).abs() < 1e-9 && (size[1] - 40.).abs() < 1e-9,
                "{size:?}"
            );
        }
        let point = min_area_footprint(&[[2., 3.]]);
        assert_eq!(
            point,
            Footprint {
                yaw_deg: 0.,
                size_mm: [0., 0.]
            }
        );
    }

    #[test]
    fn square_to_axes_turns_a_part_lying_at_an_angle_on_the_bed() {
        let ledge = dpo_io::import_bytes(
            include_bytes!("../../../tests/fixtures/synthetic/overhang_ledge.obj"),
            dpo_core::MeshFormat::Obj,
            dpo_core::LengthUnit::Millimetres,
            dpo_io::ImportLimits::default(),
        )
        .expect("ledge");
        let skewed = ManualOrientation {
            rotation_deg: [0., 0., 25.],
        };
        let squared = square_to_axes(&ledge, skewed).expect("squared");
        let placed = crate::orientation::orient(&ledge, squared)
            .expect("orient")
            .mesh;
        let (lo, hi) = placed.vertices_mm.iter().fold(
            ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]),
            |(lo, hi), p| {
                (
                    std::array::from_fn(|i| lo[i].min(p[i])),
                    std::array::from_fn(|i| hi[i].max(p[i])),
                )
            },
        );
        let mut size = [hi[0] - lo[0], hi[1] - lo[1]];
        size.sort_by(f64::total_cmp);
        assert!(
            (size[0] - 10.).abs() < 1e-6 && (size[1] - 30.).abs() < 1e-6,
            "{size:?}"
        );
        assert!((hi[2] - lo[2] - 40.).abs() < 1e-9, "height unchanged");
        let aligned = square_to_axes(&ledge, ManualOrientation::default()).expect("already square");
        assert!(aligned.is_identity(), "{aligned:?}");
    }
}

//! Approximate measurements of the validated, snapped, even/odd section profile.
//! These use millimetre geometry on the worker, never normalized GPU vertices.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Measurements {
    pub area_mm2: f64,
    /// Includes all outer, hole and island boundaries exactly once.
    pub boundary_length_mm: f64,
    /// In the displayed mesh's section-plane axes, not viewport coordinates.
    pub centroid_mm: [f64; 2],
}

#[derive(Debug, PartialEq)]
pub enum Error {
    Cancelled,
    InvalidProfile,
}

/// Input must be non-overlapping triangles from the bounded profile tessellator.
/// Translate moments near the profile before summation to avoid cancellation at
/// large world offsets. Degenerate slab-end triangles contribute zero area.
pub fn measure(
    triangles: &[[[f64; 2]; 3]],
    boundary_length_mm: f64,
    cancelled: &mut dyn FnMut() -> bool,
) -> Result<Measurements, Error> {
    if !boundary_length_mm.is_finite() || boundary_length_mm <= 0. {
        return Err(Error::InvalidProfile);
    }
    let origin = triangles.first().ok_or(Error::InvalidProfile)?[0];
    let mut area = 0.;
    let mut moments = [0.; 2];
    for (index, triangle) in triangles.iter().enumerate() {
        if index.is_multiple_of(256) && cancelled() {
            return Err(Error::Cancelled);
        }
        let [a, b, c] = *triangle;
        let weight = ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])).abs() / 2.;
        area += weight;
        for axis in 0..2 {
            let center =
                ((a[axis] - origin[axis]) + (b[axis] - origin[axis]) + (c[axis] - origin[axis]))
                    / 3.;
            moments[axis] += weight * center;
        }
    }
    if !area.is_finite() || area <= 0. {
        return Err(Error::InvalidProfile);
    }
    let centroid_mm = std::array::from_fn(|axis| origin[axis] + moments[axis] / area);
    if centroid_mm.iter().any(|v| !v.is_finite()) {
        return Err(Error::InvalidProfile);
    }
    Ok(Measurements {
        area_mm2: area,
        boundary_length_mm,
        centroid_mm,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn triangle_measurements_scale_and_translate_without_using_viewport_precision() {
        // 3-4-5 triangle: area 6, perimeter 12, centroid (1, 4/3).
        for scale in [0.001, 1., 1000.] {
            for offset in [[0., 0.], [1_000_000., -2_000_000.]] {
                let triangle = [[0., 0.], [3., 0.], [0., 4.]]
                    .map(|p| std::array::from_fn(|a| offset[a] + p[a] * scale));
                let result = measure(&[triangle], 12. * scale, &mut || false).expect("triangle");
                assert!((result.area_mm2 - 6. * scale * scale).abs() < 1e-7 * scale.max(1.));
                assert_eq!(result.boundary_length_mm, 12. * scale);
                assert!((result.centroid_mm[0] - (offset[0] + scale)).abs() < 1e-8);
                assert!((result.centroid_mm[1] - (offset[1] + 4. * scale / 3.)).abs() < 1e-8);
            }
        }
    }

    #[test]
    fn invalid_or_cancelled_metrics_never_return_partial_measurements() {
        let triangle = [[0., 0.], [3., 0.], [0., 4.]];
        for perimeter in [0., -1., f64::NAN, f64::INFINITY] {
            assert_eq!(
                measure(&[triangle], perimeter, &mut || false),
                Err(Error::InvalidProfile)
            );
        }
        assert_eq!(measure(&[], 1., &mut || false), Err(Error::InvalidProfile));
        assert_eq!(
            measure(&[[[0.; 2]; 3]], 1., &mut || false),
            Err(Error::InvalidProfile)
        );
        assert_eq!(
            measure(&[[[f64::NAN; 2]; 3]], 1., &mut || false),
            Err(Error::InvalidProfile)
        );
        let mut checkpoints = 0;
        let result = measure(&vec![triangle; 512], 12., &mut || {
            checkpoints += 1;
            checkpoints == 2
        });
        assert_eq!(result, Err(Error::Cancelled));
        assert_eq!(checkpoints, 2);
    }
}

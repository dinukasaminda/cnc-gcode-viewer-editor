use dpo_core::{Bounds, ValidationError};

/// Expand a source-frame box on both sides of each axis by nonnegative millimetres.
/// Positive margins round outward by one representable step so rounding cannot
/// reduce the requested protection. Zero leaves that axis exactly unchanged.
/// Reject out-of-range results rather than clamping the protected extent.
/// This is a box margin, not a surface offset, hole recognition or a fit guarantee.
pub fn clearance_bounds(bounds: Bounds, margin_mm: [f64; 3]) -> Result<Bounds, ValidationError> {
    bounds.validate()?;
    if margin_mm.iter().any(|v| !v.is_finite() || *v < 0.) {
        return Err(ValidationError(
            "clearance margins must be finite, nonnegative millimetres".into(),
        ));
    }
    let expanded = Bounds {
        min: std::array::from_fn(|i| {
            if margin_mm[i] == 0. {
                bounds.min[i]
            } else {
                (bounds.min[i] - margin_mm[i]).next_down()
            }
        }),
        max: std::array::from_fn(|i| {
            if margin_mm[i] == 0. {
                bounds.max[i]
            } else {
                (bounds.max[i] + margin_mm[i]).next_up()
            }
        }),
    };
    expanded.validate().map_err(|_| {
        ValidationError("clearance box exceeds the supported coordinate range".into())
    })?;
    Ok(expanded)
}

#[cfg(test)]
mod tests {
    use super::*;
    use dpo_core::MAX_COORDINATE_MM;

    #[test]
    fn per_axis_clearance_preserves_source_and_expands_planar_bounds_outward() {
        let source = Bounds {
            min: [-10., 0., 2.],
            max: [10., 0., 4.],
        };
        let expanded = clearance_bounds(source, [1., 2., 0.]).expect("valid clearance");
        assert!(expanded.contains(&source));
        assert_eq!(
            expanded.min,
            [(-11_f64).next_down(), (-2_f64).next_down(), 2.]
        );
        assert_eq!(expanded.max, [11_f64.next_up(), 2_f64.next_up(), 4.]);
        assert_eq!(
            clearance_bounds(source, [0.; 3]).expect("zero margins"),
            source
        );
        let point = Bounds {
            min: [4.; 3],
            max: [4.; 3],
        };
        assert!(clearance_bounds(point, [1.; 3])
            .expect("point clearance")
            .size()
            .iter()
            .all(|v| *v >= 2.));
    }

    #[test]
    fn invalid_or_out_of_range_clearance_is_rejected_without_clamping() {
        let source = Bounds {
            min: [0.; 3],
            max: [1.; 3],
        };
        for value in [-1., f64::NAN, f64::INFINITY, f64::NEG_INFINITY, f64::MAX] {
            assert!(clearance_bounds(source, [value, 0., 0.]).is_err());
        }
        let limit = Bounds {
            min: [MAX_COORDINATE_MM; 3],
            max: [MAX_COORDINATE_MM; 3],
        };
        assert!(clearance_bounds(limit, [1.; 3]).is_err());
        assert_eq!(
            clearance_bounds(limit, [0.; 3]).expect("exact limit"),
            limit
        );
        assert!(clearance_bounds(
            Bounds {
                min: [2.; 3],
                ..source
            },
            [1.; 3]
        )
        .is_err());
    }

    #[test]
    fn sub_ulp_margin_still_expands_both_boundaries() {
        let source = Bounds {
            min: [1_000_000.; 3],
            max: [1_000_000.; 3],
        };
        let expanded = clearance_bounds(source, [1e-15; 3]).expect("tiny positive margin");
        for axis in 0..3 {
            assert!(expanded.min[axis] < source.min[axis]);
            assert!(expanded.max[axis] > source.max[axis]);
        }
    }
}

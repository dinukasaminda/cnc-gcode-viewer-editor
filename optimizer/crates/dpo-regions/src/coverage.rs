//! Bounded coverage of closed axis-aligned boxes; not triangle or solid coverage.
use dpo_core::{Bounds, RegionMask};

const MAX_BOXES: usize = 1_024;
const MAX_FRAGMENTS: usize = 4_096;
const MAX_STEPS: usize = 65_536;

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Coverage {
    Covered,
    Uncovered,
    LimitReached,
}

/// Call only after validating all bounds and rejecting all intersecting restrictions.
pub(super) fn check(regions: &[RegionMask], affected: Bounds) -> Coverage {
    let mut boxes = Vec::new();
    for region in regions {
        if region.bounds_mm.intersects(&affected) {
            if boxes.len() == MAX_BOXES {
                return Coverage::LimitReached;
            }
            boxes.push(region.bounds_mm);
        }
    }
    // Canonical ordering makes both successful checks and budget denials independent
    // of region order. Signed zero compares equal because it is the same boundary.
    boxes.sort_by(|a, b| {
        a.min
            .partial_cmp(&b.min)
            .expect("validated finite bounds")
            .then_with(|| a.max.partial_cmp(&b.max).expect("validated finite bounds"))
    });
    boxes.dedup();
    subtract_all(&boxes, affected, MAX_FRAGMENTS, MAX_STEPS)
}

fn subtract_all(
    boxes: &[Bounds],
    affected: Bounds,
    max_fragments: usize,
    max_steps: usize,
) -> Coverage {
    let mut remaining = vec![affected];
    let mut next = Vec::new();
    let mut steps = 0;
    for cover in boxes {
        next.clear();
        for fragment in &remaining {
            if steps == max_steps {
                return Coverage::LimitReached;
            }
            steps += 1;
            subtract(*fragment, *cover, &mut next);
            if next.len() > max_fragments {
                return Coverage::LimitReached;
            }
        }
        if next.is_empty() {
            return Coverage::Covered;
        }
        std::mem::swap(&mut remaining, &mut next);
    }
    Coverage::Uncovered
}

fn subtract(mut fragment: Bounds, cover: Bounds, output: &mut Vec<Bounds>) {
    if !fragment.intersects(&cover)
        || (0..3).any(|axis| {
            fragment.min[axis] < fragment.max[axis]
                && fragment.min[axis].max(cover.min[axis])
                    >= fragment.max[axis].min(cover.max[axis])
        })
    {
        // A boundary touch cannot cover any interior of a nondegenerate dimension.
        output.push(fragment);
        return;
    }
    // Peel at most six slabs from the intersection. Residual slabs include their
    // boundaries: this conservatively retains already-covered seams, but cannot
    // discard an uncovered point. Finite closed box unions cover those seams once
    // they cover the residual interiors. Plane/line/point bounds use the same rule.
    for axis in 0..3 {
        if fragment.min[axis] < cover.min[axis] {
            let mut slab = fragment;
            slab.max[axis] = cover.min[axis];
            output.push(slab);
            fragment.min[axis] = cover.min[axis];
        }
        if fragment.max[axis] > cover.max[axis] {
            let mut slab = fragment;
            slab.min[axis] = cover.max[axis];
            output.push(slab);
            fragment.max[axis] = cover.max[axis];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn work_and_fragment_exhaustion_are_distinct_from_proven_coverage() {
        let target = Bounds {
            min: [0.; 3],
            max: [3.; 3],
        };
        let center = Bounds {
            min: [1.; 3],
            max: [2.; 3],
        };
        assert_eq!(
            subtract_all(&[center], target, 5, 10),
            Coverage::LimitReached
        );
        assert_eq!(subtract_all(&[center], target, 6, 10), Coverage::Uncovered);
        assert_eq!(
            subtract_all(&[target], target, 6, 0),
            Coverage::LimitReached
        );
        assert_eq!(subtract_all(&[target], target, 6, 1), Coverage::Covered);
    }
}

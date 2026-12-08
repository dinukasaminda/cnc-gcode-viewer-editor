//! Differential and edge-case checks against the former linear traversal.
use super::{PickIndex, Ray};

#[test]
fn nearest_two_sided_hit_and_duplicate_ties_keep_original_face_order() {
    let positions = [
        [-1., -1., 0.],
        [1., -1., 0.],
        [0., 1., 0.],
        [-1., -1., 1.],
        [1., -1., 1.],
        [0., 1., 1.],
    ];
    // Both depths, opposite windings, degenerate faces, coincident centroids,
    // and enough duplicates to force ties across distinct BVH leaves.
    let mut triangles = vec![[0, 1, 2], [3, 5, 4], [3, 4, 5], [0, 0, 0]];
    triangles.extend(std::iter::repeat_n([3, 4, 5], 40));
    let original = triangles.clone();
    let index =
        PickIndex::build(&positions, &triangles, &mut || false).expect("valid display data");
    for (origin, direction, expected) in [
        ([0., 0., 4.], [0., 0., -1.], Some(1)),
        ([0., 0., -4.], [0., 0., 1.], Some(0)),
        ([0., 0., 1.], [0., 0., -1.], Some(1)),
        ([0., 0., 0.5], [0., 0., 1.], Some(1)),
        ([0., 0., 4.], [0., 0., 1.], None),
        ([2., 0., 4.], [0., 0., -1.], None),
        ([0., 0., 4.], [1., 0., 0.], None),
        ([0., 0., 4.], [0., 0., 0.], None),
    ] {
        let ray = Ray { origin, direction };
        assert_eq!(index.pick(&positions, &triangles, &ray).face, expected);
    }
    assert_eq!(
        triangles, original,
        "indexing must not reorder source face IDs"
    );
}

#[test]
fn shared_edges_vertices_parallel_and_nearly_parallel_rays_match_linear() {
    let positions = [[-1., -1., 0.], [1., -1., 0.], [1., 1., 0.], [-1., 1., 0.]];
    let triangles = [[0, 1, 2], [0, 2, 3]];
    let index =
        PickIndex::build(&positions, &triangles, &mut || false).expect("planar display data");
    for x in [-1. - 1e-13, -1., -0.5, 0., 1., 1. + 1e-13] {
        for y in [-1., 0., 0.5, 1.] {
            for direction in [[0., 0., -1.], [-0., 1e-16, -1.], [1., 0., -1e-13]] {
                let ray = Ray {
                    origin: [x, y, 4.],
                    direction,
                };
                assert_eq!(
                    index.pick(&positions, &triangles, &ray).face,
                    super::linear_pick(&positions, &triangles, &ray)
                );
            }
        }
    }
}

#[test]
fn varied_triangle_cloud_and_rays_match_linear_reference() {
    // Fixed generator keeps the differential corpus reproducible without a dependency.
    let mut state = 0x5eed_u64;
    let mut coordinate = || {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
        ((state >> 32) as u32 as f64 / u32::MAX as f64 * 2. - 1.) as f32
    };
    let positions: Vec<_> = (0..1500)
        .map(|_| std::array::from_fn(|_| coordinate()))
        .collect();
    let triangles: Vec<_> = (0..500).map(|i| [3 * i, 3 * i + 1, 3 * i + 2]).collect();
    let index =
        PickIndex::build(&positions, &triangles, &mut || false).expect("finite triangle cloud");
    for _ in 0..1200 {
        let ray = Ray {
            origin: std::array::from_fn(|_| coordinate() as f64 * 4.),
            direction: std::array::from_fn(|_| coordinate() as f64),
        };
        assert_eq!(
            index.pick(&positions, &triangles, &ray).face,
            super::linear_pick(&positions, &triangles, &ray)
        );
    }
}

#[test]
fn empty_index_and_invalid_rays_are_safe_misses() {
    let empty = PickIndex::build(&[], &[], &mut || false).expect("empty index");
    let ray = Ray {
        origin: [0., 0., 4.],
        direction: [0., 0., -1.],
    };
    assert_eq!(empty.pick(&[], &[], &ray).face, None);
    let positions = [[-1., -1., 0.], [1., -1., 0.], [0., 1., 0.]];
    let triangles = [[0, 1, 2]];
    let index = PickIndex::build(&positions, &triangles, &mut || false).expect("valid index");
    for invalid in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        for ray in [
            Ray {
                origin: [invalid, 0., 4.],
                direction: [0., 0., -1.],
            },
            Ray {
                origin: [0., 0., 4.],
                direction: [0., invalid, -1.],
            },
        ] {
            let result = index.pick(&positions, &triangles, &ray);
            assert_eq!(result.face, None);
            assert_eq!(result.triangle_tests, 0);
        }
    }
}

#[test]
fn cancellation_discards_partial_index_during_bounds_or_partitioning() {
    let positions = [[-1., -1., 0.], [1., -1., 0.], [0., 1., 0.]];
    let triangles = vec![[0, 1, 2]; 4096];
    for stop_at in [1, 3, 10, 100] {
        let mut checkpoints = 0;
        let result = PickIndex::build(&positions, &triangles, &mut || {
            checkpoints += 1;
            checkpoints == stop_at
        });
        assert!(result
            .err()
            .expect("construction must cancel")
            .to_string()
            .contains("cancelled"));
        assert_eq!(
            checkpoints, stop_at,
            "do not continue building after cancellation"
        );
    }
    let index = PickIndex::build(&positions, &triangles, &mut || false)
        .expect("rebuild after cancellation");
    assert_eq!(
        index
            .pick(
                &positions,
                &triangles,
                &Ray {
                    origin: [0., 0., 4.],
                    direction: [0., 0., -1.]
                }
            )
            .face,
        Some(0)
    );
}

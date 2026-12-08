//! Free-angle orientation suggestions against analytic fixtures and screening.
use super::*;
use crate::orientation::orient;

fn fixture(bytes: &[u8]) -> Mesh {
    dpo_io::import_bytes(
        bytes,
        dpo_core::MeshFormat::Obj,
        dpo_core::LengthUnit::Millimetres,
        dpo_io::ImportLimits::default(),
    )
    .expect("fixture")
}

fn ledge() -> Mesh {
    fixture(include_bytes!(
        "../../../tests/fixtures/synthetic/overhang_ledge.obj"
    ))
}

/// The 20 mm cube modelled at a compound angle: no face is axis-aligned.
fn tilted_cube() -> Mesh {
    let cube = fixture(include_bytes!(
        "../../../tests/fixtures/synthetic/cube_20mm.obj"
    ));
    orient(
        &cube,
        ManualOrientation {
            rotation_deg: [30., 20., 0.],
        },
    )
    .expect("tilt")
    .mesh
}

fn request() -> Request {
    Request {
        build_envelope_mm: [180.; 3],
        overhang_angle_from_vertical_deg: 45.,
        current: ManualOrientation::default(),
    }
}

fn project(mesh: &Mesh) -> dpo_core::Project {
    dpo_core::Project {
        schema_version: dpo_core::SCHEMA_VERSION,
        name: "tilted".into(),
        source: dpo_core::SourceAsset {
            original_name: "tilted.obj".into(),
            sha256: "a".repeat(64),
            byte_length: 1,
            format: dpo_core::MeshFormat::Obj,
            input_units: dpo_core::LengthUnit::Millimetres,
        },
        regions: vec![dpo_core::RegionMask {
            id: "all".into(),
            bounds_mm: dpo_mesh::inspect(mesh).expect("valid").bounds_mm,
            mode: dpo_core::RegionMode::FullyLocked,
            boundary_tolerance_mm: 0.05,
            protected_features: vec![],
        }],
        face_sets: vec![],
    }
}

#[test]
fn ledge_suggestions_remove_the_documented_overhang_and_are_deterministic() {
    let mesh = ledge();
    let report = suggest(&mesh, &request(), |_, _| true).expect("suggestions");
    assert_eq!(report.current.origin, Origin::Current);
    assert_eq!(
        report.current.metrics.overhang_area_proxy_mm2, 200.,
        "documented baseline"
    );
    let best = &report.suggestions[0];
    assert!(best.fits_envelope && best.pareto);
    assert!(
        best.metrics.overhang_area_proxy_mm2 < 1e-6,
        "{:?}",
        best.metrics
    );
    assert!(report.suggestions.len() <= MAX_SUGGESTIONS);
    assert!(report.poses_evaluated > FACE_DIRECTIONS);
    let again = suggest(&mesh, &request(), |_, _| true).expect("again");
    let orientations = |r: &Report| {
        r.suggestions
            .iter()
            .map(|s| s.orientation)
            .collect::<Vec<_>>()
    };
    assert_eq!(orientations(&report), orientations(&again));
}

#[test]
fn a_part_modelled_at_an_angle_is_laid_flat_beyond_axis_screening() {
    let mesh = tilted_cube();
    let screening = crate::search(
        &project(&mesh),
        &mesh,
        crate::SearchOptions {
            build_envelope_mm: [180.; 3],
            max_candidates: 24,
            seed: 42,
            overhang_angle_from_vertical_deg: 45.,
            allow_reorientation: true,
        },
    )
    .expect("axis screening");
    let axis_best = screening
        .candidates
        .iter()
        .filter_map(|c| c.proxy_metrics)
        .map(|m| m.overhang_area_proxy_mm2)
        .fold(f64::INFINITY, f64::min);
    assert!(axis_best > 1., "no axis turn lays a face flat: {axis_best}");
    let report = suggest(&mesh, &request(), |_, _| true).expect("suggestions");
    let best = &report.suggestions[0];
    assert_eq!(best.origin, Origin::FlatFace);
    assert!(
        best.metrics.overhang_area_proxy_mm2 < 1e-6,
        "{:?}",
        best.metrics
    );
    assert!((best.metrics.build_height_mm - 20.).abs() < 1e-6);
    assert!(
        (best.metrics.bed_contact_area_mm2 - 400.).abs() < 1e-6,
        "a whole face on the bed"
    );
    // The suggested pose is a real orientation: the oriented copy rests that face on z = 0.
    let placed = orient(&mesh, best.orientation)
        .expect("apply suggestion")
        .mesh;
    let low = placed
        .vertices_mm
        .iter()
        .filter(|p| p[2].abs() < 1e-6)
        .count();
    assert_eq!(low, 4, "four corners on the bed");
}

#[test]
fn envelope_misses_are_reported_and_ranked_after_fitting_poses() {
    let mesh = ledge();
    let mut tight = request();
    tight.build_envelope_mm = [35., 35., 12.];
    let report = suggest(&mesh, &tight, |_, _| true).expect("suggestions");
    assert!(!report.current.fits_envelope, "40 mm tall as imported");
    let first_miss = report.suggestions.iter().position(|s| !s.fits_envelope);
    if let Some(miss) = first_miss {
        assert!(report.suggestions[miss..].iter().all(|s| !s.fits_envelope));
    }
    assert!(report
        .suggestions
        .iter()
        .filter(|s| s.fits_envelope)
        .all(|s| s.metrics.build_height_mm <= 12. + 1e-9));
    tight.build_envelope_mm = [1.; 3];
    let none = suggest(&mesh, &tight, |_, _| true).expect("suggestions");
    assert!(none
        .suggestions
        .iter()
        .all(|s| !s.fits_envelope && !s.pareto));
}

#[test]
fn invalid_requests_and_cancellation_fail_without_partial_results() {
    let mesh = ledge();
    let mut bad = request();
    bad.overhang_angle_from_vertical_deg = 0.;
    assert!(suggest(&mesh, &bad, |_, _| true).is_err());
    let mut bad = request();
    bad.build_envelope_mm = [0., 10., 10.];
    assert!(suggest(&mesh, &bad, |_, _| true).is_err());
    let mut calls = 0;
    let cancelled = suggest(&mesh, &request(), |_, _| {
        calls += 1;
        calls < 5
    });
    assert!(matches!(cancelled, Err(Error::Cancelled)));
}

#[test]
fn suggestions_square_their_footprint_so_tight_envelopes_still_fit() {
    let mesh = tilted_cube();
    let mut tight = request();
    tight.build_envelope_mm = [20.5, 20.5, 25.];
    let report = suggest(&mesh, &tight, |_, _| true).expect("suggestions");
    let best = &report.suggestions[0];
    assert!(best.fits_envelope && best.pareto, "{best:?}");
    for size in best.footprint_mm {
        assert!((size - 20.).abs() < 1e-6, "{:?}", best.footprint_mm);
    }
    // The tilted cube as modelled is wider than 20.5 mm in X/Y.
    assert!(!report.current.fits_envelope);
}

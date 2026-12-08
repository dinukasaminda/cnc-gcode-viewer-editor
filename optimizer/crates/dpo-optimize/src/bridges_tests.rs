//! Bridge classification against analytic arch and cantilever fixtures.
use super::*;
use crate::overhang::overhang_map;

/// Golden Π arch fixture: pillars x 0–10 and 30–40, slab z 12–20, extruded 10 mm,
/// so the underside of the 20 mm gap is a 20 × 10 mm bridge.
fn arch() -> Mesh {
    dpo_io::import_bytes(
        include_bytes!("../../../tests/fixtures/synthetic/bridge_arch.obj"),
        dpo_core::MeshFormat::Obj,
        dpo_core::LengthUnit::Millimetres,
        dpo_io::ImportLimits::default(),
    )
    .expect("bridge arch fixture")
}

fn ledge() -> Mesh {
    dpo_io::import_bytes(
        include_bytes!("../../../tests/fixtures/synthetic/overhang_ledge.obj"),
        dpo_core::MeshFormat::Obj,
        dpo_core::LengthUnit::Millimetres,
        dpo_io::ImportLimits::default(),
    )
    .expect("ledge")
}

fn bridges(mesh: &Mesh, span: f64) -> BridgeMap {
    let map = overhang_map(mesh, 45., || false).expect("overhang map");
    classify_bridges(mesh, &map, span, || false).expect("bridges")
}

#[test]
fn arch_underside_is_a_bridge_within_the_span_limit_only() {
    let mesh = arch();
    let report = dpo_mesh::inspect(&mesh).expect("arch report");
    assert!((report.volume_mm3.expect("closed") - 5600.).abs() < 1e-9);
    let map = overhang_map(&mesh, 45., || false).expect("map");
    assert!(
        (map.overhang_area_mm2 - 200.).abs() < 1e-9,
        "the gap underside"
    );
    let wide = bridges(&mesh, 25.);
    assert!((wide.bridge_area_mm2 - 200.).abs() < 1e-9);
    assert_eq!(wide.spans_mm.len(), 1);
    assert!(
        (wide.spans_mm[0] - 20.).abs() < 1e-9,
        "spans pillar to pillar"
    );
    let underside: Vec<usize> = (0..mesh.triangles.len())
        .filter(|f| wide.bridge[*f])
        .collect();
    assert_eq!(underside.len(), 2);
    let short = bridges(&mesh, 15.);
    assert_eq!(short.bridge_area_mm2, 0., "20 mm exceeds a 15 mm limit");
}

#[test]
fn cantilevers_stay_overhangs_and_turned_bridges_are_still_found() {
    let ledge = ledge();
    assert_eq!(
        bridges(&ledge, 100.).bridge_area_mm2,
        0.,
        "supported on one side only"
    );
    let turned = crate::orientation::orient(
        &arch(),
        crate::orientation::ManualOrientation {
            rotation_deg: [0., 0., 90.],
        },
    )
    .expect("turn")
    .mesh;
    assert!(
        (bridges(&turned, 25.).bridge_area_mm2 - 200.).abs() < 1e-6,
        "span along Y"
    );
}

#[test]
fn invalid_limits_mismatched_maps_and_cancellation_fail() {
    let mesh = arch();
    let map = overhang_map(&mesh, 45., || false).expect("map");
    for limit in [0., -1., f64::NAN, 1e6] {
        assert!(classify_bridges(&mesh, &map, limit, || false).is_err());
    }
    let other = overhang_map(&ledge(), 45., || false).expect("ledge map");
    assert!(classify_bridges(&mesh, &other, 20., || false).is_err());
    assert!(matches!(
        classify_bridges(&mesh, &map, 20., || true),
        Err(Error::Cancelled)
    ));
}

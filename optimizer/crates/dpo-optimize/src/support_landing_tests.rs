//! Support landing against analytic shelf, ledge and arch fixtures.
use super::*;
use crate::bridges::classify_bridges;
use crate::overhang::overhang_map;

fn fixture(bytes: &[u8]) -> Mesh {
    dpo_io::import_bytes(
        bytes,
        dpo_core::MeshFormat::Obj,
        dpo_core::LengthUnit::Millimetres,
        dpo_io::ImportLimits::default(),
    )
    .expect("synthetic fixture")
}

/// Golden C-bracket: base z 0–5 (x 0–20), wall x 0–5, top slab z 15–20 (x 0–30).
/// The slab underside x 5–20 overhangs the base; x 20–30 overhangs the bed.
fn shelf() -> Mesh {
    fixture(include_bytes!(
        "../../../tests/fixtures/synthetic/support_shelf.obj"
    ))
}

fn landing(mesh: &Mesh, bridge_span_mm: Option<f64>) -> LandingMap {
    let map = overhang_map(mesh, 45., || false).expect("overhang map");
    let bridges =
        bridge_span_mm.map(|span| classify_bridges(mesh, &map, span, || false).expect("bridges"));
    support_landing(mesh, &map, bridges.as_ref(), || false).expect("landing")
}

#[test]
fn shelf_columns_split_between_the_base_and_the_bed() {
    let mesh = shelf();
    let report = dpo_mesh::inspect(&mesh).expect("shelf report");
    assert!((report.volume_mm3.expect("closed") - 3000.).abs() < 1e-9);
    let result = landing(&mesh, Some(20.));
    assert!(
        (result.over_part_area_mm2 - 150.).abs() < 1e-9,
        "{result:?}"
    );
    assert!((result.over_bed_area_mm2 - 100.).abs() < 1e-9, "{result:?}");
    assert!((result.tallest_column_mm - 15.).abs() < 1e-9);
    assert_eq!(result.sample_spacing_mm, 1.);
    assert!(result.samples > 100, "every overhang face is sampled");
    // Columns rest only on the base's upward face at z = 5, x 5–20.
    let marked: Vec<usize> = (0..mesh.triangles.len())
        .filter(|f| result.landing[*f])
        .collect();
    assert_eq!(result.landing_faces, marked.len());
    assert!(!marked.is_empty());
    for face in marked {
        let corners = mesh.triangles[face].map(|v| mesh.vertices_mm[v]);
        assert!(
            corners.iter().all(|p| p[2] == 5. && p[0] >= 5.),
            "{corners:?}"
        );
    }
}

#[test]
fn cantilevers_reach_the_bed_and_bridges_need_no_columns() {
    let ledge = landing(
        &fixture(include_bytes!(
            "../../../tests/fixtures/synthetic/overhang_ledge.obj"
        )),
        Some(20.),
    );
    assert!(ledge.over_bed_area_mm2 > 0.);
    assert_eq!(ledge.over_part_area_mm2, 0.);
    assert_eq!(ledge.landing_faces, 0);
    let arch = fixture(include_bytes!(
        "../../../tests/fixtures/synthetic/bridge_arch.obj"
    ));
    let bridged = landing(&arch, Some(25.));
    assert_eq!(bridged.samples, 0, "the gap is a bridge candidate");
    let unbridged = landing(&arch, None);
    assert!((unbridged.over_bed_area_mm2 - 200.).abs() < 1e-9);
    assert!((unbridged.tallest_column_mm - 12.).abs() < 1e-9);
}

#[test]
fn turned_shelves_land_the_same_and_bad_inputs_fail() {
    let turned = crate::orientation::orient(
        &shelf(),
        crate::orientation::ManualOrientation {
            rotation_deg: [0., 0., 37.],
        },
    )
    .expect("turn")
    .mesh;
    let result = landing(&turned, Some(20.));
    assert!((result.over_part_area_mm2 - 150.).abs() < 1e-6);
    assert!((result.over_bed_area_mm2 - 100.).abs() < 1e-6);
    let mesh = shelf();
    let map = overhang_map(&mesh, 45., || false).expect("map");
    let other = overhang_map(&turned, 45., || false).expect("turned map");
    let wrong = classify_bridges(&turned, &other, 20., || false).expect("bridges");
    let ledge = fixture(include_bytes!(
        "../../../tests/fixtures/synthetic/overhang_ledge.obj"
    ));
    let ledge_map = overhang_map(&ledge, 45., || false).expect("ledge map");
    assert!(support_landing(&mesh, &ledge_map, None, || false).is_err());
    let mut short = wrong;
    short.bridge.pop();
    assert!(support_landing(&mesh, &map, Some(&short), || false).is_err());
    assert!(matches!(
        support_landing(&mesh, &map, None, || true),
        Err(Error::Cancelled)
    ));
}

//! Opt-in: copyrighted source assets stay outside the repository.
use dpo_core::LengthUnit;
use dpo_io::{create_project, import_file, load_project, sha256, write_obj_new, ImportLimits};
use dpo_mesh::inspect;
use serde_json::Value;
use std::path::Path;

const MANIFEST: &str = include_str!("../../../tests/fixtures/real_world/manifest.json");

fn close(actual: f64, expected: f64) {
    assert!((actual - expected).abs() <= 1e-8 * expected.abs().max(1.));
}

#[test]
fn benchmark_registry_has_explicit_provenance_and_unmeasured_status() {
    let manifest: Value = serde_json::from_str(MANIFEST).unwrap();
    assert_eq!(manifest["schema_version"], 1);
    let fixtures = manifest["fixtures"].as_array().unwrap();
    assert_eq!(fixtures.len(), 3);
    for (fixture, id) in fixtures.iter().zip(["BM-01", "BM-02", "BM-03"]) {
        assert_eq!(fixture["id"], id);
        assert_eq!(fixture["sha256"].as_str().unwrap().len(), 64);
        assert!(fixture["source_url"]
            .as_str()
            .unwrap()
            .starts_with("https://www.printables.com/model/"));
        assert!(fixture["license_url"]
            .as_str()
            .unwrap()
            .starts_with("https://creativecommons.org/"));
        assert_eq!(fixture["slicer_validation"], "not_run");
        assert_eq!(fixture["physical_validation"], "not_run");
        assert_eq!(
            fixture["distribution"],
            "excluded_from_repository_and_release_bundles"
        );
    }
}

#[test]
#[ignore = "requires exact licensed originals in benchmarks/cache; see docs/PHASE1_BENCHMARKS.md"]
fn originals_import_export_and_project_roundtrip_without_source_changes() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let manifest: Value = serde_json::from_str(MANIFEST).unwrap();
    for fixture in manifest["fixtures"].as_array().unwrap() {
        let path = root.join(fixture["cache_path"].as_str().unwrap());
        let before =
            std::fs::read(&path).expect("missing fixture: follow docs/PHASE1_BENCHMARKS.md");
        assert_eq!(sha256(&before), fixture["sha256"], "{}", fixture["id"]);
        assert_eq!(
            before.len() as u64,
            fixture["byte_length"].as_u64().unwrap()
        );
        let imported =
            import_file(&path, LengthUnit::Millimetres, ImportLimits::default()).unwrap();
        let report = inspect(&imported.mesh).unwrap();
        let actual = serde_json::to_value(&report).unwrap();
        for key in [
            "vertex_count",
            "triangle_count",
            "boundary_edges",
            "non_manifold_edges",
            "inconsistent_winding_edges",
            "degenerate_triangles",
            "duplicate_triangles",
        ] {
            assert_eq!(
                actual[key], fixture["expected"][key],
                "{} {key}",
                fixture["id"]
            );
        }
        for (a, e) in report
            .dimensions_mm
            .into_iter()
            .zip(fixture["expected"]["dimensions_mm"].as_array().unwrap())
        {
            close(a, e.as_f64().unwrap());
        }
        close(
            report.surface_area_mm2,
            fixture["expected"]["surface_area_mm2"].as_f64().unwrap(),
        );
        close(
            report.volume_mm3.unwrap(),
            fixture["expected"]["volume_mm3"].as_f64().unwrap(),
        );
        assert_eq!(
            report.components.len() as u64,
            fixture["expected_components"].as_u64().unwrap()
        );
        assert_eq!(
            report.bounds_mm.fits_envelope([180.; 3]).unwrap(),
            fixture["fits_after_translation_without_rotation"]
                .as_bool()
                .unwrap()
        );
        let temp = tempfile::tempdir().unwrap();
        let obj = temp.path().join("copy.obj");
        let exported = write_obj_new(&obj, &imported.mesh).unwrap();
        assert_eq!(exported.sha256, sha256(&std::fs::read(&obj).unwrap()));
        let copy = import_file(&obj, LengthUnit::Millimetres, ImportLimits::default()).unwrap();
        let copied = inspect(&copy.mesh).unwrap();
        close(copied.surface_area_mm2, report.surface_area_mm2);
        close(copied.volume_mm3.unwrap(), report.volume_mm3.unwrap());
        assert_eq!(copy.mesh.vertices_mm, imported.mesh.vertices_mm);
        assert_eq!(copy.mesh.triangles, imported.mesh.triangles);
        let project = temp.path().join("original.dpo");
        create_project(&project, fixture["id"].as_str().unwrap(), &imported, vec![]).unwrap();
        let (_, reopened) = load_project(&project, ImportLimits::default()).unwrap();
        assert_eq!(reopened.vertices_mm, imported.mesh.vertices_mm);
        assert_eq!(reopened.triangles, imported.mesh.triangles);
        assert_eq!(std::fs::read(project.join("source.bin")).unwrap(), before);
        assert_eq!(std::fs::read(&path).unwrap(), before);
    }
}

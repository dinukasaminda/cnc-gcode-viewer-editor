use dpo_core::{LengthUnit, MeshFormat};
use dpo_io::{import_bytes, import_file, sha256, write_obj_new, ImportLimits};
use dpo_mesh::inspect;

#[test]
fn obj_export_roundtrips_geometry_and_hash_without_overwriting() {
    let mut mesh = import_bytes(
        include_bytes!("../../../tests/fixtures/synthetic/cube_20mm.obj"),
        MeshFormat::Obj,
        LengthUnit::Millimetres,
        ImportLimits::default(),
    )
    .unwrap();
    for p in &mut mesh.vertices_mm {
        for v in p {
            *v = *v * 1.23456789012345 + 0.000000001;
        }
    }
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("candidate.obj");
    let exported = write_obj_new(&path, &mesh).unwrap();
    let bytes = std::fs::read(&path).unwrap();
    assert_eq!(exported.sha256, sha256(&bytes));
    assert_eq!(exported.byte_length, bytes.len() as u64);
    let imported = import_file(&path, LengthUnit::Millimetres, ImportLimits::default()).unwrap();
    assert_eq!(mesh.vertices_mm, imported.mesh.vertices_mm);
    assert_eq!(mesh.triangles, imported.mesh.triangles);
    assert_eq!(
        inspect(&mesh).unwrap().volume_mm3,
        inspect(&imported.mesh).unwrap().volume_mm3
    );
    assert!(write_obj_new(&path, &mesh).is_err());
    assert_eq!(bytes, std::fs::read(&path).unwrap());
}

#[test]
fn object_names_cannot_inject_geometry_or_directives() {
    let mut mesh = import_bytes(
        include_bytes!("../../../tests/fixtures/synthetic/cube_20mm.obj"),
        MeshFormat::Obj,
        LengthUnit::Millimetres,
        ImportLimits::default(),
    )
    .unwrap();
    mesh.objects[0].name = "bad\nv 1000 1000 1000\r#comment".into();
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("candidate.obj");
    write_obj_new(&path, &mesh).unwrap();
    let imported = import_file(&path, LengthUnit::Millimetres, ImportLimits::default()).unwrap();
    assert_eq!(imported.mesh.vertices_mm.len(), 8);
    assert_eq!(imported.mesh.triangles.len(), 12);
    assert_eq!(imported.mesh.objects.len(), 1);
}

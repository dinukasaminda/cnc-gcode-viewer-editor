use dpo_core::PrinterProfile;
use dpo_io::MAX_PRINTER_PROFILE_BYTES;

const EXAMPLE: &[u8] = include_bytes!("../../../docs/examples/printer-constraints.json");

#[test]
fn printer_profile_snapshot_preserves_bytes_and_tracks_exact_file_identity() {
    let temp = tempfile::tempdir().expect("directory");
    let path = temp.path().join("printer.json");
    std::fs::write(&path, EXAMPLE).expect("write fixture");
    let loaded = dpo_io::load_printer_profile(&path).expect("valid profile");
    assert_eq!(loaded.source_bytes(), EXAMPLE);
    assert_eq!(loaded.sha256(), dpo_io::sha256(EXAMPLE));
    assert_eq!(loaded.profile().build_envelope_mm, [160., 170., 180.]);
    assert_eq!(std::fs::read(&path).expect("preserved input"), EXAMPLE);
    let compact = serde_json::to_vec(loaded.profile()).expect("json");
    std::fs::write(&path, &compact).expect("change on disk");
    let changed = dpo_io::load_printer_profile(&path).expect("reload");
    assert_eq!(loaded.profile(), changed.profile());
    assert_ne!(loaded.sha256(), changed.sha256());
    assert_eq!(loaded.source_bytes(), EXAMPLE);
}

#[test]
fn printer_profile_rejects_missing_unknown_duplicate_and_unsupported_fields() {
    let value: serde_json::Value = serde_json::from_slice(EXAMPLE).expect("example");
    for field in [
        "schema_version",
        "name",
        "revision",
        "build_envelope_mm",
        "nozzle_diameter_mm",
        "layer_height_range_mm",
    ] {
        let mut missing = value.clone();
        missing.as_object_mut().expect("object").remove(field);
        assert!(
            dpo_io::parse_printer_profile(&serde_json::to_vec(&missing).expect("json")).is_err()
        );
    }
    for (field, extra) in [
        ("schema_version", serde_json::json!(2)),
        ("units", serde_json::json!("inches")),
        ("inherits", serde_json::json!("external.json")),
        ("start_gcode", serde_json::json!("G28")),
    ] {
        let mut changed = value.clone();
        changed[field] = extra;
        assert!(
            dpo_io::parse_printer_profile(&serde_json::to_vec(&changed).expect("json")).is_err()
        );
    }
    let duplicate = String::from_utf8(EXAMPLE.to_vec()).expect("utf8").replacen(
        '{',
        "{\"schema_version\":1,",
        1,
    );
    assert!(dpo_io::parse_printer_profile(duplicate.as_bytes()).is_err());
    for malformed in [b"null".as_slice(), b"[]", b"{", b"\xff", b"{} trailing"] {
        assert!(dpo_io::parse_printer_profile(malformed).is_err());
    }
}

#[test]
fn printer_constraint_validation_rejects_nonfinite_and_incompatible_dimensions() {
    let profile: PrinterProfile = serde_json::from_slice(EXAMPLE).expect("example");
    for value in [0., -1., 10001., f64::NAN, f64::INFINITY] {
        let mut changed = profile.clone();
        changed.build_envelope_mm[1] = value;
        assert!(changed.validate().is_err());
    }
    for value in [0., 0.049, 5.1, f64::NAN, f64::INFINITY] {
        let mut changed = profile.clone();
        changed.nozzle_diameter_mm = value;
        assert!(changed.validate().is_err());
    }
    for range in [
        [0., 0.2],
        [0.3, 0.2],
        [0.1, 0.401],
        [f64::NAN, 0.2],
        [0.1, f64::INFINITY],
    ] {
        let mut changed = profile.clone();
        changed.layer_height_range_mm = range;
        assert!(changed.validate().is_err());
    }
    for text in [
        "",
        " leading",
        "trailing ",
        "control\nvalue",
        &"x".repeat(129),
    ] {
        for name in [true, false] {
            let mut changed = profile.clone();
            if name {
                changed.name = text.into();
            } else {
                changed.revision = text.into();
            }
            assert!(changed.validate().is_err());
        }
    }
    let mut boundary = profile;
    boundary.build_envelope_mm = [1., 10_000., 1.];
    boundary.nozzle_diameter_mm = 0.05;
    boundary.layer_height_range_mm = [0.05; 2];
    boundary.validate().expect("inclusive supported boundary");
}

#[test]
fn printer_profile_input_is_bounded_and_requires_a_regular_existing_file() {
    let mut bytes = EXAMPLE.to_vec();
    bytes.resize(MAX_PRINTER_PROFILE_BYTES, b' ');
    dpo_io::parse_printer_profile(&bytes).expect("exact byte limit");
    bytes.push(b' ');
    assert!(matches!(
        dpo_io::parse_printer_profile(&bytes),
        Err(dpo_io::Error::Limit(_))
    ));
    let temp = tempfile::tempdir().expect("directory");
    let path = temp.path().join("large.json");
    std::fs::write(&path, bytes).expect("oversized file");
    assert!(matches!(
        dpo_io::load_printer_profile(&path),
        Err(dpo_io::Error::Limit(_))
    ));
    assert!(dpo_io::load_printer_profile(temp.path()).is_err());
    assert!(dpo_io::load_printer_profile(&temp.path().join("missing.json")).is_err());
}

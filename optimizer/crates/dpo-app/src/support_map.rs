//! `dpo support-map`: overhangs, bridge candidates and support landing for one pose.
//!
//! Matches the desktop overhang map: the same classifier, bridge rule and
//! vertical-column landing check, applied to the source as imported, to a saved
//! project orientation, or to an explicit rotation. Geometric proxy only.
use dpo_core::{LengthUnit, SourceAsset};
use dpo_io::{import_file_with_units, load_project_orientation, load_project_source, ImportLimits};
use dpo_optimize::bridges::{self, BridgeMap};
use dpo_optimize::orientation::{self, ManualOrientation};
use dpo_optimize::overhang::{self, OverhangMap};
use dpo_optimize::support_landing::{self, LandingMap};
use serde::Serialize;
use std::error::Error;
use std::path::Path;

pub struct Options {
    pub units: Option<LengthUnit>,
    pub rotation_deg: Option<[f64; 3]>,
    pub overhang_angle_deg: f64,
    pub max_bridge_mm: f64,
    pub json: bool,
}

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
enum OrientationSource {
    Source,
    SavedProject,
    CommandLine,
}

#[derive(Serialize)]
struct Report {
    report_schema_version: u32,
    source: SourceAsset,
    orientation_deg: [f64; 3],
    orientation_source: OrientationSource,
    overhang: OverhangMap,
    bridges: BridgeMap,
    support_landing: LandingMap,
    evidence: &'static str,
    slicer_metrics: Option<()>,
}

pub fn parse_rotation(value: &str) -> Result<[f64; 3], String> {
    let parts = value
        .split(',')
        .map(|v| v.trim().parse::<f64>())
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| "rotation must contain three numbers: X,Y,Z degrees".to_string())?;
    let rotation: [f64; 3] = parts
        .try_into()
        .map_err(|_| "rotation must contain three angles".to_string())?;
    if rotation.iter().any(|v| !v.is_finite()) {
        return Err("rotation angles must be finite".into());
    }
    Ok(rotation)
}

pub fn run(input: &Path, options: Options) -> Result<(), Box<dyn Error>> {
    let limits = ImportLimits::default();
    let (source, mesh, saved) = if input.is_dir() {
        if options.units.is_some() {
            return Err("--units applies to model files; projects record their units".into());
        }
        let (project, imported) = load_project_source(input, limits)?;
        let saved = load_project_orientation(input, &project)?;
        (project.source, imported.mesh, saved)
    } else {
        let imported = import_file_with_units(input, options.units, limits)?;
        (imported.source().clone(), imported.mesh, None)
    };
    let (rotation_deg, orientation_source) = match (options.rotation_deg, saved) {
        (Some(rotation), _) => (rotation, OrientationSource::CommandLine),
        (None, Some(rotation)) => (rotation, OrientationSource::SavedProject),
        (None, None) => ([0.; 3], OrientationSource::Source),
    };
    let pose = ManualOrientation { rotation_deg };
    pose.validate()?;
    // The identity pose maps the source as imported, like the desktop does.
    let mesh = if pose.is_identity() {
        mesh
    } else {
        orientation::orient(&mesh, pose)?.mesh
    };
    let never = || false;
    let overhang = overhang::overhang_map(&mesh, options.overhang_angle_deg, never)?;
    let bridges = bridges::classify_bridges(&mesh, &overhang, options.max_bridge_mm, never)?;
    let landing = support_landing::support_landing(&mesh, &overhang, Some(&bridges), never)?;
    let report = Report {
        report_schema_version: 1,
        source,
        orientation_deg: pose.normalized().rotation_deg,
        orientation_source,
        overhang,
        bridges,
        support_landing: landing,
        evidence: "geometric_proxy",
        slicer_metrics: None,
    };
    if options.json {
        println!("{}", serde_json::to_string_pretty(&report)?);
    } else {
        print_text(&report);
    }
    Ok(())
}

fn print_text(report: &Report) {
    let [x, y, z] = report.orientation_deg;
    let from = match report.orientation_source {
        OrientationSource::Source => "source as imported",
        OrientationSource::SavedProject => "saved project orientation",
        OrientationSource::CommandLine => "--rotation",
    };
    let (o, b, l) = (&report.overhang, &report.bridges, &report.support_landing);
    println!(
        "Source: {}\nSHA-256: {}",
        report.source.original_name, report.source.sha256
    );
    println!("Orientation: X {x:.3}°, Y {y:.3}°, Z {z:.3}° ({from})");
    println!(
        "Overhang: {:.3} mm² of {:.3} mm² surface ({} faces) beyond {:.1}° from vertical",
        o.overhang_area_mm2,
        o.surface_area_mm2,
        o.overhang_faces,
        o.overhang_angle_from_vertical_deg
    );
    println!("Bed contact: {:.3} mm²", o.bed_contact_area_mm2);
    let longest = b.spans_mm.iter().copied().fold(0., f64::max);
    println!(
        "Bridge candidates within {:.3} mm: {:.3} mm² in {} region(s), longest span {longest:.3} mm",
        b.max_span_mm,
        b.bridge_area_mm2,
        b.spans_mm.len()
    );
    println!(
        "Support columns: {:.3} mm² over the bed, {:.3} mm² resting on the part ({} face(s)), tallest {:.3} mm ({} samples at {:.3} mm)",
        l.over_bed_area_mm2,
        l.over_part_area_mm2,
        l.landing_faces,
        l.tallest_column_mm,
        l.samples,
        l.sample_spacing_mm
    );
    println!("Geometric proxy only: vertical columns; no slicer supports, material or print time.");
}

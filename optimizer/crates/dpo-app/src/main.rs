use clap::{Parser, Subcommand, ValueEnum};
use dpo_core::{LengthUnit, RegionMask, RegionMode, SourceAsset, DEFAULT_BOUNDARY_TOLERANCE_MM};
use dpo_io::{create_project, import_file_with_units, load_project, ImportLimits};
use dpo_mesh::{inspect, Mesh, MeshReport};
use serde::Serialize;
use std::{error::Error, path::PathBuf, process::ExitCode};

mod optimization;
mod support_map;

#[derive(Parser)]
#[command(
    name = "dpo",
    version,
    about = "Dhorix Print Optimizer — mesh inspection and orientation screening"
)]
struct Args {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Validate Dhorix printer constraints and show exact file provenance; no slicing.
    InspectPrinterProfile {
        input: PathBuf,
        #[arg(long)]
        json: bool,
    },
    /// Screen print orientations using geometry proxies; export a new comparison bundle.
    Optimize {
        project: PathBuf,
        /// Rectangular build envelope in millimetres, X,Y,Z.
        #[arg(long, value_parser = parse_bed)]
        bed: [f64; 3],
        /// New output directory; existing outputs and sources are never overwritten.
        #[arg(long)]
        out: PathBuf,
        /// Permit whole-part rigid rotation, including fully locked parts; local masks stay unchanged.
        #[arg(long)]
        allow_reorientation: bool,
        /// Number of axis-aligned orientations to evaluate (1..24), including the baseline.
        #[arg(long, default_value_t = 24)]
        max_candidates: usize,
        #[arg(long, default_value_t = 42)]
        seed: u64,
        /// Overhang threshold measured from vertical; geometry heuristic, not a slicer setting.
        #[arg(long, default_value_t = 45.0)]
        overhang_angle: f64,
        #[arg(long)]
        json: bool,
    },
    /// Inspect STL/OBJ (explicit --units) or 3MF (embedded units).
    Inspect {
        input: PathBuf,
        /// Required for STL/OBJ; for 3MF, an optional assertion of the embedded unit.
        #[arg(long, value_enum)]
        units: Option<Units>,
        /// Optional build envelope in mm, X,Y,Z; checks fit after translation only.
        #[arg(long, value_parser = parse_bed)]
        bed: Option<[f64; 3]>,
        #[arg(long)]
        json: bool,
    },
    /// Create a new directory project with exact source bytes and a fully locked region.
    Import {
        input: PathBuf,
        /// Required for STL/OBJ; for 3MF, an optional assertion of the embedded unit.
        #[arg(long, value_enum)]
        units: Option<Units>,
        /// New directory path, conventionally ending in .dpo. Must not exist.
        #[arg(long)]
        project: PathBuf,
        #[arg(long)]
        name: Option<String>,
    },
    /// Map overhangs, bridge candidates and support landing (geometric proxy; no slicing).
    SupportMap {
        /// STL/OBJ/3MF model, or a .dpo project (uses its saved orientation).
        input: PathBuf,
        /// Required for STL/OBJ; for 3MF, an optional assertion of the embedded unit.
        #[arg(long, value_enum)]
        units: Option<Units>,
        /// Degrees about X, then Y, then Z; overrides a project's saved orientation.
        #[arg(long, value_parser = support_map::parse_rotation, allow_hyphen_values = true)]
        rotation: Option<[f64; 3]>,
        /// Overhang threshold measured from vertical; geometry heuristic, not a slicer setting.
        #[arg(long, default_value_t = 45.0)]
        overhang_angle: f64,
        /// Longest span treated as a bridge candidate, in millimetres.
        #[arg(long, default_value_t = 20.0)]
        max_bridge: f64,
        #[arg(long)]
        json: bool,
    },
    /// Verify a saved project's source hash and inspect its geometry.
    Open {
        project: PathBuf,
        #[arg(long, value_parser = parse_bed)]
        bed: Option<[f64; 3]>,
        #[arg(long)]
        json: bool,
    },
}

#[derive(Clone, Copy, ValueEnum)]
enum Units {
    Mm,
    Cm,
    M,
    In,
}
impl From<Units> for LengthUnit {
    fn from(value: Units) -> Self {
        match value {
            Units::Mm => Self::Millimetres,
            Units::Cm => Self::Centimetres,
            Units::M => Self::Metres,
            Units::In => Self::Inches,
        }
    }
}

fn parse_bed(value: &str) -> Result<[f64; 3], String> {
    let parts = value
        .split(',')
        .map(|v| v.trim().parse::<f64>())
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| "bed must contain three numbers: X,Y,Z".to_string())?;
    let bed: [f64; 3] = parts
        .try_into()
        .map_err(|_| "bed must contain three dimensions".to_string())?;
    if bed.iter().any(|v| !v.is_finite() || *v <= 0.) {
        return Err("bed dimensions must be finite and positive".into());
    }
    Ok(bed)
}

#[derive(Serialize)]
struct Inspection<'a> {
    report_schema_version: u32,
    source: &'a SourceAsset,
    geometry: MeshReport,
    build_envelope_mm: Option<[f64; 3]>,
    fits_after_translation_without_rotation: Option<bool>,
    slicer_metrics: Option<()>,
    structural_results: Option<()>,
}

fn print_report(
    source: &SourceAsset,
    mesh: &Mesh,
    bed: Option<[f64; 3]>,
    json: bool,
) -> Result<(), Box<dyn Error>> {
    let geometry = inspect(mesh)?;
    let fits = bed
        .map(|b| geometry.bounds_mm.fits_envelope(b))
        .transpose()?;
    let report = Inspection {
        report_schema_version: 1,
        source,
        geometry,
        build_envelope_mm: bed,
        fits_after_translation_without_rotation: fits,
        slicer_metrics: None,
        structural_results: None,
    };
    if json {
        println!("{}", serde_json::to_string_pretty(&report)?);
    } else {
        let g = &report.geometry;
        println!(
            "Source: {}\nSHA-256: {}",
            source.original_name, source.sha256
        );
        println!(
            "{} vertices, {} triangles, {} edge-connected component(s)",
            g.vertex_count,
            g.triangle_count,
            g.components.len()
        );
        println!(
            "Dimensions: {:.6} × {:.6} × {:.6} mm",
            g.dimensions_mm[0], g.dimensions_mm[1], g.dimensions_mm[2]
        );
        println!("Surface area: {:.6} mm²", g.surface_area_mm2);
        match g.volume_mm3 {
            Some(volume) => {
                println!("Oriented-shell volume: {volume:.6} mm³ (not filament consumption)")
            }
            None => println!("Volume: unavailable — mesh topology or orientation needs review"),
        }
        println!(
            "Edges: {} open, {} non-manifold, {} inconsistent winding",
            g.boundary_edges, g.non_manifold_edges, g.inconsistent_winding_edges
        );
        if let Some(fits) = fits {
            println!("Envelope fit after translation, without rotation: {fits}");
        }
        for warning in &g.warnings {
            println!("Warning: {warning}");
        }
        println!("Slicing and structural analysis: not run");
    }
    Ok(())
}

fn run(args: Args) -> Result<(), Box<dyn Error>> {
    let limits = ImportLimits::default();
    match args.command {
        Command::InspectPrinterProfile { input, json } => {
            let loaded = dpo_io::load_printer_profile(&input)?;
            if json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&serde_json::json!({
                        "report_schema_version": 1,
                        "profile": loaded.profile(),
                        "source_sha256": loaded.sha256(),
                        "source_byte_length": loaded.source_bytes().len(),
                        "manufacturer_verified": false,
                        "slicer_metrics": null
                    }))?
                );
            } else {
                let profile = loaded.profile();
                println!("{} · revision {}\nEnvelope (mm): {:?}\nNozzle (mm): {}\nLayer range (mm): {:?}\nSHA-256: {}\nUser-declared constraints; manufacturer verification and slicing not performed.",
                    profile.name, profile.revision, profile.build_envelope_mm, profile.nozzle_diameter_mm, profile.layer_height_range_mm, loaded.sha256());
            }
        }
        Command::Optimize {
            project,
            bed,
            out,
            allow_reorientation,
            max_candidates,
            seed,
            overhang_angle,
            json,
        } => {
            optimization::run(
                &project,
                &out,
                dpo_optimize::SearchOptions {
                    build_envelope_mm: bed,
                    max_candidates,
                    seed,
                    overhang_angle_from_vertical_deg: overhang_angle,
                    allow_reorientation,
                },
                json,
            )?;
        }
        Command::Inspect {
            input,
            units,
            bed,
            json,
        } => {
            let imported = import_file_with_units(&input, units.map(Into::into), limits)?;
            print_report(imported.source(), &imported.mesh, bed, json)?;
        }
        Command::Import {
            input,
            units,
            project,
            name,
        } => {
            let imported = import_file_with_units(&input, units.map(Into::into), limits)?;
            let report = inspect(&imported.mesh)?;
            let name = name.unwrap_or_else(|| {
                input
                    .file_stem()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned()
            });
            let regions = vec![RegionMask {
                id: "original-model".into(),
                bounds_mm: report.bounds_mm,
                mode: RegionMode::FullyLocked,
                boundary_tolerance_mm: DEFAULT_BOUNDARY_TOLERANCE_MM,
                protected_features: vec![],
            }];
            create_project(&project, &name, &imported, regions)?;
            println!(
                "Created {}\nOriginal source preserved; all geometry is fully locked.",
                project.display()
            );
            print_report(imported.source(), &imported.mesh, None, false)?;
        }
        Command::SupportMap {
            input,
            units,
            rotation,
            overhang_angle,
            max_bridge,
            json,
        } => {
            support_map::run(
                &input,
                support_map::Options {
                    units: units.map(Into::into),
                    rotation_deg: rotation,
                    overhang_angle_deg: overhang_angle,
                    max_bridge_mm: max_bridge,
                    json,
                },
            )?;
        }
        Command::Open { project, bed, json } => {
            let (project, mesh) = load_project(&project, limits)?;
            print_report(&project.source, &mesh, bed, json)?;
        }
    }
    Ok(())
}

fn main() -> ExitCode {
    match run(Args::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("dpo: {error}");
            ExitCode::from(1)
        }
    }
}

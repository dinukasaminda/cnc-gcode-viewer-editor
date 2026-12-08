//! Capability discovery and print-model inspection.
use crate::robot_inputs::parse;
use crate::tools;
use crate::workspace::Workspace;
use crate::ToolError;
use dpo_core::LengthUnit;
use dpo_io::{import_file_with_units, ImportLimits};
use dpo_mesh::inspect;
use serde::Deserialize;
use serde_json::{json, Value};

pub fn capabilities(workspace: &Workspace) -> Value {
    let names: Vec<Value> = tools::catalog()
        .into_iter()
        .map(|t| t["name"].clone())
        .collect();
    json!({
        "server": "dhorix-print-optimizer",
        "version": env!("CARGO_PKG_VERSION"),
        "protocol_versions": crate::PROTOCOL_VERSIONS,
        "workspace": ".",
        "read_only": workspace.read_only(),
        "units": "millimetres, kilograms, degrees, newton-metres",
        "tools": names,
        "never": [
            "runs shell commands, scripts or external programs (Blender, slicers)",
            "overwrites or deletes existing files",
            "reads outside the workspace",
        ],
        "model_formats": ["stl", "obj", "3mf"],
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct InspectArgs {
    path: String,
    units: Option<Units>,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Units {
    Mm,
    Cm,
    M,
    In,
}

pub fn inspect_model(workspace: &Workspace, arguments: &Value) -> Result<Value, ToolError> {
    let args: InspectArgs = parse(arguments)?;
    let path = workspace.input(&args.path)?;
    let units = args.units.map(|u| match u {
        Units::Mm => LengthUnit::Millimetres,
        Units::Cm => LengthUnit::Centimetres,
        Units::M => LengthUnit::Metres,
        Units::In => LengthUnit::Inches,
    });
    let model = import_file_with_units(&path, units, ImportLimits::default())?;
    let report = inspect(&model.mesh).map_err(|e| ToolError::InvalidInput(e.to_string()))?;
    let source = model.source();
    Ok(json!({
        "file": workspace.show(&path),
        "sha256": source.sha256,
        "format": source.format,
        "input_units": source.input_units,
        "vertices": report.vertex_count,
        "triangles": report.triangle_count,
        "objects": report.objects.len(),
        "components": report.components.len(),
        "dimensions_mm": report.dimensions_mm,
        "bounds_mm": report.bounds_mm,
        "surface_area_mm2": report.surface_area_mm2,
        "closed_shell_volume_mm3": report.volume_mm3,
        "volume_note": "Oriented-shell volume, not filament use; slicing was not run.",
        "open_edges": report.boundary_edges,
        "non_manifold_edges": report.non_manifold_edges,
        "inconsistent_winding_edges": report.inconsistent_winding_edges,
        "warnings": report.warnings,
    }))
}

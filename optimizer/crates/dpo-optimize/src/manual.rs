//! Manual settings experiments. No slicer invocation, ranking or predicted savings.
use dpo_core::{Bounds, PrinterProfile, Project};
use dpo_mesh::Mesh;
use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Slicer {
    BambuStudio,
    CrealityPrint,
}

impl Slicer {
    pub fn label(self) -> &'static str {
        match self {
            Self::BambuStudio => "Bambu Studio",
            Self::CrealityPrint => "Creality Print",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum InfillPattern {
    Grid,
    Gyroid,
}

impl InfillPattern {
    pub fn label(self) -> &'static str {
        match self {
            Self::Grid => "Grid",
            Self::Gyroid => "Gyroid",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Parameters {
    pub layer_height_mm: f64,
    pub wall_loops: u32,
    pub top_shell_layers: u32,
    pub bottom_shell_layers: u32,
    pub infill_percent: u32,
    pub infill_pattern: InfillPattern,
    pub enable_support: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub printer: PrinterProfile,
    pub slicer: Slicer,
    /// User's filament/profile name. Does not infer temperatures or strength.
    pub material: String,
    pub baseline: Parameters,
    pub trial_infill_percent: u32,
    pub trial_layer_height_mm: f64,
}

#[derive(Debug, Error)]
#[error("invalid manual parameter request: {0}")]
pub struct Error(pub String);

impl Request {
    pub fn validate(&self) -> Result<(), Error> {
        self.printer.validate().map_err(|e| Error(e.to_string()))?;
        if self.material.is_empty()
            || self.material.trim() != self.material
            || self.material.len() > 128
            || self.material.chars().any(char::is_control)
        {
            return Err(Error("material must be trimmed, nonempty and at most 128 bytes without control characters".into()));
        }
        let [min, max] = self.printer.layer_height_range_mm;
        for height in [self.baseline.layer_height_mm, self.trial_layer_height_mm] {
            if !height.is_finite() || height < min || height > max {
                return Err(Error(
                    "layer height is outside the declared printer limits".into(),
                ));
            }
        }
        if self.trial_layer_height_mm < self.baseline.layer_height_mm
            || self.trial_infill_percent > self.baseline.infill_percent
            || self.baseline.infill_percent > 100
        {
            return Err(Error("trials must use no more infill (0–100%) and no finer layer height than the baseline".into()));
        }
        if [
            self.baseline.wall_loops,
            self.baseline.top_shell_layers,
            self.baseline.bottom_shell_layers,
        ]
        .iter()
        .any(|n| !(1..=100).contains(n))
        {
            return Err(Error(
                "wall loops and top/bottom layers must be 1–100".into(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Serialize)]
pub struct Trial {
    pub name: String,
    pub parameters: Parameters,
}

#[derive(Debug, Serialize)]
pub struct Plan {
    pub schema_version: u32,
    pub input_project: Project,
    pub source_geometry_sha256: String,
    pub request: Request,
    pub fits_envelope_after_translation: bool,
    pub policy_denials: Vec<dpo_regions::Denial>,
    pub trials: Vec<Trial>,
    pub slicer_metrics: Option<()>,
    pub structural_results: Option<()>,
}

/// Propose at most four whole-model process settings lists for the unchanged
/// original mesh. Restrictions are checked over the complete source-frame bounds.
/// A locked overlap leaves only the user's baseline, never an unauthorized trial.
pub fn generate(project: &Project, mesh: &Mesh, request: Request) -> Result<Plan, Error> {
    project.validate().map_err(|e| Error(e.to_string()))?;
    request.validate()?;
    if mesh.triangles.len() > crate::MAX_TRIANGLES {
        return Err(Error(
            "manual plan exceeds the 250000-triangle limit".into(),
        ));
    }
    mesh.validate().map_err(|e| Error(e.to_string()))?;
    dpo_mesh::validate_face_sets(mesh, &project.face_sets).map_err(|e| Error(e.to_string()))?;
    let mut bounds = Bounds {
        min: [f64::INFINITY; 3],
        max: [f64::NEG_INFINITY; 3],
    };
    for p in &mesh.vertices_mm {
        for (axis, value) in p.iter().enumerate() {
            bounds.min[axis] = bounds.min[axis].min(*value);
            bounds.max[axis] = bounds.max[axis].max(*value);
        }
    }
    let policy_denials = dpo_regions::preflight(
        &project.regions,
        bounds,
        dpo_regions::OperationKind::LocalProcessSettings,
    )
    .map_err(|e| Error(e.to_string()))?;
    let mut trials = vec![Trial {
        name: "Baseline — user-entered settings".into(),
        parameters: request.baseline.clone(),
    }];
    if policy_denials.is_empty() {
        let less_infill = request.trial_infill_percent < request.baseline.infill_percent;
        let coarser = request.trial_layer_height_mm > request.baseline.layer_height_mm;
        if less_infill {
            trials.push(Trial {
                name: "Lower infill trial".into(),
                parameters: Parameters {
                    infill_percent: request.trial_infill_percent,
                    ..request.baseline.clone()
                },
            });
        }
        if coarser {
            trials.push(Trial {
                name: "Coarser layers trial".into(),
                parameters: Parameters {
                    layer_height_mm: request.trial_layer_height_mm,
                    ..request.baseline.clone()
                },
            });
        }
        if less_infill && coarser {
            trials.push(Trial {
                name: "Combined trial".into(),
                parameters: Parameters {
                    infill_percent: request.trial_infill_percent,
                    layer_height_mm: request.trial_layer_height_mm,
                    ..request.baseline.clone()
                },
            });
        }
    }
    Ok(Plan {
        schema_version: 1,
        input_project: project.clone(),
        source_geometry_sha256: dpo_mesh::geometry_sha256(mesh),
        fits_envelope_after_translation: bounds
            .fits_envelope(request.printer.build_envelope_mm)
            .map_err(|e| Error(e.to_string()))?,
        request,
        policy_denials,
        trials,
        slicer_metrics: None,
        structural_results: None,
    })
}

/// Human-readable transfer sheet. No preset import, command line or G-code output.
pub fn parameter_text(plan: &Plan, index: usize) -> Result<String, Error> {
    let trial = plan
        .trials
        .get(index)
        .ok_or_else(|| Error("unknown parameter trial".into()))?;
    let r = &plan.request;
    let p = &trial.parameters;
    let baseline = &r.baseline;
    let rows = [
        (
            "Layer height (mm)",
            p.layer_height_mm.to_string(),
            baseline.layer_height_mm.to_string(),
        ),
        (
            "Wall loops / wall line count",
            p.wall_loops.to_string(),
            baseline.wall_loops.to_string(),
        ),
        (
            "Top shell layers",
            p.top_shell_layers.to_string(),
            baseline.top_shell_layers.to_string(),
        ),
        (
            "Bottom shell layers",
            p.bottom_shell_layers.to_string(),
            baseline.bottom_shell_layers.to_string(),
        ),
        (
            "Sparse infill density (%)",
            p.infill_percent.to_string(),
            baseline.infill_percent.to_string(),
        ),
        (
            "Sparse infill pattern",
            p.infill_pattern.label().into(),
            baseline.infill_pattern.label().into(),
        ),
        (
            "Enable support",
            p.enable_support.to_string(),
            baseline.enable_support.to_string(),
        ),
    ];
    let mut text = format!("DHORIX — MANUAL PARAMETER LIST\n{}\nPrinter: {}\nSlicer: {}\nMaterial/profile: {}\nNozzle: {} mm\nModel: {}\nSource SHA-256: {}\nGeometry SHA-256: {}\nOriginal source geometry; orientation is chosen manually in the slicer.\nEnvelope fit after translation only: {}\n\nParameter: selected value [baseline]\n", trial.name, r.printer.name, r.slicer.label(), r.material, r.printer.nozzle_diameter_mm, plan.input_project.source.original_name.replace(['\n', '\r'], " "), plan.input_project.source.sha256, plan.source_geometry_sha256, plan.fits_envelope_after_translation);
    for (label, selected, original) in rows {
        text.push_str(&format!("{label}: {selected} [{original}]\n"));
    }
    text.push_str("\nUse your slicer's matching printer/nozzle and filament preset. Keep its temperature, cooling, speed, flow, first-layer, support style and other settings unchanged between comparisons. Labels may vary by slicer version. Check top/bottom minimum-thickness overrides and variable/adaptive layer settings.\nThese values are user-entered or unvalidated trials, not ranked recommendations. A coarser layer changes surface finish and shell thickness; less infill may reduce stiffness/strength. No print-time, mass, cost or strength improvement has been measured. Slice baseline and trial manually with identical remaining settings; compare preview and statistics before choosing. No slicer is launched by Dhorix.\n");
    if !plan.policy_denials.is_empty() {
        text.push_str("\nOnly baseline listed: whole-model process changes are blocked by region permissions.\n");
    }
    Ok(text)
}

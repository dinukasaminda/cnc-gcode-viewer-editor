//! Desktop orchestration over the same deterministic engine used by the CLI.
use crate::scene::Scene;
use dpo_mesh::Mesh;
use dpo_optimize::{geometry_sha256, ScreeningStatus, SearchReport};
use std::{io::Write, path::Path, sync::Arc};

pub struct Preview {
    pub index: usize,
    pub stack_step: Option<usize>,
    pub mesh: Arc<Mesh>,
    pub scene: Arc<Scene>,
}

impl Preview {
    pub fn label(&self) -> String {
        self.stack_step.map_or_else(
            || format!("Candidate {:02}", self.index + 1),
            |step| format!("History step {step}"),
        )
    }
}

pub fn preview(report: &SearchReport, source: &Mesh, index: usize) -> Result<Preview, String> {
    if geometry_sha256(source) != report.source_geometry_sha256 {
        return Err("Optimization results belong to a different source model".into());
    }
    let candidate = report.candidates.get(index).ok_or("Unknown candidate")?;
    if candidate.status != ScreeningStatus::Screened {
        return Err("Rejected candidates cannot be previewed or exported".into());
    }
    let mesh = candidate
        .placement
        .apply_mesh(source)
        .map_err(|e| e.to_string())?;
    if candidate.geometry_sha256.as_deref() != Some(geometry_sha256(&mesh).as_str()) {
        return Err("Candidate geometry does not match the screening report".into());
    }
    let inspected = dpo_mesh::inspect(&mesh).map_err(|e| e.to_string())?;
    let scene = Scene::build(&mesh, &inspected).map_err(|e| e.to_string())?;
    Ok(Preview {
        index,
        stack_step: None,
        mesh: Arc::new(mesh),
        scene: Arc::new(scene),
    })
}

/// Exports one explicitly chosen candidate plus the complete search and provenance.
/// New directory only; failed writes leave a partial directory for inspection.
pub fn export(
    report: &SearchReport,
    source: &Mesh,
    index: usize,
    out: &Path,
) -> Result<(), String> {
    if std::fs::symlink_metadata(out).is_ok() {
        return Err("Output already exists; choose a new folder".into());
    }
    let candidate = preview(report, source, index)?;
    std::fs::create_dir(out).map_err(|e| e.to_string())?;
    let artifact = dpo_io::write_obj_new(&out.join("candidate.obj"), &candidate.mesh)
        .map_err(|e| e.to_string())?;
    let json = serde_json::to_vec_pretty(&serde_json::json!({
        "search": report,
        "artifacts": [{"candidate_id": report.candidates[index].id, "path": "candidate.obj",
            "sha256": artifact.sha256, "byte_length": artifact.byte_length, "units": "millimetres"}]
    }))
    .map_err(|e| e.to_string())?;
    let mut file = std::fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(out.join("report.json"))
        .map_err(|e| e.to_string())?;
    file.write_all(&json)
        .and_then(|_| file.sync_all())
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::loader::{load, Input, Model};
    use std::sync::atomic::AtomicBool;

    fn report(model: &Model, bed: [f64; 3]) -> SearchReport {
        dpo_optimize::search(
            &model.project.clone(),
            &model.mesh,
            dpo_optimize::SearchOptions {
                build_envelope_mm: bed,
                max_candidates: 24,
                seed: 42,
                overhang_angle_from_vertical_deg: 45.,
                allow_reorientation: true,
            },
        )
        .unwrap()
    }

    #[test]
    fn mismatched_source_or_candidate_hash_cannot_create_an_export() {
        let model = load(Input::Demo, &AtomicBool::new(false)).unwrap();
        let mut report = report(&model, [180.; 3]);
        let mut changed = (*model.mesh).clone();
        changed.vertices_mm[0][0] += 1.;
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("export");
        assert!(export(&report, &changed, 0, &out)
            .unwrap_err()
            .contains("different source"));
        assert!(!out.exists());
        report.candidates[0].geometry_sha256 = Some("0".repeat(64));
        assert!(export(&report, &model.mesh, 0, &out)
            .unwrap_err()
            .contains("does not match"));
        assert!(!out.exists());
    }

    #[test]
    fn rejected_and_unknown_candidates_never_preview_or_export() {
        let model = load(Input::Demo, &AtomicBool::new(false)).unwrap();
        let report = report(&model, [1.; 3]);
        assert!(preview(&report, &model.mesh, 0).is_err());
        assert!(preview(&report, &model.mesh, 100).is_err());
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("export");
        assert!(export(&report, &model.mesh, 0, &out).is_err());
        assert!(!out.exists());
    }
}

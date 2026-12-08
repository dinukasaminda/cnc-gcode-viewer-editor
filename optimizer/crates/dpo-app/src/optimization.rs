use dpo_io::{load_project, write_obj_new, ImportLimits};
use dpo_optimize::{
    geometry_sha256, search, Outcome, ScreeningStatus, SearchOptions, SearchReport,
};
use serde::Serialize;
use std::{error::Error, fs::OpenOptions, io::Write, path::Path};

#[derive(Serialize)]
struct Artifact {
    candidate_id: String,
    path: String,
    sha256: String,
    byte_length: u64,
    units: &'static str,
}

#[derive(Serialize)]
struct Bundle {
    search: SearchReport,
    artifacts: Vec<Artifact>,
}

fn write_new(path: &Path, bytes: &[u8]) -> Result<(), Box<dyn Error>> {
    let mut file = OpenOptions::new().write(true).create_new(true).open(path)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    Ok(())
}

fn markdown(report: &SearchReport) -> String {
    let mut text = format!("# Orientation screening\n\nOutcome: **{:?}**\n\nRun: `{}`\n\nThis comparison uses geometric proxies only. Slicing and structural analysis have not run.\n\n| Candidate | Baseline | Status | Proxy Pareto | Overhang proxy (mm²) | Height (mm) | Bed contact (mm²) |\n|---|---|---|---|---:|---:|---:|\n", report.outcome, report.run_id);
    for c in &report.candidates {
        let values = c
            .proxy_metrics
            .map(|m| {
                format!(
                    "{:.6} | {:.6} | {:.6}",
                    m.overhang_area_proxy_mm2, m.build_height_mm, m.bed_contact_area_mm2
                )
            })
            .unwrap_or_else(|| "not evaluated | not evaluated | not evaluated".into());
        text.push_str(&format!(
            "| {} | {} | {:?} | {} | {} |\n",
            c.id, c.baseline, c.status, c.on_proxy_pareto_front, values
        ));
    }
    text.push_str("\n## Rejections\n\n");
    if report
        .candidates
        .iter()
        .all(|c| c.rejection_reasons.is_empty())
    {
        text.push_str("None.\n");
    }
    for c in &report.candidates {
        for reason in &c.rejection_reasons {
            text.push_str(&format!("- `{}`: {reason}\n", c.id));
        }
    }
    text.push_str("\n## Scope and limitations\n\n");
    for warning in &report.warnings {
        text.push_str(&format!("- {warning}\n"));
    }
    text.push_str("\nExported OBJ coordinates are millimetres in the print frame. Region masks remain in the original model frame in report.json; each candidate records the transform. Open an OBJ with explicit millimetre units and slice with a validated profile before making print decisions.\n");
    text
}

pub fn run(
    project_path: &Path,
    out: &Path,
    options: SearchOptions,
    json: bool,
) -> Result<(), Box<dyn Error>> {
    // Refuse existing files/directories/symlinks before doing expensive geometry work.
    match std::fs::symlink_metadata(out) {
        Ok(_) => return Err("output already exists; choose a new run directory".into()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(e.into()),
    }
    let (project, mesh) = load_project(project_path, ImportLimits::default())?;
    let report = search(&project, &mesh, options)?;
    std::fs::create_dir(out)?;
    let mut artifacts = Vec::new();
    for candidate in &report.candidates {
        if candidate.status != ScreeningStatus::Screened {
            continue;
        }
        let placed = candidate.placement.apply_mesh(&mesh)?;
        if candidate.geometry_sha256.as_deref() != Some(&geometry_sha256(&placed)) {
            return Err("candidate geometry changed between evaluation and export".into());
        }
        let path = format!("{}.obj", candidate.id);
        let exported = write_obj_new(&out.join(&path), &placed)?;
        artifacts.push(Artifact {
            candidate_id: candidate.id.clone(),
            path,
            sha256: exported.sha256,
            byte_length: exported.byte_length,
            units: "millimetres",
        });
    }
    let summary = markdown(&report);
    let bundle = Bundle {
        search: report,
        artifacts,
    };
    write_new(&out.join("comparison.md"), summary.as_bytes())?;
    let json_bytes = serde_json::to_vec_pretty(&bundle)?;
    // A complete, parseable report.json is the completion marker. A failed write
    // can leave a partial report, which must not be treated as a completed run.
    write_new(&out.join("report.json"), &json_bytes)?;
    if json {
        println!("{}", String::from_utf8(json_bytes)?);
    } else {
        println!(
            "Orientation screening: {:?}\nEvaluated: {}\nProxy Pareto candidates: {}\nReport: {}",
            bundle.search.outcome,
            bundle.search.candidates.len(),
            bundle.search.pareto_candidate_ids.len(),
            out.join("comparison.md").display()
        );
        println!("Geometry proxies only. No measured filament, support, time or strength improvement is claimed.");
    }
    if bundle.search.outcome == Outcome::NoFittingOrientation {
        return Err(
            "no orientation passed screening; rejection reasons were saved in the report".into(),
        );
    }
    Ok(())
}

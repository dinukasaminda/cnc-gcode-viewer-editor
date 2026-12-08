//! Optimization and inspection commands: screening, suggestions, overhang map, symmetry.

use std::sync::Arc;

use dpo_mesh::symmetry::{self, Axis, MirrorPlane, SymmetryReport};
use dpo_optimize::bridges::{self, BridgeMap};
use dpo_optimize::orientation::{self, ManualOrientation};
use dpo_optimize::orientation_search::{self, Report as SuggestReport, Request};
use dpo_optimize::overhang::{self, FaceClass, OverhangMap};
use dpo_optimize::support_landing::{self, LandingMap};
use dpo_optimize::{search, SearchOptions, SearchReport};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::State;

use super::session::ModelSummary;
use super::{blocking, err, CmdResult, OptimizerState};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScreenOptions {
    pub bed_mm: [f64; 3],
    pub max_candidates: usize,
    pub seed: u64,
    pub overhang_angle_deg: f64,
}

/// Screens axis-aligned turns of the current pose (whole-part rigid placement only).
#[tauri::command]
pub async fn optimizer_screen(
    state: State<'_, OptimizerState>,
    options: ScreenOptions,
) -> CmdResult<Value> {
    let session = state.snapshot()?;
    let (report, json) = blocking(move || {
        let project = session.screening_project()?;
        let report = search(
            &project,
            &session.oriented,
            SearchOptions {
                build_envelope_mm: options.bed_mm,
                max_candidates: options.max_candidates,
                seed: options.seed,
                overhang_angle_from_vertical_deg: options.overhang_angle_deg,
                allow_reorientation: true,
            },
        )
        .map_err(err)?;
        let json = serde_json::to_value(&report).map_err(err)?;
        Ok((Arc::new(report), json))
    })
    .await?;
    if let Some(current) = state.0.lock().map_err(err)?.as_mut() {
        current.screening = Some(report);
    }
    Ok(json)
}

fn candidate_orientation(
    report: &SearchReport,
    id: &str,
    current: ManualOrientation,
) -> CmdResult<ManualOrientation> {
    let candidate = report
        .candidates
        .iter()
        .find(|c| c.id == id)
        .ok_or_else(|| format!("no screened candidate '{id}'"))?;
    if candidate.status != dpo_optimize::ScreeningStatus::Screened {
        return Err(format!("candidate '{id}' was rejected"));
    }
    // New pose = candidate turn · current pose (both proper rotations).
    let m = candidate.placement.rotation.matrix();
    let r = current.matrix();
    let combined: [[f64; 3]; 3] = std::array::from_fn(|i| {
        std::array::from_fn(|j| (0..3).map(|k| f64::from(m[i][k]) * r[k][j]).sum())
    });
    Ok(orientation::from_matrix(&combined).normalized())
}

/// Makes a screened candidate the Model-stage orientation.
#[tauri::command]
pub async fn optimizer_apply_candidate(
    state: State<'_, OptimizerState>,
    id: String,
) -> CmdResult<ModelSummary> {
    let session = state.snapshot()?;
    let next = blocking(move || {
        let report = session
            .screening
            .clone()
            .ok_or("run orientation screening first")?;
        let pose = candidate_orientation(&report, &id, session.orientation)?;
        session.with_orientation(pose)
    })
    .await?;
    let summary = next.summary()?;
    state.store(next)?;
    Ok(summary)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SuggestOptions {
    pub bed_mm: [f64; 3],
    pub overhang_angle_deg: f64,
}

/// Free-angle orientation suggestions (largest flat faces + an even sphere sweep).
#[tauri::command]
pub async fn optimizer_suggest(
    state: State<'_, OptimizerState>,
    options: SuggestOptions,
) -> CmdResult<SuggestReport> {
    let session = state.snapshot()?;
    blocking(move || {
        orientation_search::suggest(
            &session.imported.mesh,
            &Request {
                build_envelope_mm: options.bed_mm,
                overhang_angle_from_vertical_deg: options.overhang_angle_deg,
                current: session.orientation,
            },
            |_, _| true,
        )
        .map_err(err)
    })
    .await
}

/// Per-face overlay codes for the viewer.
const FACE_SELF_SUPPORTING: u8 = 0;
const FACE_BED_CONTACT: u8 = 1;
const FACE_OVERHANG: u8 = 2;
const FACE_BRIDGE: u8 = 3;
const FACE_LANDING: u8 = 4;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OverhangResult {
    overhang: OverhangMap,
    bridges: BridgeMap,
    support_landing: LandingMap,
    /// One code per triangle: 0 self-supporting, 1 bed contact, 2 overhang,
    /// 3 bridge candidate, 4 support column lands here.
    face_codes: Vec<u8>,
    /// Overhang severity per triangle, 0..1.
    severity: Vec<f32>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OverhangOptions {
    pub overhang_angle_deg: f64,
    pub max_bridge_mm: f64,
}

/// Overhang map, bridge candidates and support landing for the current pose.
#[tauri::command]
pub async fn optimizer_overhang(
    state: State<'_, OptimizerState>,
    options: OverhangOptions,
) -> CmdResult<OverhangResult> {
    let session = state.snapshot()?;
    blocking(move || {
        let mesh = &session.oriented;
        let never = || false;
        let map = overhang::overhang_map(mesh, options.overhang_angle_deg, never).map_err(err)?;
        let bridges =
            bridges::classify_bridges(mesh, &map, options.max_bridge_mm, never).map_err(err)?;
        let landing =
            support_landing::support_landing(mesh, &map, Some(&bridges), never).map_err(err)?;
        let face_codes = map
            .faces
            .iter()
            .enumerate()
            .map(|(i, face)| {
                if bridges.bridge.get(i).copied().unwrap_or(false) {
                    FACE_BRIDGE
                } else if face.class == FaceClass::Overhang {
                    FACE_OVERHANG
                } else if landing.landing.get(i).copied().unwrap_or(false) {
                    FACE_LANDING
                } else if face.class == FaceClass::BedContact {
                    FACE_BED_CONTACT
                } else {
                    FACE_SELF_SUPPORTING
                }
            })
            .collect();
        let severity = map.faces.iter().map(|f| f.severity as f32).collect();
        Ok(OverhangResult {
            overhang: map,
            bridges,
            support_landing: landing,
            face_codes,
            severity,
        })
    })
    .await
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SymmetryOptions {
    /// "x", "y" or "z".
    pub axis: String,
    /// "bounds" (bounding-box centre), "centroid" (surface centroid) or "custom".
    pub plane: String,
    pub offset_mm: Option<f64>,
    pub tolerance_mm: f64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SymmetryResult {
    report: SymmetryReport,
    area_within_tolerance: f64,
    face_deviation_mm: Vec<f32>,
}

/// Sampled mirror-symmetry deviation of the current pose about an X/Y/Z plane.
#[tauri::command]
pub async fn optimizer_symmetry(
    state: State<'_, OptimizerState>,
    options: SymmetryOptions,
) -> CmdResult<SymmetryResult> {
    let session = state.snapshot()?;
    blocking(move || {
        let mesh = &session.oriented;
        let axis = match options.axis.as_str() {
            "x" => Axis::X,
            "y" => Axis::Y,
            "z" => Axis::Z,
            other => return Err(format!("unknown axis '{other}'")),
        };
        let offset_mm = match options.plane.as_str() {
            "bounds" => symmetry::bounds_center_mm(mesh, axis).map_err(err)?,
            "centroid" => symmetry::surface_centroid_mm(mesh, axis).map_err(err)?,
            "custom" => options.offset_mm.ok_or("enter a plane offset")?,
            other => return Err(format!("unknown plane '{other}'")),
        };
        let report = symmetry::mirror_deviation(mesh, MirrorPlane { axis, offset_mm }, || false)
            .map_err(|e| format!("{e:?}"))?;
        Ok(SymmetryResult {
            area_within_tolerance: report.area_fraction_within(options.tolerance_mm),
            face_deviation_mm: report.face_deviation_mm.clone(),
            report,
        })
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::optimizer::session::{nearest_face, Session};
    use dpo_core::LengthUnit;
    use dpo_io::{import_file_with_units, ImportLimits};
    use std::path::PathBuf;

    fn ledge() -> Session {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../optimizer/tests/fixtures/synthetic/overhang_ledge.obj");
        let imported = import_file_with_units(
            &path,
            Some(LengthUnit::Millimetres),
            ImportLimits::default(),
        )
        .expect("ledge fixture imports");
        Session::new(path, Arc::new(imported), ManualOrientation::default()).expect("pose")
    }

    fn options() -> SearchOptions {
        SearchOptions {
            build_envelope_mm: [180., 180., 180.],
            max_candidates: 24,
            seed: 42,
            overhang_angle_from_vertical_deg: 45.,
            allow_reorientation: true,
        }
    }

    #[test]
    fn applying_the_best_candidate_reproduces_its_metrics() {
        let session = ledge();
        let project = session.screening_project().expect("project");
        let report = search(&project, &session.oriented, options()).expect("screening");
        let best = report
            .candidates
            .iter()
            .filter(|c| c.on_proxy_pareto_front && !c.baseline)
            .min_by(|a, b| {
                let (a, b) = (a.proxy_metrics.unwrap(), b.proxy_metrics.unwrap());
                a.overhang_area_proxy_mm2
                    .total_cmp(&b.overhang_area_proxy_mm2)
                    .then(a.build_height_mm.total_cmp(&b.build_height_mm))
            })
            .expect("a better pose exists for the ledge");
        let expected = best.proxy_metrics.unwrap();
        let pose = candidate_orientation(&report, &best.id, session.orientation).expect("pose");
        let next = session.with_orientation(pose).expect("re-pose");
        let map = overhang::overhang_map(&next.oriented, 45., || false).expect("map");
        let size = next.summary().expect("summary").report.dimensions_mm;
        assert!((map.overhang_area_mm2 - expected.overhang_area_proxy_mm2).abs() < 1e-6);
        assert!((size[2] - expected.build_height_mm).abs() < 1e-6);
        // README: side placements of the ledge have no overhang and are 10 mm tall.
        assert!(map.overhang_area_mm2 < 1e-6);
        assert!((size[2] - 10.).abs() < 1e-6);
    }

    #[test]
    fn candidate_turns_compose_with_an_existing_pose() {
        let session = ledge()
            .with_orientation(ManualOrientation {
                rotation_deg: [90., 0., 0.],
            })
            .expect("pose");
        let project = session.screening_project().expect("project");
        let report = search(&project, &session.oriented, options()).expect("screening");
        for c in report
            .candidates
            .iter()
            .filter(|c| c.status == dpo_optimize::ScreeningStatus::Screened)
        {
            let pose = candidate_orientation(&report, &c.id, session.orientation).expect("pose");
            let next = session.with_orientation(pose).expect("re-pose");
            let dims = next.summary().unwrap().report.dimensions_mm;
            let expected = c.dimensions_mm.expect("dims");
            for i in 0..3 {
                assert!(
                    (dims[i] - expected[i]).abs() < 1e-6,
                    "{}: {dims:?} vs {expected:?}",
                    c.id
                );
            }
        }
    }

    #[test]
    fn lay_flat_puts_the_picked_face_on_the_bed() {
        let session = ledge();
        // Pick the centre of some face that is not already on the bed.
        let mesh = &session.oriented;
        let face = (0..mesh.triangles.len())
            .find(|f| {
                let n = crate::optimizer::session::face_normal(mesh, *f).unwrap();
                n[2] > 0.9
            })
            .expect("an up-facing face");
        let [a, b, c] = mesh.triangles[face].map(|v| mesh.vertices_mm[v]);
        let centre: [f64; 3] = std::array::from_fn(|i| (a[i] + b[i] + c[i]) / 3.);
        assert_eq!(nearest_face(mesh, centre), Some(face));
        let n = crate::optimizer::session::face_normal(mesh, face).unwrap();
        let pose = ManualOrientation::lay_flat(n).expect("lay flat");
        let next = session.with_orientation(pose).expect("re-pose");
        let flipped = crate::optimizer::session::face_normal(&next.oriented, face).unwrap();
        assert!(flipped[2] < -0.999, "face now points down: {flipped:?}");
    }
}

//! Ordered rigid-orientation objectives. Geometry stays immutable in source space.
use crate::{Candidate, Error, ScreeningStatus, SearchOptions};
use dpo_core::Project;
use dpo_mesh::Mesh;
use serde::{Deserialize, Serialize};

/// Limits replay to at most 384 candidate evaluations; only one mesh state is retained.
pub const MAX_STEPS: usize = 16;
pub const ALGORITHM_VERSION: &str = "orientation-stack-v1";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Method {
    #[default]
    LowestHeight,
    LeastOverhang,
    LargestBedContact,
    /// Least overhang area whose vertical support columns rest on the part.
    FewestSupportMarks,
}

impl Method {
    pub const ALL: [Self; 4] = [
        Self::LowestHeight,
        Self::LeastOverhang,
        Self::LargestBedContact,
        Self::FewestSupportMarks,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::LowestHeight => "Lowest build height",
            Self::LeastOverhang => "Least overhang area",
            Self::LargestBedContact => "Largest bed contact",
            Self::FewestSupportMarks => "Fewest support marks on part",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            Self::LowestHeight => "Height",
            Self::LeastOverhang => "Overhang",
            Self::LargestBedContact => "Contact",
            Self::FewestSupportMarks => "Marks",
        }
    }

    /// Lower is better. Support marks place `input` as screened and drop vertical
    /// columns from every overhang face (bridge candidates are not excluded).
    fn score(
        self,
        candidate: &Candidate,
        input: &Mesh,
        overhang_angle_deg: f64,
        cancelled: &mut impl FnMut() -> bool,
    ) -> Result<Option<f64>, Error> {
        let Some(metrics) = candidate.proxy_metrics else {
            return Ok(None);
        };
        Ok(Some(match self {
            Self::LowestHeight => metrics.build_height_mm,
            Self::LeastOverhang => metrics.overhang_area_proxy_mm2,
            Self::LargestBedContact => -metrics.bed_contact_area_mm2,
            Self::FewestSupportMarks => {
                let placed = candidate.placement.apply_mesh(input)?;
                let map =
                    crate::overhang::overhang_map(&placed, overhang_angle_deg, &mut *cancelled)?;
                crate::support_landing::support_landing(&placed, &map, None, &mut *cancelled)?
                    .over_part_area_mm2
            }
        }))
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Step {
    pub method: Method,
    pub options: SearchOptions,
}

#[derive(Debug, Serialize)]
pub struct StepResult {
    pub step: Step,
    pub input_geometry_sha256: String,
    pub candidates_evaluated: usize,
    /// Placement is relative to the previous step, not the source model.
    pub selected: Candidate,
}

#[derive(Debug, Serialize)]
pub struct Report {
    pub schema_version: u32,
    pub algorithm_version: &'static str,
    pub orientation_algorithm_version: &'static str,
    pub application_version: &'static str,
    pub id: String,
    /// Original source-frame project, including unchanged permissions and face sets.
    pub input_project: Project,
    pub source_geometry_sha256: String,
    pub output_geometry_sha256: String,
    pub steps: Vec<StepResult>,
    pub warnings: Vec<String>,
}

pub struct Evaluation {
    pub report: Report,
    pub mesh: Mesh,
}

/// Replays the entire recipe from the immutable original. To preview a prefix,
/// pass only that prefix. Cancellation/failure never returns a partial result.
/// Equal objective scores retain the first candidate (baseline first), avoiding
/// arbitrary rotations when another pass cannot improve the selected objective.
pub fn evaluate(
    project: &Project,
    source: &Mesh,
    steps: &[Step],
    mut proceed: impl FnMut(usize, usize) -> bool,
) -> Result<Evaluation, Error> {
    if steps.len() > MAX_STEPS || source.triangles.len() > crate::MAX_TRIANGLES {
        return Err(Error::Request(
            "stack exceeds 16 steps or 250000 triangles".into(),
        ));
    }
    project.validate()?;
    dpo_mesh::validate_face_sets(source, &project.face_sets)?;
    source.validate()?;
    if !proceed(0, steps.len()) {
        return Err(Error::Cancelled);
    }
    let source_hash = crate::geometry_sha256(source);
    let id = crate::hash(&serde_json::to_vec(&(
        ALGORITHM_VERSION,
        crate::ALGORITHM_VERSION,
        project,
        &source_hash,
        steps,
    ))?);
    let mut mesh = source.clone();
    let mut results = Vec::with_capacity(steps.len());
    let mut frame_project = project.clone();
    for (index, step) in steps.iter().enumerate() {
        let input_hash = crate::geometry_sha256(&mesh);
        // Rigid placements retain triangle order and membership. Rebind only the
        // temporary validation copy to this print frame after validating the
        // original bindings above. Source policies/annotations never change.
        for set in &mut frame_project.face_sets {
            set.geometry_sha256.clone_from(&input_hash);
        }
        let search =
            crate::search_with_control(&frame_project, &mesh, step.options.clone(), |_, _| {
                proceed(index, steps.len())
            })?;
        let mut best: Option<(usize, f64)> = None;
        let mut cancelled = || !proceed(index, steps.len());
        for (candidate_index, candidate) in search.candidates.iter().enumerate() {
            if candidate.status != ScreeningStatus::Screened {
                continue;
            }
            let angle = step.options.overhang_angle_from_vertical_deg;
            let Some(score) = step.method.score(candidate, &mesh, angle, &mut cancelled)? else {
                continue;
            };
            if best.is_none_or(|(_, previous)| score < previous - 1e-9 * previous.abs().max(1.)) {
                best = Some((candidate_index, score));
            }
        }
        let (chosen, _) = best.ok_or_else(|| {
            Error::Request(format!(
                "step {} has no fitting orientation; history retained",
                index + 1
            ))
        })?;
        let count = search.candidates.len();
        let selected = search
            .candidates
            .into_iter()
            .nth(chosen)
            .ok_or_else(|| Error::Request("selected stack candidate is unavailable".into()))?;
        mesh = selected.placement.apply_mesh(&mesh)?;
        if selected.geometry_sha256.as_deref() != Some(crate::geometry_sha256(&mesh).as_str()) {
            return Err(Error::Request(
                "stack output does not match screened geometry".into(),
            ));
        }
        results.push(StepResult {
            step: step.clone(),
            input_geometry_sha256: input_hash,
            candidates_evaluated: count,
            selected,
        });
    }
    if !proceed(steps.len(), steps.len()) {
        return Err(Error::Cancelled);
    }
    Ok(Evaluation {
        report: Report {
            schema_version: 1,
            algorithm_version: ALGORITHM_VERSION,
            orientation_algorithm_version: crate::ALGORITHM_VERSION,
            application_version: env!("CARGO_PKG_VERSION"),
            id,
            input_project: project.clone(),
            source_geometry_sha256: source_hash,
            output_geometry_sha256: crate::geometry_sha256(&mesh),
            steps: results,
            warnings: vec![
                "Rigid orientation objectives only; no hollowing, remeshing, material removal or structural solver.".into(),
                "Overhang, contact and support marks are geometric proxies, not support mass, adhesion, filament savings or print time.".into(),
                "Later objectives can undo earlier gains. Repeating a method may leave geometry unchanged; no cumulative benefit is implied.".into(),
                "Step placements use the preceding print frame. Regions and named selections remain in immutable source coordinates.".into(),
            ],
        },
        mesh,
    })
}

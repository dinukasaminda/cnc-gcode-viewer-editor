//! Editing source-frame bounding-box policies. No mesh mutation or face-mask claim.
use dpo_core::{Bounds, Project, RegionMask, RegionMode, DEFAULT_BOUNDARY_TOLERANCE_MM};
use std::collections::VecDeque;

pub struct Editor {
    pub selected: Option<usize>,
    pub draft: Option<RegionMask>,
    pub features: String,
    pub clearance_margin_mm: [f64; 3],
    saved: Vec<RegionMask>,
    undo: VecDeque<Snapshot>,
    redo: VecDeque<Snapshot>,
}

impl Default for Editor {
    fn default() -> Self {
        Self {
            selected: None,
            draft: None,
            features: String::new(),
            clearance_margin_mm: [1.; 3],
            saved: Vec::new(),
            undo: VecDeque::new(),
            redo: VecDeque::new(),
        }
    }
}

struct Snapshot {
    regions: Vec<RegionMask>,
    bytes: usize,
}

impl Snapshot {
    fn new(regions: Vec<RegionMask>) -> Self {
        let bytes = serde_json::to_vec(&regions).map_or(8 * 1024 * 1024 + 1, |v| v.len());
        Self { regions, bytes }
    }
}

impl Editor {
    pub fn new(project: &Project) -> Self {
        let mut editor = Self {
            saved: project.regions.clone(),
            ..Self::default()
        };
        editor.select((!project.regions.is_empty()).then_some(0), project);
        editor
    }

    pub fn select(&mut self, index: Option<usize>, project: &Project) {
        self.selected = index.filter(|i| *i < project.regions.len());
        self.draft = self.selected.map(|i| project.regions[i].clone());
        self.features = self
            .draft
            .as_ref()
            .map_or(String::new(), |r| r.protected_features.join("\n"));
    }

    fn draft_region(&self) -> Option<RegionMask> {
        self.draft.clone().map(|mut r| {
            r.protected_features = self
                .features
                .lines()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .collect();
            r
        })
    }

    pub fn draft_changed(&self, project: &Project) -> bool {
        self.draft_region().as_ref() != self.selected.and_then(|i| project.regions.get(i))
    }

    pub fn unsaved(&self, project: &Project) -> bool {
        project.regions != self.saved
    }
    pub fn mark_saved(&mut self, project: &Project) {
        self.saved = project.regions.clone();
    }
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    fn replace(
        &mut self,
        project: &mut Project,
        regions: Vec<RegionMask>,
        selected: Option<usize>,
    ) -> Result<bool, String> {
        if regions.len() > 128 {
            return Err("Desktop editor supports at most 128 regions".into());
        }
        for r in &regions {
            if r.id.len() > 256
                || r.protected_features.len() > 32
                || r.protected_features.iter().any(|f| f.len() > 256)
            {
                return Err(
                    "Use region/feature names up to 256 bytes and at most 32 features per region"
                        .into(),
                );
            }
        }
        let mut next = project.clone();
        next.regions = regions;
        next.validate().map_err(|e| e.to_string())?;
        if next == *project {
            return Ok(false);
        }
        self.undo.push_back(Snapshot::new(std::mem::replace(
            &mut project.regions,
            next.regions,
        )));
        self.redo.clear();
        self.trim_history();
        self.select(selected, project);
        Ok(true)
    }

    fn trim_history(&mut self) {
        // Bound retained history by both count and serialized size.
        for history in [&mut self.undo, &mut self.redo] {
            while history.len() > 32
                || history.iter().map(|s| s.bytes).sum::<usize>() > 8 * 1024 * 1024
            {
                history.pop_front();
            }
        }
    }

    pub fn apply(&mut self, project: &mut Project) -> Result<bool, String> {
        let index = self.selected.ok_or("Select a region first")?;
        let draft = self.draft_region().ok_or("Select a region first")?;
        let mut regions = project.regions.clone();
        *regions.get_mut(index).ok_or("Unknown region")? = draft;
        self.replace(project, regions, Some(index))
    }

    pub fn add(&mut self, project: &mut Project, bounds: Bounds) -> Result<bool, String> {
        self.add_box(project, bounds, "region", RegionMode::FullyLocked)
    }

    /// Adds a fully editable box (for body edits the user explicitly allows).
    /// Overlapping restrictive regions still apply.
    pub fn add_editable(&mut self, project: &mut Project, bounds: Bounds) -> Result<bool, String> {
        if self.draft_changed(project) {
            return Err("Apply or revert the region draft before adding a region".into());
        }
        self.add_box(project, bounds, "bodies", RegionMode::FullyEditable)
    }

    /// Snapshot a padded selection as a locked spatial box, without a face binding.
    pub fn add_clearance(&mut self, project: &mut Project, bounds: Bounds) -> Result<bool, String> {
        if self.draft_changed(project) {
            return Err("Apply or revert the region draft before adding clearance".into());
        }
        let bounds = dpo_regions::clearance_bounds(bounds, self.clearance_margin_mm)
            .map_err(|e| e.to_string())?;
        self.add_box(project, bounds, "clearance", RegionMode::FullyLocked)
    }

    fn add_box(
        &mut self,
        project: &mut Project,
        bounds: Bounds,
        prefix: &str,
        mode: RegionMode,
    ) -> Result<bool, String> {
        let mut n = 1;
        while project
            .regions
            .iter()
            .any(|r| r.id == format!("{prefix}-{n}"))
        {
            n += 1;
        }
        let mut regions = project.regions.clone();
        regions.push(RegionMask {
            id: format!("{prefix}-{n}"),
            bounds_mm: bounds,
            mode,
            boundary_tolerance_mm: DEFAULT_BOUNDARY_TOLERANCE_MM,
            protected_features: vec![],
        });
        let selected = Some(regions.len() - 1);
        self.replace(project, regions, selected)
    }

    pub fn remove(&mut self, project: &mut Project) -> Result<bool, String> {
        let index = self.selected.ok_or("Select a region first")?;
        if index >= project.regions.len() {
            return Err("Unknown region".into());
        }
        let mut regions = project.regions.clone();
        regions.remove(index);
        let selected = (!regions.is_empty()).then_some(index.min(regions.len().saturating_sub(1)));
        self.replace(project, regions, selected)
    }

    pub fn undo(&mut self, project: &mut Project) -> bool {
        let Some(previous) = self.undo.pop_back() else {
            return false;
        };
        self.redo.push_back(Snapshot::new(std::mem::replace(
            &mut project.regions,
            previous.regions,
        )));
        self.trim_history();
        self.select((!project.regions.is_empty()).then_some(0), project);
        true
    }

    pub fn redo(&mut self, project: &mut Project) -> bool {
        let Some(next) = self.redo.pop_back() else {
            return false;
        };
        self.undo.push_back(Snapshot::new(std::mem::replace(
            &mut project.regions,
            next.regions,
        )));
        self.trim_history();
        self.select((!project.regions.is_empty()).then_some(0), project);
        true
    }
}

pub fn mode_label(mode: RegionMode) -> &'static str {
    match mode {
        RegionMode::FullyEditable => "Fully editable",
        RegionMode::ExteriorFrozen => "Exterior frozen",
        RegionMode::FullyLocked => "Fully locked",
        RegionMode::SlicerOnly => "Slicer only",
    }
}

pub fn face_bounds(mesh: &dpo_mesh::Mesh, face: usize) -> Option<Bounds> {
    let triangle = mesh.triangles.get(face)?;
    let points = triangle.map(|i| mesh.vertices_mm[i]);
    Some(Bounds {
        min: std::array::from_fn(|i| points.iter().map(|p| p[i]).fold(f64::INFINITY, f64::min)),
        max: std::array::from_fn(|i| {
            points
                .iter()
                .map(|p| p[i])
                .fold(f64::NEG_INFINITY, f64::max)
        }),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::loader::{load, Input};
    use std::sync::atomic::AtomicBool;

    #[test]
    fn clearance_rejects_invalid_inputs_and_drafts_without_changing_history() {
        let mut model = load(Input::Demo, &AtomicBool::new(false)).expect("demo");
        let before = model.project.clone();
        let mut editor = Editor::new(&model.project);
        editor.clearance_margin_mm = [-1., 0., 0.];
        assert!(editor
            .add_clearance(&mut model.project, model.report.bounds_mm)
            .is_err());
        assert_eq!(model.project, before);
        assert!(!editor.can_undo());
        editor.clearance_margin_mm = [1.; 3];
        editor.draft.as_mut().expect("draft").id = "unsaved name".into();
        assert!(editor
            .add_clearance(&mut model.project, model.report.bounds_mm)
            .is_err());
        assert_eq!(model.project, before);
        assert!(!editor.can_undo());
        assert_eq!(editor.draft.as_ref().expect("draft").id, "unsaved name");
    }

    #[test]
    fn clearance_unique_names_and_region_limit_preserve_existing_policies() {
        let mut model = load(Input::Demo, &AtomicBool::new(false)).expect("demo");
        let mut editor = Editor::new(&model.project);
        for i in 1..128 {
            editor
                .add_clearance(&mut model.project, model.report.bounds_mm)
                .expect("clearance");
            assert_eq!(model.project.regions[i].id, format!("clearance-{i}"));
            assert_eq!(model.project.regions[i].mode, RegionMode::FullyLocked);
        }
        let before = model.project.clone();
        assert!(editor
            .add_clearance(&mut model.project, model.report.bounds_mm)
            .is_err());
        assert_eq!(model.project, before);
        assert!(editor.undo(&mut model.project));
        assert_eq!(model.project.regions.len(), 127);
        assert!(editor.redo(&mut model.project));
        assert_eq!(model.project, before);
    }

    #[test]
    fn history_validates_preserves_source_and_clears_redo_after_branching() {
        let mut model = load(Input::Demo, &AtomicBool::new(false)).unwrap();
        let original = model.project.clone();
        let mut e = Editor::new(&model.project);
        e.draft.as_mut().unwrap().mode = RegionMode::SlicerOnly;
        assert!(e.draft_changed(&model.project));
        e.apply(&mut model.project).unwrap();
        assert!(e.unsaved(&model.project));
        assert_eq!(model.project.source, original.source);
        e.mark_saved(&model.project);
        assert!(!e.unsaved(&model.project));
        assert!(e.undo(&mut model.project));
        assert_eq!(model.project, original);
        assert!(e.unsaved(&model.project));
        assert!(e.redo(&mut model.project));
        assert!(!e.unsaved(&model.project));
        e.undo(&mut model.project);
        e.add(&mut model.project, model.report.bounds_mm).unwrap();
        assert!(!e.can_redo());
        let before = model.project.clone();
        e.draft.as_mut().unwrap().id = "original-model".into();
        assert!(e.apply(&mut model.project).is_err());
        assert_eq!(model.project, before);
        e.draft.as_mut().unwrap().id = "unique".into();
        e.draft.as_mut().unwrap().bounds_mm.min[0] = f64::NAN;
        assert!(e.apply(&mut model.project).is_err());
        assert_eq!(model.project, before);
    }

    #[test]
    fn overlapping_locked_boxes_remain_restrictive_after_undo_redo_and_remove() {
        let mut model = load(Input::Demo, &AtomicBool::new(false)).unwrap();
        let mut e = Editor::new(&model.project);
        e.draft.as_mut().unwrap().mode = RegionMode::FullyEditable;
        e.apply(&mut model.project).unwrap();
        let bounds = face_bounds(&model.mesh, 0).unwrap();
        e.add(&mut model.project, bounds).unwrap();
        let denied = |p: &Project| {
            !dpo_regions::preflight(
                &p.regions,
                bounds,
                dpo_regions::OperationKind::ExteriorGeometry,
            )
            .unwrap()
            .is_empty()
        };
        assert!(denied(&model.project));
        e.undo(&mut model.project);
        assert!(!denied(&model.project));
        e.redo(&mut model.project);
        assert!(denied(&model.project));
        e.select(Some(1), &model.project);
        e.remove(&mut model.project).unwrap();
        assert!(!denied(&model.project));
        e.remove(&mut model.project).unwrap();
        assert!(denied(&model.project), "uncovered space fails closed");
    }
}

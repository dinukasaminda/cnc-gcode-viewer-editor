//! Editing named source selections independently of region permissions.
use dpo_core::{FaceSet, Project};
use std::collections::VecDeque;

#[derive(Default)]
pub(crate) struct Editor {
    pub name: String,
    saved: Vec<FaceSet>,
    undo: VecDeque<Snapshot>,
    redo: VecDeque<Snapshot>,
}

struct Snapshot {
    sets: Vec<FaceSet>,
    bytes: usize,
}

impl Snapshot {
    fn new(sets: Vec<FaceSet>) -> Self {
        let bytes = serde_json::to_vec(&sets).map_or(usize::MAX, |v| v.len());
        Self { sets, bytes }
    }
}

impl Editor {
    pub fn new(project: &Project) -> Self {
        Self {
            saved: project.face_sets.clone(),
            ..Self::default()
        }
    }

    pub fn unsaved(&self, project: &Project) -> bool {
        project.face_sets != self.saved
    }

    pub fn mark_saved(&mut self, project: &Project) {
        self.saved = project.face_sets.clone();
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    fn replace(&mut self, project: &mut Project, sets: Vec<FaceSet>) -> Result<(), String> {
        dpo_core::validate_face_sets(&sets).map_err(|e| e.to_string())?;
        let before = std::mem::replace(&mut project.face_sets, sets);
        self.undo.push_back(Snapshot::new(before));
        self.redo.clear();
        trim(&mut self.undo);
        Ok(())
    }

    pub fn add(&mut self, project: &mut Project, set: FaceSet) -> Result<(), String> {
        let mut sets = project.face_sets.clone();
        sets.push(set);
        self.replace(project, sets)?;
        self.name.clear();
        Ok(())
    }

    pub fn remove(&mut self, project: &mut Project, index: usize) -> Result<(), String> {
        let mut sets = project.face_sets.clone();
        if index >= sets.len() {
            return Err("Unknown saved face set".into());
        }
        sets.remove(index);
        self.replace(project, sets)
    }

    pub fn undo(&mut self, project: &mut Project) {
        if let Some(snapshot) = self.undo.pop_back() {
            let current = std::mem::replace(&mut project.face_sets, snapshot.sets);
            self.redo.push_back(Snapshot::new(current));
            trim(&mut self.redo);
        }
    }

    pub fn redo(&mut self, project: &mut Project) {
        if let Some(snapshot) = self.redo.pop_back() {
            let current = std::mem::replace(&mut project.face_sets, snapshot.sets);
            self.undo.push_back(Snapshot::new(current));
            trim(&mut self.undo);
        }
    }
}

fn trim(history: &mut VecDeque<Snapshot>) {
    while history.len() > 32
        || history
            .iter()
            .fold(0usize, |total, s| total.saturating_add(s.bytes))
            > 8 * 1024 * 1024
    {
        history.pop_front();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::loader::{self, Input};
    use std::sync::atomic::AtomicBool;

    #[test]
    fn saved_set_history_tracks_dirty_state_and_preserves_permissions() {
        let mut model = loader::load(Input::Demo, &AtomicBool::new(false)).expect("demo");
        let original = model.project.clone();
        let mut editor = Editor::new(&model.project);
        let set = FaceSet {
            name: "Mount".into(),
            geometry_sha256: model.geometry_sha256.clone(),
            triangle_count: model.mesh.triangles.len() as u32,
            faces: vec![0, 1],
        };
        editor
            .add(&mut model.project, set.clone())
            .expect("store selection");
        assert!(editor.unsaved(&model.project));
        let stored = model.project.clone();
        assert!(editor.add(&mut model.project, set).is_err());
        assert_eq!(
            model.project, stored,
            "duplicate names cannot overwrite a set"
        );
        editor.undo(&mut model.project);
        assert_eq!(model.project, original);
        assert!(!editor.unsaved(&model.project));
        editor.redo(&mut model.project);
        editor.mark_saved(&model.project);
        assert!(!editor.unsaved(&model.project));
        editor.remove(&mut model.project, 0).expect("remove");
        assert!(editor.unsaved(&model.project));
        editor.undo(&mut model.project);
        assert!(!editor.unsaved(&model.project));
        assert_eq!(model.project.regions, original.regions);
        assert_eq!(model.project.source, original.source);
        editor
            .remove(&mut model.project, 0)
            .expect("branch history");
        assert!(!editor.can_redo());
    }
}

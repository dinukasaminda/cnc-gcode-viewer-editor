//! Transient source-face selection. Persistent permissions remain conservative boxes.
use crate::scene::{face_info, MAX_DISPLAY_TRIANGLES};
use dpo_core::Bounds;
use dpo_mesh::Mesh;
use std::{collections::VecDeque, sync::Arc};

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum Tool {
    #[default]
    Face,
    Surface,
    Shell,
    Brush,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum Operation {
    #[default]
    Replace,
    Add,
    Remove,
}

pub struct Topology {
    neighbors: Vec<[Option<usize>; 3]>,
    normals: Vec<[f64; 3]>,
}

impl Topology {
    pub fn build(mesh: &Mesh) -> Result<Self, String> {
        Self::build_with_control(mesh, || false)
    }

    /// Cooperatively cancel preparation between bounded batches. Validation and
    /// the bounded edge sort remain indivisible; never publish a partial topology.
    pub fn build_with_control(
        mesh: &Mesh,
        mut cancelled: impl FnMut() -> bool,
    ) -> Result<Self, String> {
        let checkpoint = |cancelled: &mut dyn FnMut() -> bool| {
            if cancelled() {
                Err("Selection preparation cancelled".to_owned())
            } else {
                Ok(())
            }
        };
        checkpoint(&mut cancelled)?;
        mesh.validate().map_err(|e| e.to_string())?;
        if mesh.triangles.len() > MAX_DISPLAY_TRIANGLES {
            return Err("Selection exceeds the desktop triangle limit".into());
        }
        let mut normals = Vec::with_capacity(mesh.triangles.len());
        for i in 0..mesh.triangles.len() {
            if i % 1024 == 0 {
                checkpoint(&mut cancelled)?;
            }
            normals.push(face_info(mesh, i).0);
        }
        let mut owners = vec![0; mesh.triangles.len()];
        for (i, object) in mesh.objects.iter().enumerate() {
            for batch in owners
                [object.first_triangle..object.first_triangle + object.triangle_count]
                .chunks_mut(1024)
            {
                checkpoint(&mut cancelled)?;
                batch.fill(i);
            }
        }
        let mut edges = Vec::with_capacity(mesh.triangles.len() * 3);
        for (face, triangle) in mesh.triangles.iter().enumerate() {
            if face % 1024 == 0 {
                checkpoint(&mut cancelled)?;
            }
            for slot in 0..3 {
                let (a, b) = (triangle[slot], triangle[(slot + 1) % 3]);
                edges.push((a.min(b), a.max(b), face, slot));
            }
        }
        checkpoint(&mut cancelled)?;
        edges.sort_unstable();
        checkpoint(&mut cancelled)?;
        let mut neighbors = vec![[None; 3]; mesh.triangles.len()];
        let mut first = 0;
        let mut next_checkpoint = 0;
        while first < edges.len() {
            if first >= next_checkpoint {
                checkpoint(&mut cancelled)?;
                next_checkpoint = first + 1024;
            }
            let mut end = first + 1;
            while end < edges.len()
                && (edges[end].0, edges[end].1) == (edges[first].0, edges[first].1)
            {
                if end % 1024 == 0 {
                    checkpoint(&mut cancelled)?;
                }
                end += 1;
            }
            // Never flood across a boundary, non-manifold edge, degenerate face or object boundary.
            if end - first == 2 && edges[first].0 != edges[first].1 {
                let (_, _, a, sa) = edges[first];
                let (_, _, b, sb) = edges[first + 1];
                if a != b
                    && owners[a] == owners[b]
                    && normals[a] != [0.; 3]
                    && normals[b] != [0.; 3]
                {
                    neighbors[a][sa] = Some(b);
                    neighbors[b][sb] = Some(a);
                }
            }
            first = end;
        }
        checkpoint(&mut cancelled)?;
        Ok(Self { neighbors, normals })
    }

    pub fn grow(&self, seed: usize, tool: Tool, angle_degrees: f64) -> Result<Vec<usize>, String> {
        if seed >= self.neighbors.len()
            || !angle_degrees.is_finite()
            || !(0.0..=90.).contains(&angle_degrees)
        {
            return Err("Invalid selection seed or angle".into());
        }
        if matches!(tool, Tool::Face | Tool::Brush) {
            return Ok(vec![seed]);
        }
        let threshold = angle_degrees.to_radians().cos();
        let mut visited = vec![false; self.neighbors.len()];
        let mut faces = vec![seed];
        visited[seed] = true;
        let mut cursor = 0;
        while cursor < faces.len() {
            let face = faces[cursor];
            for next in self.neighbors[face].iter().flatten().copied() {
                if visited[next] {
                    continue;
                }
                visited[next] = true;
                // Compare to the seed, not each previous face: no cumulative angular drift.
                let alignment = crate::scene::dot(self.normals[seed], self.normals[next]);
                if tool == Tool::Shell || alignment + 1e-12 >= threshold {
                    faces.push(next);
                }
            }
            cursor += 1;
        }
        faces.sort_unstable();
        Ok(faces)
    }
}

#[derive(Clone, Default)]
pub struct Snapshot {
    pub flags: Arc<Vec<u32>>,
    pub count: usize,
    pub bounds: Option<Bounds>,
    pub area_mm2: f64,
}

#[derive(Default)]
pub struct Selection {
    pub tool: Tool,
    pub operation: Operation,
    pub angle_degrees: f64,
    pub brush_radius_pixels: u32,
    pub current: Snapshot,
    undo: VecDeque<Snapshot>,
    redo: VecDeque<Snapshot>,
    stroke: Option<Stroke>,
}

struct Stroke {
    before: Snapshot,
    operation: Operation,
    touched: bool,
}

impl Selection {
    pub fn new() -> Self {
        Self {
            angle_degrees: 15.,
            ..Self::default()
        }
    }
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn apply(
        &mut self,
        mesh: &Mesh,
        faces: &[usize],
        operation: Operation,
    ) -> Result<(), String> {
        if self.stroke.is_some() {
            return Err("Finish the active brush stroke first".into());
        }
        self.update(mesh, faces, operation, true)
    }

    fn update(
        &mut self,
        mesh: &Mesh,
        faces: &[usize],
        operation: Operation,
        record: bool,
    ) -> Result<(), String> {
        let n = mesh.triangles.len();
        if n > MAX_DISPLAY_TRIANGLES || faces.iter().any(|i| *i >= n) {
            return Err("Selection contains an invalid face or exceeds the desktop limit".into());
        }
        let mut flags = if operation == Operation::Replace || self.current.flags.len() != n {
            vec![0; n]
        } else {
            (*self.current.flags).clone()
        };
        for face in faces {
            flags[*face] = u32::from(operation != Operation::Remove);
        }
        if flags == *self.current.flags
            || (self.current.count == 0 && flags.iter().all(|v| *v == 0))
        {
            return Ok(());
        }
        let mut next = Snapshot {
            flags: Arc::new(flags),
            ..Snapshot::default()
        };
        for (face, flag) in next.flags.iter().enumerate() {
            if *flag == 0 {
                continue;
            }
            next.count += 1;
            next.area_mm2 += face_info(mesh, face).1;
            let bounds = crate::regions::face_bounds(mesh, face).ok_or("Unknown selected face")?;
            next.bounds = Some(next.bounds.map_or(bounds, |b| Bounds {
                min: std::array::from_fn(|i| b.min[i].min(bounds.min[i])),
                max: std::array::from_fn(|i| b.max[i].max(bounds.max[i])),
            }));
        }
        let before = std::mem::replace(&mut self.current, next);
        if record {
            self.undo.push_back(before);
            self.redo.clear();
            self.trim();
        }
        Ok(())
    }

    pub fn is_painting(&self) -> bool {
        self.stroke.is_some()
    }

    pub fn begin_stroke(&mut self, operation: Operation) {
        if self.stroke.is_none() {
            self.stroke = Some(Stroke {
                before: self.current.clone(),
                operation,
                touched: false,
            });
        }
    }

    pub fn paint(&mut self, mesh: &Mesh, faces: &[usize]) -> Result<(), String> {
        let Some(stroke) = &self.stroke else {
            return Err("No active brush stroke".into());
        };
        if faces.is_empty() {
            return Ok(());
        }
        let operation = if stroke.operation == Operation::Replace && stroke.touched {
            Operation::Add
        } else {
            stroke.operation
        };
        self.update(mesh, faces, operation, false)?;
        let stroke = self.stroke.as_mut().expect("active stroke checked above");
        stroke.touched = true;
        Ok(())
    }

    pub fn finish_stroke(&mut self) {
        if let Some(stroke) = self.stroke.take() {
            if stroke.before.flags != self.current.flags {
                self.undo.push_back(stroke.before);
                self.redo.clear();
                self.trim();
            }
        }
    }

    pub fn cancel_stroke(&mut self) {
        if let Some(stroke) = self.stroke.take() {
            self.current = stroke.before;
        }
    }

    pub fn undo(&mut self) {
        if self.is_painting() {
            return;
        }
        if let Some(previous) = self.undo.pop_back() {
            self.redo
                .push_back(std::mem::replace(&mut self.current, previous));
            self.trim();
        }
    }
    pub fn redo(&mut self) {
        if self.is_painting() {
            return;
        }
        if let Some(next) = self.redo.pop_back() {
            self.undo
                .push_back(std::mem::replace(&mut self.current, next));
            self.trim();
        }
    }
    fn trim(&mut self) {
        for history in [&mut self.undo, &mut self.redo] {
            while history.len() > 32
                || history.iter().map(|s| s.flags.len() * 4).sum::<usize>() > 8 * 1024 * 1024
            {
                history.pop_front();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn cube() -> Mesh {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/fixtures/synthetic/cube_20mm.obj");
        dpo_io::import_file(
            &path,
            dpo_core::LengthUnit::Millimetres,
            dpo_io::ImportLimits::default(),
        )
        .unwrap()
        .mesh
    }
    #[test]
    fn cube_face_patch_and_shell_have_known_areas_and_bounds() {
        let mesh = cube();
        let topology = Topology::build(&mesh).unwrap();
        let hash = dpo_optimize::geometry_sha256(&mesh);
        let mut selection = Selection::new();
        for (tool, count, area) in [
            (Tool::Face, 1, 200.),
            (Tool::Surface, 2, 400.),
            (Tool::Shell, 12, 2400.),
        ] {
            let faces = topology.grow(0, tool, 15.).unwrap();
            selection.apply(&mesh, &faces, Operation::Replace).unwrap();
            assert_eq!(selection.current.count, count);
            assert_eq!(selection.current.area_mm2, area);
        }
        assert_eq!(selection.current.bounds.unwrap().size(), [20.; 3]);
        assert_eq!(dpo_optimize::geometry_sha256(&mesh), hash);
        assert!(topology.grow(99, Tool::Shell, 15.).is_err());
        assert!(topology.grow(0, Tool::Surface, f64::NAN).is_err());
    }
    #[test]
    fn flood_stops_at_non_manifold_edges_vertex_contacts_and_object_boundaries() {
        let mesh = Mesh {
            vertices_mm: vec![
                [0., 0., 0.],
                [1., 0., 0.],
                [0., 1., 0.],
                [0., -1., 0.],
                [0., 0., 1.],
                [2., 0., 0.],
                [2., 1., 0.],
            ],
            triangles: vec![[0, 1, 2], [1, 0, 3], [0, 1, 4], [1, 5, 6]],
            objects: vec![dpo_mesh::ObjectGroup {
                name: "test".into(),
                first_triangle: 0,
                triangle_count: 4,
            }],
        };
        assert_eq!(
            Topology::build(&mesh)
                .unwrap()
                .grow(0, Tool::Shell, 15.)
                .unwrap(),
            vec![0]
        );
        let mut mesh = cube();
        mesh.objects = (0..12)
            .map(|i| dpo_mesh::ObjectGroup {
                name: format!("face-{i}"),
                first_triangle: i,
                triangle_count: 1,
            })
            .collect();
        assert_eq!(
            Topology::build(&mesh)
                .unwrap()
                .grow(0, Tool::Shell, 15.)
                .unwrap(),
            vec![0]
        );
    }
    #[test]
    fn set_operations_history_and_invalid_faces_preserve_selection() {
        let mesh = cube();
        let mut s = Selection::new();
        s.apply(&mesh, &[0, 1], Operation::Replace).unwrap();
        s.apply(&mesh, &[1, 2], Operation::Add).unwrap();
        assert_eq!(s.current.count, 3);
        s.apply(&mesh, &[0], Operation::Remove).unwrap();
        assert_eq!(s.current.count, 2);
        s.undo();
        assert_eq!(s.current.count, 3);
        s.redo();
        assert_eq!(s.current.count, 2);
        let before = s.current.flags.clone();
        assert!(s.apply(&mesh, &[999], Operation::Replace).is_err());
        assert!(Arc::ptr_eq(&before, &s.current.flags));
        s.undo();
        s.apply(&mesh, &[], Operation::Replace).unwrap();
        assert!(!s.can_redo());
        assert_eq!(s.current.count, 0);
        assert!(s.current.bounds.is_none());
    }
    #[test]
    fn surface_angle_is_relative_to_seed_and_does_not_accumulate() {
        let normal = |degrees: f64| [degrees.to_radians().sin(), 0., degrees.to_radians().cos()];
        let topology = Topology {
            neighbors: vec![
                [Some(1), None, None],
                [Some(0), Some(2), None],
                [Some(1), None, None],
            ],
            normals: vec![normal(0.), normal(10.), normal(20.)],
        };
        assert_eq!(topology.grow(0, Tool::Surface, 15.).unwrap(), vec![0, 1]);
        assert_eq!(topology.grow(0, Tool::Surface, 0.).unwrap(), vec![0]);
        assert_eq!(topology.grow(0, Tool::Shell, 15.).unwrap(), vec![0, 1, 2]);
    }
    #[test]
    fn brush_commit_cancel_and_empty_strokes_preserve_history() {
        let mesh = cube();
        let mut s = Selection::new();
        s.apply(&mesh, &[0, 1, 2], Operation::Replace).unwrap();
        s.apply(&mesh, &[3], Operation::Add).unwrap();
        s.undo();
        let before = s.current.flags.clone();
        assert!(s.can_redo());
        s.begin_stroke(Operation::Replace);
        s.paint(&mesh, &[4]).unwrap();
        s.paint(&mesh, &[5]).unwrap();
        assert_eq!(s.current.count, 2);
        assert!(s.apply(&mesh, &[0], Operation::Add).is_err());
        assert!(s.paint(&mesh, &[999]).is_err());
        s.cancel_stroke();
        assert!(Arc::ptr_eq(&before, &s.current.flags));
        assert!(s.can_redo());
        s.begin_stroke(Operation::Replace);
        s.finish_stroke();
        assert!(Arc::ptr_eq(&before, &s.current.flags));
        assert!(s.can_redo());
        s.begin_stroke(Operation::Remove);
        s.paint(&mesh, &[0]).unwrap();
        s.paint(&mesh, &[1]).unwrap();
        s.finish_stroke();
        assert_eq!(s.current.count, 1);
        assert!(!s.can_redo());
        s.undo();
        assert_eq!(s.current.count, 3);
        s.redo();
        assert_eq!(s.current.count, 1);
    }

    #[test]
    fn batched_brush_hits_validate_atomically_and_empty_batches_do_not_replace() {
        let mesh = cube();
        let mut selection = Selection::new();
        selection
            .apply(&mesh, &[0, 1], Operation::Replace)
            .expect("initial selection");
        selection.begin_stroke(Operation::Replace);
        selection.paint(&mesh, &[]).expect("empty batch");
        assert_eq!(selection.current.count, 2);
        selection
            .paint(&mesh, &[4, 5, 4])
            .expect("first batch replaces");
        assert_eq!(selection.current.count, 2);
        selection.paint(&mesh, &[6, 7]).expect("later batch adds");
        let before = selection.current.flags.clone();
        assert!(selection.paint(&mesh, &[8, 999]).is_err());
        assert!(Arc::ptr_eq(&before, &selection.current.flags));
        selection.finish_stroke();
        assert_eq!(selection.current.count, 4);
        selection.undo();
        assert_eq!(selection.current.count, 2);
        assert_eq!(&selection.current.flags[..2], &[1, 1]);
    }
}

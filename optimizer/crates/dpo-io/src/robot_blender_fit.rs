//! Blender script that fits parts of a source model (GLB, glTF, OBJ, STL) onto
//! robot links.
//!
//! Inside Blender it opens the robot scene (running `blender_import.py` if it
//! is not open), imports the source model, decimates each mapped source object
//! to a triangle budget, converts it into the robot frame (millimetres; X
//! forward, Y left, Z up) and then into its link's frame, closes open boundary
//! loops (parts cut from one model are open where they met), and replaces that
//! link object's mesh. The source objects are then removed from the scene. Running
//! `blender_export.py` afterwards writes the fitted parts for import.
use crate::robot_blender::{header, literal, IMPORT_SCRIPT};
use dpo_robot::model::RobotModel;
use serde::{Deserialize, Serialize};
use std::fmt::Write;
use std::path::Path;

pub const FIT_SCRIPT: &str = "blender_fit.py";

/// How the source model's axes and units map to the robot frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SourceFrame {
    /// Blender world axis the model faces: glTF/GLB imports face −Y.
    pub front: Front,
    /// Robot millimetres per Blender unit of the import (1000 for metres).
    pub scale: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Front {
    NegativeY,
    PositiveY,
    PositiveX,
    NegativeX,
}

impl Default for SourceFrame {
    fn default() -> Self {
        Self {
            front: Front::NegativeY,
            scale: 1000.,
        }
    }
}

impl Front {
    /// Rows of the rotation from Blender world to robot axes (Z stays up).
    fn rows(self) -> [[i8; 3]; 2] {
        match self {
            Self::NegativeY => [[0, -1, 0], [1, 0, 0]],
            Self::PositiveY => [[0, 1, 0], [-1, 0, 0]],
            Self::PositiveX => [[1, 0, 0], [0, 1, 0]],
            Self::NegativeX => [[-1, 0, 0], [0, -1, 0]],
        }
    }
}

const FIT_BODY: &str = r##"

def link_objects(scene):
    return {o["dhorix_link"]: o for o in scene.objects
            if o.type == "MESH" and o.get("dhorix_link") in LINKS}


scene = None
for candidate in bpy.data.scenes:
    if candidate.name.startswith(SCENE) and link_objects(candidate):
        scene = candidate
if scene is None:
    exec(compile(open(os.path.join(FOLDER, IMPORT_SCRIPT), encoding="utf-8").read(),
                 IMPORT_SCRIPT, "exec"), {"__name__": "__main__"})
    scene = next(s for s in bpy.data.scenes if s.name.startswith(SCENE) and link_objects(s))
targets = link_objects(scene)


def import_source():
    extension = os.path.splitext(SOURCE)[1].lower()
    if extension in (".glb", ".gltf"):
        try:
            bpy.ops.import_scene.gltf(filepath=SOURCE, merge_vertices=True)
        except TypeError:
            bpy.ops.import_scene.gltf(filepath=SOURCE)
    elif extension == ".obj":
        bpy.ops.wm.obj_import(filepath=SOURCE)
    elif extension == ".stl":
        bpy.ops.wm.stl_import(filepath=SOURCE)
    else:
        raise RuntimeError("Unsupported source model: " + SOURCE)


# Import into a scratch scene with default units so SCALE alone sets millimetres.
source_scene = bpy.data.scenes.new("Dhorix source")
before = set(bpy.data.objects)
if bpy.context.window is not None:
    bpy.context.window.scene = source_scene
    import_source()
else:
    with bpy.context.temp_override(scene=source_scene,
                                   view_layer=source_scene.view_layers[0],
                                   collection=source_scene.collection):
        import_source()
imported = [o for o in bpy.data.objects if o not in before]
by_name = {o.name: o for o in imported if o.type == "MESH"}


def weld(obj):
    """Merge vertices split along normal/UV seams so shells close."""
    import bmesh
    size = max(obj.dimensions) or 1.0
    bm = bmesh.new()
    bm.from_mesh(obj.data)
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=size * 1e-6)
    bm.to_mesh(obj.data)
    bm.free()


def find(name):
    if name in by_name:
        return by_name[name]
    matches = [o for n, o in by_name.items() if n.split(".")[0] == name]
    if len(matches) != 1:
        raise RuntimeError("Source object %r not found (or ambiguous) in %s" % (name, SOURCE))
    return matches[0]


def close_shell(mesh):
    """Close open boundary loops (e.g. where parts were cut apart) with a fan
    around each loop's centre, then point normals outward, so the part has a
    volume. Returns the number of loops closed."""
    import bmesh
    bm = bmesh.new()
    bm.from_mesh(mesh)
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-4)
    used = set()
    closed = 0
    for start in [e for e in bm.edges if e.is_boundary and len(e.link_faces) == 1]:
        if start in used:
            continue
        ring = []
        edge = start
        while edge is not None and edge not in used:
            used.add(edge)
            loop = next(l for l in edge.link_faces[0].loops if l.edge == edge)
            ring.append(loop.vert)
            head = loop.link_loop_next.vert
            edge = next((e for e in head.link_edges
                         if e not in used and e.is_boundary and len(e.link_faces) == 1), None)
        if len(ring) < 3:
            continue
        centre = sum((v.co for v in ring), ring[0].co * 0) / len(ring)
        hub = bm.verts.new(centre)
        for a, b in zip(ring, ring[1:] + ring[:1]):
            if a is not b:
                try:
                    bm.faces.new((hub, b, a))
                except ValueError:
                    pass
        closed += 1
    bmesh.ops.triangulate(bm, faces=bm.faces[:])
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces[:])
    bm.to_mesh(mesh)
    bm.free()
    mesh.update()
    return closed


def part_name(item):
    return item if isinstance(item, str) else item["object"]


def cut_part(mesh, to_robot_frame, cut, robot_to_link):
    """Keep one side of a plane given in robot millimetres; the opening it
    leaves is closed later like the model's own cut loops."""
    import bmesh
    bm = bmesh.new()
    bm.from_mesh(mesh)
    bm.transform(to_robot_frame)
    keep_positive = cut["keep"] == "positive"
    bmesh.ops.bisect_plane(bm, geom=bm.verts[:] + bm.edges[:] + bm.faces[:],
                           plane_co=Vector(cut["point_mm"]),
                           plane_no=Vector(cut["normal"]).normalized(),
                           clear_inner=keep_positive, clear_outer=not keep_positive)
    bm.transform(robot_to_link)
    bmesh.ops.triangulate(bm, faces=bm.faces[:])
    bm.verts.index_update()
    vertices = [v.co[:] for v in bm.verts]
    faces = [tuple(v.index for v in f.verts) for f in bm.faces]
    bm.free()
    return vertices, faces


welded = set()


def triangles(mesh):
    return sum(len(p.vertices) - 2 for p in mesh.polygons)


to_robot = Matrix.Diagonal((SCALE, SCALE, SCALE, 1.0)) @ SOURCE_TO_ROBOT
report = {}
for link, names in MAPPING.items():
    if link not in targets:
        raise RuntimeError("Robot has no link object %r" % link)
    sources = [(find(part_name(item)), None if isinstance(item, str) else item.get("cut"))
               for item in names]
    for obj, _ in sources:
        if obj.name not in welded:
            weld(obj)
            welded.add(obj.name)
    total = sum(triangles(o.data) for o, _ in sources) or 1
    to_link = Matrix(LINKS[link][0]).inverted() @ to_robot
    vertices, faces = [], []
    for obj, cut in sources:
        ratio = min(1.0, TARGET_TRIANGLES / total)
        modifier = None
        if ratio < 1.0:
            modifier = obj.modifiers.new("dhorix_decimate", "DECIMATE")
            modifier.ratio = ratio
        depsgraph = bpy.context.evaluated_depsgraph_get()
        evaluated = obj.evaluated_get(depsgraph)
        mesh = evaluated.to_mesh()
        try:
            mesh.calc_loop_triangles()
            transform = to_link @ obj.matrix_world
            flip = transform.determinant() < 0
            offset = len(vertices)
            if cut is None:
                vertices.extend((transform @ v.co)[:] for v in mesh.vertices)
                for t in mesh.loop_triangles:
                    a, b, c = (offset + i for i in t.vertices)
                    faces.append((a, c, b) if flip else (a, b, c))
            else:
                cut_vertices, cut_faces = cut_part(mesh, to_robot @ obj.matrix_world, cut,
                                                   Matrix(LINKS[link][0]).inverted())
                vertices.extend(cut_vertices)
                for a, b, c in cut_faces:
                    a, b, c = offset + a, offset + b, offset + c
                    faces.append((a, c, b) if flip else (a, b, c))
        finally:
            evaluated.to_mesh_clear()
            if modifier is not None:
                obj.modifiers.remove(modifier)
    fitted = bpy.data.meshes.new(link)
    fitted.from_pydata(vertices, [], faces)
    fitted.update()
    filled = close_shell(fitted)
    targets[link].data = fitted
    report[link] = {"triangles": len(fitted.polygons), "loops_closed": filled}
for obj in imported:
    bpy.data.objects.remove(obj, do_unlink=True)
bpy.data.scenes.remove(source_scene)
if bpy.context.window is not None:
    bpy.context.window.scene = scene
print("Dhorix: fitted %d links: %s" % (len(report), report))
if RUN_EXPORT:
    exec(compile(open(os.path.join(FOLDER, EXPORT_SCRIPT), encoding="utf-8").read(),
                 EXPORT_SCRIPT, "exec"), {"__name__": "__main__"})
else:
    print("Next: check the fit, then run blender_export.py.")
"##;

/// One source object for a link, whole or cut by a plane.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum SourcePart {
    Whole(String),
    Cut { object: String, cut: Cut },
}

impl SourcePart {
    pub fn object(&self) -> &str {
        match self {
            Self::Whole(name) | Self::Cut { object: name, .. } => name,
        }
    }
}

/// A plane in robot millimetres; the part keeps the side the normal points to
/// (`positive`) or the other side.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cut {
    pub point_mm: [f64; 3],
    pub normal: [f64; 3],
    pub keep: Keep,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Keep {
    Positive,
    Negative,
}

/// What to fit: a source model, which of its objects form each link, its frame
/// and the per-link triangle budget.
#[derive(Clone, Debug)]
pub struct Fit<'a> {
    /// Absolute path of the source model.
    pub source: &'a Path,
    /// Link name → source objects (whole, or one side of a cut).
    pub mapping: &'a [(String, Vec<SourcePart>)],
    pub frame: SourceFrame,
    pub target_triangles: usize,
    /// Run `blender_export.py` right after fitting.
    pub run_export: bool,
}

/// Fit script for a parts folder at absolute `folder`.
pub fn fit_script(model: &RobotModel, folder: &Path, files: &[String], fit: &Fit) -> String {
    let mut table = String::from("{\n");
    for (link, parts) in fit.mapping {
        // JSON strings, lists and objects are valid Python literals.
        let parts = serde_json::to_string(parts).expect("source parts serialize");
        let _ = writeln!(table, "    {}: {parts},", literal(link));
    }
    table.push('}');
    let [x, y] = fit.frame.front.rows();
    format!(
        "{head}\
         SOURCE = {source}\n\
         IMPORT_SCRIPT = {import}\n\
         EXPORT_SCRIPT = {export}\n\
         MAPPING = {table}\n\
         # Blender world → robot axes (X forward, Y left, Z up) and units.\n\
         SOURCE_TO_ROBOT = Matrix((({x0}, {x1}, {x2}, 0), ({y0}, {y1}, {y2}, 0), (0, 0, 1, 0), (0, 0, 0, 1)))\n\
         SCALE = {scale}\n\
         TARGET_TRIANGLES = {target_triangles}\n\
         RUN_EXPORT = {run}\n{body}",
        head = header("fit source model parts onto links", model, folder, files),
        source = literal(&fit.source.to_string_lossy()),
        import = literal(IMPORT_SCRIPT),
        export = literal(crate::robot_blender::EXPORT_SCRIPT),
        x0 = x[0],
        x1 = x[1],
        x2 = x[2],
        y0 = y[0],
        y1 = y[1],
        y2 = y[2],
        scale = fit.frame.scale,
        target_triangles = fit.target_triangles,
        run = if fit.run_export { "True" } else { "False" },
        body = FIT_BODY,
    )
}

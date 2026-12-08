//! Blender scripts written into a robot parts folder.
//!
//! `blender_import.py` builds a new scene with one mesh object per link, placed
//! at its zero-pose transform, in millimetres (1 Blender unit = 1 mm). After
//! editing, `blender_export.py` writes every link object back to its part OBJ in
//! the link frame (modifiers applied, triangulated), even if the object was moved
//! or scaled. Dhorix never launches Blender: the user, or an agent through
//! Blender's own tools, runs these scripts inside Blender.
use dpo_robot::kinematics::forward;
use dpo_robot::model::RobotModel;
use std::fmt::Write;
use std::path::Path;

pub const IMPORT_SCRIPT: &str = "blender_import.py";
pub const EXPORT_SCRIPT: &str = "blender_export.py";

pub struct Scripts {
    pub import: String,
    pub export: String,
}

/// A Python string literal (JSON string syntax is valid Python).
pub(crate) fn literal(text: &str) -> String {
    serde_json::to_string(text).expect("strings always serialize")
}

/// Python dict: link name → (4×4 world matrix at zero pose, part file, colour).
fn links_table(model: &RobotModel, files: &[String]) -> String {
    let posed = forward(model, [0.; 3], &vec![0.; model.joints.len()]);
    let mut table = String::from("{\n");
    for ((link, frame), file) in model.links.iter().zip(&posed.links).zip(files) {
        let r = frame.rotation;
        let o = frame.origin;
        let rows: Vec<String> = (0..3)
            .map(|i| format!("({}, {}, {}, {})", r[i][0], r[i][1], r[i][2], o[i]))
            .collect();
        let color = link.color.map_or("None".to_string(), |c| {
            format!("({}, {}, {})", c[0], c[1], c[2])
        });
        let _ = writeln!(
            table,
            "    {}: (({}, (0, 0, 0, 1)), {}, {}),",
            literal(&link.name),
            rows.join(", "),
            literal(file),
            color
        );
    }
    table.push('}');
    table
}

const IMPORT_BODY: &str = r##"
def read_obj(path):
    vertices, faces = [], []
    with open(path, encoding="utf-8") as handle:
        for line in handle:
            parts = line.split()
            if not parts:
                continue
            if parts[0] == "v":
                vertices.append(tuple(float(x) for x in parts[1:4]))
            elif parts[0] == "f":
                faces.append(tuple(int(x.split("/")[0]) - 1 for x in parts[1:]))
    return vertices, faces


scene = bpy.data.scenes.new(SCENE)
try:
    scene.unit_settings.system = "METRIC"
    scene.unit_settings.scale_length = 0.001
    scene.unit_settings.length_unit = "MILLIMETERS"
except (TypeError, AttributeError):
    pass
if bpy.context.window is not None:
    bpy.context.window.scene = scene
for name, (matrix, file, color) in LINKS.items():
    vertices, faces = read_obj(os.path.join(FOLDER, file))
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(vertices, [], faces)
    mesh.update()
    obj = bpy.data.objects.new(name, mesh)
    obj.matrix_world = Matrix(matrix)
    obj["dhorix_link"] = name
    if color is not None:
        obj.color = (color[0] / 255, color[1] / 255, color[2] / 255, 1.0)
    scene.collection.objects.link(obj)
print("Dhorix: imported %d links into scene '%s'" % (len(LINKS), scene.name))
"##;

const EXPORT_BODY: &str = r##"
def link_objects(scene):
    return [o for o in scene.objects if o.type == "MESH" and o.get("dhorix_link") in LINKS]


scene = bpy.context.scene
objects = link_objects(scene)
if not objects:
    for candidate in bpy.data.scenes:
        if candidate.name.startswith(SCENE) and link_objects(candidate):
            scene = candidate
    if bpy.context.window is not None:
        bpy.context.window.scene = scene
    objects = link_objects(scene)
if not objects:
    raise RuntimeError("No Dhorix link objects found; run blender_import.py first.")
claimed = {}
for obj in objects:
    name = obj["dhorix_link"]
    if name in claimed:
        raise RuntimeError("Objects %s and %s both claim link %s" % (claimed[name], obj.name, name))
    claimed[name] = obj.name
depsgraph = bpy.context.evaluated_depsgraph_get()
written = []
for obj in objects:
    name = obj["dhorix_link"]
    matrix, file, _ = LINKS[name]
    to_link = Matrix(matrix).inverted() @ obj.matrix_world
    flip = to_link.determinant() < 0
    evaluated = obj.evaluated_get(depsgraph)
    mesh = evaluated.to_mesh()
    try:
        mesh.calc_loop_triangles()
        lines = ["# Dhorix robot part %s edited in Blender; link frame, millimetres" % name]
        for vertex in mesh.vertices:
            p = to_link @ vertex.co
            lines.append("v %.6f %.6f %.6f" % (p.x, p.y, p.z))
        for triangle in mesh.loop_triangles:
            a, b, c = triangle.vertices
            if flip:
                b, c = c, b
            lines.append("f %d %d %d" % (a + 1, b + 1, c + 1))
    finally:
        evaluated.to_mesh_clear()
    with open(os.path.join(FOLDER, file), "w", encoding="utf-8") as handle:
        handle.write("\n".join(lines) + "\n")
    written.append(name)
skipped = sorted(set(LINKS) - set(written))
print("Dhorix: wrote %d parts to %s" % (len(written), FOLDER))
if skipped:
    print("Dhorix: unchanged (no object found): " + ", ".join(skipped))
print("Next: import this folder in Dhorix (Robot lab, or dpo_robot_import_parts).")
"##;

pub(crate) fn header(purpose: &str, model: &RobotModel, folder: &Path, files: &[String]) -> String {
    format!(
        "# Dhorix robot parts — {purpose}\n\
         # Generated by Dhorix Print Optimizer for robot {name}. Run inside Blender:\n\
         # Scripting workspace > Open > Run Script, or `blender --python <this file>`.\n\
         # Units are millimetres (1 Blender unit = 1 mm); parts are in link frames.\n\
         import os\n\
         import bpy\n\
         from mathutils import Matrix, Vector\n\n\
         FOLDER = {folder}\n\
         SCENE = {scene}\n\
         LINKS = {links}\n",
        name = literal(&model.name),
        folder = literal(&folder.to_string_lossy()),
        scene = literal(&format!("Dhorix: {}", model.name)),
        links = links_table(model, files),
    )
}

/// Import and export scripts for a parts folder at absolute path `folder`.
pub fn scripts(model: &RobotModel, folder: &Path, files: &[String]) -> Scripts {
    Scripts {
        import: header("import into a new Blender scene", model, folder, files) + IMPORT_BODY,
        export: header("write edited link meshes back", model, folder, files) + EXPORT_BODY,
    }
}

"""Dhorix project runner: runs a project's `project.py` and returns the robot.

Reads one JSON request on stdin:
    {"root": project folder, "cadquery_path": vendored CadQuery folder,
     "api_source": the `dhorix` module, "tolerance_mm": float, "angular_rad": float}
and writes {"robot": {...}, "world": {...} or null, "meshes": [...], "files": [...]}
or {"error": str}
on stdout. Output printed by the project goes to stderr. Shared vertices of a
tessellated solid are welded so closed solids give closed meshes.
"""

import contextlib
import json
import os
import sys
import traceback
import types


def relative(path, root):
    return os.path.relpath(path, root).replace(os.sep, "/")


def describe(error, root):
    """The error with the deepest project file and line it came from."""
    if type(error).__name__ == "DhorixError":
        return str(error)
    frames = [
        f for f in traceback.extract_tb(error.__traceback__)
        if os.path.abspath(f.filename).startswith(root + os.sep)
    ]
    where = f"{relative(frames[-1].filename, root)}:{frames[-1].lineno}: " if frames else ""
    message = " ".join(str(error).split())
    if len(message) > 300:
        message = message[:300] + "…"
    return f"{where}{type(error).__name__}: {message}"


def tessellate(cq, shape, tolerance, angular):
    if isinstance(shape, cq.Workplane):
        shapes = [v for v in shape.vals() if isinstance(v, cq.Shape)]
        if not shapes:
            raise ValueError("the Workplane holds no shape")
        shape = shapes[0] if len(shapes) == 1 else cq.Compound.makeCompound(shapes)
    elif isinstance(shape, cq.Assembly):
        shape = shape.toCompound()
    elif not isinstance(shape, cq.Shape):
        raise TypeError(
            f"a part's shape is a CadQuery Workplane, Shape or Assembly or dx.mesh_file(), "
            f"not {type(shape).__name__}"
        )
    points, triangles = shape.tessellate(tolerance, angular)
    index, vertices, remap = {}, [], []
    for p in points:
        key = (round(p.x, 5), round(p.y, 5), round(p.z, 5))
        if key not in index:
            index[key] = len(vertices)
            vertices.append(list(key))
        remap.append(index[key])
    faces = [t for t in ([remap[a], remap[b], remap[c]] for a, b, c in triangles)
             if len(set(t)) == 3]
    if not faces:
        raise ValueError("the shape has no faces")
    return {"vertices_mm": vertices, "triangles": faces}


def shape_mesh(cq, dx, shape, request):
    if isinstance(shape, dx.MeshFile):
        return {"file": shape.path}
    return tessellate(cq, shape, request["tolerance_mm"], request["angular_rad"])


def build(request):
    root = os.path.realpath(request["root"])
    sys.dont_write_bytecode = True
    sys.path[0:0] = [request["cadquery_path"], root]
    dx = types.ModuleType("dhorix")
    dx.__file__ = "<dhorix>"
    exec(compile(request["api_source"], "<dhorix>", "exec"), dx.__dict__)
    dx._root = root
    sys.modules["dhorix"] = dx
    os.chdir(root)
    entry = os.path.join(root, "project.py")
    with open(entry, encoding="utf-8") as handle:
        code = compile(handle.read(), entry, "exec")
    with contextlib.redirect_stdout(sys.stderr):
        exec(code, {"__name__": "__main__", "__file__": entry})
    import cadquery as cq

    if len(dx._robots) != 1:
        raise dx.DhorixError(f"project.py: create exactly one dx.Robot (found {len(dx._robots)})")
    robot = dx._robots[0]
    meshes, components = [], []
    for c in robot.components:
        parts = []
        for p in c.parts:
            try:
                meshes.append(shape_mesh(cq, dx, p.shape, request))
            except Exception as error:
                raise dx.DhorixError(f"{p.where}: part {p.name}: {describe(error, root)}")
            parts.append({"name": p.name, "material": p.material.name, "mesh": len(meshes) - 1,
                          "origin_mm": p.origin_mm, "rotation_deg": p.rotation_deg,
                          "where": p.where})
        components.append({"name": c.name, "foot": c.foot, "mass_kg": c.mass_kg,
                           "description": c.description, "parts": parts, "where": c.where})
    if len(dx._worlds) > 1:
        raise dx.DhorixError(f"{dx._worlds[1].where}: create at most one dx.World")
    world = None
    for w in dx._worlds:
        items = []
        for item in w.items:
            try:
                meshes.append(shape_mesh(cq, dx, item.shape, request))
            except Exception as error:
                raise dx.DhorixError(f"{item.where}: world item {item.name}: "
                                     f"{describe(error, root)}")
            items.append({"name": item.name, "color_rgb": item.color_rgb,
                          "mesh": len(meshes) - 1, "origin_mm": item.origin_mm,
                          "rotation_deg": item.rotation_deg, "where": item.where})
        world = {"name": w.name, "spawn_mm": w.spawn_mm, "spawn_yaw_deg": w.spawn_yaw_deg,
                 "description": w.description, "items": items, "where": w.where}
    materials = [{k: getattr(m, k) for k in ("name", "color_rgb", "finish", "density_g_cm3",
                                             "fill_fraction", "description", "where")}
                 for m in robot.materials]
    files = ["project.py"]
    for module in list(sys.modules.values()):
        path = getattr(module, "__file__", None)
        if path and not path.startswith("<") and os.path.realpath(path).startswith(root + os.sep):
            rel = relative(os.path.realpath(path), root)
            if rel not in files:
                files.append(rel)
    return {
        "api_version": dx.API_VERSION,
        "robot": {"name": robot.name, "root": robot.root, "origin_mm": robot.origin_mm,
                  "description": robot.description, "materials": materials,
                  "components": components, "joints": robot.joints, "servos": robot.servos,
                  "motions": robot.motions, "pid": robot.pid_settings},
        "world": world,
        "meshes": meshes,
        "files": files,
    }


def main():
    request = json.load(sys.stdin)
    try:
        reply = build(request)
    except Exception as error:  # Reported to the loader with its file and line.
        reply = {"error": describe(error, os.path.realpath(request["root"]))}
    json.dump(reply, sys.stdout, separators=(",", ":"))


if __name__ == "__main__":
    main()

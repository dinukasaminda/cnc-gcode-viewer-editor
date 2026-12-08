"""Dhorix robot projects in Python.

A project folder holds `project.py`, which builds one robot with this module
and CadQuery, plus any modules it imports (for example `parts/rod.py`). Units:
millimetres, degrees, kilograms. Frames: X forward, Y left, Z up.

    import cadquery as cq
    import dhorix as dx

    robot = dx.Robot("Walker", root="body")
    white = robot.material("white", color_rgb=(236, 236, 230), finish="satin")
    body = robot.component("body", mass_kg=0.3)
    body.part("shell", white, cq.Workplane().box(80, 60, 40))
    ...

Dhorix runs the file, checks every value and builds each part's shape. A part's
shape is a CadQuery Workplane, Shape or Assembly, or `dx.mesh_file("x.obj")`.

A project may also build one `dx.World`: a playground of solid shapes (floor,
steps, walls, pits) the robot stands in, starting at the world's spawn point.
"""

import inspect
import math
import os

API_VERSION = 1
FINISHES = ("gloss", "satin", "matte")
MOTIONS = ("turn", "hinge")

_robots = []
_worlds = []
MAX_WORLD_ITEMS = 400
_root = os.getcwd()


class DhorixError(ValueError):
    """A wrong value; the message names where it was given."""


def _where():
    """`file:line` of the project code that called into this module."""
    for frame in inspect.stack()[2:]:
        if frame.filename != __file__ and not frame.filename.startswith("<"):
            path = os.path.relpath(frame.filename, _root).replace(os.sep, "/")
            return f"{path}:{frame.lineno}"
    return "project.py"


def _fail(message, where):
    raise DhorixError(f"{where}: {message}")


def _number(value, what, where, low=-math.inf, high=math.inf):
    if isinstance(value, bool) or not isinstance(value, (int, float)):
        _fail(f"{what} must be a number, not {value!r}", where)
    value = float(value)
    if not math.isfinite(value) or not low <= value <= high:
        _fail(f"{what} must be between {low} and {high}, not {value}", where)
    return value


def _vector(value, size, what, where):
    try:
        items = list(value)
    except TypeError:
        _fail(f"{what} must be {size} numbers", where)
    if len(items) != size:
        _fail(f"{what} must be {size} numbers, not {len(items)}", where)
    return [_number(v, what, where) for v in items]


def _name(value, what, where):
    if not isinstance(value, str) or not value.strip() or len(value) > 120:
        _fail(f"{what} must be a short, non-empty name", where)
    return value


class MeshFile:
    """A triangle mesh file in the project (OBJ, millimetres) used as a shape."""

    def __init__(self, path):
        self.path = str(path).replace(os.sep, "/")


def mesh_file(path):
    """Uses an OBJ file inside the project folder as a part's shape."""
    return MeshFile(path)


class Material:
    def __init__(self, name, color_rgb, finish, density_g_cm3, fill_fraction, description, where):
        self.name = _name(name, "material name", where)
        rgb = _vector(color_rgb, 3, "color_rgb", where)
        if any(c < 0 or c > 255 or c != int(c) for c in rgb):
            _fail("color_rgb must be three whole numbers 0-255", where)
        if finish not in FINISHES:
            _fail(f"finish must be one of {', '.join(FINISHES)}", where)
        self.color_rgb = [int(c) for c in rgb]
        self.finish = finish
        self.density_g_cm3 = _number(density_g_cm3, "density_g_cm3", where, 0.01, 25)
        self.fill_fraction = _number(fill_fraction, "fill_fraction", where, 0, 1)
        self.description = str(description)
        self.where = where


class Part:
    def __init__(self, name, material, shape, origin_mm, rotation_deg, where):
        self.name = _name(name, "part name", where)
        self.material = material
        self.shape = shape
        self.origin_mm = _vector(origin_mm, 3, "origin_mm", where)
        self.rotation_deg = _vector(rotation_deg, 3, "rotation_deg", where)
        self.where = where


class Component:
    """A rigid component; its frame's origin is the pivot of its joint."""

    def __init__(self, robot, name, foot, mass_kg, description, where):
        self._robot = robot
        self.name = _name(name, "component name", where)
        self.foot = bool(foot)
        self.mass_kg = None if mass_kg is None else _number(mass_kg, "mass_kg", where, 0, 1000)
        self.description = str(description)
        self.parts = []
        self.where = where

    def part(self, name, material, shape, origin_mm=(0, 0, 0), rotation_deg=(0, 0, 0)):
        """Adds a part: `shape` placed by rotation (X, then Y, then Z), then origin."""
        where = _where()
        if not isinstance(material, Material):
            material = self._robot._material_named(material, where)
        if any(p.name == name for p in self.parts):
            _fail(f"{self.name} already has a part {name}", where)
        part = Part(name, material, shape, origin_mm, rotation_deg, where)
        self.parts.append(part)
        return part


class Robot:
    """One robot. Create exactly one in `project.py`."""

    def __init__(self, name, root, origin_mm=(0, 0, 0), description=""):
        where = _where()
        self.name = _name(name, "robot name", where)
        self.root = _name(root, "root component", where)
        self.origin_mm = _vector(origin_mm, 3, "origin_mm", where)
        self.description = str(description)
        self.materials, self.components, self.joints = [], [], []
        self.servos, self.motions, self.pid_settings = [], [], []
        self.where = where
        _robots.append(self)

    def _material_named(self, name, where):
        for m in self.materials:
            if m.name == name:
                return m
        _fail(f"no material {name!r}; add it with robot.material()", where)

    def material(self, name, color_rgb, finish="matte", density_g_cm3=1.24, fill_fraction=1.0,
                 description=""):
        """Appearance, and the density × fill used for masses not entered."""
        where = _where()
        if any(m.name == name for m in self.materials):
            _fail(f"material {name} is defined twice", where)
        m = Material(name, color_rgb, finish, density_g_cm3, fill_fraction, description, where)
        self.materials.append(m)
        return m

    def component(self, name, mass_kg=None, foot=False, description=""):
        """A rigid component; leave out mass_kg to compute it from closed parts."""
        where = _where()
        if any(c.name == name for c in self.components):
            _fail(f"component {name} is defined twice", where)
        c = Component(self, name, foot, mass_kg, description, where)
        self.components.append(c)
        return c

    def joint(self, name, parent, child, pivot_mm, axis, limits_deg, motion="hinge",
              description=""):
        """A revolute joint; pivot and axis in the parent component's frame."""
        where = _where()
        if motion not in MOTIONS:
            _fail(f"motion must be one of {', '.join(MOTIONS)}", where)
        limits = _vector(limits_deg, 2, "limits_deg", where)
        if limits[0] > limits[1]:
            _fail("limits_deg must be [lowest, highest]", where)
        self.joints.append({
            "name": _name(name, "joint name", where),
            "parent": _name(getattr(parent, "name", parent), "parent", where),
            "child": _name(getattr(child, "name", child), "child", where),
            "pivot_mm": _vector(pivot_mm, 3, "pivot_mm", where),
            "axis": _vector(axis, 3, "axis", where),
            "limits_deg": limits,
            "motion": motion,
            "description": str(description),
            "where": where,
        })

    def servo(self, joint, model, torque_nm, speed_dps, mass_g=0.0):
        """The servo driving `joint`; joints without one use default ratings."""
        where = _where()
        self.servos.append({
            "joint": _name(joint, "joint", where),
            "model": str(model),
            "torque_nm": _number(torque_nm, "torque_nm", where, 0, 1000),
            "speed_dps": _number(speed_dps, "speed_dps", where, 0, 100000),
            "mass_g": _number(mass_g, "mass_g", where, 0, 100000),
            "where": where,
        })

    def motion(self, name, keyframes, description=""):
        """Keyframes as (time_s, {joint: degrees}); angles ease between them."""
        where = _where()
        frames = []
        for item in keyframes:
            try:
                time_s, angles = item
            except (TypeError, ValueError):
                _fail("each keyframe is (time_s, {joint: degrees})", where)
            frames.append({
                "time_s": _number(time_s, "time_s", where, 0, 3600),
                "angles_deg": {
                    _name(j, "joint", where): _number(a, f"angle of {j}", where)
                    for j, a in dict(angles).items()
                },
            })
        self.motions.append({"name": _name(name, "motion name", where), "keyframes": frames,
                             "description": str(description), "where": where})

    def pid(self, joint, kp, ki, kd, start_deg=0.0, target_deg=30.0, duration_s=1.5,
            max_overshoot_pct=5.0):
        """PID gains (N·m per rad, per rad·s, per rad/s) and the step test to tune them."""
        where = _where()
        setting = {"joint": _name(joint, "joint", where), "where": where}
        for key, value in (("kp", kp), ("ki", ki), ("kd", kd), ("start_deg", start_deg),
                           ("target_deg", target_deg), ("duration_s", duration_s),
                           ("max_overshoot_pct", max_overshoot_pct)):
            setting[key] = _number(value, key, where)
        self.pid_settings.append(setting)


class WorldItem:
    def __init__(self, name, shape, color_rgb, origin_mm, rotation_deg, where):
        self.name = _name(name, "world item name", where)
        rgb = _vector(color_rgb, 3, "color_rgb", where)
        if any(c < 0 or c > 255 or c != int(c) for c in rgb):
            _fail("color_rgb must be three whole numbers 0-255", where)
        self.color_rgb = [int(c) for c in rgb]
        self.shape = shape
        self.origin_mm = _vector(origin_mm, 3, "origin_mm", where)
        self.rotation_deg = _vector(rotation_deg, 3, "rotation_deg", where)
        self.where = where


class World:
    """The playground around the robot. Create at most one.

    Items are solid shapes in world millimetres (Z up, ground level z = 0);
    the robot stands on the highest upward-facing surface under its feet, so
    a floor with pits cut into it, steps and ramps all carry it. The robot
    starts at spawn_mm (x, y), turned spawn_yaw_deg about Z from facing +X.
    """

    def __init__(self, name, spawn_mm=(0, 0), spawn_yaw_deg=0.0, description=""):
        where = _where()
        self.name = _name(name, "world name", where)
        self.spawn_mm = _vector(spawn_mm, 2, "spawn_mm", where)
        self.spawn_yaw_deg = _number(spawn_yaw_deg, "spawn_yaw_deg", where, -360, 360)
        self.description = str(description)
        self.items = []
        self.where = where
        _worlds.append(self)

    def add(self, name, shape, color_rgb=(160, 160, 160), origin_mm=(0, 0, 0),
            rotation_deg=(0, 0, 0)):
        """Adds a solid: `shape` rotated (X, then Y, then Z), then moved to origin_mm."""
        where = _where()
        if any(i.name == name for i in self.items):
            _fail(f"the world already has an item {name}", where)
        if len(self.items) >= MAX_WORLD_ITEMS:
            _fail(f"a world holds at most {MAX_WORLD_ITEMS} items", where)
        item = WorldItem(name, shape, color_rgb, origin_mm, rotation_deg, where)
        self.items.append(item)
        return item

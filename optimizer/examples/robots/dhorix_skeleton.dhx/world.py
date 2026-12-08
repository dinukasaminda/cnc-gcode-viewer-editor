"""The playground: a floor with pits, a staircase and ramp, a walled hall
with an entrance gate, crates, barrels, a hurdle and a ball.

Imported by project.py. World millimetres: ground level z = 0, the robot
starts at the origin facing +X (up the stairs).
"""

import cadquery as cq

import dhorix as dx

FLOOR = (1800, 1200, 50)  # x, y, thickness below z = 0
CENTRE_X = 500
PIT_DEPTH = 40

world = dx.World("Playground", spawn_mm=(0, 0), spawn_yaw_deg=0,
                 description="Floor with pits, stairs and ramp, a hall, crates and barrels")


def floor():
    """The ground slab, its top at z = 0, with a square and a round pit."""
    x, y, t = FLOOR
    slab = cq.Workplane("XY").box(x, y, t).translate((CENTRE_X, 0, -t / 2))
    square = cq.Workplane("XY").box(140, 100, PIT_DEPTH).translate((600, 260, -PIT_DEPTH / 2))
    round_pit = (
        cq.Workplane("XY", origin=(900, 300, -PIT_DEPTH)).circle(80).extrude(PIT_DEPTH + 1)
    )
    return slab.cut(square).cut(round_pit)


def staircase(rise_mm=12, tread_mm=60, steps=3, landing_mm=200, ramp_mm=180, width_mm=260):
    """Steps up along +X from x = 0, a landing, then a ramp back down; the
    profile drawn in XZ and extruded width_mm across Y (centred)."""
    top = rise_mm * steps
    points = [(0, 0)]
    for k in range(steps):
        points += [(k * tread_mm, (k + 1) * rise_mm), ((k + 1) * tread_mm, (k + 1) * rise_mm)]
    run = steps * tread_mm + landing_mm
    points += [(run, top), (run + ramp_mm, 0)]
    profile = cq.Workplane("XZ").polyline(points).close()
    return profile.extrude(width_mm / 2, both=True)


def wall(length_mm, height_mm, thickness_mm=10):
    """A wall along X from x = 0, standing on z = 0, centred on y = 0."""
    return cq.Workplane("XY").box(length_mm, thickness_mm, height_mm).translate(
        (length_mm / 2, 0, height_mm / 2)
    )


def gate(span_mm, height_mm, post_mm=16):
    """Two posts span_mm apart across Y and a lintel on top: an entrance arch."""
    posts = (
        cq.Workplane("XY")
        .pushPoints([(0, -span_mm / 2), (0, span_mm / 2)])
        .rect(post_mm, post_mm)
        .extrude(height_mm)
    )
    lintel = cq.Workplane("XY").box(post_mm, span_mm + post_mm, post_mm).translate(
        (0, 0, height_mm + post_mm / 2)
    )
    return posts.union(lintel)


def crate(size_mm):
    """A crate standing on z = 0 with bevelled edges."""
    return cq.Workplane("XY").box(size_mm, size_mm, size_mm).translate((0, 0, size_mm / 2)).edges().chamfer(3)


def barrel(diameter_mm, height_mm):
    """A barrel standing on z = 0 with rounded rims."""
    return cq.Workplane("XY").circle(diameter_mm / 2).extrude(height_mm).edges().fillet(4)


def hurdle(span_mm, bar_z_mm, bar_mm=10):
    """Two posts span_mm apart across Y and a round bar between them."""
    posts = (
        cq.Workplane("XY")
        .pushPoints([(0, -span_mm / 2), (0, span_mm / 2)])
        .circle(6)
        .extrude(bar_z_mm + bar_mm)
    )
    bar = (
        cq.Workplane("XZ", origin=(0, span_mm / 2, bar_z_mm))
        .circle(bar_mm / 2)
        .extrude(span_mm)
    )
    return posts.union(bar)


world.add("floor", floor(), color_rgb=(92, 112, 100))
world.add("stairs", staircase(), color_rgb=(232, 150, 60), origin_mm=(150, 0, 0))
# The hall: a corridor along +X on the robot's right, entered through a gate.
for side, y in (("north", -280), ("south", -440)):
    world.add(f"hall_{side}_wall", wall(520, 140), color_rgb=(70, 120, 190), origin_mm=(100, y, 0))
world.add("hall_gate", gate(176, 280), color_rgb=(220, 220, 228), origin_mm=(92, -360, 0))
world.add("crate_1", crate(80), color_rgb=(170, 122, 72), origin_mm=(-200, 250, 0))
world.add("crate_2", crate(60), color_rgb=(186, 136, 84), origin_mm=(260, 380, 0),
          rotation_deg=(0, 0, 20))
world.add("barrel_1", barrel(70, 90), color_rgb=(200, 64, 52), origin_mm=(-150, -250, 0))
world.add("barrel_2", barrel(70, 90), color_rgb=(200, 64, 52), origin_mm=(760, -60, 0))
world.add("hurdle", hurdle(300, 40), color_rgb=(240, 200, 40), origin_mm=(1100, 0, 0))
world.add("ball", cq.Workplane("XY").sphere(50), color_rgb=(150, 90, 200),
          origin_mm=(1200, 380, 50))

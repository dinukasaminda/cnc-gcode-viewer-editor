"""Robot frame parts: servos, servo hubs, open struts, plates and standoffs.

Every function returns a CadQuery solid centred on the part origin unless its
docstring says otherwise. Millimetres.
"""

import cadquery as cq


def block(x_mm, y_mm, z_mm, round_mm=1.0):
    """A box centred on the origin with its upright edges rounded."""
    body = cq.Workplane("XY").box(x_mm, y_mm, z_mm)
    return body.edges("|Z").fillet(round_mm) if round_mm > 0 else body


def servo(x_mm, y_mm, z_mm, ear_mm=4.0, ear_at=0.25):
    """A hobby servo body centred on the origin, with mounting ears sticking
    out ear_mm front and back (X) at ear_at of its height below the top."""
    body = block(x_mm, y_mm, z_mm, 1.0)
    ears = block(x_mm + 2 * ear_mm, y_mm * 0.9, 2.0, 0.8).translate((0, 0, z_mm / 2 - z_mm * ear_at))
    for x in (-(x_mm / 2 + ear_mm / 2), x_mm / 2 + ear_mm / 2):
        hole = cq.Workplane("XY").circle(0.9).extrude(4, both=True).translate((x, 0, z_mm / 2 - z_mm * ear_at))
        ears = ears.cut(hole)
    return body.union(ears)


def hub(diameter_mm, height_mm, axis="Z"):
    """A servo horn hub: a cylinder from the origin along +axis ("Z" or "Y"),
    its far end flat (the seat for the next part) and its near edge rounded."""
    plane = "XY" if axis == "Z" else "XZ"
    length = height_mm if axis == "Z" else -height_mm  # XZ extrudes along -Y
    disc = cq.Workplane(plane).circle(diameter_mm / 2).extrude(length)
    near = "<Z" if axis == "Z" else "<Y"
    return disc.faces(near).edges().fillet(min(diameter_mm, height_mm) * 0.25)


def strut(x_mm, y_mm, length_mm, wall_mm=2.5, cap_mm=3.0):
    """An open rectangular link along Z, exactly length_mm long: four corner
    rails between solid end caps, with windows through every side. The caps
    are flat so the link seats flush on the next part."""
    body = cq.Workplane("XY").box(x_mm, y_mm, length_mm)
    window = length_mm - 2 * cap_mm
    body = body.cut(cq.Workplane("XY").box(x_mm - 2 * wall_mm, y_mm + 2, window))
    body = body.cut(cq.Workplane("XY").box(x_mm + 2, y_mm - 2 * wall_mm, window))
    return body


def plate(x_mm, y_mm, thickness_mm, hole_mm=3.0, pitch_mm=8.0, round_mm=3.0, margin_mm=4.0):
    """A flat plate centred on the origin with rounded corners and a grid of
    lightening/mounting holes inset margin_mm from its edges."""
    body = block(x_mm, y_mm, thickness_mm, round_mm)
    nx = max(int((x_mm - 2 * margin_mm) // pitch_mm) + 1, 1)
    ny = max(int((y_mm - 2 * margin_mm) // pitch_mm) + 1, 1)
    points = [
        (-(nx - 1) * pitch_mm / 2 + i * pitch_mm, -(ny - 1) * pitch_mm / 2 + j * pitch_mm)
        for i in range(nx) for j in range(ny)
    ]
    holes = cq.Workplane("XY").pushPoints(points).circle(hole_mm / 2).extrude(thickness_mm, both=True)
    return body.cut(holes)


def standoffs(x_mm, y_mm, length_mm, diameter_mm=4.0):
    """Four hexagonal standoffs on the corners of an x_mm by y_mm rectangle,
    running from z = 0 up length_mm."""
    corners = [(sx * x_mm / 2, sy * y_mm / 2) for sx in (-1, 1) for sy in (-1, 1)]
    return cq.Workplane("XY").pushPoints(corners).polygon(6, diameter_mm).extrude(length_mm)


def gripper(width_mm=16.0, depth_mm=12.0, finger_mm=18.0):
    """A two-finger gripper hanging from z = 0: a palm block and two fingers
    along -Z with inward-bent tips."""
    palm = block(depth_mm, width_mm, 6, 1).translate((0, 0, -3))
    for sign in (-1, 1):
        y = sign * (width_mm / 2 - 1.5)
        finger = block(depth_mm * 0.6, 3, finger_mm, 0.6).translate((0, y, -6 - finger_mm / 2))
        tip = block(depth_mm * 0.6, 5, 3, 0.6).translate((0, y - sign * 2, -6 - finger_mm + 1.5))
        palm = palm.union(finger).union(tip)
    return palm


def foot_plate(heel_x_mm=-22.0, toe_x_mm=42.0, half_width_mm=18.0, thickness_mm=5.0):
    """A sole plate from heel to toe, its bottom at z = 0, with rounded
    corners, a chamfered toe and a row of lightening slots."""
    length = toe_x_mm - heel_x_mm
    body = (
        block(length, 2 * half_width_mm, thickness_mm, 5)
        .translate(((heel_x_mm + toe_x_mm) / 2, 0, thickness_mm / 2))
    )
    slots = (
        cq.Workplane("XY")
        .pushPoints([(heel_x_mm + length * f, 0) for f in (0.3, 0.5, 0.7)])
        .slot2D(half_width_mm * 1.2, 4, 90)
        .extrude(thickness_mm * 3, both=True)
    )
    return body.cut(slots)

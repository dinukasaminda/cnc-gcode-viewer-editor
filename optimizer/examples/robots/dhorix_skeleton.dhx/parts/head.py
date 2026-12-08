"""The sensor head: a rounded box with two camera eyes and an antenna."""

import cadquery as cq

from parts.frame import block


def sensor_head(x_mm=40.0, y_mm=52.0, z_mm=32.0):
    """The head shell from z = 0 up z_mm, its face at +X, with two camera
    lenses, a status bar and an antenna on top."""
    shell = block(x_mm, y_mm, z_mm, 6).translate((0, 0, z_mm / 2)).faces(">Z").edges().fillet(4)
    for y in (-y_mm * 0.24, y_mm * 0.24):
        lens = (
            cq.Workplane("YZ", origin=(x_mm / 2 - 1, y, z_mm * 0.55))
            .circle(y_mm * 0.13)
            .extrude(5)
            .faces(">X")
            .workplane()
            .hole(y_mm * 0.13)
        )
        shell = shell.union(lens)
    antenna = cq.Workplane("XY", origin=(-x_mm * 0.25, y_mm * 0.3, z_mm - 1)).circle(1.2).extrude(16)
    tip = cq.Workplane("XY").sphere(2.5).translate((-x_mm * 0.25, y_mm * 0.3, z_mm + 15))
    return shell.union(antenna).union(tip)


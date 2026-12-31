#!/usr/bin/env python3
"""Write path_and_box.step and path_rings_inch.step with OpenCascade
(cadquery-ocp 8.0): curves that belong to no face, as a flight path is
drawn in a CAD program.

    python3 -m venv venv && venv/bin/pip install cadquery-ocp
    venv/bin/python -I test-fixtures/step/make_paths.py
"""

import math
import pathlib

from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge as Edge
from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeWire as Wire
from OCP.BRepPrimAPI import BRepPrimAPI_MakeBox as Box
from OCP.GC import GC_MakeArcOfCircle as Arc
from OCP.Geom import Geom_Circle
from OCP.gp import gp_Ax2, gp_Dir, gp_Pnt as P
from OCP.Interface import Interface_Static
from OCP.STEPControl import STEPControl_AsIs, STEPControl_Writer

HERE = pathlib.Path(__file__).parent


def write(name, shapes, unit):
    w = STEPControl_Writer()
    Interface_Static.SetCVal_s("write.step.unit", unit)
    for s in shapes:
        w.Transfer(s, STEPControl_AsIs)
    w.Write(str(HERE / name))


# A box and a path of a line, a quarter circle and a line, in mm.
h = math.sqrt(0.5)
arc = Arc(P(100, 0, 0), P(100 + 50 * h, 50 - 50 * h, 0), P(150, 50, 0)).Value()
path = Wire(
    Edge(P(0, 0, 0), P(100, 0, 0)).Edge(),
    Edge(arc).Edge(),
    Edge(P(150, 50, 0), P(150, 50, 80)).Edge(),
).Wire()
box = Box(P(-10, -10, -10), P(170, 70, 90)).Shape()
write("path_and_box.step", [box, path], "MM")

# A circle of 20 mm across and a square of 40 mm whose sides were drawn
# one by one, two of them backwards, in a file in inches.
ring = Edge(Geom_Circle(gp_Ax2(P(100, 0, 0), gp_Dir(0, 0, 1)), 10)).Edge()
c = [P(0, 0, 0), P(40, 0, 0), P(40, 40, 0), P(0, 40, 0)]
sides = [(0, 1), (2, 1), (2, 3), (0, 3)]
write(
    "path_rings_inch.step",
    [ring] + [Edge(c[a], c[b]).Edge() for a, b in sides],
    "INCH",
)

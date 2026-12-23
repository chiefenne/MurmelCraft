"""A finned pipe from a few numbers: the metal as STEP (for CAD) and STL (to look at).

    python finned_pipe.py [--length 60] [--name finned_pipe]

Change the numbers below, or give single fins their own size: each entry of
FINS is one fin (length and thickness in mm, angle in degrees from x). The
pipe's axis is z. Needs build123d (Python 3.12 or later).
"""

import argparse
import math

from build123d import Box, Cylinder, Pos, Rot, export_step, export_stl

DIAMETER = 20.0  # outside, mm
WALL = 2.0  # mm
FINS = [{"length": 20.0, "thickness": 1.0, "angle": 45.0 * k} for k in range(8)]


def finned_pipe(diameter, wall, fins, length):
    """The metal of `length` mm of pipe, from z = 0 upwards."""
    radius = diameter / 2
    body = Cylinder(radius, length)
    for f in fins:
        # a fin starts inside the wall, so that the two become one body
        reach = f["length"] + radius
        body += Rot(0, 0, f["angle"]) * Pos(reach / 2, 0, 0) * Box(reach, f["thickness"], length)
    body -= Cylinder(radius - wall, length)
    return Pos(0, 0, length / 2) * body


def main():
    a = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    a.add_argument("--length", type=float, default=60.0, help="length along the pipe, mm")
    a.add_argument("--name", default="finned_pipe", help="name of the files in exports/")
    a = a.parse_args()

    part = finned_pipe(DIAMETER, WALL, FINS, a.length)
    export_step(part, f"exports/{a.name}.step")
    export_stl(part, f"exports/{a.name}.stl")

    solids = part.solids()
    print(f"{len(solids)} solid, {part.volume:.1f} mm³ of metal, {len(FINS)} fins")
    print(f"bore: {math.pi * (DIAMETER / 2 - WALL) ** 2:.2f} mm² of free cross-section")
    size = part.bounding_box().size
    print(f"size: {size.X:.1f} x {size.Y:.1f} x {size.Z:.1f} mm")
    print(f"wrote exports/{a.name}.step and exports/{a.name}.stl")
    if len(solids) != 1:
        raise SystemExit("the fins do not touch the pipe: check their lengths and angles")


if __name__ == "__main__":
    main()

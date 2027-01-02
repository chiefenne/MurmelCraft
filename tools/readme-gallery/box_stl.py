#!/usr/bin/env python3
"""Write boxes as one ASCII STL: box_stl.py out.stl x0,y0,z0,x1,y1,z1 [...]."""

import sys

QUADS = ((0, 2, 3, 1), (4, 5, 7, 6), (0, 1, 5, 4), (2, 6, 7, 3), (0, 4, 6, 2), (1, 3, 7, 5))

with open(sys.argv[1], "w") as out:
    out.write("solid boxes\n")
    for box in sys.argv[2:]:
        v = [float(n) for n in box.split(",")]
        at = [(v[3 * (i & 1)], v[1 + 3 * (i >> 1 & 1)], v[2 + 3 * (i >> 2)]) for i in range(8)]
        for a, b, c, d in QUADS:
            for tri in ((a, b, c), (a, c, d)):
                out.write("facet normal 0 0 0\nouter loop\n")
                for n in tri:
                    out.write("vertex %g %g %g\n" % at[n])
                out.write("endloop\nendfacet\n")
    out.write("endsolid boxes\n")

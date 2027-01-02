#!/usr/bin/env python3
"""Put copies of an ASCII STL in rows: row_of.py part.stl OUT_DIR COLUMNS ROWS STEP_X STEP_Y."""

import pathlib
import sys

source, out, columns, rows, dx, dy = sys.argv[1:]
lines = open(source).read().splitlines()
for n in range(int(columns) * int(rows)):
    x, y = (n % int(columns)) * float(dx), (n // int(columns)) * float(dy)
    with open(pathlib.Path(out) / f"{n}.stl", "w") as copy:
        for line in lines:
            if line.lstrip().startswith("vertex"):
                _, a, b, c = line.split()
                line = f"vertex {float(a) + x:.6g} {float(b) + y:.6g} {c}"
            copy.write(line + "\n")

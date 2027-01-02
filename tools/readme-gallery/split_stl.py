#!/usr/bin/env python3
"""Split the named solids of an ASCII STL (`patch.export_stl`) into groups.

    split_stl.py all.stl OUT_DIR housing=housing tubes=tube_ plates=baffle,tube_sheet

Each group takes the solids whose name starts with one of its prefixes; the
first group that fits wins.
"""

import pathlib
import sys

source, out, *groups = sys.argv[1:]
groups = [(name, tuple(starts.split(","))) for name, starts in (g.split("=") for g in groups)]
files = {name: open(pathlib.Path(out) / f"{name}.stl", "w") for name, _ in groups}
now = None
for line in open(source):
    if line.startswith("solid"):
        solid = line.split(maxsplit=1)[1]
        now = next((files[name] for name, starts in groups if solid.startswith(starts)), None)
    if now:
        now.write(line)
for file in files.values():
    file.close()

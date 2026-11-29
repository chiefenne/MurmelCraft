"""Write the synthetic STL fixtures of MurmelCraft's STL reader.

Run from the repository root: python3 -I test-fixtures/stl/make_stl.py
Only the Python standard library; every shape is made here from its
coordinates, so no customer or CAD geometry is involved.
"""

import math
import pathlib
import struct

HERE = pathlib.Path(__file__).resolve().parent


def quad(a, b, c, d):
    return [(a, b, c), (a, c, d)]


def box_sides(x=1.0, y=1.0, z=1.0):
    """The six sides of a box, two triangles each, wound outward."""
    return [
        ("bottom", quad((0, 0, 0), (0, y, 0), (x, y, 0), (x, 0, 0))),
        ("top", quad((0, 0, z), (x, 0, z), (x, y, z), (0, y, z))),
        ("front", quad((0, 0, 0), (x, 0, 0), (x, 0, z), (0, 0, z))),
        ("back", quad((0, y, 0), (0, y, z), (x, y, z), (x, y, 0))),
        ("inlet", quad((0, 0, 0), (0, 0, z), (0, y, z), (0, y, 0))),
        ("outlet", quad((x, 0, 0), (x, y, 0), (x, y, z), (x, 0, z))),
    ]


def fmt(v):
    return repr(float(v))


def ascii_stl(solids):
    out = []
    for name, tris in solids:
        out.append(f"solid {name}")
        for t in tris:
            out.append("  facet normal 0 0 0")
            out.append("    outer loop")
            for p in t:
                out.append("      vertex " + " ".join(fmt(v) for v in p))
            out.append("    endloop")
            out.append("  endfacet")
        out.append(f"endsolid {name}")
    return ("\n".join(out) + "\n").encode("ascii")


def binary_stl(tris, header=b"MurmelCraft test fixture"):
    b = bytearray(header.ljust(80, b" "))
    b += struct.pack("<I", len(tris))
    for t in tris:
        b += struct.pack("<3f", 0, 0, 0)
        for p in t:
            b += struct.pack("<3f", *p)
        b += b"\0\0"
    return bytes(b)


def cylinder(n=64, r=0.5, h=2.0):
    """A cylinder along x with flat caps: the side as one solid, each cap
    a fan from its centre (a plane pick must take a cap, not the side)."""
    ring = [(r * math.cos(2 * math.pi * k / n), r * math.sin(2 * math.pi * k / n)) for k in range(n)]
    side, inlet, outlet = [], [], []
    for k in range(n):
        (y0, z0), (y1, z1) = ring[k], ring[(k + 1) % n]
        side += quad((0, y0, z0), (0, y1, z1), (h, y1, z1), (h, y0, z0))
        inlet.append(((0, 0, 0), (0, y1, z1), (0, y0, z0)))
        outlet.append(((h, 0, 0), (h, y0, z0), (h, y1, z1)))
    return [("wall", side), ("inlet", inlet), ("outlet", outlet)]


def main():
    sides = box_sides()
    every = [t for _, ts in sides for t in ts]
    files = {
        "box-named.stl": ascii_stl(sides),
        "box-binary.stl": binary_stl(every, b"solid box written as binary"),
        "box-open.stl": ascii_stl([(n, ts) for n, ts in sides if n != "top"]),
        "box-flipped.stl": binary_stl(every[:3] + [(every[3][0], every[3][2], every[3][1])] + every[4:]),
        "cylinder.stl": ascii_stl(cylinder()),
    }
    for name, data in files.items():
        (HERE / name).write_bytes(data)
        print(name, len(data), "bytes")


if __name__ == "__main__":
    main()

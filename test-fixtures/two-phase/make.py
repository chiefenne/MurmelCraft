"""Write jet.vtu: the result of a two-phase solver as far as the liquid
needs it, made from shapes and not computed. Numpy only.

24 x 10 x 12 hexahedra of 1 mm. A jet 1.3 cells thick enters at x = 0 and
ends after 13 cells; two drops, 2.4 and 1.6 cells across, fly on ahead of
it; a pool 2.5 cells deep covers the floor. `volume_fraction` is the share
of 8 x 8 x 8 points of each cell in the liquid, `speed` grows with x.

    python3 -I test-fixtures/two-phase/make.py
"""

from pathlib import Path

import numpy as np

N = (24, 10, 12)
S = 8
H = 1e-3


def liquid(p):
    x, y, z = p[..., 0], p[..., 1], p[..., 2]
    jet = np.hypot(y - 5.1, z - 8.2 + 0.02 * x**1.5) < 0.65
    jet &= x < 13

    def ball(c, d):
        return ((p - np.array(c)) ** 2).sum(-1) < (d / 2) ** 2

    return jet | (z < 2.5) | ball((16.4, 5.0, 6.7), 2.4) | ball((20.3, 5.3, 5.9), 1.6)


i, j, k = (np.arange(n) for n in N)
q = (np.arange(S) + 0.5) / S
share = np.zeros(N)
for a in q:
    for b in q:
        for c in q:
            g = np.stack(np.meshgrid(i + a, j + b, k + c, indexing="ij"), -1)
            share += liquid(g)
share /= S**3

pts = [
    f"{x * H:g} {y * H:g} {z * H:g}"
    for z in range(N[2] + 1)
    for y in range(N[1] + 1)
    for x in range(N[0] + 1)
]
nid = lambda x, y, z: (z * (N[1] + 1) + y) * (N[0] + 1) + x
cells, alpha, speed = [], [], []
for z in k:
    for y in j:
        for x in i:
            ring = [(0, 0), (1, 0), (1, 1), (0, 1)]
            cells.append(
                " ".join(str(nid(x + a, y + b, z + c)) for c in (0, 1) for a, b in ring)
            )
            alpha.append(f"{share[x, y, z]:.6g}")
            speed.append(f"{1 + 0.25 * x:g}")
n = len(cells)


def data(kind, name, values, more=""):
    return (
        f'<DataArray type="{kind}" Name="{name}"{more} format="ascii">\n'
        + "\n".join(values)
        + "\n</DataArray>\n"
    )


text = (
    '<?xml version="1.0"?>\n'
    '<VTKFile type="UnstructuredGrid" version="1.0" byte_order="LittleEndian">\n'
    f'<UnstructuredGrid><Piece NumberOfPoints="{len(pts)}" NumberOfCells="{n}">\n'
    "<Points>\n" + data("Float64", "Points", pts, ' NumberOfComponents="3"') + "</Points>\n<Cells>\n"
    + data("Int64", "connectivity", cells)
    + data("Int64", "offsets", [" ".join(str(8 * (c + 1)) for c in range(n))])
    + data("UInt8", "types", [" ".join(["12"] * n)])
    + "</Cells>\n<CellData>\n"
    + data("Float64", "volume_fraction", alpha)
    + data("Float64", "speed", speed)
    + "</CellData>\n</Piece></UnstructuredGrid></VTKFile>\n"
)
Path(__file__).with_name("jet.vtu").write_text(text)

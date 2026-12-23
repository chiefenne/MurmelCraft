"""Fin efficiency of a finned pipe, written into a FoehnCraft result as a 3D field.

    python fin_efficiency.py RESULT OUT --radius 0.010 --fins 8 --air 333.15

RESULT  a fields.vtkhdf of FoehnCraft with a solid zone and an air zone
OUT     the result with two more fields; RESULT itself is not changed:
          fin_efficiency      each fin's efficiency, the same in all its cells
          fin_local           (T - T_air) / (T_root - T_air), cell by cell
        Both are not a number outside the fins.

The efficiency of a fin is the heat it gives off over the heat it would give
off if all of it were as warm as its root. With one heat transfer coefficient
over the fin that is the mean of fin_local over the surface that air touches.
Fins that do not stand evenly are given one by one: --angles 0 50 180.
The pipe's axis is z through x = y = 0, and lengths are in metres.
"""

import argparse
import shutil

import h5py
import numpy as np

# faces of the cell types, by VTK's numbering of their corners
FACES = {
    10: [(0, 1, 3), (1, 2, 3), (2, 0, 3), (0, 2, 1)],
    12: [(0, 4, 7, 3), (1, 2, 6, 5), (0, 1, 5, 4), (3, 7, 6, 2), (0, 3, 2, 1), (4, 5, 6, 7)],
    13: [(0, 1, 2), (3, 5, 4), (0, 3, 4, 1), (1, 4, 5, 2), (2, 5, 3, 0)],
    14: [(0, 3, 2, 1), (0, 1, 4), (1, 2, 4), (2, 3, 4), (3, 0, 4)],
}


def read(grid):
    """Points, and for each cell type its cells' corners and numbers in the file."""
    counts = [grid[k][:] for k in ("NumberOfPoints", "NumberOfCells", "NumberOfConnectivityIds")]
    points, types = grid["Points"][:], grid["Types"][:]
    offsets, corners = grid["Offsets"][:], grid["Connectivity"][:]
    ids = grid["PointData/GlobalPointIds"][:] if "PointData/GlobalPointIds" in grid else None
    cells = {}
    p0 = c0 = k0 = 0
    for part, (np_, nc, nk) in enumerate(zip(*counts)):
        start = offsets[c0 + part : c0 + part + nc] + k0
        for t in np.unique(types[c0 : c0 + nc]):
            if t not in FACES:
                raise SystemExit(f"cells of VTK type {t} are not handled")
            here = np.flatnonzero(types[c0 : c0 + nc] == t)
            n = 1 + max(max(f) for f in FACES[t])
            local = corners[start[here][:, None] + np.arange(n)] + p0
            cells.setdefault(int(t), []).append((here + c0, local))
        p0, c0, k0 = p0 + np_, c0 + nc, k0 + nk
    cells = {t: tuple(np.concatenate(x) for x in zip(*v)) for t, v in cells.items()}
    if ids is None:
        # the parts of a file repeat the points they share
        _, ids = np.unique(np.round(points, 9), axis=0, return_inverse=True)
    return points, ids.ravel(), cells


def shared_faces(points, ids, cells, keep):
    """The faces between two kept cells: both cells, the centre and the area."""
    keys, owner, centre, area = [], [], [], []
    for t, (number, corner) in cells.items():
        use = keep[number]
        number, corner = number[use], corner[use]
        for f in FACES[t]:
            c = corner[:, f]
            p = points[c]
            key = np.full((len(c), 4), -1, dtype=np.int64)
            key[:, : len(f)] = ids[c]
            keys.append(np.sort(key, axis=1))
            owner.append(number)
            centre.append(p.mean(axis=1))
            a = np.cross(p[:, 1] - p[:, 0], p[:, 2] - p[:, 0])
            if len(f) == 4:
                a = a + np.cross(p[:, 2] - p[:, 0], p[:, 3] - p[:, 0])
            area.append(np.linalg.norm(a, axis=1) / 2)
    keys, owner = np.concatenate(keys), np.concatenate(owner)
    centre, area = np.concatenate(centre), np.concatenate(area)
    order = np.lexsort(keys.T)
    same = np.all(keys[order[1:]] == keys[order[:-1]], axis=1)
    a, b = order[:-1][same], order[1:][same]
    return owner[a], owner[b], centre[a], area[a]


def fin_efficiency(centres, faces, solid, air, temperature, radius, angles, t_air):
    """Each fin's root temperature, area and efficiency, and the fin of each cell."""

    def fin_of(xyz):
        """The fin whose angle is nearest."""
        angle = np.degrees(np.arctan2(xyz[:, 1], xyz[:, 0]))
        away = np.abs((angle[:, None] - np.asarray(angles) + 180) % 360 - 180)
        return away.argmin(axis=1)

    r = np.hypot(centres[:, 0], centres[:, 1])
    in_fin = solid & (r > radius)
    a, b, centre, area = faces
    # the root: faces between metal inside and metal outside the pipe's wall
    a, b = np.where(r[a] < r[b], a, b), np.where(r[a] < r[b], b, a)
    root = solid[a] & in_fin[b] & (r[a] <= radius)
    part = np.clip((radius - r[a]) / np.maximum(r[b] - r[a], 1e-30), 0, 1)
    t_root = temperature[a] + part * (temperature[b] - temperature[a])
    # the surface: faces between a fin and the air
    skin = (in_fin[a] & air[b]) | (in_fin[b] & air[a])
    metal = np.where(in_fin[a], a, b)
    rows = []
    for k in range(len(angles)):
        m = root & (fin_of(centre) == k)
        s = skin & (fin_of(centre) == k)
        if not m.any() or not s.any():
            raise SystemExit(f"fin {k + 1} was not found: check --radius and the angles")
        t0 = np.average(t_root[m], weights=area[m])
        mean = np.average(temperature[metal[s]], weights=area[s])
        rows.append((t0, area[s].sum(), (mean - t_air) / (t0 - t_air)))
    return np.array(rows), np.where(in_fin, fin_of(centres), -1)


def main():
    a = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    a.add_argument("result")
    a.add_argument("out")
    a.add_argument("--radius", type=float, required=True, help="outer radius of the pipe, m")
    a.add_argument("--fins", type=int, help="how many fins, evenly spaced")
    a.add_argument("--air", type=float, required=True, help="temperature of the air, K")
    a.add_argument("--first", type=float, default=0.0, help="angle of the first fin from x, degrees")
    a.add_argument("--angles", type=float, nargs="+", help="the angle of each fin from x, degrees")
    a.add_argument("--solid", default="metal", help="name of the metal's zone")
    a.add_argument("--gas", default="air", help="name of the air's zone")
    a = a.parse_args()
    if bool(a.fins) == bool(a.angles):
        raise SystemExit("give --fins for evenly spaced fins, or --angles for single ones")
    angles = a.angles or [a.first + 360 / a.fins * k for k in range(a.fins)]

    with h5py.File(a.result) as f:
        grid = f["VTKHDF/internal"] if "internal" in f["VTKHDF"] else f["VTKHDF"]
        temperature = grid["CellData/temperature"][:]
        zone = grid["CellData/zone"][:]
        names = dict(n.decode().split("=", 1) for n in grid["FieldData/zone_names"][:])
        numbers = {name: int(n) for n, name in names.items()}
        for name in (a.solid, a.gas):
            if name not in numbers:
                raise SystemExit(f"no zone {name}; the result has {', '.join(numbers)}")
        ghost = grid["CellData/vtkGhostType"][:] if "vtkGhostType" in grid["CellData"] else zone * 0
        points, ids, cells = read(grid)

    centres = np.empty((len(zone), 3))
    for number, corner in cells.values():
        centres[number] = points[corner].mean(axis=1)
    faces = shared_faces(points, ids, cells, ghost == 0)
    rows, fin = fin_efficiency(
        centres, faces, zone == numbers[a.solid], zone == numbers[a.gas],
        temperature, a.radius, angles, a.air,
    )

    nan = np.full(len(zone), np.nan)
    root = np.append(rows[:, 0], np.nan)[fin]
    value = np.where(fin >= 0, np.append(rows[:, 2], np.nan)[fin], nan)
    local = np.where(fin >= 0, (temperature - a.air) / (root - a.air), nan)
    shutil.copyfile(a.result, a.out)
    with h5py.File(a.out, "r+") as f:
        data = f["VTKHDF/internal/CellData" if "internal" in f["VTKHDF"] else "VTKHDF/CellData"]
        for name, v in (("fin_efficiency", value), ("fin_local", local)):
            if name in data:
                del data[name]
            data.create_dataset(name, data=v)

    print("fin  angle  root temperature  surface  efficiency")
    for k, (t0, s, eta) in enumerate(rows):
        print(f"{k + 1:3}  {angles[k]:4.0f}°  {t0:13.2f} K  {s * 1e6:5.0f} mm²  {eta:9.4f}")
    mean = np.average(rows[:, 2], weights=rows[:, 1])
    print(f"all {len(angles)} fins: {mean:.4f}")
    print(f"wrote {a.out} with the fields fin_efficiency and fin_local")


if __name__ == "__main__":
    main()

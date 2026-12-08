"""Writes the h5py VTKHDF fixtures: one small UnstructuredGrid (a strip of
tetrahedra) stored in the ways h5py offers, to check that our readers take
what a Python script writes.

    python3 make_h5py_fixtures.py OUT_DIR [NAME ...]

Needs h5py and numpy. The files are committed; run this only to add a case.
Each case is a function below; its docstring says what it stores.
"""
import sys
import numpy as np
import h5py

CASES = {}


def case(f):
    CASES[f.__name__] = f
    return f


def strip(n):
    """n tetrahedra sharing faces in a row: n + 3 points."""
    t = np.arange(n + 3, dtype=float)
    pts = np.stack([t, (t % 2), (t % 3) * 0.5], 1)
    conn = np.stack([np.arange(n) + k for k in range(4)], 1).ravel()
    return pts, conn.astype(np.int64)


def grid(g, n=8, attrs=True, only=None, **dkw):
    """The datasets of an UnstructuredGrid of n cells in group g; dkw goes
    to create_dataset (chunks, compression, maxshape), for the datasets
    named in `only` (all when None), the others are contiguous."""
    pts, conn = strip(n)
    if attrs:
        g.attrs["Version"] = np.array([2, 2], np.int64)
    small = dict(dtype=np.int64)
    g.create_dataset("NumberOfPoints", data=np.array([n + 3]), **small)
    g.create_dataset("NumberOfCells", data=np.array([n]), **small)
    g.create_dataset("NumberOfConnectivityIds", data=np.array([4 * n]), **small)
    arrays = [
        ("Points", pts),
        ("Types", np.full(n, 10, np.uint8)),
        ("Offsets", np.arange(0, 4 * n + 1, 4, dtype=np.int64)),
        ("Connectivity", conn),
    ]
    cd = g.create_group("CellData")
    for name, a in arrays + [("CellData/pressure", np.arange(n, dtype=float))]:
        kw = dict(dkw) if only is None or name in only else {}
        if "chunks" in kw and a.ndim == 2:
            kw["chunks"] = (kw["chunks"][0], 3)
        if kw.get("maxshape") == "unlimited":
            kw["maxshape"] = (None,) * a.ndim
        if kw.get("maxshape") == "rows":
            kw["maxshape"] = (None,) + a.shape[1:]
        g.create_dataset(name, data=a, **kw)
    return cd


def typed(path, write_type, libver="earliest"):
    with h5py.File(path, "w", libver=libver) as f:
        g = f.create_group("VTKHDF")
        write_type(f, g)
        grid(g)


def low_level(g, value, pad, size):
    t = h5py.h5t.C_S1.copy()
    t.set_size(size)
    t.set_strpad(pad)
    sp = h5py.h5s.create(h5py.h5s.SCALAR)
    a = h5py.h5a.create(g.id, b"Type", t, sp)
    fill = b" " if pad == h5py.h5t.STR_SPACEPAD else b"\0"
    a.write(np.array(value.ljust(size, fill), dtype=f"S{size}"), mtype=t)


# --- the Type attribute -------------------------------------------------

@case
def type_fixed_nullterm(p):
    """Type = np.bytes_: fixed 16 bytes, null-terminated ASCII (h5py's
    usual way, and what KoflCraft writes)."""
    typed(p, lambda f, g: g.attrs.__setitem__("Type", np.bytes_("UnstructuredGrid")))


@case
def type_fixed_nullpad(p):
    """Type in 24 null-padded bytes (FoehnCraft writes null-padded)."""
    typed(p, lambda f, g: low_level(g, b"UnstructuredGrid", h5py.h5t.STR_NULLPAD, 24))


@case
def type_fixed_spacepad(p):
    """Type in 24 space-padded bytes (Fortran style)."""
    typed(p, lambda f, g: low_level(g, b"UnstructuredGrid", h5py.h5t.STR_SPACEPAD, 24))


@case
def type_fixed_utf8(p):
    """Type as fixed-length UTF-8."""
    typed(p, lambda f, g: g.attrs.create(
        "Type", "UnstructuredGrid", dtype=h5py.string_dtype("utf-8", 16)))


@case
def type_vlen_utf8(p):
    """Type = a Python str: variable-length UTF-8 (h5py's default)."""
    typed(p, lambda f, g: g.attrs.__setitem__("Type", "UnstructuredGrid"))


@case
def type_vlen_ascii(p):
    """Type as variable-length ASCII."""
    typed(p, lambda f, g: g.attrs.create(
        "Type", "UnstructuredGrid", dtype=h5py.string_dtype("ascii")))


@case
def type_array_of_one(p):
    """Type as a 1-element array of fixed strings."""
    typed(p, lambda f, g: g.attrs.__setitem__("Type", np.array([b"UnstructuredGrid"])))


@case
def type_committed(p):
    """Type with a committed (shared, named) datatype: the attribute points
    at /string16 instead of holding its datatype."""
    def w(f, g):
        f["string16"] = np.dtype("S16")
        g.attrs.create("Type", np.bytes_("UnstructuredGrid"), dtype=f["string16"])
    typed(p, w)


@case
def type_committed_latest(p):
    """Type with a committed datatype, libver latest."""
    def w(f, g):
        f["string16"] = np.dtype("S16")
        g.attrs.create("Type", np.bytes_("UnstructuredGrid"), dtype=f["string16"])
    typed(p, w, "latest")


@case
def type_missing(p):
    """No Type attribute on /VTKHDF (it is on the root group instead)."""
    typed(p, lambda f, g: f.attrs.__setitem__("Type", np.bytes_("UnstructuredGrid")))


@case
def type_number(p):
    """Type as an integer: not a string."""
    typed(p, lambda f, g: g.attrs.__setitem__("Type", np.int32(4)))


@case
def type_dense_attrs(p):
    """Type among 20 attributes, so they go to dense storage (libver latest)."""
    def w(f, g):
        for i in range(20):
            g.attrs[f"note_{i:02}"] = np.bytes_(f"note {i}")
        g.attrs["Type"] = np.bytes_("UnstructuredGrid")
    typed(p, w, "latest")


@case
def type_huge_attr(p):
    """Type next to a 72 kB attribute: dense storage, and that attribute
    is a huge fractal heap object (libver latest)."""
    def w(f, g):
        g.attrs["blob"] = np.zeros(9000, dtype=np.float64)
        g.attrs["Type"] = np.bytes_("UnstructuredGrid")
    typed(p, w, "latest")


# --- storage of the datasets -------------------------------------------

def stored(p, libver, n=8, only=None, **dkw):
    with h5py.File(p, "w", libver=libver) as f:
        g = f.create_group("VTKHDF")
        g.attrs["Type"] = np.bytes_("UnstructuredGrid")
        grid(g, n, only=only, **dkw)


@case
def gzip_shuffle(p):
    """Chunked, shuffle + deflate (h5py compression='gzip'), libver earliest."""
    stored(p, "earliest", 64, chunks=(16,), compression="gzip", shuffle=True)


@case
def gzip_v110(p):
    """Deflate, one chunk per dataset: libver v110 (single-chunk index)."""
    stored(p, "v110", 64, compression="gzip")


@case
def fixed_array_v110(p):
    """Fixed-array chunk index (fixed size, libver v110), 8 chunks."""
    stored(p, "v110", 64, chunks=(8,))


@case
def paged_fixed_array_v110(p):
    """Paged fixed-array chunk index: 1,500 chunks of one row (pages of
    1,024 entries), deflate (Offsets only)."""
    stored(p, "v110", 1500, ["Offsets"], chunks=(1,), compression="gzip")


@case
def extensible_array_v110(p):
    """Extensible-array chunk index (one unlimited dimension), 3,000 chunks
    so that super blocks and secondary blocks are used (Offsets only)."""
    stored(p, "v110", 3000, ["Offsets"], chunks=(1,), maxshape="rows")


@case
def extensible_array_gzip_v110(p):
    """Extensible-array chunk index with deflate (filtered records)."""
    stored(p, "v110", 600, chunks=(4,), maxshape="rows", compression="gzip")


@case
def btree2_v110(p):
    """Version 2 B-tree chunk index (two unlimited dimensions), 2,000 chunks
    so that the tree has internal nodes (Points only)."""
    stored(p, "v110", 2000, ["Points"], chunks=(1,), maxshape="unlimited")


@case
def btree2_gzip_v110(p):
    """Version 2 B-tree chunk index with deflate (filtered records)."""
    stored(p, "v110", 600, chunks=(3,), maxshape="unlimited", compression="gzip")


@case
def extensible_array_latest(p):
    """Extensible-array chunk index written by libver latest (HDF5 2.0
    writes layout message version 5)."""
    stored(p, "latest", 300, chunks=(2,), maxshape="rows", compression="gzip")


@case
def btree2_latest(p):
    """Version 2 B-tree chunk index written by libver latest."""
    stored(p, "latest", 300, chunks=(2,), maxshape="unlimited", compression="gzip")


@case
def sparse_arrays(p):
    """Not VTKHDF: sparse_arrays.h5 with two datasets of one-element chunks
    where only a few chunks are written, so that pages of the index stay
    unwritten: /fixed (5,000 rows, paged fixed array, rows 10, 3000, 4999
    set) and /extensible (200,000 rows, extensible array whose later data
    blocks are paged, rows 3, 140001, 150000 set)."""
    with h5py.File(p.replace(".vtkhdf", ".h5"), "w", libver="v110") as f:
        d = f.create_dataset("fixed", shape=(5000,), chunks=(1,), dtype="f8")
        d[10], d[3000], d[4999] = 3.0, 7.0, 2.0
        d = f.create_dataset("extensible", shape=(200000,), maxshape=(None,),
                             chunks=(1,), dtype="f8")
        d[3], d[140001], d[150000] = 1.0, 9.0, 5.0


if __name__ == "__main__":
    out, names = sys.argv[1], sys.argv[2:] or list(CASES)
    for name in names:
        CASES[name](f"{out}/{name}.vtkhdf")
        print(name)

"""The five objects of the ride along a streamline: nose +X, up +Z, length 1.

All made from formulas, no outside model. Needs numpy. Run from anywhere:
    python3 -I assets/riders/models.py
"""

import struct
from pathlib import Path

import numpy as np

OUT = Path(__file__).resolve().parent


def write(name, tris):
    t = np.asarray(tris, float).reshape(-1, 3, 3)
    n = np.cross(t[:, 1] - t[:, 0], t[:, 2] - t[:, 0])
    l = np.linalg.norm(n, axis=1)
    k = l > 1e-14
    t = t[k]
    n = n[k] / l[k][:, None]
    lo = t.reshape(-1, 3).min(0)
    hi = t.reshape(-1, 3).max(0)
    s = 1 / (hi[0] - lo[0])
    c = np.array([(lo[0] + hi[0]) / 2, 0, 0])
    t = (t - c) * s
    with open(OUT / f"{name}.stl", "wb") as f:
        f.write(b"MurmelCraft".ljust(80))
        f.write(struct.pack("<I", len(t)))
        for a, b in zip(t, n):
            f.write(struct.pack("<12fH", *b, *a.reshape(-1), 0))
    print(name, len(t), "triangles", np.round((hi - lo) * s, 2))


def loft(rings, cap=True):
    r = [np.asarray(x, float) for x in rings]
    m = len(r[0])
    T = []
    for a, b in zip(r, r[1:]):
        for i in range(m):
            j = (i + 1) % m
            T += [[a[i], b[i], b[j]], [a[i], b[j], a[j]]]
    if cap:
        for q, flip in ((r[0], 0), (r[-1], 1)):
            c = q.mean(0)
            for i in range(m):
                j = (i + 1) % m
                T.append([c, q[j], q[i]] if flip else [c, q[i], q[j]])
    return T


def body(st, n=40, p=2.0):
    """st: x, half width, half height, z of the centre."""
    a = np.linspace(0, 2 * np.pi, n, endpoint=False)
    c, s = np.cos(a), np.sin(a)
    f = lambda v: np.sign(v) * abs(v) ** (2 / p)
    return loft([np.c_[np.full(n, x), w * f(c), z + h * f(s)] for x, w, h, z in st])


def curve(xs, pts, k=40):
    """smooth stations through the points (monotone cubic by hand: pchip)."""
    pts = np.asarray(pts, float)
    x = pts[:, 0]
    out = [np.interp(xs, x, pts[:, i]) for i in range(1, pts.shape[1])]
    # soften the corners
    o = np.array(out).T
    for _ in range(6):
        o[1:-1] = 0.25 * o[:-2] + 0.5 * o[1:-1] + 0.25 * o[2:]
    return [(xx, *v) for xx, v in zip(xs, o)]


def foil(chord, t, n=14):
    u = 0.5 * (1 - np.cos(np.linspace(0, np.pi, n)))
    y = (
        5
        * t
        * (
            0.2969 * np.sqrt(u)
            - 0.126 * u
            - 0.3516 * u**2
            + 0.2843 * u**3
            - 0.1036 * u**4
        )
    )
    return np.r_[
        np.c_[-u * chord, y * chord], np.c_[-u[-2:0:-1] * chord, -y[-2:0:-1] * chord]
    ]


def wing(secs, side=1, vertical=False, lift=0):
    """secs: span, x of the leading edge, chord, thickness, z."""
    R = []
    for s, x, c, t, z in secs:
        q = foil(c, t)
        R.append(
            np.c_[
                x + q[:, 0],
                np.full(len(q), 0.0) + q[:, 1] + lift,
                np.full(len(q), s) + z,
            ]
            if vertical
            else np.c_[x + q[:, 0], np.full(len(q), side * s), z + q[:, 1]]
        )
    return loft(R)


def both(secs):
    return wing(secs, 1) + wing(secs, -1)


xs = lambda a, b, n=48: np.linspace(a, b, n)
# jet
J = body(
    curve(
        xs(1, 0, 60),
        [
            (0, 0.045, 0.045, 0),
            (0.1, 0.06, 0.055, 0),
            (0.35, 0.07, 0.062, 0),
            (0.6, 0.06, 0.058, 0),
            (0.8, 0.038, 0.04, -0.004),
            (0.93, 0.016, 0.017, -0.01),
            (1, 0.002, 0.002, -0.012),
        ][::1],
    )
)
J += body(
    [
        (x, 0.03 * w, 0.034 * w, 0.045)
        for x, w in [
            (0.83, 0.02),
            (0.8, 0.45),
            (0.76, 0.8),
            (0.7, 1),
            (0.62, 0.95),
            (0.52, 0.7),
            (0.44, 0.35),
            (0.4, 0.05),
        ]
    ],
    24,
)
for sd in (1, -1):
    a = np.linspace(0, 2 * np.pi, 28, endpoint=False)
    J += loft(
        [
            np.c_[np.full(28, x), sd * y + w * np.cos(a), z + h * np.sin(a)]
            for x, y, w, h, z in [
                (0.62, 0.066, 0.022, 0.03, -0.008),
                (0.55, 0.068, 0.03, 0.036, -0.008),
                (0.35, 0.064, 0.034, 0.036, -0.006),
                (0.15, 0.045, 0.035, 0.036, -0.002),
                (0, 0.036, 0.03, 0.03, 0),
                (-0.03, 0.036, 0.025, 0.025, 0),
            ]
        ]
    )
J += both(
    [
        (0.03, 0.62, 0.5, 0.045, -0.012),
        (0.1, 0.47, 0.37, 0.04, -0.012),
        (0.33, 0.23, 0.13, 0.035, -0.018),
        (0.345, 0.2, 0.09, 0.03, -0.018),
    ]
)
J += both(
    [
        (0.03, 0.17, 0.19, 0.04, 0),
        (0.17, 0.04, 0.09, 0.035, -0.005),
        (0.178, 0.02, 0.06, 0.03, -0.005),
    ]
)
for sd in (1, -1):
    J += wing(
        [
            (0.03, 0.24, 0.2, 0.04, 0),
            (0.17, 0.09, 0.1, 0.035, 0),
            (0.185, 0.06, 0.06, 0.03, 0),
        ],
        vertical=True,
        lift=sd * 0.05,
    )
write("jet", J)
# propeller plane / glider
P = body(
    curve(
        xs(1, 0, 60),
        [
            (0, 0.008, 0.012, 0.03),
            (0.2, 0.018, 0.025, 0.02),
            (0.45, 0.04, 0.05, 0.005),
            (0.65, 0.055, 0.068, 0),
            (0.85, 0.052, 0.056, -0.005),
            (0.96, 0.04, 0.042, -0.005),
            (1, 0.012, 0.012, -0.005),
        ],
    )
)
P += body(
    [
        (x, 0.042 * w, 0.045 * w, 0.055)
        for x, w in [
            (0.74, 0.02),
            (0.7, 0.6),
            (0.64, 1),
            (0.55, 0.95),
            (0.45, 0.55),
            (0.38, 0.05),
        ]
    ],
    24,
)
P += both(
    [
        (0.0, 0.76, 0.2, 0.13, -0.02),
        (0.35, 0.75, 0.17, 0.12, 0.0),
        (0.6, 0.72, 0.12, 0.11, 0.02),
        (0.64, 0.69, 0.07, 0.1, 0.022),
    ]
)
P += both(
    [
        (0.0, 0.13, 0.13, 0.1, 0.03),
        (0.2, 0.1, 0.09, 0.09, 0.03),
        (0.215, 0.08, 0.05, 0.08, 0.03),
    ]
)
P += wing(
    [
        (0.02, 0.16, 0.17, 0.09, 0.0),
        (0.17, 0.07, 0.1, 0.08, 0.0),
        (0.19, 0.05, 0.05, 0.07, 0.0),
    ],
    vertical=True,
)
for k in range(3):
    q = 2 * np.pi * k / 3
    b = np.array(
        wing(
            [
                (0.01, 1.0, 0.02, 0.2, 0),
                (0.08, 1.005, 0.03, 0.12, 0),
                (0.145, 1.0, 0.014, 0.12, 0),
            ]
        )
    )
    c, s = np.cos(q), np.sin(q)
    P += [[[v[0], c * v[1] - s * v[2], s * v[1] + c * v[2]] for v in t] for t in b]
P += body(
    [
        (1.03, 0.001, 0.001, 0),
        (1.02, 0.013, 0.013, 0),
        (1.0, 0.02, 0.02, 0),
        (0.985, 0.02, 0.02, 0),
    ],
    20,
)
write("propeller-plane", P)


# paper plane
def sheet(a, b, c, t=0.004):
    a, b, c = map(np.array, (a, b, c))
    n = np.cross(b - a, c - a)
    n = n / np.linalg.norm(n) * t / 2
    return loft([np.array([a, b, c]) - n, np.array([a, b, c]) + n])


Q = []
for s in (1, -1):
    Q += sheet((1, 0, 0), (0, s * 0.02, 0), (0, s * 0.32, 0.05))
    Q += sheet((1, 0, 0), (0, s * 0.32, 0.05), (0.03, s * 0.31, 0.075))
    Q += sheet((1, 0, 0), (0, 0, -0.13), (0, s * 0.02, 0))
write("paper-plane", Q)
# dart
D = body(
    [
        (1, 0.0006, 0.0006, 0),
        (0.98, 0.003, 0.003, 0),
        (0.78, 0.004, 0.004, 0),
        (0.77, 0.012, 0.012, 0),
        (0.75, 0.02, 0.02, 0),
        (0.7, 0.022, 0.022, 0),
    ]
    + [
        (0.69 - 0.01 * i, 0.022 - 0.004 * (i % 2), 0.022 - 0.004 * (i % 2), 0)
        for i in range(18)
    ]
    + [
        (0.5, 0.022, 0.022, 0),
        (0.46, 0.014, 0.014, 0),
        (0.44, 0.009, 0.009, 0),
        (0.1, 0.008, 0.008, 0),
        (0.0, 0.006, 0.006, 0),
    ],
    32,
)
for k in range(4):
    q = 2 * np.pi * k / 4 + np.pi / 4
    c, s = np.cos(q), np.sin(q)
    R = []
    for sp, x, ch in [
        (0.004, 0.3, 0.3),
        (0.05, 0.24, 0.25),
        (0.1, 0.17, 0.19),
        (0.115, 0.11, 0.1),
    ]:
        R.append(
            np.array(
                [
                    [x, 0.0, sp],
                    [x - ch * 0.5, 0.0025, sp],
                    [x - ch, 0, sp],
                    [x - ch * 0.5, -0.0025, sp],
                ]
            )
        )
    D += [
        [[v[0], c * v[1] - s * v[2], s * v[1] + c * v[2]] for v in t] for t in loft(R)
    ]
write("dart", D)
# submarine
S = body(
    [
        (x, 0.075 * w, 0.075 * w, 0)
        for x, w in [
            (1, 0.02),
            (0.985, 0.35),
            (0.95, 0.65),
            (0.9, 0.85),
            (0.82, 0.98),
            (0.7, 1),
            (0.4, 1),
            (0.25, 0.85),
            (0.12, 0.5),
            (0.03, 0.2),
            (0, 0.12),
        ]
    ],
    40,
)
S += loft(
    [
        np.c_[
            0.72 + foil(0.2, 0.22)[:, 0] * k - (1 - k) * 0.02,
            foil(0.2, 0.22)[:, 1] * k,
            np.full(26, z),
        ]
        for z, k in [(0.05, 1), (0.14, 0.95), (0.15, 0.85)]
    ]
)
S += both([(0.0, 0.68, 0.07, 0.12, 0.115), (0.13, 0.66, 0.05, 0.1, 0.115)])
S += both([(0.0, 0.14, 0.09, 0.12, 0), (0.13, 0.1, 0.06, 0.1, 0)])
S += wing(
    [(-0.13, 0.1, 0.06, 0.1, 0), (0, 0.14, 0.09, 0.12, 0), (0.13, 0.1, 0.06, 0.1, 0)],
    vertical=True,
)
for k in range(5):
    q = 2 * np.pi * k / 5
    b = np.array(
        wing(
            [
                (0.01, 0.0, 0.03, 0.15, 0),
                (0.05, 0.0, 0.04, 0.1, 0),
                (0.075, -0.012, 0.015, 0.1, 0),
            ]
        )
    )
    c, s = np.cos(q), np.sin(q)
    S += [[[v[0], c * v[1] - s * v[2], s * v[1] + c * v[2]] for v in t] for t in b]
write("submarine", S)

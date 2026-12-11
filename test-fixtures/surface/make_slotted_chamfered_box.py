"""A made-up fluid box 10 x 10 x 10 with a blind slot 0.6 x 6 x 2 on its
top (KoflCraft's slotted box) and one top edge chamfered 0.4 x 0.4 along y
(KoflCraft's chamfered bar section), as ASCII STL. Every face is planar
with a known outward normal; triangles are wound to it."""
import sys

def emit(tris, out):
    out.write("solid slotted_chamfered\n")
    for t in tris:
        out.write("facet normal 0 0 0\nouter loop\n")
        for v in t:
            out.write("vertex %r %r %r\n" % tuple(float(c) for c in v))
        out.write("endloop\nendfacet\n")
    out.write("endsolid slotted_chamfered\n")

def sub(a, b): return [a[i] - b[i] for i in range(3)]
def cross(a, b): return [a[1]*b[2]-a[2]*b[1], a[2]*b[0]-a[0]*b[2], a[0]*b[1]-a[1]*b[0]]
def dot(a, b): return sum(a[i]*b[i] for i in range(3))

tris = []
def add(t, n):
    if dot(cross(sub(t[1], t[0]), sub(t[2], t[0])), n) < 0:
        t = [t[0], t[2], t[1]]
    tris.append(t)

def grid(at, us, vs, n, skip=lambda um, vm: False):
    for i in range(len(us) - 1):
        for j in range(len(vs) - 1):
            u0, u1, v0, v1 = us[i], us[i+1], vs[j], vs[j+1]
            if skip(0.5*(u0+u1), 0.5*(v0+v1)):
                continue
            add([at(u0, v0), at(u1, v0), at(u1, v1)], n)
            add([at(u0, v0), at(u1, v1), at(u0, v1)], n)

c = 9.6  # the chamfer runs from (9.6, y, 10) to (10, y, 9.6)
xs = [0, 2, 4, 4.6, 6, 8, c, 10]
ys = [0, 2, 4, 6, 8, 10]
zs = [0, 2, 4, 6, 8, c, 10]
xt = [0, 2, 4, 4.6, 6, 8, c]   # top, up to the chamfer
zt = [0, 2, 4, 6, 8, c]        # side x = 10, up to the chamfer
corner = lambda um, vm: um > c and vm > c
grid(lambda u, v: [u, v, 0], xs, ys, [0, 0, -1])
grid(lambda u, v: [u, v, 10], xt, ys, [0, 0, 1],
     lambda um, vm: 4.0 < um < 4.6 and 2.0 < vm < 8.0)
grid(lambda u, v: [10, u, v], ys, zt, [1, 0, 0])
grid(lambda u, v: [0, u, v], ys, zs, [-1, 0, 0])
for y, n in ((0, [0, -1, 0]), (10, [0, 1, 0])):
    grid(lambda u, v, y=y: [u, y, v], xs, zs, n, corner)
    add([[c, y, c], [10, y, c], [c, y, 10]], n)
# the chamfer strip
r = 2 ** -0.5
grid(lambda u, v: [c + 0.4 * u, v, 10 - 0.4 * u], [0, 1], ys, [r, 0, r])
# the blind slot, 0.6 wide, 2 deep
sx, sy, sz = [4.0, 4.6], [2, 4, 6, 8], [10, 11, 12]
grid(lambda u, v: [u, v, 12], sx, sy, [0, 0, 1])
grid(lambda u, v: [4.0, u, v], sy, sz, [-1, 0, 0])
grid(lambda u, v: [4.6, u, v], sy, sz, [1, 0, 0])
grid(lambda u, v: [u, 2, v], sx, sz, [0, -1, 0])
grid(lambda u, v: [u, 8, v], sx, sz, [0, 1, 0])
emit(tris, open(sys.argv[1], "w") if len(sys.argv) > 1 else sys.stdout)

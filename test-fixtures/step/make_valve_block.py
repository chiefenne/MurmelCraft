"""Make valve_block.step: a block with a cross bore and a pin standing in
it, two bodies in millimetres with a name and a colour each. Gmsh's writer
(OpenCASCADE) leaves names and colours out, so they are written here.

    pip install gmsh==4.15.2; python3 make.py OUT_DIR
"""

import re
import sys

import gmsh

BODIES = [("block", (0.8, 0.25, 0.1)), ("pin", (0.1, 0.35, 0.8))]

path = sys.argv[1] + "/valve_block.step"
gmsh.initialize()
gmsh.option.setNumber("General.Terminal", 0)
occ = gmsh.model.occ
block = occ.addBox(-20, -20, -15, 40, 40, 30)
bore = occ.addCylinder(-21, 0, 0, 42, 0, 0, 8)
occ.cut([(3, block)], [(3, bore)])
occ.addCylinder(0, 0, -7, 0, 0, 14, 3)
occ.synchronize()
gmsh.write(path)
gmsh.finalize()

with open(path) as f:
    text = f.read()
translator = "Open CASCADE STEP translator 7.8 1"
for k, (name, _) in enumerate(BODIES, 1):
    text = text.replace(f"'{translator}.{k}'", f"'{name}'")
text = text.replace(f"'{translator}'", "'valve block'")
# no date, so the file is the same each time
text = re.sub(r"'\d{4}-\d\d-\d\dT[\d:]+'", "'2026-12-23T00:00:00'", text)

solids = re.findall(r"#(\d+) = MANIFOLD_SOLID_BREP", text)
context = re.search(r"#(\d+) = \( GEOMETRIC_REPRESENTATION_CONTEXT", text).group(1)
n = max(int(x) for x in re.findall(r"^#(\d+)", text, re.M)) + 1
lines, styled = [], []
for solid, (name, rgb) in zip(solids, BODIES, strict=True):
    lines += [
        f"#{n} = COLOUR_RGB('{name}',{rgb[0]},{rgb[1]},{rgb[2]});",
        f"#{n + 1} = FILL_AREA_STYLE_COLOUR('',#{n});",
        f"#{n + 2} = FILL_AREA_STYLE('',(#{n + 1}));",
        f"#{n + 3} = SURFACE_STYLE_FILL_AREA(#{n + 2});",
        f"#{n + 4} = SURFACE_SIDE_STYLE('',(#{n + 3}));",
        f"#{n + 5} = SURFACE_STYLE_USAGE(.BOTH.,#{n + 4});",
        f"#{n + 6} = PRESENTATION_STYLE_ASSIGNMENT((#{n + 5}));",
        f"#{n + 7} = STYLED_ITEM('color',(#{n + 6}),#{solid});",
    ]
    styled.append(f"#{n + 7}")
    n += 8
lines.append(
    f"#{n} = MECHANICAL_DESIGN_GEOMETRIC_PRESENTATION_REPRESENTATION('',"
    f"({','.join(styled)}),#{context});"
)
head, tail = text.rsplit("ENDSEC;", 1)
with open(path, "w") as f:
    f.write(head + "\n".join(lines) + "\nENDSEC;" + tail)

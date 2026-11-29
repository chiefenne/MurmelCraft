"""Write vtk-sphere.vtkhdf with VTK's own VTKHDF writer (VTK, BSD), so
MurmelCraft's surface reader is checked against a writer that is not
its own. Run from the repository root (needs `pip install vtk`):

    python3 -I test-fixtures/surface/make_vtk_surface.py

A VTK sphere (8 x 6 resolution: 48 triangles), the cell data `patch`
(0 where the facet centre has z >= 0, else 1) and the field data
`patch_names` = top, bottom and `patch_roles` = wall, (empty). Chunks of
64 values keep the file small (the default chunk is 25,000 values).
"""

import pathlib

import vtk

HERE = pathlib.Path(__file__).resolve().parent

s = vtk.vtkSphereSource()
s.SetThetaResolution(8)
s.SetPhiResolution(6)
s.Update()
pd = s.GetOutput()
centres = vtk.vtkCellCenters()
centres.SetInputData(pd)
centres.Update()
patch = vtk.vtkIntArray()
patch.SetName("patch")
for i in range(pd.GetNumberOfCells()):
    patch.InsertNextValue(0 if centres.GetOutput().GetPoint(i)[2] >= 0 else 1)
pd.GetCellData().AddArray(patch)
for name, values in [("patch_names", ["top", "bottom"]), ("patch_roles", ["wall", ""])]:
    a = vtk.vtkStringArray()
    a.SetName(name)
    for v in values:
        a.InsertNextValue(v)
    pd.GetFieldData().AddArray(a)
w = vtk.vtkHDFWriter()
w.SetChunkSize(64)
w.SetFileName(str(HERE / "vtk-sphere.vtkhdf"))
w.SetInputData(pd)
w.Write()
print("cells", pd.GetNumberOfCells(), "points", pd.GetNumberOfPoints(), "top", sum(1 for i in range(patch.GetNumberOfTuples()) if patch.GetValue(i) == 0), "vtk", vtk.vtkVersion.GetVTKVersion())

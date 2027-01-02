# Gallery: Meshes

Part of the [gallery](../gallery.md). Cells, layers, quality, and what is inside. How: the [guide](../guide.md).

| # | Picture | How |
|---|---|---|
| 33 | [Mesh](#mesh) | keys 1 to 4 |
| 34 | [Prism layers at a corner](#prism-layers) | `view.set_camera`, parallel projection |
| 35 | [Cell types under a clip plane](#cell-types-under-a-clip-plane) | `display.color_by`, `clip.set` |
| 36 | [Where are the worst cells?](#cell-quality) | `display.color_by` `quality` |
| 37 | [Grey outside, red inside](#inside-colour) | `display.sides`, `clip.set` |
| 38 | [Blocks pulled apart](#exploded-blocks) | `display.explode` |

<a id="mesh"></a>
## 33. Mesh

The Manifold shaded with edges in one solid colour (green by default): the inlet pipe, its bend and the box. Keys 1 to 4 switch between shaded with edges, shaded, wireframe and feature edges.

<p align="center"><a href="../../assets/readme/tour/01-mesh.png"><img src="../../assets/readme/tour/01-mesh.png" width="880" alt="The MurmelCraft window with KoflCraft's Manifold mesh shaded green with its edges: the inlet pipe with its bend runs into the box; the model tree on the left, the Properties panel on the right, the view cube top right"></a></p>

<a id="prism-layers"></a>
## 34. Prism layers at a corner

KoflCraft's mesh of the quick start's junction, on its symmetry plane:
layers of thin cells follow the wall round the corner, polyhedra fill the
core.

<p align="center"><a href="../../assets/readme/gallery/prism-layers.jpg"><img src="../../assets/readme/gallery/prism-layers.jpg" width="880" alt="A green section through a mesh: irregular many-sided cells, and along the wall thin rows of cells that bend round the corner where the branch meets the pipe"></a></p>

<a id="cell-types-under-a-clip-plane"></a>
## 35. Cell types under a clip plane

The mesh coloured by cell type under a flat clip plane, with its drag handles: the slide arrow and the two tilt arcs. Prism layers along the walls, polyhedra in the core.

<p align="center"><a href="../../assets/readme/tour/02-cell-types-clip.png"><img src="../../assets/readme/tour/02-cell-types-clip.png" width="880" alt="The Manifold coloured by cell type and cut by a flat clip plane through the pipe and the box: prism layers along the walls and polyhedra in the core, the clip plane's slide arrow and tilt arcs in front"></a></p>

<a id="cell-quality"></a>
## 36. Where are the worst cells?

The same mesh coloured by non-orthogonality: pale cells are good, dark red
ones are the few a solver has to work on. Skewness, aspect ratio and others
work the same way, with a histogram and a threshold.

<p align="center"><a href="../../assets/readme/gallery/cell-quality.jpg"><img src="../../assets/readme/gallery/cell-quality.jpg" width="880" alt="The section of a pipe junction mesh in pale to dark orange, each cell by its non-orthogonality up to 80 degrees; a few dark red cells lie scattered in the core"></a></p>

<a id="inside-colour"></a>
## 37. Grey outside, red inside

A [flanged elbow](../../test-fixtures/step/flanged_elbow.step) from a STEP
file, cut open: faces seen from behind are red, so you see at once what is
metal and what is the bore. Each geometry may have its own two colours.
On `main` since 1.1.0, so it comes with the next release.

<p align="center"><a href="../../assets/readme/gallery/inside-colour.jpg"><img src="../../assets/readme/gallery/inside-colour.jpg" width="880" alt="A grey pipe elbow with two flanges, cut through lengthwise; the inside of the metal shows brick red round the grey bore"></a></p>

<a id="exploded-blocks"></a>
## 38. Blocks pulled apart

KoflCraft's block mesh of a tetrahedron, its blocks moved away from each
other so each can be seen; from the [example chats](../chats.md).

<p align="center"><a href="../../assets/readme/chats/tetrahedron-exploded.jpg"><img src="../../assets/readme/chats/tetrahedron-exploded.jpg" width="880" alt="A tetrahedron made of four hexahedral blocks pulled apart, each in its own colour with its mesh lines"></a></p>

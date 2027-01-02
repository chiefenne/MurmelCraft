# Gallery: From CAD to mesh

Part of the [gallery](../gallery.md). What comes before the mesh: flow spaces, repairs, patches, blocks and porous structures. How: [prepare for meshing](../prepare-for-meshing.md), [patches](../patches.md), [blocks](../blocking-tutorial.md), [recipes](../recipes/everyday.md).

| # | Picture | How |
|---|---|---|
| 39 | [The openings of a CAD part](#flow-openings) | `flow.find`, `flow.mark` |
| 40 | [The flow space behind them](#flow-space) | `flow.use`, `flow.save` |
| 41 | [A broken surface](#heal-broken) | `heal.check`, `solid.set` |
| 42 | [The same surface repaired](#heal-repaired) | `heal.repair` |
| 43 | [Patch picking](#patch-picking) | Shift + B |
| 44 | [Blocking editor](#blocking-editor) | Prepare ▸ New blocking… |
| 45 | [A graded gyroid](#gyroid) | `porous.new`, `porous.grade` |
| 46 | [A gyroid joined into a housing](#gyroid-in-can) | `porous.house` |
| 47 | [A honeycomb](#honeycomb) | `porous.set` `shape` `hexagon` |

<a id="flow-openings"></a>
## 39. The openings of a CAD part

Parts are drawn as metal, a solver needs the space inside. MurmelCraft
finds the openings of the shell-and-tube heat exchanger of [test-fixtures](../../test-fixtures/step/SHELL_TUBE_HX.step), a STEP file drawn in Fusion, and names them; a click marks one it missed.

<p align="center"><a href="../../assets/readme/gallery/flow-openings.jpg"><img src="../../assets/readme/gallery/flow-openings.jpg" width="880" alt="The MurmelCraft window with a grey heat exchanger whose pipe ends are marked orange and blue and labelled inlet and outlet; the Flow space step on the right lists them"></a></p>

<a id="flow-space"></a>
## 40. The flow space behind them

The same part one click later: the space the water fills, with a patch for
each opening, ready for KoflCraft.

<p align="center"><a href="../../assets/readme/gallery/flow-space.jpg"><img src="../../assets/readme/gallery/flow-space.jpg" width="880" alt="The space inside the heat exchanger's shell as a violet body with three coloured ends, inlet and two outlets"></a></p>

<a id="heal-broken"></a>
## 41. A broken surface

A plane through a damaged STL (FoehnCraft's lumpy test ball, with a
hole and triangles turned round): blue is solid, orange is where nobody can
say. The list on the right names each fault and goes to it.

<p align="center"><a href="../../assets/readme/gallery/heal-broken.jpg"><img src="../../assets/readme/gallery/heal-broken.jpg" width="880" alt="The Heal step of Prepare for meshing: a section through a rounded body, mostly blue, with orange patches where a hole and turned triangles make the inside doubtful; the panel lists the faults in red"></a></p>

<a id="heal-repaired"></a>
## 42. The same surface repaired

After *Repair all as proposed* nothing on the plane is in doubt. MurmelCraft
uses KoflCraft's own code for both, so what passes here meshes there.

<p align="center"><a href="../../assets/readme/gallery/heal-repaired.jpg"><img src="../../assets/readme/gallery/heal-repaired.jpg" width="880" alt="The same section after the repair: the whole body is blue, no orange is left, and the panel says that nothing on this plane is in doubt"></a></p>

<a id="patch-picking"></a>
## 43. Patch picking

Naming the boundary patches of an STL before KoflCraft meshes it (Boundaries ▸ Define patches, Shift + B): the Smooth tool takes the whole inlet pipe wall in one click; see [patches.md](../patches.md).

<p align="center"><a href="../../assets/readme/patch-picking.png"><img src="../../assets/readme/patch-picking.png" width="880" alt="The MurmelCraft window naming the patches of KoflCraft's Manifold STL: the inlet cap is blue and the outlet named; the Smooth tool has taken the whole inlet pipe wall with its bend in one click, shown in pink and stopping at the inlet cap and at the box; the name popup reads pipe_wall with the role Wall; the patch panel on the right lists the pick tools Flat, Smooth, Normal, Box and Brush, the edge angle of 30 degrees and the patches"></a></p>

<a id="blocking-editor"></a>
## 44. Blocking editor

Blocks for KoflCraft's block mesher, built by hand on an STL: sweep a
section of the duct, extrude faces, connect, split, set the cells. Here the
tee of the [blocking guide](../blocking-tutorial.md), six blocks, checked and
saved; `kofl mesh` makes the grid. On `main` (from the release after 1.1.0
on) the editor also opens the blocks of a 2D part in a flat view.

<p align="center"><a href="../images/blocking-tutorial/10-the-tee-built-by-hand.png"><img src="../images/blocking-tutorial/10-the-tee-built-by-hand.png" width="880" alt="The MurmelCraft window with a see-through tee and six blocks drawn on it in violet, one edge picked in pink; the Blocking panel on the right lists the tools, the picked edge with its 9 cells, and the check: passed, 2816 cells"></a></p>

<a id="gyroid"></a>
## 45. A graded gyroid

A porous structure drawn live from its formula, in copper: walls grow
thicker along x and cells smaller along z. KoflCraft makes the exact surface
and the mesh from the same file.

<p align="center"><a href="../../assets/readme/gallery/gyroid.jpg"><img src="../../assets/readme/gallery/gyroid.jpg" width="880" alt="A block of copper lattice of smooth winding walls, airy and thin at one end, dense and thick at the other"></a></p>

<a id="gyroid-in-can"></a>
## 46. A gyroid joined into a housing

The structure fills the bore of a can and grows into its wall as one solid,
cut open here.

<p align="center"><a href="../../assets/readme/gallery/gyroid-in-can.jpg"><img src="../../assets/readme/gallery/gyroid-in-can.jpg" width="880" alt="A metal can cut in half lengthwise, filled with winding walls that run smoothly into its shell, all in shining aluminium"></a></p>

<a id="honeycomb"></a>
## 47. A honeycomb

Channels with six, four or three sides, by pitch or cells per square inch,
as in a catalyst carrier.

<p align="center"><a href="../../assets/readme/gallery/honeycomb.jpg"><img src="../../assets/readme/gallery/honeycomb.jpg" width="880" alt="A pale ceramic block of six-sided channels side by side, seen from above at an angle"></a></p>

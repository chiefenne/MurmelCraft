# Quick start: hot water mixes into cold water

In about half an hour you take a pipe junction from its STL file to a
picture of the flow. Hot water (60 °C) enters a pipe of cold water (20 °C)
through a side branch. You see where the hot jet goes, how it mixes and how
warm the wall gets.

![Streamlines of the hot water, coloured by temperature: they enter through the branch, bend into the pipe and mix](images/quickstart/chat-mixing.jpg)

Three programs work one after the other. Each has its own page of this quick
start, and MurmelCraft is the first and the last step:

| Step | Program | What happens | Page |
|---|---|---|---|
| 1 | **MurmelCraft** | you name the openings and walls of the STL | [below](#1-name-the-openings) |
| 2 | **KoflCraft** | fills the pipe with cells (25 s) | [KoflCraft quick start](https://github.com/chiefenne/KoflCraft/blob/main/docs/quickstart.md) |
| 3 | **FoehnCraft** | computes flow and temperature (about 1 min) | [FoehnCraft quick start](https://github.com/chiefenne/Foehncraft/blob/main/docs/quickstart.md) |
| 4 | **MurmelCraft** | you look at the result and get to know the window | [below](#3-look-at-the-result) |

[Part A](#part-a-by-hand) does it by hand. [Part B](#part-b-with-an-ai-assistant)
does the same with an AI assistant that works the program for you. If a step
does not work, look at [If something goes wrong](#if-something-goes-wrong).

## Before you start

1. Install the three programs. The easiest way is the installer
    [Kraxn](kraxn.md): tick MurmelCraft, KoflCraft and FoehnCraft. The other
    ways are in the [README](../README.md#install).
2. Make a folder and get the input files. In a terminal (macOS, Linux, or
    Git Bash on Windows):

    ```sh
    mkdir -p ~/t-junction && cd ~/t-junction
    base=https://raw.githubusercontent.com/chiefenne/Foehncraft/main/examples/quickstart
    for f in t_junction.stl patches_ready.json mesh_coarse.json mesh_fine.json t_junction.toml; do
     curl -fLO $base/$f
    done
    ```

    Without a terminal, download them one by one from
    [examples/quickstart](https://github.com/chiefenne/Foehncraft/tree/main/examples/quickstart).

The geometry is one half of the junction, because the other half is its
mirror image. That halves the computing time. The main pipe has a diameter
of 50 mm, the branch 28 mm. The STL is in millimetres.

# Part A: by hand

## 1. Name the openings

The STL is only a skin of 9 008 triangles. The solver has to know where the
water enters, where it leaves, and what is wall. You click each opening and
give it a name.

1. Start MurmelCraft and choose **File ▸ Import ▸ STL surface…**. Pick
    `t_junction.stl`. The panel **Prepare for meshing** opens on the right, at
    its step **Patches**.
2. Click **Define patches**. Move the pointer over the big flat face at the
    front. MurmelCraft outlines the triangle under the pointer and, after a
    moment, the whole flat face that a click will take.

    ![The pointer rests on the flat face of the half pipe and the whole face is outlined](images/quickstart/01-hover-the-plane.png)

3. Click. A small window asks for the name. Type `symmetry` and press Enter.
    The role changes to Symmetry by itself, because the name says so.

    ![The name window with the name symmetry and the role Symmetry](images/quickstart/02-name-the-patch.png)

4. Do the same for the three openings. Use exactly these names, because the
    case file of the solver uses them too:

    | Face | Name | Role |
    |---|---|---|
    | the half circle at the near end of the long pipe | `inlet_cold` | Inlet |
    | the half circle on top of the branch | `inlet_hot` | Inlet |
    | the half circle at the far end of the long pipe | `outlet` | Outlet |

    The far end is hidden at first. Click a corner of the view cube at the top
    right to turn the model until you see it, or drag with the mouse.

5. Click **Auto** next to the heading Patches. Everything that has no name
    yet becomes `walls`.

    ![Five patches in five colours: symmetry, inlet_cold, inlet_hot, outlet and walls](images/quickstart/03-five-patches.png)

6. Compare the list with this one. The numbers are the triangles of each
    patch:

    | symmetry | inlet_cold | inlet_hot | outlet | walls |
    |---|---|---|---|---|
    | 129 | 56 | 41 | 56 | 8 726 |

    A wrong click is no problem: Ctrl + Z (Cmd + Z on a Mac) takes it back,
    and a double-click on a name in the list changes it.

7. Choose **Prepare ▸ Save surface file as…** and save as `t_junction.vtkhdf`
    in the same folder. This file holds the triangles together with your
    names.

More about naming, also for openings that are not flat:
[Boundary patches of a surface model](patches.md).

## 2. Mesh it and compute it

Two commands do the work. The pages of the two programs explain them line by
line; this is the short version:

```sh
cd ~/t-junction
kofl mesh t_junction.vtkhdf mesh_coarse --settings mesh_coarse.json
foehn flow t_junction.toml --out run_coarse
```

- Meshing: [KoflCraft quick start](https://github.com/chiefenne/KoflCraft/blob/main/docs/quickstart.md)
- Computing: [FoehnCraft quick start](https://github.com/chiefenne/Foehncraft/blob/main/docs/quickstart.md)

You can go straight on when `run_coarse/fields.vtkhdf` is there.

## 3. Look at the result

**The temperature on the mirror plane**

1. **File ▸ Open…** and pick `run_coarse/fields.vtkhdf`. The names you gave
    in step 1 are in the list on the left, under Patches.
2. Press `2` for the shaded look without cell edges.
3. The result opens coloured by its velocity (up to version 1.1.0 by patch).
    Open the list **Colour by** in the toolbar, go to the fields and
    choose **temperature**.
4. Click the face **Right** of the view cube. You now look straight at the
    mirror plane, that is, into the middle of the pipe.

    ![The temperature on the mirror plane: the hot jet from the branch bends into the pipe and mixes on the way to the outlet](images/quickstart/04-temperature.png)

    The scale is in kelvin: 293 K is 20 °C and 333 K is 60 °C. The hot jet
    does not reach the opposite wall. The cold water pushes it back up and
    carries it along the middle of the pipe.

**The way of the hot water**

1. Under RESULTS on the left, click the **+** of *Slices and surfaces* and
    choose **Add streamlines ▸ From a patch ▸ inlet_hot**. The pipe turns
    see-through and lines show the way of the water.
2. Right-click the new row *Streamlines 1* for its look: **Shaded tubes**,
    and **Colour by** temperature. Click a corner of the view cube for a view
    in perspective.

    ![Tubes follow the hot water from the branch into the pipe](images/quickstart/05-streamlines.png)

**A number at a point**

1. Hide the streamlines with the eye in front of their row, and click
    **Right** on the view cube again.
2. Press Shift + P and click two pipe diameters behind the branch, in the
    middle of the pipe. The probe shows the temperature there, about 320 K
    (47 °C). It depends a little on where you click.

    ![A probe behind the branch reads 320.5 K](images/quickstart/06-probe.png)

**A check of the mesh at the wall**

1. Choose **y_plus** in the list Colour by. It says how thick the first cell
    at the wall is, measured in the scale of the turbulence there. This mesh
    uses wall functions, which work best with values of about 30 and more. The
    average here is 33. It is lower where the water is slow, in front of the
    branch.

    ![y+ on the pipe wall: mostly between 20 and 45, higher where the jet speeds up the water](images/quickstart/07-y-plus.png)

**Keep it**

1. **File ▸ Export ▸ Export image…** writes a picture.
    **File ▸ Save session as…** keeps the whole view (colours, streamlines,
    probe, camera), so you can go on tomorrow.

## 4. Look closer and get to know the window

You have a first picture. These steps show more of the flow, and on the way
you meet the parts of the window you will use every day. You cannot break
anything: Ctrl + Z takes back every step, also a turn of the camera. On a Mac,
read Cmd for Ctrl and Option for Alt.

![The window with numbers on its parts](images/quickstart/08-the-window.png)

| | Part | What it is for |
|---|---|---|
| 1 | **Menus** | every command, sorted by topic, with its key beside it |
| 2 | **Search** (`S`) | finds every command, field and patch by its name |
| 3 | **Toolbar** | what you need most: fit, view, look, Colour by |
| 4 | **Model tree** (`T`) | everything in the scene. The eye hides a row, a right-click shows what you can do with it, the **+** adds something new |
| 5 | **View cube** | click a face, an edge or a corner to look from there |
| 6 | **Colour bar** | the scale; its title opens the settings of the colours |
| 7 | **Properties** (`P`) | the numbers of the row you selected in the tree |
| 8 | **Status bar** | hints for the mouse, the number of cells, messages in red if something fails |

**Switch between quantities**

1. Click the name of the quantity on top of the colour bar. A menu opens. Its
    first row holds the list of all quantities. Choose **speed**, then
    **pressure**, then **k** (the energy of the turbulence). The menu stays
    open, so you can go through them one by one.

    ![The menu of the colour bar with the list of quantities; speed is shown in bands](images/quickstart/09-quantities.png)

    The water is fastest in the jet, where it bends round the corner into the
    pipe. Right behind the branch it nearly stands still, and the pressure is
    lowest there. The turbulence is strongest between the two.

2. In the same menu, click **Banded** and **Contour lines**. Bands make it
    easier to read a value from a picture. The keys `B` and `L` do the same.
3. Go back to **temperature** and to **Smooth**. Close the menu with Esc.

**Cut through the pipe**

1. Click the house above the view cube, or press `R`, for the home view. Then
    press Shift + Y. A slice cuts the pipe in the middle, three pipe diameters
    behind the branch. Drag the white arrow to move it, and the orange and blue
    ones to tilt it. Then take the moves back with Ctrl + Z.
2. Right-click the row *Slice 1* in the tree and choose **Arrows on this
    slice**. Right-click the new row *Arrows: velocity* and choose **Only the
    part in the slice**. The arrows now show how the water turns, without its
    way along the pipe.
3. Hide the pipe with the eye in front of `fields.vtkhdf`, press Alt + 1 to
    look from the front and zoom in with the mouse wheel. Shift + H hides the
    handles of the slice.

    ![The slice from the front: warm in the middle, arrows go up along the wall and down in the middle](images/quickstart/10-swirl.png)

    The water goes up along the wall and comes down in the middle. The other
    half of the pipe does the same in the mirror, so the jet makes a pair of
    vortices. They stir the hot water into the cold.

4. Show the pipe again with its eye and press `R`. Right-click *Slice 1* and
    choose **Slice: a series of 5 through the mesh**. You see how the hot core
    grows wider and cooler on its way.

    ![Five slices through the see-through pipe, coloured by temperature](images/quickstart/11-slices.png)

**Where is it hotter than …?**

1. Hide the slice and the arrows with their eyes. Press Alt + I. A surface
    appears on which the temperature has one value everywhere, an iso-surface.
    A small mark on the colour bar shows the value.
2. Press `S`, type `iso temperature 320` and press Enter. Inside this surface
    the water is hotter than 320 K (47 °C). Now try 310: that surface reaches
    the outlet.

    ![The surface of 320 K ends less than three pipe diameters behind the branch](images/quickstart/12-hot-core.png)

**Find any command with the search**

You just used it: `S` opens the search, and it is the fastest way to
everything in MurmelCraft.

1. Press `S` and type `vortcity`, with the typing error. **Derive vorticity**
    is still the first hit. Press Enter. MurmelCraft computes the vorticity
    and adds it at the end of the list of quantities of the colour bar.

    ![The search finds Derive vorticity although the word has a typing error](images/quickstart/13-search.png)

2. The search also takes a command with its values in one line:

    | Type | What happens |
    |---|---|
    | `colour field pressure` | colours by pressure |
    | `slice y 0.1` | moves the slice 0.1 m from the middle of the model towards the branch |
    | `iso temperature 310` | sets the iso-surface to 310 K |
    | `undo` | finds the undo and shows its key |

    A grey hit does not fit at the moment. **Tab** opens a small form
    for the values of a hit, **F1** opens its page in the manual, and the arrow
    up brings back what you typed before.

**Good to know**

- **Ctrl + B** saves the view with its camera. It gets a row under *Saved
  views*; `V` goes from one to the next.
- **Ctrl + F** filters the tree. Type `inlet` and only the two inlets are left
  under Patches.
- **Ctrl + /** lists all keys, and **F1** opens the manual.
- The small moon beside the search changes between dark and light. Light is
  often better for a report.
- **Alt + T** makes the pipe see-through or solid.

## 5. The finer mesh

Make a finer mesh, run the same case on it and open that result too:

```sh
kofl mesh t_junction.vtkhdf mesh_fine --settings mesh_fine.json
foehn flow t_junction.toml --set 'mesh.file="mesh_fine/foehncraft.vtkhdf"' --out run_fine
```

Together that takes about 3 minutes. Then open `run_fine/fields.vtkhdf`,
colour it by temperature and press `1` for the cell edges. Compare it with
the coarse result:

![The temperature behind the branch on both meshes with the cells drawn in](images/quickstart/coarse-and-finer.jpg)

The jet is in the same place, but the layer between hot and cold water is
thinner on the finer mesh. The coarse mesh smears it out. The
[FoehnCraft page](https://github.com/chiefenne/Foehncraft/blob/main/docs/quickstart.md#5-the-finer-mesh)
compares the numbers and says how to find out whether a mesh is fine enough.

What else MurmelCraft can show of a result (charts, regions, your own
formulas, movies) is in the [post-processing guide](post-processing.md).

# Part B: with an AI assistant

An AI assistant can do the same steps for you. You write what you want in
plain words, the assistant calls the tools of MurmelCraft, and you check what
it did. It uses the same tools as the buttons of the window.

## 1. Connect it once

You need an assistant that can start programs on your computer. This is the
entry for Claude Code; other assistants are in [agents.md](agents.md).

```sh
claude mcp add --scope user murmelcraft-live -- /full/path/to/murmel mcp --live --root ~/t-junction
claude mcp list
```

`murmel` lies beside `murmelcraft` in the installed folder. The assistant may
read and write only in `~/t-junction`. With `--live` it works in your open
window, so you see every step, and **Stop** in the status bar ends it
(macOS and Linux). On Windows leave out `--live`; the assistant then works
without a window and shows you pictures.

## 2. Name the openings

Start MurmelCraft, start the assistant in `~/t-junction` and write:

> *"Open t_junction.stl. It is half of a T-junction with a mirror plane at
> x = 0. Name the patches: inlet_cold is the pipe end at the smallest y,
> outlet the end at the largest y, inlet_hot the top of the branch, symmetry
> the mirror plane, all the rest walls. Show me a picture and save it as
> t_junction.vtkhdf."*

These calls came from this chat. They are recorded in
[tools/agent/chats/quickstart](../tools/agent/chats/quickstart) (`patches.json`,
with the answers beside it):

| # | Call | What came back |
|---|---|---|
| 1 | `mesh.open` | 9 008 triangles, from (−25, −150, −25) to (0, 450, 130) mm |
| 2 | `patch.select_plane` at (−10, −150, 0) | `inlet_cold`, 56 triangles, 981 mm² |
| 3 | `patch.select_plane` at (−6, 0, 130) | `inlet_hot`, 41 triangles, 308 mm² |
| 4 | `patch.select_plane` at (−10, 450, 0) | `outlet`, 56 triangles, 981 mm² |
| 5 | `patch.select_plane` at (0, 100, 0) | `symmetry`, 129 triangles |
| 6 | `patch.rest` | `walls`, 8 726 triangles |
| 7 | `patch.list` | every triangle is in exactly one patch |
| 8 to 10 | `display.color_by`, `view.standard`, `export.image` | the picture below |
| 11 | `patch.save` | `t_junction.vtkhdf` |

![The five patches in the picture of the assistant](images/quickstart/chat-patches.jpg)

**Check it yourself.** Two half circles must have the same area (the pipe has
the same diameter at both ends), and the picture must show the names where
you expect them.

## 3. Look at the result

After meshing and computing (the assistant can do that too, see the AI part
of the [KoflCraft](https://github.com/chiefenne/KoflCraft/blob/main/docs/quickstart.md)
and [FoehnCraft](https://github.com/chiefenne/Foehncraft/blob/main/docs/quickstart.md)
pages), write:

> *"Open run_coarse/fields.vtkhdf. Show me the way of the hot water, coloured
> by temperature. Is the water well mixed at the outlet?"*

The calls (`mixing.json` in the same folder):

| # | Call | What came back |
|---|---|---|
| 1, 2 | `mesh.open`, `field.list` | 26 434 cells; temperature from 293.1 to 333.2 K |
| 3, 4 | `display.render_mode`, `display.color_by` | shaded, coloured by temperature |
| 5 | `stream.set` from `inlet_hot`, 40 seeds, tubes | the streamlines |
| 6, 7 | `view.standard`, `export.image` | the picture at the top of this page |
| 8 | `stream.clear` | |
| 9 | `probe.at` 3 mm below the top wall at the outlet | 305.4 K |
| 10 | `probe.at` 3 mm above the bottom wall at the outlet | 303.0 K |

A good answer from these numbers: *"Not yet. Completely mixed water would
have 306.5 K everywhere. At the outlet the water near the top is at 305.4 K
and near the bottom at 303.0 K, so the middle must be warmer than the
average. The picture shows it: the green core is the rest of the hot jet."*

**Check it yourself.** Ask the assistant for the points where it read a
number, and place a probe there in the window.

# If something goes wrong

| What you see | What to do |
|---|---|
| `command not found: kofl`, `foehn` or `murmel` | The program is installed but the terminal does not know its folder. Open a new terminal first. If that does not help, use the full path of the program, for example `/Applications/MurmelCraft.app/Contents/MacOS/murmel`. See [install.md](install.md). |
| The window does not open, or closes at once | MurmelCraft needs a graphics driver: Metal on macOS, Vulkan on Linux, DirectX 12 on Windows. On Linux, `vulkaninfo --summary` must list your graphics card; without one, install `mesa-vulkan-drivers`, which draws on the CPU. Over a remote desktop the driver is often missing. |
| macOS or Windows warns about an unknown program | [install.md](install.md#a-downloaded-release) shows the button that allows it. |
| `curl: (22) … 404` | The address has a typing error. Open the [folder](https://github.com/chiefenne/Foehncraft/tree/main/examples/quickstart) in a browser and download the files there. |
| The STL opens but no panel is on the right | **Prepare ▸ Define patches** opens it. |
| A click takes only a part of a face, or nothing | The tool **Flat** must be on. The pointer must be on the face itself, not on its edge. |
| `t_junction.vtkhdf` is not in the folder | The file dialog starts in the folder used last. Save again and look at the folder in the dialog. |
| The mesher stops with `PATCH001` … has no role | A patch still has the role Unspecified. Choose the role in the list, or click **Auto**, and save again. |
| The solver stops with `BC001` or `BC002` | A name differs from the table in step 1. Double-click it in the list, correct it, save, and mesh again. |
| The result opens without colours | Up to version 1.1.0 a result opens in the colours of its patches. Choose a field in Colour by; the list has to be scrolled. |
| The window is slow | The coarse result has about 27 000 cells and is no problem for a normal computer. If the status bar shows `llvmpipe`, the CPU draws: install the driver of the graphics card. |
| The assistant does not list the tools | The path of `murmel` in the entry is wrong, or the folder after `--root` does not exist. [agents.md](agents.md) has a list of causes. |

Is it something else? Open an
[issue](https://github.com/chiefenne/MurmelCraft/issues) with the message, the
step and your system.

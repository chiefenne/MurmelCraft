# Quick start: look closer at a result

**Do the [FoehnCraft quick start](https://github.com/chiefenne/Foehncraft/blob/main/docs/quickstart.md) first.**
It takes a pipe junction from its STL to a picture of the flow, with all three
programs: you name the openings in MurmelCraft, make the mesh, compute the flow
and look at the temperature. It also tells you what to install and which files
to download.

Here you go on with that result. You get to know the window, and you see why
the hot and the cold water mix. That takes about 20 minutes. You cannot break
anything: Ctrl + Z takes back every step, also a turn of the camera.

![The slice from the front: warm in the middle, arrows go up along the wall and down in the middle](images/quickstart/swirl.jpg)

<a id="1-name-the-openings"></a><a id="3-look-at-the-result"></a><a id="5-the-finer-mesh"></a>

| Step | What you learn |
|---|---|
| [1](#1-the-parts-of-the-window) | the parts of the window |
| [2](#2-switch-between-quantities) | speed, pressure, turbulence: one click each |
| [3](#3-cut-through-the-pipe) | slices, and arrows on them |
| [4](#4-where-is-it-hotter-than-) | a surface of one temperature |
| [5](#5-find-any-command-with-the-search) | the search, the fastest way to everything |

The open text is all you need. The lines with a small triangle open more
background and other ways. An AI assistant can do the steps too:
[With an AI assistant](#with-an-ai-assistant).

**Versions.** Text and pictures are from MurmelCraft 1.1.0, with the result of
the FoehnCraft quick start. With these you get the same pictures. A newer
version can look a little different. On a Mac, read Cmd for Ctrl and Option
for Alt.

**View files.** Below each picture you find the name of a view file, if there
is one. Choose **File ▸ Open…** and pick it in the folder `t-junction/views`:
your result opens with the same camera and colours as in the picture. Use it to
compare, or if you get lost.

<details markdown="1">
<summary><b>I do not have the result</b></summary>

You can download it:
[t-junction-1.zip](https://github.com/chiefenne/Foehncraft/releases/download/v2.5.0/t-junction-1.zip)
holds the input and view files, and
[t-junction-1-finished.zip](https://github.com/chiefenne/Foehncraft/releases/download/v2.5.0/t-junction-1-finished.zip)
the finished meshes and results. Unpack both in the same place. They fill one
folder, `t-junction`.

</details>

## 1. The parts of the window

Choose **File ▸ Open…** and pick `views/streamlines.murmel`. This is the
picture with the way of the hot water from the FoehnCraft quick start.

![The window with numbers on its parts](images/quickstart/the-window.jpg)

*View file: `views/streamlines.murmel`*

| | Part | What it is for |
|---|---|---|
| 1 | **Menus** | every command, sorted by topic, with its key beside it |
| 2 | **Search** (`S`) | finds every command, field and patch by its name |
| 3 | **Toolbar** | what you need most: fit, view, look, Colour by |
| 4 | **Model tree** (`T`) | everything in the scene. The eye hides a row, a right-click shows what you can do with it, the **+** adds something new |
| 5 | **View cube** | click a face, an edge or a corner to look from there |
| 6 | **Colour bar** | the scale; its title opens the settings of the colours |
| 7 | **Properties** (`P`) | the button opens a panel with the numbers of the row you selected in the tree |
| 8 | **Status bar** | hints for the mouse, the number of cells, messages in red if something fails |

**Try the mouse.** Drag to turn the model, drag with the middle button to move
it, and turn the wheel to zoom. Press `R` to come back to the home view.

<details markdown="1">
<summary><b>I use a trackpad, a Mac mouse or a SpaceMouse</b></summary>

There are ready-made mouse settings for other programs and devices, and every
key and button can be changed: **Ctrl + /** lists the keys, and the
[list of keys](keys.md) has them all.

</details>

## 2. Switch between quantities

1. Open `run_coarse/fields.vtkhdf` and press `2` for the look without cell
    edges. Choose any quantity in the list **Colour by**, for example
    **speed**.
2. Click the name of the quantity on top of the colour bar. A menu opens. Its
    first row holds the list of all quantities. Choose **speed**, then
    **pressure**, then **k** (the energy of the turbulence). The menu stays
    open, so you can go through them one by one.
3. Choose **speed** again and click **Banded**. Bands make it easier to read a
    value from a picture. **Contour lines** draws a line between them.

    ![The menu of the colour bar with the list of quantities; speed is shown in bands](images/quickstart/quantities.jpg)

    *View file: `views/speed.murmel` (without the open menu)*

4. Go back to **temperature** and to **Smooth**. Close the menu with Esc.

**What you should see.** The water is fastest, about 1.5 m/s, where the jet
bends round the corner into the pipe. That is twice the mean speed in the pipe
behind the branch. Just behind this corner it nearly stands still, and the
pressure is lowest. The turbulence is strongest between the fast and the slow
water.

<details markdown="1">
<summary><b>What do the names in the list mean?</b></summary>

| Name | What it is |
|---|---|
| `velocity`, `velocity_x`, `_y`, `_z` | the velocity and its three parts, in m/s |
| `speed` | how fast, whatever the direction |
| `pressure` | the pressure in Pa |
| `temperature` | in K |
| `k`, `omega`, `nu_t` | the energy of the turbulence, how fast its eddies turn over, and how much they stir |
| `wall_shear_stress` | the friction of the water on the wall, in Pa |
| `y_plus` | how thick the first cell at the wall is, [explained here](https://github.com/chiefenne/Foehncraft/blob/main/docs/quickstart.md#a-check-of-the-mesh-at-the-wall) |

</details>

<details markdown="1">
<summary><b>Keys for the colours</b></summary>

`B` switches the bands on and off, `L` the contour lines. Everything else about
colours, such as a fixed range for several pictures, is in the
[post-processing guide](post-processing.md).

</details>

## 3. Cut through the pipe

**One slice, with arrows**

1. Click the house above the view cube, or press `R`, for the home view. Then
    press Shift + Y. A slice cuts the pipe in the middle, three pipe diameters
    behind the branch.
2. Drag the white arrow to move the slice, and the orange and blue ones to
    tilt it. Then take the moves back with Ctrl + Z.
3. Right-click the row *Slice 1* in the tree and choose **Arrows on this
    slice**. Right-click the new row *Arrows: velocity* and choose **Only the
    part in the slice**. The arrows now show how the water turns, without its
    way along the pipe.
4. Hide the pipe with the eye in front of `fields.vtkhdf`, press Alt + 1 to
    look from the front and zoom in with the mouse wheel. Shift + H hides the
    handles of the slice.

*View file: `views/swirl.murmel`, the [picture at the top](#quick-start-look-closer-at-a-result)*

**What you should see.** The water goes up along the wall and comes down in the
middle. The other half of the pipe does the same in the mirror, so the jet
makes a pair of vortices. They stir the hot water into the cold.

<details markdown="1">
<summary><b>Where do the vortices come from?</b></summary>

The jet comes in from above and is bent by the main flow. The main flow has to
go around it, like wind around a chimney. It pushes the sides of the jet
back and up, while the middle of the jet still moves down. So both sides start
to turn. This pair of vortices appears in every jet that enters a cross
flow.

</details>

**Several slices at once**

1. Show the pipe again with its eye and press `R`. Hide the arrows with their
    eye.
2. Right-click *Slice 1* and choose **Slice: a series of 5 through the mesh**.

![Five slices through the see-through pipe, coloured by temperature](images/quickstart/slices.jpg)

*View file: `views/slices.murmel`*

**What you should see.** The first slice lies in front of the branch, where all
the water is cold. On the other four the hot core grows wider and cooler. In
the last one, near the outlet, the water is between about 303 and 308 K.

## 4. Where is it hotter than …?

1. Hide the slices with their eye. Press Alt + I. A surface appears on which
    the temperature has one value everywhere, an **iso-surface**. A small mark
    on the colour bar shows the value.
2. Press `S`, type `iso temperature 320` and press Enter.

![The surface of 320 K ends less than two pipe diameters behind the branch](images/quickstart/hot-core.jpg)

*View file: `views/hot-core.murmel`*

**What you should see.** Inside this surface the water is hotter than 320 K
(47 °C). It ends about one and a half pipe diameters behind the branch. Now try
310: that surface is about four times as long, but it ends before the outlet
too. Nowhere at the outlet is the water hotter than 310 K.

<details markdown="1">
<summary><b>What is this good for?</b></summary>

It answers questions about a limit. For example: a sensor or a plastic pipe
must not get hotter than 47 °C. The surface shows how far from the branch it
must be, and a picture of it is easy to understand for someone who has never
seen a flow computation.

Keep in mind that this is the coarse mesh. On the
[finer one](https://github.com/chiefenne/Foehncraft/blob/main/docs/quickstart.md#8-the-finer-mesh) the hot core reaches further.

</details>

## 5. Find any command with the search

You just used it: `S` opens the search, and it is the fastest way to
everything in MurmelCraft.

1. Press `S` and type `vortcity`, with the typing error. **Derive vorticity**
    is still the first hit.

    ![The search finds Derive vorticity although the word has a typing error](images/quickstart/search.jpg)

2. Press Enter. MurmelCraft computes the vorticity, that is, how fast the water
    turns at each place. It adds it at the end of the list of quantities.
3. The search also takes a command with its values in one line. Try these:

    | Type | What happens |
    |---|---|
    | `colour field pressure` | colours by pressure |
    | `slice y 0.1` | moves the slice 0.1 m from the middle of the model towards the branch |
    | `iso temperature 310` | sets the iso-surface to 310 K |
    | `undo` | finds the undo and shows its key |

<details markdown="1">
<summary><b>More about the search</b></summary>

A grey hit does not fit at the moment. **Tab** opens a small form for the
values of a hit, **F1** opens its page in the manual, and the arrow up brings
back what you typed before.

</details>

## Good to know

- **File ▸ Save session as…** keeps the whole view, so you can go on tomorrow.
  The view files are such sessions.
- **Ctrl + B** saves the view with its camera. It gets a row under *Saved
  views*; `V` goes from one to the next.
- **Ctrl + F** filters the tree. Type `inlet` and only the two inlets are left
  under Patches.
- **Ctrl + /** lists all keys, and **F1** opens the manual.
- The small moon beside the search changes between dark and light. Light is
  often better for a report.
- **Alt + T** makes the pipe see-through or solid.

## Where to go next

- [Post-processing guide](post-processing.md): charts, regions, your own
  formulas, movies
- [Boundary patches of a surface model](patches.md): name openings that are not
  flat
- [The MurmelCraft guide](guide.md): what the program can do with which file
- [KoflCraft quick start](https://github.com/chiefenne/KoflCraft/blob/main/docs/quickstart.md): understand and change the mesh

<a id="part-b-with-an-ai-assistant"></a>

## With an AI assistant

The [FoehnCraft quick start](https://github.com/chiefenne/Foehncraft/blob/main/docs/quickstart.md#part-b-with-an-ai-assistant)
shows how to connect an assistant to all three programs, and a whole chat from
the STL to the picture. With `--live` the assistant works in your open window,
so you see every step, and **Stop** in the status bar ends it (macOS and
Linux). It uses the same tools as the buttons of the window.

Open `run_coarse/fields.vtkhdf` and try these:

> *"Cut the pipe 150 mm behind the branch and show me with arrows how the water
> turns there. Look at it from the front."*

You should get the [picture at the top](#quick-start-look-closer-at-a-result).

> *"How far behind the branch is the water still hotter than 320 K? And hotter
> than 310 K?"*

A good answer: *"About 70 mm and 290 mm."* Ask how it found these numbers.
Compare with [step 4](#4-where-is-it-hotter-than-).

> *"Is the water well mixed at the outlet? Read the temperature near the top
> and near the bottom."*

A good answer: *"Not yet. Completely mixed water would have 306.5 K everywhere.
Near the top it is at 303.0 K, near the bottom at 307.8 K."*

**Check it yourself.** Ask for the points where it read a number, and place a
probe there in the window (Shift + P).

<details markdown="1">
<summary><b>More about assistants</b></summary>

- [How to connect other assistants](agents.md), and what to do if one does not
  list the tools
- Recorded calls for naming the patches and for the streamlines:
  [tools/agent/chats/quickstart](../tools/agent/chats/quickstart)

</details>

## If something goes wrong

| What you see | What to do |
|---|---|
| The window does not open, or closes at once | MurmelCraft needs a graphics driver: Metal on macOS, Vulkan on Linux, DirectX 12 on Windows. On Linux, `vulkaninfo --summary` must list your graphics card; without one, install `mesa-vulkan-drivers`, which draws on the CPU. Over a remote desktop the driver is often missing. |
| macOS or Windows warns about an unknown program | [install.md](install.md#a-downloaded-release) shows the button that allows it. |
| A view file says that it cannot find the mesh | It looks for `mesh_coarse`, `run_coarse` or `run_fine` beside the folder `views`. Use exactly these names, and do not move the view file. |
| The result opens without the colours of a field | Up to version 1.1.0 a result opens in the colours of its patches. Choose a field in Colour by; the list has to be scrolled. |
| My picture has another background than here | You use the light theme. The small moon beside the search changes it. |
| The window is slow | This result has about 22 000 cells and is no problem for a normal computer. If the status bar shows `llvmpipe`, the CPU draws: install the driver of the graphics card. |
| The assistant does not list the tools | The path of `murmel` in the entry is wrong, or the folder after `--root` does not exist. [agents.md](agents.md) has a list of causes. |

Problems with naming the openings, the mesh or the run are in the
[table of the FoehnCraft quick start](https://github.com/chiefenne/Foehncraft/blob/main/docs/quickstart.md#if-something-goes-wrong).
Is it something else? Open an
[issue](https://github.com/chiefenne/MurmelCraft/issues) with the message, the
step and your system.

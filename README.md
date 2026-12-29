<p align="center">
  <img src="assets/logo/murmelcraft-256.png" alt="MurmelCraft logo: an engraved marmot on a magenta rounded square" width="180" height="180">
</p>

<h1 align="center">MurmelCraft</h1>

<p align="center">
  An open-source desktop viewer and post-processor for CFD meshes and results, written in Rust. The shared window of <a href="https://github.com/chiefenne/KoflCraft">KoflCraft</a> and <a href="https://github.com/chiefenne/Foehncraft">Foehncraft</a>.
</p>

<table>
  <tr>
    <td width="46%"><a href="docs/quickstart.md"><img src="docs/images/quickstart/chat-mixing.jpg" alt="Streamlines of the hot water, coloured by temperature: they enter through the branch, bend into the pipe and mix" width="400" height="241"></a></td>
    <td>
      <h3>New here? Start with the quick start</h3>
      <p>In about half an hour you take a pipe junction from its STL file to a picture of the flow: name the openings, mesh it with KoflCraft, compute it with FoehnCraft, look at the result. By hand, or with an AI assistant.</p>
      <p><b><a href="docs/quickstart.md">▶ Open the quick start</a></b></p>
    </td>
  </tr>
</table>

<table>
  <tr>
    <td><a href="docs/gallery.md#streamlines"><img src="assets/readme/grid/04-streamlines.jpg" alt="Streamline tubes coloured by speed run from the inlet pipe of the Manifold through its bend into the box" width="290" height="181"></a></td>
    <td><a href="docs/gallery.md#vorticity-iso-surface-and-slices"><img src="assets/readme/grid/05-vorticity-iso-slices.jpg" alt="Three speed slices across the box of the Manifold and an orange iso-surface of the vorticity magnitude" width="290" height="181"></a></td>
    <td><a href="docs/gallery.md#cell-types-under-a-clip-plane"><img src="assets/readme/grid/02-cell-types-clip.jpg" alt="The Manifold coloured by cell type under a flat clip plane with its slide arrow and tilt arcs: prism layers along the walls, polyhedra in the core" width="290" height="181"></a></td>
  </tr>
  <tr>
    <td><a href="docs/gallery.md#patch-picking"><img src="assets/readme/grid/patch-picking.jpg" alt="Naming the patches of the Manifold STL: the Smooth tool has taken the whole inlet pipe wall in one click, with the name popup and the patch panel" width="290" height="181"></a></td>
    <td><a href="docs/gallery.md#measure-and-probe"><img src="assets/readme/grid/07-measure-probe.jpg" alt="The Manifold coloured by wall shear stress with two measurements and a probe whose values fill the Properties panel" width="290" height="181"></a></td>
    <td><a href="docs/gallery.md#run-monitor"><img src="assets/readme/grid/run-monitor.jpg" alt="The Run monitor comparing three FoehnCraft runs of the lid-driven cavity on 32, 48 and 64 cells: residuals on a log axis, the largest velocity on the right axis, a probe and the lowest pressure below, beside the cavity's velocity field" width="290" height="181"></a></td>
  </tr>
</table>

<sub>Screenshots of the window, each linked to its entry in the
[gallery](docs/gallery.md): streamline tubes from the inlet; speed slices
with a smooth vorticity iso-surface; cell types under a clip plane with its
drag handles; naming the boundary patches of an STL; measurements and a
probe on the wall shear stress; the Run monitor comparing three FoehnCraft
runs of the lid-driven cavity. The first five show a laminar FoehnCraft run
(Re = 167) on KoflCraft's Manifold mesh, 229,615 polyhedra and prisms. The
gallery also has the [slideshow](docs/gallery.md#slideshow), the light
theme, the SpaceMouse and the sprays; how
the pictures are made is in [tools/readme-tour](tools/readme-tour/README.md).</sub>

<p align="center">
  <b><a href="docs/quickstart.md">Quick start</a></b> ·
  <b><a href="#install">Install</a></b> ·
  <b><a href="docs/features.md">What works today</a></b> ·
  <b><a href="docs/gallery.md">Gallery</a></b> ·
  <b><a href="docs/chats.md">Example chats</a></b> ·
  <b><a href="#connect-an-ai-assistant-claude-chatgpt-others">Connect an assistant</a></b> ·
  <b><a href="docs/post-processing.md">Post-processing guide</a></b> ·
  <b><a href="#documentation">Documentation</a></b>
</p>

---

> **Status: release 1.1.0 (tag `v1.1.0`).** New in 1.1.0: broken STL surfaces
> are found and repaired in the window, an STL is in millimetres, and slow
> actions run beside the window with real progress. The V1.0 milestone of the UI
> spec is done: meshes of KoflCraft and results of FoehnCraft (also
> OpenFOAM, Fluent and VTK files by import), STEP models and their flow
> spaces, a Blocking editor, porous structures, slices, iso-surfaces,
> arrows, streamlines, sprays and time series, large meshes beyond the
> memory, picture and movie export, an MCP server that drives the
> window, and a chat (in the window and in Ratsch, its own window) where
> an assistant drives MurmelCraft, KoflCraft and FoehnCraft. [What works
> today](docs/features.md) lists what is on `main` now,
> [CHANGELOG.md](CHANGELOG.md) what changed and
> [changelog.d](changelog.d) the changes since the release.

[![CI](https://github.com/chiefenne/MurmelCraft/actions/workflows/ci.yml/badge.svg)](https://github.com/chiefenne/MurmelCraft/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/chiefenne/MurmelCraft)](https://github.com/chiefenne/MurmelCraft/releases)
[![Rust 1.98+](https://img.shields.io/badge/rust-1.98%2B-orange.svg)](#install)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)

## Ask in a chat

> *"Open the FoehnCraft result of the Manifold and show me how the air
> moves through the box. Is there a recirculation?"*

An AI assistant connected to MurmelCraft's MCP server (`murmel mcp`)
opened the result, cut it through the middle, coloured it by speed, put
arrows on the cut and probed two points, then answered: *"Yes, two. The
bend delivers a jet that crosses the box and reaches the far wall; there
it splits and turns back along both sides at about 0.01 m/s, a fifth of
the inlet speed."* Eleven tool calls, the same ones the window's buttons
make; nobody clicked.

<p align="center">
  <a href="docs/chats.md#2-where-does-the-air-go"><img src="assets/readme/chats/manifold-box-flow.jpg" width="800" alt="Top view of the Manifold cut through its middle, coloured by speed with white arrows: the air comes up the inlet pipe, turns through the bend, crosses the box as a jet to the far wall and turns back along both sides to the outlet pipe"></a>
</p>

<sub>FoehnCraft's laminar run (Re = 167) on KoflCraft's Manifold mesh,
137,682 polyhedra. Four recorded chats, with every call and what came
back: check a mesh, see the flow, read the pressure drop, pull the blocks
of a block mesh apart, in [docs/chats.md](docs/chats.md). Connect your
own assistant: [below](#connect-an-ai-assistant-claude-chatgpt-others).</sub>

### The chat in the window, and Ratsch

Shift + S opens a chat beside the model tree. Write what you want done;
the assistant (Claude Code, OpenAI Codex, the Claude or OpenAI API with
your key, a local model, or the offline typed commands) does it with
MurmelCraft's tools and with KoflCraft's and FoehnCraft's beside them,
each call one step in a box you can open.

<p align="center">
  <img src="assets/readme/chats/chat-in-murmelcraft.png" width="800" alt="MurmelCraft with the chat docked on the right: two typed lines hid the walls, cut the Manifold result at z, coloured the cut by speed, put arrows on it and turned to the top view; each step is listed as done">
</p>

<sub>The docked chat with the offline typed commands on FoehnCraft's
Manifold result: two lines, ten steps, every one a real call.</sub>

**Ratsch** is the same chat as a program of its own (`ratsch`, and
`Ratsch.app` in the Mac `.dmg`). It drives all three programs: here it
meshes an STL with KoflCraft, runs the case with FoehnCraft and opens the
result in MurmelCraft, each long job allowed once on its card.

<p align="center">
  <img src="assets/readme/chats/ratsch.png" width="800" alt="Ratsch: the message asks to mesh manifold.stl, run the laminar case and report where the air goes and the pressure drop; three steps are done (mesh build 1 min 36 s, flow run 1 min 24 s, mesh open 2.6 s) and the answer gives 138,115 polyhedra, 148 iterations, a top speed of 0.088 m/s and a pressure drop of 0.017 Pa">
</p>

<sub>The three steps and their numbers are real (KoflCraft 0.6.0 and
FoehnCraft 2.2.0 on the Manifold). No assistant could sign in where the
picture was made, so the answer's sentences were written from those
results.</sub>

## What works today

Every action is one tool, the same in the window, the `murmel` command and
the MCP server. Which tool fits which job, how to call it, and what works
with what (with combination matrices and a command card) is in the
**[MurmelCraft guide](docs/guide.md)**; short scripts are in the
[recipes](docs/recipes.md).

- **Meshes.** KoflCraft's `foehncraft.vtu` and `foehncraft.vtkhdf` with
  their evidence, by File ▸ Open; OpenFOAM, Fluent `.msh`, VTK, STEP and STL
  files by File ▸ Import. Colour by patch, patch role, cell type, cell
  zone or cell quality with a histogram and a threshold of the worst
  cells; up to 8 clip planes with drag handles, crinkle or flat.
- **Results.** FoehnCraft's `fields.vtkhdf` (our own HDF5 reader) coloured
  flat, smooth or banded with contour lines and nine colour maps shared
  with FoehnCraft and KoflCraft; slices, smooth iso-surfaces, vector
  arrows, streamlines, surface values and datum surfaces; see-through
  geometry and cutouts to look inside.
- **Derived fields.** Vorticity, Q, λ₂, total pressure and Cp, FoehnCraft's
  own wall and turbulence quantities through `foehn`, and a field
  calculator for your own formulas (`grad`, `curl`, `div`).
- **Sprays, particles and runs.** Spray parcels, SPH particles by the
  million with or without a mesh, or their liquid as a smooth surface, injector devices, time series with a
  player, charts and statistics of a spray, and a run monitor that plots
  and compares FoehnCraft runs while they are running.
- **Look and measure.** Picking with a Properties panel, measurements with
  snapping, probes with history plots, regions of interest, a model tree
  with saved views, undo and redo, session files.
- **Navigation.** Orbit about the cursor (free or turntable), three
  projection modes, a view cube, mouse presets (three-button, Apple,
  Fusion, ParaView), a 3Dconnexion SpaceMouse (macOS), and every shortcut
  configurable with a clash warning.
- **Large meshes.** All threads for reading and building surfaces;
  blocked VTKHDF files beyond the memory budget open as an overview with
  slices, iso-surfaces, probes and streamlines read block by block.
- **From CAD to mesh.** STEP models with one patch per body, the flow
  space of a part or an assembly taken out of the metal, a Blocking editor
  for KoflCraft's block mesher
  ([guide](docs/blocking-tutorial.md)), and porous structures (TPMS
  lattices, honeycombs) shown live, graded and joined into housings.
- **Boundary patches.** Naming the patches of an STL before KoflCraft
  meshes it, with five pick tools and the surface file
  ([docs/patches.md](docs/patches.md)).
- **Pictures and movies.** Images up to 32768 pixels with legend and
  axes, materials, sun and shadows, a floor and scenery; movies as MP4 (with ffmpeg) or GIF.
- **For agents and keyboards.** Every action is a tool shared by the
  window, the `murmel` command and the MCP server (`--live` drives the
  open window); a search that runs every command (S); F6 regions, a focus
  ring, screen-reader names and WCAG AA contrast.

**[The full list, with the tools and keys of each feature →](docs/features.md)** ·
[gallery](docs/gallery.md)

## Install

### Quick install with Kraxn

> **Download Kraxn, latest release:** [macOS](https://github.com/chiefenne/MurmelCraft/releases/latest/download/kraxn-macos-universal.dmg) · [Windows](https://github.com/chiefenne/MurmelCraft/releases/latest/download/kraxn-windows-x86_64.exe) · [Linux x86-64](https://github.com/chiefenne/MurmelCraft/releases/latest/download/kraxn-linux-x86_64.tar.gz) · [Linux ARM](https://github.com/chiefenne/MurmelCraft/releases/latest/download/kraxn-linux-aarch64.tar.gz)  
> macOS 11 or newer (ARM and x86-64), Windows 10 or 11, Linux with glibc 2.28 or newer. All files and checksums: [releases](https://github.com/chiefenne/MurmelCraft/releases/latest).

**Kraxn** is the installer of MurmelCraft, KoflCraft and FoehnCraft: one
file for your system that needs nothing else on the computer (no Rust, no
Python, no package manager). It downloads the programs from the releases,
checks them against `SHA256SUMS.txt` and installs them for you or for
every user, with versions side by side and the PATH set. If you want, it
also sets up FoehnCraft's Python with Gmsh, ffmpeg for MP4 movies, the
examples, the MCP servers of your AI assistants, and the build environment
for building from source (Rust, a C compiler, CMake, on the Mac the
Command Line Tools).

1. Download Kraxn with the links above, or from the
   [latest release](https://github.com/chiefenne/MurmelCraft/releases/latest)
   (`kraxn-macos-universal.dmg`, `kraxn-windows-x86_64.exe`,
   `kraxn-linux-x86_64.tar.gz`, `kraxn-linux-aarch64.tar.gz`).
2. Start it:
   - **macOS:** open the `.dmg`, drag Kraxn into Applications and open it.
     From v0.9.2 on it is signed and notarized by Apple; older Kraxn asks
     once (see [Kraxn's guide](docs/kraxn.md)).
   - **Windows:** double-click the `.exe`; if SmartScreen warns, **More
     info** ▸ **Run anyway**.
   - **Linux:** `tar xzf kraxn-*linux*.tar.gz && ./kraxn-*/kraxn`; over SSH
     Kraxn asks the same questions in the terminal.
3. Choose the programs, for you or for every user, and the extras (tick
   **Set up the build environment** to build from source), then
   **Install**. Kraxn checks every download and starts each program once
   at the end.

Kraxn also updates, switches the default version, uninstalls, installs
without internet from a folder of downloads and repeats an install from a
plan file (`kraxn apply plan.toml`). Everything is in
[Kraxn's guide](docs/kraxn.md).

### Download a release

To install by hand instead: the ready-to-run programs are attached to
each [release](https://github.com/chiefenne/MurmelCraft/releases/latest),
with `SHA256SUMS.txt` to check them:

| System | File | Then |
|---|---|---|
| macOS 11 or newer, ARM and x86-64 | `murmelcraft-<version>-macos-universal.dmg` | drag MurmelCraft (and Ratsch, the chat window) into Applications |
| Linux x86-64 (glibc 2.28 or newer: RHEL/Rocky/Alma 8 and 9, Debian 11-13, Ubuntu 20.04 and newer) | `murmelcraft-<version>-linux-x86_64.tar.gz` | unpack, run `./murmelcraft` |
| Linux aarch64, 64-bit ARM (glibc 2.28 or newer) | `murmelcraft-<version>-linux-aarch64.tar.gz` | unpack, run `./murmelcraft` |
| Windows 10 or 11, x86-64 | `murmelcraft-<version>-windows-x86_64.zip` | unpack, run `murmelcraft.exe` |

Each holds the window `murmelcraft`, the command line `murmel` (`murmel
mcp` is the MCP server), `murmel-mcp` and, from v0.12.0 on, `ratsch`, the
chat window of its own. From v0.9.2 on the Mac app is
signed and notarized by Apple. Older Mac releases, Windows SmartScreen,
Linux drivers and checking a download:
[docs/install.md](docs/install.md#a-downloaded-release).

### Build from source

You need Rust 1.98 or newer ([rustup](https://rustup.rs); `rustup update
stable` if `rustc --version` is older), a C compiler and linker, Git and a
GPU driver (Metal on macOS, Vulkan on Linux, DirectX 12 on Windows); no
CMake, HDF5 or Gmsh. The commands for each system are in
[docs/install.md](docs/install.md). Then:

```sh
git clone https://github.com/chiefenne/MurmelCraft.git
cd MurmelCraft
cargo build --release --locked
target/release/murmelcraft test-fixtures/channel/foehncraft.vtu
```

The first build takes a few minutes. It builds `murmelcraft`, `murmel`
and `murmel-mcp` into `target/release/`, with fonts, icons, help pages
and translations built in. To call them by name:

```sh
cargo install --locked --path crates/murmel-app   # murmelcraft
cargo install --locked --path crates/murmel-cli   # murmel
```

To update: `git checkout main && git pull --ff-only`, then build (and
install) again. CI builds and tests on Linux (Ubuntu, with Mesa's software
Vulkan); macOS is tested by hand, and Windows is not checked yet.
Optional: `ffmpeg` on the `PATH` for MP4 movies, and
[FoehnCraft](https://github.com/chiefenne/Foehncraft)'s `foehn` for the
fields only its models give.

## Build and run

```sh
cargo run --release -p murmel-app -- test-fixtures/channel/foehncraft.vtu
cargo run --release -p murmel-app -- test-fixtures/openfoam/dual_polyhedra
cargo run --release -p murmel-cli -- call view.screenshot \
  --input '{"mesh": "test-fixtures/channel/foehncraft.vtu", "view": "iso", "path": "shot.png"}'
cargo run -p murmel-cli -- commands --markdown   # docs/tools.md
cargo run --release -p murmel-cli -- mcp --root .  # the MCP server on stdio
```

## Connect an AI assistant (Claude, ChatGPT, others)

The chat mode is an AI assistant on your own computer that starts
MurmelCraft's MCP server and calls its tools, the same ones the window's
buttons call. Any assistant that can start a local ("stdio") MCP server
can do it; it has been tested with Claude Code. ChatGPT and Claude in a
web browser or on a phone cannot start a program on your computer.

| Command | What the assistant drives |
|---|---|
| `murmel mcp --live --root DIR` | your open window: you watch every step, Undo works, **Stop** in the status bar ends it (macOS and Linux) |
| `murmel mcp --root DIR` | a session of its own without a window; screenshots come back as pictures |

`DIR` is the folder the assistant may read and write. With **Claude Code**,
in the MurmelCraft folder after a build (or with the path of `murmel` from
a release):

```sh
mkdir -p ~/murmel-work
claude mcp add --scope user murmelcraft-live -- "$PWD/target/release/murmel" mcp --live --root ~/murmel-work
cp test-fixtures/channel/foehncraft.vtu ~/murmel-work/channel.vtu
cp test-fixtures/vtkhdf/channel_fields.vtkhdf ~/murmel-work/
```

Start the window (`target/release/murmelcraft`), start `claude` and ask,
for example:

> *"Use murmelcraft-live: open channel.vtu. Is the mesh good enough for
> FoehnCraft, and where are the worst cells? Show me a screenshot."*

> *"Open channel_fields.vtkhdf, cut it along the channel, colour the cut
> by speed, put arrows on it and tell me the pressure drop from the inlet
> to the outlet."*

Claude Desktop, ChatGPT (Codex), Gemini CLI and other assistants, the
release paths and what to do when it does not connect:
[docs/agents.md](docs/agents.md). The server itself: [docs/mcp.md](docs/mcp.md).

## Documentation

| Kind | Where |
|---|---|
| **Quick start**: from an STL to a picture of the flow, with KoflCraft and FoehnCraft, by hand and with an AI assistant | [docs/quickstart.md](docs/quickstart.md) |
| Install and update on macOS, Linux and Windows; the Kraxn installer | [docs/install.md](docs/install.md), [docs/kraxn.md](docs/kraxn.md) |
| Which tool for what, how to call it, what works with what | [docs/guide.md](docs/guide.md), [docs/recipes.md](docs/recipes.md) |
| Everything on `main` now, and the pictures of the window | [docs/features.md](docs/features.md), [docs/gallery.md](docs/gallery.md) |
| Post-processing step by step (fields, slices, iso-surfaces, arrows, streamlines) | [docs/post-processing.md](docs/post-processing.md) |
| Boundary patches of an STL; the surface file | [docs/patches.md](docs/patches.md), [docs/surface-file.md](docs/surface-file.md) |
| Keys, menus, mouse and SpaceMouse | [docs/keys.md](docs/keys.md), [docs/menus.md](docs/menus.md), [docs/spacemouse.md](docs/spacemouse.md) |
| Session files, picture and movie export | [docs/sessions.md](docs/sessions.md), [docs/export.md](docs/export.md) |
| The chat: assistants, what runs and what asks | [docs/chat.md](docs/chat.md) |
| Large meshes and the blocked VTKHDF layout | [docs/performance.md](docs/performance.md), [docs/blocked-vtkhdf.md](docs/blocked-vtkhdf.md) |
| AI assistants: setup, the MCP server, recorded chats | [docs/agents.md](docs/agents.md), [docs/mcp.md](docs/mcp.md), [docs/chats.md](docs/chats.md) |
| Tools of the window, the CLI and the MCP server | [docs/tools.md](docs/tools.md) |
| Keyboard and screen-reader use | [docs/accessibility.md](docs/accessibility.md) |
| Changes and releases | [CHANGELOG.md](CHANGELOG.md), [docs/release.md](docs/release.md) |
| Rules for agents and contributors | [AGENTS.md](AGENTS.md), [docs/pitfalls.md](docs/pitfalls.md) |

## How it is built

MurmelCraft is developed in the way of the
[ArtCraft Craft Anything apps](https://getartcraft.com/apps/craft-anything),
like KoflCraft and Foehncraft: Rust, egui and eframe on wgpu, one engine
with thin front ends, every action a registered tool that the window, the
command line and the MCP server share, built step by step with a coding
agent in a study, plan, build, check loop. The look is our own: own design
tokens, open-licence fonts and icons.

## Why the name

The *Murmeltier* (marmot) is the lookout of the Alps: it sits up on a
rock and watches the valley. MurmelCraft watches over the meshes of
KoflCraft and the flows of Foehncraft.

## License

MIT licence ([LICENSE](LICENSE)). Fonts Inter and JetBrains Mono (SIL OFL
1.1), icons Lucide (ISC); see [assets/PROVENANCE.md](assets/PROVENANCE.md).

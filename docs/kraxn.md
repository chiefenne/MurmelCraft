# Kraxn, the installer

Kraxn installs MurmelCraft, KoflCraft and FoehnCraft on macOS, Linux and
Windows, for you alone or for every user of the computer, from the GitHub
releases or from a folder of downloaded files, with several versions side
by side. *Kraxn* is Tyrolean for the carrying frame on your back: it
carries the three up the hill.

![Kraxn 0.2.0, the home screen "Install the family" in the dark theme](images/kraxn-installer-home.png)

*Kraxn 0.2.0 on macOS, dark theme: the home screen lists the three programs, with buttons to install or update them and to manage what is installed.*

> **Download Kraxn, latest release:** [macOS](https://github.com/chiefenne/MurmelCraft/releases/latest/download/kraxn-macos-universal.dmg) · [Windows](https://github.com/chiefenne/MurmelCraft/releases/latest/download/kraxn-windows-x86_64.exe) · [Linux x86-64](https://github.com/chiefenne/MurmelCraft/releases/latest/download/kraxn-linux-x86_64.tar.gz) · [Linux ARM](https://github.com/chiefenne/MurmelCraft/releases/latest/download/kraxn-linux-aarch64.tar.gz)  
> macOS 11 or newer (Apple silicon and Intel), Windows 10 or 11, Linux with glibc 2.28 or newer. All files and checksums: [releases](https://github.com/chiefenne/MurmelCraft/releases/latest).

This page describes the core, the window, the text mode, source builds,
menu entries and file types. Python and Gmsh, ffmpeg, examples and the
AI assistant set-up follow in the next pull requests.

## Start it

Every release of MurmelCraft, KoflCraft and FoehnCraft carries Kraxn, one
file per system, without the version in its name so that the download
links above always point at the newest release (`kraxn --version` and the
release notes say which Kraxn it is): `Kraxn.app` in
`kraxn-macos-universal.dmg`, `kraxn-windows-x86_64.exe`, and `kraxn` in
`kraxn-linux-x86_64.tar.gz` or `kraxn-linux-aarch64.tar.gz`. It needs
nothing else on the computer: no Rust, no Python, no package manager
(downloads, SHA-256 checks and unpacking are built in; on Windows the C
runtime is linked in). From v0.9.2 on, the Mac
app is signed with an Apple Developer ID and notarized by Apple, so it
opens with a normal double click. Kraxn 0.2.0 from v0.9.1 and older is not
signed: macOS asks once before the first start (first option: System
Settings ▸ Privacy & Security ▸ Security ▸ **Open Anyway**, the way Apple
describes it in
[Open a Mac app from an unknown developer](https://support.apple.com/guide/mac-help/mh40616/mac); second option: `xattr -dr com.apple.quarantine /Applications/Kraxn.app` in the Terminal).
On Windows Kraxn is not signed: SmartScreen lets it through under
**More info** ▸ **Run anyway**. The programs
Kraxn installs are downloaded by Kraxn itself, not by a browser, so macOS
does not ask again for them.

On Windows a double click starts only the window (Kraxn lets go of the
console window Windows opens for it); started from a terminal, Kraxn keeps
it for the text mode. When the window cannot open (no graphics driver, a
remote session without a desktop) and Kraxn was started from a terminal,
it asks the same questions there.

From the source:

```sh
cargo run --release -p kraxn            # the window (the text mode without a desktop)
cargo run --release -p kraxn -- text    # the questions in this terminal
cargo run --release -p kraxn -- apply plan.toml
cargo run --release -p kraxn -- call installed.list --input '{"scope": "user"}'
```

The window walks through the same questions as the text mode, one page
each: for you or for every user (and the folder), the GitHub releases or a
folder of downloads, which programs and versions (a program with no file
for this computer says so), the PATH, then every step with those that
need administrator rights marked. Install runs them on a thread and shows
each step's result, the SHA-256 check and the start check. "Save as plan
file" writes the answers for `kraxn apply`. "Manage what is installed"
lists the versions for you or for every user, makes one the default and
removes one version or all of a program. The window opens on the three programs,
each with its logo and what it does; a side bar shows Kraxn's logo and the
steps of the install (done ones checked), or the programs on the other
pages. Choices are cards, the main button of a page is in the accent, and
the window and its icon carry Kraxn's logo. The window follows the system's
dark or light theme (the sun and moon button switches it) and uses
MurmelCraft's design tokens; every control has a name for screen readers.

The text mode asks: what to do (install, change the default version, remove,
list), for whom, where from, which programs and versions, and whether to
put them on the PATH. It then shows every step, marks those that need
administrator rights, offers to save the answers as a plan file, and runs
on a yes. After the install it starts each product's check
(`murmel help`, `kofl commands`, `foehn info`) and says what came back.

## For whom, and where

| System | For you | For every user |
|---|---|---|
| macOS | `~/.local/opt/<Title>/<version>`, links in `~/.local/bin` | `/opt/<Title>/<version>`, links in `/usr/local/bin` |
| Linux | `~/.local/opt/<Title>/<version>`, links in `~/.local/bin` | `/opt/foehncraft/<Title>/<version>`, links in `/usr/local/bin` |
| Windows | `%LOCALAPPDATA%\Programs\Kraxn\<Title>\<version>`, links in `...\Kraxn\bin` | `%ProgramFiles%\Kraxn\<Title>\<version>`, links in `...\Kraxn\bin` |

`<Title>` is `MurmelCraft`, `KoflCraft` or `Foehncraft`. Another root
(`prefix` in a plan, or the folder question) puts everything below it,
with the links in `<prefix>/bin`. On Linux the system folder is the suite
folder `/opt/foehncraft`, the same that `tools/install-shared.sh` uses;
installs below `/opt/<Title>` made earlier are still found, listed,
updated and removed.

## Who may read the install (macOS and Linux)

Kraxn sets the modes itself, so your `umask` (0007, say) never decides
them, and root's neither. By default every user may read and run:
folders and programs 755, files 644, for a system install also
`/opt/foehncraft` and the product folders.

| Choice (window, text mode) | Plan | Modes |
|---|---|---|
| Every user | `permissions = "everyone"` (default) | 755 / 644 |
| One group | `permissions = "group"`, `group = "cfd"` | 750 / 640, owned by the group |
| My own modes | `permissions = "custom"`, `dir_mode = "0750"`, `file_mode = "0640"` | yours (octal) |

`dir_mode` and `file_mode` also change the modes of the group choice, and
`group` goes with `custom`. Programs get the execute bits that fit the
read bits of `file_mode`. Kraxn refuses modes any user could write
(`o+w`), modes that lock out you (folders below 0700, files below 0600)
and a group that does not exist (`KRX010`, `KRX008`). Windows keeps the
access rules of its folders; the setting is not offered there.

Each version folder holds `bin/` with the programs, `README.md`,
`LICENSE` and `kraxn.toml` (what Kraxn installed: the release file, its
SHA-256 and whether `SHA256SUMS.txt` confirmed it). On macOS and Linux it
also holds `env.sh` and `env.csh`, the product folder holds `current` (the
default version), `use.sh` (`<name>-use VERSION` switches a shell) and
module files for Environment Modules and Lmod: the files of
`tools/install-shared.sh`, so Kraxn and that script see each other's
versions. On Windows the default is in `default.txt` and the links are
hard links (no administrator rights or developer mode needed).

The links on the PATH point through `current`, so a new default needs no
new links. Kraxn puts the PATH folder on the PATH of new terminals when it
is not there yet: a marked block in `~/.profile` (and `~/.bashrc`,
`~/.zshrc` if you have them) on Linux, in `~/.zprofile` (and
`~/.bash_profile`) on macOS, the user's or the machine's `Path` on
Windows. Removing the last product takes the block away again.

## Menu entry and file types

MurmelCraft, the program with a window, gets a menu entry (`menu = true`,
the default) and opens its files (`file_types = true`): `.murmel`
sessions by default, `.vtu` and `.vtkhdf` under "Open with", so a
program that already opens those (ParaView) keeps them. Ratsch, the chat
window in MurmelCraft's release from 0.12.0 on, gets a menu entry of its
own the same way (`io.github.chiefenne.ratsch.desktop`, `Ratsch.app`,
`Ratsch.lnk`, starting `current/bin/ratsch`), without file types; an
older MurmelCraft, which has no `ratsch`, gets none. The catalogue names
such programs under `[[product.apps]]`.

| System | Menu entry | File types |
|---|---|---|
| Linux | `io.github.chiefenne.murmelcraft.desktop` and its icon in `~/.local/share` (every user: `/usr/local/share`), starting `current/bin/murmelcraft` | a shared-mime-info file, `update-mime-database`, `xdg-mime default` for `.murmel` |
| macOS | `MurmelCraft.app` in `~/Applications` (every user: `/Applications`), whose program is `current/bin/murmelcraft` | not yet: macOS hands a double-clicked file to the app by an Apple Event, which MurmelCraft does not read yet |
| Windows | `MurmelCraft.lnk` in the Start menu (the user's or everybody's), naming the default version's program; a new default writes it again | `HKCU\Software\Classes` (every user: `HKLM`): `MurmelCraft.murmel` as `.murmel`'s default, `OpenWithProgids` for `.vtu` and `.vtkhdf` |

Removing MurmelCraft removes them again, Ratsch's too (on macOS only an
app Kraxn wrote).

## Python, ffmpeg and examples

**Python for FoehnCraft** (`python = "venv"`, the default): a venv in the
version folder (`<version>/venv`) with Gmsh, NumPy, Matplotlib and h5py
from PyPI, the same as `tools/install-shared.sh --python venv`. `env.sh`,
`env.csh` and the module file put `venv/bin` on the PATH, so after
`source …/current/env.sh` the example scripts find `python` and `gmsh`.
When Python 3 or its venv module is missing, Kraxn installs it first
(apt or dnf, Homebrew, winget); on Linux it also installs the libraries
the pip Gmsh loads (libGLU and four X11 and OpenMP libraries), asking for
administrator rights only for that step. At the end it runs
`import gmsh, numpy, matplotlib, h5py` and starts Gmsh once in the venv.
`python = "system"` uses the distribution's packages instead
(`python3-gmsh` and the others, with apt or dnf, no pip); `python =
"none"` leaves Python out. Without internet, pip takes the packages from
a `wheels` folder in the folder of downloads (make it with
`pip download -d wheels gmsh numpy matplotlib h5py` on a computer of the
same system); without one, Kraxn installs the programs and says that the
venv was left out.

**ffmpeg for MurmelCraft** (`ffmpeg = true`, the default): MurmelCraft
writes MP4 movies with the system's ffmpeg. When it is missing, Kraxn
installs it (apt `ffmpeg`, dnf `ffmpeg-free`, Homebrew, winget
`Gyan.FFmpeg`). When that is not possible or does not work, the install
goes on and says so; GIF movies need nothing.

**Examples** (`examples = true`, the default): KoflCraft's and
FoehnCraft's `examples` folder from the release's source (GitHub's
archive of the tag, or the source build's), copied to
`<version>/examples`. Without internet, put the release page's "Source
code (tar.gz)" (`KoflCraft-0.3.1.tar.gz`, `Foehncraft-1.3.0.tar.gz`) in
the folder of downloads; without it, Kraxn says that the examples were
left out.

The venv and the examples are in the version folder, so removing the
version removes them too.

## AI assistants

Kraxn finds the AI assistants on this computer that can start a local
MCP server: Claude Code (its `claude` program), Claude Desktop (macOS and
Windows), ChatGPT's Codex (`~/.codex`, shared by the `codex` command, the
ChatGPT desktop app and the IDE extension) and Gemini CLI (`~/.gemini`).
The window ticks the ones it finds; the text mode asks for each; a plan
names them (`assistants = ["claude-code", "codex"]`). Each installed
program's server is registered under the name its README uses:

| Program | Name | Command |
|---|---|---|
| MurmelCraft | `murmelcraft-live` (Windows: `murmelcraft`) | `murmel mcp --live --root ~/murmel-work` (Windows: without `--live`) |
| KoflCraft | `koflcraft` | `kofl mcp --read-root ~/kofl-work --write-root ~/kofl-work` |
| FoehnCraft | `foehn` | `foehn mcp --read-root ~/foehn-work --write-root ~/foehn-work` |

The command is the default version's program (through `current`, or the
PATH folder's link on Windows), so a new default needs no new
registration; `assistant_dir` names one folder for all three instead of
the `~/…-work` folders, which Kraxn makes. Claude Code is changed with
its own `claude mcp remove` and `claude mcp add --scope user`; Claude
Desktop's `claude_desktop_config.json`, Gemini's `settings.json` (their
`mcpServers`) and Codex's `config.toml` (`[mcp_servers.NAME]`) are edited
directly, the rest of each file kept (JSON keys come back sorted). Before
any change Kraxn copies the file to `<file>.kraxn-backup`. At the end it
starts each server once and asks it MCP's `initialize`; the answer is
part of the result. Claude Desktop reads its settings when it starts, so
restart it. Removing a program takes its server out of the assistants
again, but only an entry that points into that install.

## Administrator rights

Kraxn runs as you. Only the steps that write into system folders run with
administrator rights: Kraxn writes them to a file in a folder only you can
read and starts `kraxn admin-run` with the system's own prompt (`sudo` in
a terminal, `pkexec` on a Linux desktop, the macOS password dialog,
Windows UAC). Downloads, checks and unpacking never run elevated.

On Linux the window stays yours, also for the system install: only
`kraxn admin-run` runs as root, started through `/bin/sh` with umask 022
(pkexec and sudo pass on the umask of the user, which with 0007 made
folders nobody else could enter and a result file the window could not
read). When no password window can open (no polkit agent in the session,
or Wayland without one) or the request is refused, the window says which
and gives the way out: `sudo /path/to/kraxn text` in a terminal. Starting
the whole window as root (`pkexec kraxn`, `xhost +`, `ssh -X root@`) is
not needed and Debian's desktop does not allow it.

## Checks

Every file is checked against the release's `SHA256SUMS.txt` before
anything is copied. A file that does not match stops the install
(`KRX004`); a file no `SHA256SUMS.txt` lists stops it too (`KRX005`),
unless the plan says `require_checksums = false`, and then the report says
"not checked". Archives may hold only plain files below their one top
folder; a link or a path outside it is refused (`KRX006`).

## Build from the source

When a release has no file for your computer (an older Linux, a system
the releases do not cover yet), or you want FoehnCraft's MPI or GPU
backend, Kraxn builds the release from its source: choose "Build from
the source" for a program in the window, answer `s` in the text mode, or
write `from = "source"` in a plan.

Kraxn first checks the tools the build needs and lists them on the steps
page:

| Tool | Needed by | When it is missing, Kraxn… |
|---|---|---|
| Rust (at least the product's `min_rust`) | all three | updates it with `rustup`, or downloads `rustup-init` (checked against its `.sha256`) and installs Rust into your `~/.cargo` |
| C compiler and linker (and C++ for FoehnCraft) | all three | Linux: `apt-get install build-essential` or `dnf install gcc gcc-c++ make` (administrator); Windows: the Visual Studio C++ Build Tools with `winget`; macOS: starts Apple's installer of the Command Line Tools (`xcode-select --install`, it asks in its own window) and waits up to an hour until `xcode-select -p` finds them |
| CMake 3.10 or newer | FoehnCraft (HDF5 and METIS) | `apt`/`dnf`, `brew install cmake`, `winget install Kitware.CMake`; without those (a Mac without Homebrew, Windows without winget, another Linux) Kitware's own CMake 3.31.6 from its GitHub release, checked against the release's `SHA-256.txt`, into Kraxn's tools folder (`~/.local/share/kraxn/tools/cmake`, Windows `%LOCALAPPDATA%\Kraxn\tools\cmake`), as you |
| Open MPI and libclang | FoehnCraft with `mpi` | `apt`/`dnf` (`libopenmpi-dev openmpi-bin libclang-dev` or `openmpi-devel clang-devel`), `brew install open-mpi`; not on Windows |

The steps that install tools show before anything runs, like every other
step; a tool only you can install (a C compiler on a Linux without `apt`
or `dnf`, Open MPI on a Mac without Homebrew) stops the plan with
`KRX015` and a note what to do, and "Check again" looks once more. Kraxn
searches its own tools folder too, and the build's PATH includes it. Then Kraxn downloads GitHub's
archive of the release's tag, runs `cargo install --locked` for each of
the product's programs (with `--features`, and `-C target-cpu=native`
when you ask for a build tuned for this computer), shows cargo's output
as it comes and puts the programs into place like a release's. The
build runs as you; only the copy into system folders asks for
administrator rights. The receipt (`kraxn.toml`) says `source = "build"`
with the tag, the features and `rustc --version`. A build needs the
internet (cargo downloads the crates), so it does not combine with a
folder of downloads. The build folder (several GB for FoehnCraft) is in
Kraxn's temporary work folder and is removed when Kraxn ends.

## The build environment

To build MurmelCraft, KoflCraft and FoehnCraft from their source
yourself (a clone of the repository, your own changes), tick "Set up the
build environment" on the programs page (with or without a program),
choose its number in the text mode, or write `build_env = true` in a plan.
Kraxn then checks and installs, for you, what building all three needs:
Rust (the highest `min_rust` of the three), a C and C++ compiler and
linker, and CMake, as in the table above; "Also Open MPI and libclang"
(`build_env_mpi = true`, not on Windows) adds FoehnCraft's `mpi` feature.

The tools stay on your PATH: rustup is run without `--no-modify-path`, so
it puts `~/.cargo/bin` into your shell start files (the user's Path on
Windows); a CMake Kraxn fetched from Kitware is linked into `~/.local/bin`
(`cmake`, `ctest`, `cpack`), which Kraxn puts on the PATH of new terminals
as for the programs, and on Windows its `bin` folder goes on the user's
Path. Open a new terminal afterwards. A Rust that is already in
`~/.cargo/bin` but not on the PATH (an earlier source build by Kraxn) gets
a note: `source ~/.cargo/env`. The build environment needs the internet.

## Without internet

Put the release archives of your system and their `SHA256SUMS.txt` in a
folder (or one folder per product or release, each with its own
`SHA256SUMS.txt`) and choose "A folder of downloaded release files", or
set `offline_dir` in the plan. Online, Kraxn uses the system's
certificates (company proxies with their own root certificate work) and
the proxy of `HTTPS_PROXY` or `ALL_PROXY`; `GITHUB_TOKEN` lifts GitHub's
limit of 60 requests an hour.

## Plan files

```toml
format = "kraxn.plan"
format_version = "1.0"
scope = "system"            # user (default) or system
# prefix = "/apps"          # another install root
# offline_dir = "/srv/kraxn"
# permissions = "group"     # everyone (default), group or custom (macOS, Linux)
# group = "cfd"             # with group
# dir_mode = "0750"         # octal; with custom, or to change a preset
# file_mode = "0640"
path = true                 # put the programs on the PATH (default)
menu = true                 # MurmelCraft's menu entry (default)
file_types = true           # .murmel, .vtu, .vtkhdf open in MurmelCraft (default)
python = "venv"             # FoehnCraft's Python: venv (default), system or none
ffmpeg = true               # ffmpeg for MurmelCraft's MP4 movies if missing (default)
examples = true             # KoflCraft's and FoehnCraft's examples (default)
assistants = ["claude-code"]  # register the MCP servers: claude-code,
                            # claude-desktop, codex, gemini (default: none)
# assistant_dir = "/home/me/cfd"  # their folder (default: ~/<program>-work)
# build_env = true          # Rust, C/C++ compiler, CMake for your own builds
#                           # (a plan may then have no [[install]])
# build_env_mpi = true      # with build_env: Open MPI and libclang too
require_checksums = true    # default

[[install]]
product = "foehncraft"
version = "1.3.0"           # default: latest
make_default = true         # default
# replace = true            # install the same version again
# from = "source"           # build here instead of the release file
# features = ["mpi"]        # with from = "source": mpi, cuda
# native = true             # with from = "source": for this CPU only

[[install]]
product = "koflcraft"
```

`kraxn apply plan.toml` shows the steps and asks; `--yes` runs without the
question (for scripts), `--dry-run` only shows them. An unknown field
stops the plan, so a typo never changes an install silently.

## Tools

Every action is a tool of the registry, JSON in and out, the same for the
text mode, the window and `kraxn call`: [kraxn-tools.md](kraxn-tools.md).

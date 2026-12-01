# Kraxn, the installer of MurmelCraft, KoflCraft and FoehnCraft: every
# string the text mode and the window show. Kraxn is Tyrolean for the
# carrying frame on your back.

app-title = Kraxn
app-line = Kraxn { $version } installs MurmelCraft, KoflCraft and FoehnCraft.
app-system = This computer: { $system } (release files { $files }).

# The main menu of the text mode
menu-title = What do you want to do?
menu-install = Install or update programs
menu-default = Change the default version
menu-remove = Remove a version or a program
menu-list = Show what is installed
menu-quit = Quit

ask-choice = Choose a number
ask-choice-default = Choose a number [{ $default }]
ask-bad-choice = Please type one of the numbers shown.
ask-yes-no-yes = { $question } [Y/n]
ask-yes-no-no = { $question } [y/N]

# For whom
scope-title = For whom?
scope-user = Only for you ({ $root }, no administrator rights)
scope-system = For every user of this computer ({ $root }, asks for administrator rights)
folder-ask = Install folder (Enter for { $root })
perm-title = Who may read the install?
perm-everyone = Every user (folders 755, files 644)
perm-group = One group (folders 750, files 640)
perm-custom = My own modes (octal)
perm-group-ask = Group name
perm-dir-ask = Mode of folders (such as 0755)
perm-file-ask = Mode of files (such as 0644)
perm-bad = { $why }

# Where from
source-title = Where should the programs come from?
source-online = Download the releases from GitHub
source-folder = A folder of downloaded release files (no internet)
source-folder-ask = The folder with the release archives and SHA256SUMS.txt
source-folder-missing = That folder does not exist.

# Which programs
products-title = Which programs?
products-ask = Numbers separated by commas, or Enter for all
products-row = { $title } { $latest }{ $installed }
products-latest = (latest { $version })
products-no-file = (no release for this computer)
products-buildable = (no release file for this computer: Kraxn can build { $version } from the source)
products-installed = , installed: { $versions }
products-none = Nothing chosen.
products-build-env = The build environment: Rust, a C and C++ compiler and CMake, to build the three from their source yourself
build-env-mpi-ask = Also Open MPI and libclang (FoehnCraft with the mpi feature)?

product-murmelcraft = MurmelCraft, the viewer: meshes and results in a window
product-koflcraft = KoflCraft, the mesher: polyhedral meshes with prism layers
product-foehncraft = FoehnCraft, the solver: flows, heat and more

version-ask = Version of { $title } (Enter for { $latest })
default-ask = Make { $title } { $version } the default version?
path-ask = Put the programs on the PATH of new terminals?
menu-ask = Add a menu entry for { $title }?
file-types-ask = Let { $title } open { $types } files? (.murmel by default; the others under "Open with")
examples-ask = Copy the examples of { $titles } from the release's source?
ffmpeg-ask = Install ffmpeg for { $titles }'s MP4 movies, if it is missing?
python-ask = Python for { $title }'s scripts and Gmsh:
python-venv = Its own venv with { $pip } (recommended)
python-system = The system's packages (apt or dnf, no pip)
python-none = No Python
assistant-ask = Register { $servers } with { $host }?
done-mcp = MCP server { $name }: { $message }

# Source builds
from-ask = Install { $title } from the release (r) or build it from the source here (s)?
build-ask = { $title } has no release file for this computer. Build { $version } from the source (several minutes)?
feature-ask = Build { $title } with { $feature }: { $about }?
feature-mpi = runs on several processes (Open MPI)
feature-cuda = the GPU backend (an NVIDIA driver at run time)
native-ask = Tune the build for this computer's processor? (the programs may then not run on other computers)
tools-title = Tools this install needs:
tools-ok = { $need }: there ({ $found })
tools-fix = { $need }: { $found }, Kraxn installs it (see the steps)
tools-manual = { $need }: missing; { $manual }
tools-missing = missing
tools-blocked = Kraxn cannot install every tool the build needs: install the missing ones as described, then check again.

# The steps before they run
steps-title = Kraxn will do this:
steps-admin = (needs administrator rights)
save-ask = Save this as a plan file for other computers? Type a file name, or Enter to skip
saved = Saved { $file }. On another computer: kraxn apply { $file }
go-ask = Start now?
cancelled = Nothing was changed.

# While it runs and after
run-download = Download { $file }: { $percent } %
run-step-ok = Done: { $title }
run-step-failed = Failed: { $title }
done-ok = Done: { $what }.
done-version = { $title } { $version } in { $dir }
done-already = { $title } { $version } was installed already
done-checked = SHA-256 checked against SHA256SUMS.txt
done-unchecked = not checked: no SHA256SUMS.txt listed it
done-built = built here from the source ({ $file })
done-started = { $command }: { $message }
done-failed = It did not work: { $message }
done-new-terminal = Open a new terminal to use the programs by name.

# What is installed
list-title = Installed for { $scope } in { $root }:
list-scope-user = you
list-scope-system = every user
list-none = Nothing.
list-row = { $title } { $version }{ $default }
list-default = (default)
list-other = Installed by another tool

default-title = Which version should be the default?
remove-title = What should go?
remove-all = All versions of { $title }
remove-confirm = Remove it now?
pick-product = Which program?

# The window
win-installer = Installer
win-welcome-title = Install the family
win-welcome-text = Kraxn carries MurmelCraft, KoflCraft and FoehnCraft up the hill: the releases or a build from the source, for you or for everybody, several versions side by side.
win-role-murmelcraft = The viewer
win-role-koflcraft = The mesher
win-role-foehncraft = The solver
win-about-murmelcraft = Meshes and results in a window, fields, slices, streamlines and movies.
win-about-koflcraft = Polyhedral meshes with prism layers, from geometry to solver-ready.
win-about-foehncraft = Flows, heat and more, on your cores, MPI ranks or the GPU.
win-step-scope = For whom
win-step-source = Where from
win-step-products = Programs
win-step-options = Options
win-step-review = Review
win-step-running = Installation
win-sub-scope = Kraxn puts each program into its own version folder, so versions can live side by side.
win-sub-source = Without internet, use a folder with the release archives and their SHA256SUMS.txt.
win-sub-products = Pick the programs and versions. Programs without a release for this computer can be built from the source.
win-sub-options = A few choices about how the programs fit into your system.
win-sub-review = Nothing has changed yet. These are the steps Kraxn takes when you press Install.
win-manage-user = Installed for you
win-manage-system = Installed for every user
win-sub-manage = The versions Kraxn installed, the default one marked.
win-scope-user-title = Only for you
win-scope-user-text = Into { $root }. No administrator rights needed.
win-scope-system-title = For every user
win-scope-system-text = Into { $root }. Kraxn asks for administrator rights once, only for the copy.
win-source-online-text = The newest releases, checked against their SHA256SUMS.txt.
win-source-folder-text = For computers without internet: archives you downloaded elsewhere.
win-theme-light = Light theme
win-theme-dark = Dark theme
win-manage = Manage what is installed
win-folder = Install folder (leave it empty for the one shown)
win-choose = Choose…
win-perm-title = Who may read the install?
win-perm-everyone-title = Every user
win-perm-everyone-text = Folders and programs 755, files 644, whatever your umask is.
win-perm-group-title = One group
win-perm-group-text = Folders 750, files 640, owned by the group below. Everybody else is locked out.
win-perm-custom-title = My own modes
win-perm-custom-text = You give the modes of folders and files (octal). Programs get the execute bits that fit.
win-perm-group = Group (empty: keep the group of the user)
win-perm-dir = Folders
win-perm-file = Files
win-admin-note = Kraxn asks for administrator rights once, only for the copy into the system folders.
win-loading = Asking for the releases…
win-latest = Latest
win-version = Version
win-make-default = Make it the default
win-installed = Installed: { $versions }
win-options = Options
win-from-source = Build from the source
win-build-env = Set up the build environment
win-build-env-text = Rust, a C and C++ compiler and CMake (on the Mac Apple's Command Line Tools), so you can build MurmelCraft, KoflCraft and FoehnCraft from their source yourself. Kraxn installs what is missing, for you, and puts it on your PATH.
win-build-env-mpi = Also Open MPI and libclang (FoehnCraft with the mpi feature)
win-native = Tune source builds for this computer's processor (the programs may then not run on other computers)
win-check-again = Check again
win-build-log = Build output
win-menu = A menu entry for { $title }
win-file-types = { $title } opens { $types } files (.murmel by default; the others under "Open with")
win-assistants = AI assistants
win-assistants-text = Kraxn registers the MCP servers ({ $servers }) with the assistants you tick, keeps a copy of each settings file, and starts every server once at the end.
win-assistants-none = No AI assistant found ({ $hosts }).
win-assistants-missing = Not found: { $hosts }.
win-examples = Copy the examples of { $titles } from the release's source
win-ffmpeg = Install ffmpeg for { $titles }'s MP4 movies, if it is missing (GIF needs nothing)
win-python = Python for { $title }'s scripts and Gmsh
win-python-venv = Its own venv
win-python-system = The system's packages
win-python-none = No Python
win-python-venv-text = A venv in the version folder with { $pip } from PyPI (offline: from a wheels folder next to the downloads). Recommended.
win-python-system-text = The distribution's packages (apt or dnf); nothing is installed with pip.
win-python-none-text = No Python; the programs work without it, the example scripts do not.
win-plan-file = Plan file
win-save-plan = Save the plan
win-running = Installing…
win-done = Done
win-failed = It did not work
win-sub-running = Kraxn works through the steps; you can watch each one here.
win-sub-done = Everything is in place. What Kraxn did and checked:
win-sub-failed = Kraxn stopped at the step that failed; the lines below say why.
win-make-default-of = Make { $version } the default
win-remove-of = Remove { $version }
win-back = Back
win-next = Next
win-install = Install
win-close = Close

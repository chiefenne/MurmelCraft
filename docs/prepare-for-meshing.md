# Prepare for meshing: the panel

**Status: decided on 2026-12-10.** The maintainer chose option A on all
twelve decision cards: the right panel with a step bar, free steps,
colour and line style, select then Keep/Relax/Automatic, one live
slider, one list with blockers first, one undo history, a Save button
(Ctrl + S while open), the ids `edge.*`, `small_feature.*` and
`prepare.*`, the Prepare menu with the panel opening on an STL, Auto in
Patches as the rest becomes walls, and `dev-integration` as the
integration branch. **Built so far:** the panel shell (section 11).
The pictures are mock-ups. The requirements are PM-01 to PM-13 in
[requirements.md](requirements.md). This page is the design of the one
guided panel that takes an STL to a surface KoflCraft can mesh: the
layout, the four steps, how feature lines are drawn and picked, the
angle slider, the small-features list, undo, saving, and the tool ids
agents use. Section 10 lists what MurmelCraft needs from the shared
crate. Pictures use a made-up flanged pipe (PM-13).

## 1. Layout

One panel, **Prepare for meshing**, on the right of the viewport, where
the patch panel is today (it replaces it). From top to bottom:

1. The title row: the panel's name, its key (Shift + B) and close.
2. The step bar: **1 Patches · 2 Edges · 3 Small features · 4 Check**.
   Each step shows its state: a number (not run), a green tick (done), a
   yellow ! (needs a look) or a red ✕ (stops the mesh). A click on a step
   opens it; Next goes on.
3. The step's own controls, and only those (section 2). Each step has
   an **Auto** button at the top right.
4. The foot row: Undo, Redo, Save (a dot when there are unsaved
   changes), Next.

The model tree keeps its Patches heading and gains a **Feature lines**
heading (Keep, Relax, Loose ends, each with its count and eye) once the
crate is there.

![The window at the Edges step](images/prepare-for-meshing/1-window-edges.jpg)

## 2. The four steps

![The four steps](images/prepare-for-meshing/2-four-steps.jpg)

| Step | Shows | Auto does | Arrives |
|---|---|---|---|
| **Patches** | Today's patch editor: the pick tools Flat, Smooth, Normal, Box and Brush; the patch list (colour, name, role, facets); Rest → walls, Clear all; Load patches, Export STL with named solids | names every facet left without a role a wall (`patch.rest`), until KoflCraft's patch proposal is in the crate | with the shell (PM-12) |
| **Edges** | The detection angle slider; the four line classes with counts and eyes (Keep, Relax, Unmarked, Loose ends); the selection box: count, length, the rule's reason, Keep (K), Relax (Shift + K), Automatic (U) | detects at the slider's angle, then proposes keep or relax by the rule of PM-08; lines a person marked stay as they are (PM-06) | with the crate |
| **Small features** | Filter chips by kind (and *Stops the mesh*); one list of the features, each with its number, kind, size, the local cell size and its action (Relax or Resolve); a click flies to it | finds them and sets each action by the rule of PM-09 | with the crate |
| **Check** | One row per step and one for the file: green, yellow or red with a short line each; Go to (the first red item); Save surface file | runs Auto of every step in order that is not done yet, then checks | with the shell (patches and file rows); the rest with the crate |

Before the crate existed, Edges and Small features were visible but
inactive (the picture below). Since 2026-12-10 both work on the crate
(section 12).

![Edges, Small features and Check before the crate](images/prepare-for-meshing/3-shell-before-crate.jpg)

## 3. How lines are drawn

| Class | Look | Why |
|---|---|---|
| Keep | thick (3 px) solid, amber | what the mesh follows; reads on the grey-blue surface and away from the green mesh, the magenta accent and the patch colours |
| Relax | thin (1.4 px) dashed, grey | still there, clearly not followed |
| Unmarked | thin (1.6 px) solid, blue | no decision yet |
| Loose end | a red ring at the end of a line | an open line that stops on a smooth surface |
| Corner | a small light square | where kept lines meet |
| Selected | the selection colour over the line's own style | as every other selection |

Colour and line style both carry the class, so the classes stay apart in
grey-scale prints and for colour-blind eyes. All colours are tokens
(`[prepare]` in `assets/tokens.toml`), configurable as every colour is.
Each class has an eye in the step and in the tree.

![Line looks A, B and C](images/prepare-for-meshing/4-line-looks.jpg)

## 4. Picking lines

| Action | Picks |
|---|---|
| Click on a line | the line (a polyline from corner to corner or end to end) |
| Double-click | its chain: the lines it joins through corners, as the crate links them |
| Drag a box | every line with a point inside |
| Shift + any of these | adds to the selection; Ctrl (Cmd) + takes away |
| Hover | outlines the line under the pointer, its tip names class, length and reason |

Then **Keep** (K), **Relax** (Shift + K) or **Automatic** (U: the mark goes
back to the rule, origin automatic). A person's mark sets origin 1. The
keys act only while the Edges step is open and lines are selected; like
every key they are set in the Shortcuts window and in `settings.toml`
`[keys]`, with the clash warning.

A drag with a modifier key or another mouse button still navigates, as
in the patch editor's Box and Brush.

## 5. The detection angle slider

One slider: **Find lines turning more than [30°]**, 10 to 90°, with a
number box. While it is dragged the lines follow live (section 10 asks
the crate for the speed); on release the new angle is one undo step and
the proposal runs again, keeping every line a person marked. The keep
rule's own numbers (40°, 2 local cells) are in Settings, not in the
step. The slider's start value is savable as the default (right-click,
`[defaults.prepare] detect_angle_deg`).

## 6. The small-features list

One list, sorted by what matters most: features that stop the mesh
first, then by size against the local cell size. Each row: a kind icon,
the number (#3), kind and size (“Thin gap 0.12 mm”), one line of why
(“thinner than the min size 0.20 mm: stops the mesh”), and the action
(Relax or Resolve) in a drop-down. A click on a row flies the camera
to the feature and outlines it; J and Shift + J go to the next and the
previous. Filter chips by kind (All, Stops the mesh, Gaps, Short
lines, Narrow faces, Thin walls, Holes) show counts. A changed action
sets origin 1 for that feature, as a person's line mark does.

## 7. Undo and redo

One history for the whole panel: patch edits, line marks, angle changes
and small-feature actions. Ctrl + Z and Ctrl + Shift + Z step back and
forward through it while the panel is open, whatever step is showing,
and the step bar jumps to the step the undone edit belongs to. The
existing `patch.undo` becomes the Patches part of `prepare.undo`, and
`patch.undo` stays as a name for scripts. The camera and display keep
their own journal (`journal.undo`) as today.

## 8. Saving

Everything is saved into the surface file (PM-04), never in the session
file. **Save** in the foot row (and Ctrl + S while the panel is open)
writes the surface file; the first save asks for the path, beside the
STL. A dot marks unsaved changes, closing the panel or the model with
unsaved changes asks. Save writes format 1.1 when the surface has
feature lines, else 1.0. The file says the unit of its numbers
(`length_unit`, PM-23). The 1.1 reading and writing is MurmelCraft's
own HDF5 code (the maintainer, 2026-12-10: it is not in the crate), with
a contract test against KoflCraft-written files.

## 9. Tools for agents

Every control calls one of these tools, so `murmel call`, `murmel run`
and the MCP server do what the panel does (PM-11). The line tools are
named as KoflCraft's (the maintainer, 2026-12-10). Unlike KoflCraft's,
which read and write a file each call, MurmelCraft's work on the open
surface model; `prepare.save` writes the file.

| Tool | Does |
|---|---|
| `window.prepare`, `window.prepare_step:<step>` | opens the panel, at a step (Shift + B) |
| `prepare.status` | each step's state and counts, the file's state (read-only) |
| `prepare.auto` `{step}` | Auto of patches, edges, small_features or all |
| `prepare.undo`, `prepare.redo` | the panel's one history; names the step of the edit |
| `prepare.save` `{path?}` | writes the surface file (1.1 with lines) |
| `prepare.set_unit` `{unit}` | says the unit of the model's numbers: mm (an STL's until said otherwise), cm, m or in |
| `patch.*` | the patch editor |
| `edge.detect` `{strong_deg?}` | finds the feature lines, no proposal |
| `edge.propose` `{cell_size?, min_size?, strong_deg?, weak_deg?}` | keep or relax by the rule, finds the small features; marks set by hand stay |
| `edge.set` `{class: keep \| relax \| auto, lines \| selected}` | marks lines by hand (origin 1), or back to the rule; the proposal runs again |
| `edge.list` `{class?}` | lines with class, origin, reason, length, turn, loose ends; the small features |
| `feature.small` `{relax?, auto?}` | lets the mesh go over small features, or gives them back to the rule |
| `edge.preview` `{strong_deg \| clear}` | the slider's live lines (nothing stored) |
| `edge.hover` `{ndc}` | the line under a screen point (read-only) |
| `edge.select` `{lines \| ndc \| box, mode}` | the selection (set, add, remove) |
| `edge.show` `{class, on}` | a class's eye |
| `feature.go` `{number}` | flies the camera to a small feature |

Codes PREP001 to PREP008 (`murmel diag codes`).

## 10. What MurmelCraft needs from the shared crate

Written before the crate, for the KoflCraft project, to shape its API.
Crate commit c5fd430 answers 3, 5, 6, 8 and 12 in its own way (one cell
size instead of a local size; line numbers instead of stable keys; the
1.1 file stays in each tool, item 9 dropped); what is still open is in
section 12.

1. **Borrowed input.** Work on the surface as MurmelCraft holds it:
   points `&[[f64; 3]]`, triangles `&[[u32; 3]]`, facet patch `&[i32]`,
   without copying; patch borders come from the facet patch.
2. **Prepare once, re-detect fast.** A `Prepared` value built once per
   surface (edge adjacency, dihedral angles sorted) so that a new angle
   costs only the edges above it.
3. **Lines as data.** `detect(&Prepared, &Settings) -> Lines`: each line
   a polyline of point ids, closed or open, both end kinds (corner, loose
   end, patch border, another line), length, its largest and mean turn,
   and its chain id; corners as point ids.
4. **Stable line keys.** A key per line that survives a re-detection
   at another angle, and `carry_marks(old, new)` that moves person-set
   marks over and reports the marks that no longer fit any line.
5. **Proposal.** `propose(&Lines, &Sizing, &Marks, &Settings) -> Marks`
   with class, origin and reason code per line, never changing origin 1.
6. **Reasons in words.** A reason code table with a short English text
   per code (“turns 33°, under 40°”) and the numbers that fill it, so
   MurmelCraft can show and translate it.
7. **Local cell size.** The same sizing KoflCraft meshes with:
   `local_size(point)` and the min size, so the panel's “local cell” is
   KoflCraft's.
8. **Small features.** `find_small(...) -> Vec<SmallFeature>` with a
   stable id, kind, size, local size, where it is (a point, a box, its
   facets or lines), the default action, whether it stops the mesh and
   why; `set_action(id, action)` with origin, as for lines.
9. **The 1.1 file.** `read(path) -> SurfaceFile` that also takes 1.0,
   and `write(path, &SurfaceFile)` that writes `<path>.part` and moves
   it into place; it keeps the attributes and field data it does not own
   (`patch_colors`, `stl_sha256`, `murmelcraft_version`, …); strings
   variable-length (VTK crashes on fixed ones); VTK 9.4 or newer opens it.
10. **Speed on 1 M triangles** (about 1.5 M edges) on one core of the
    iMac: prepare under 1 s; re-detect plus carry marks under 50 ms
    (a live slider at 20 frames a second); propose under 100 ms; find
    small features under 2 s, and again under 200 ms after one mark;
    read or write 1.1 under 1 s. About 300 bytes a triangle at most.
11. **Threads and cancel.** `Send + Sync`, no global state, a cancel
    flag and a progress callback for the long calls, so MurmelCraft runs
    them on a worker thread with its progress bar and Cancel.
12. **Same answer everywhere.** Deterministic: the same input and
    settings give the same lines in the same order on every platform,
    with a test both tools run.
13. **Dependency hygiene.** A tag per version
    (`mesh-features-v0.x.y`), MIT, no `unsafe`, no GPU, no C library,
    Rust 1.98 or older, serde for the JSON settings, and made-up test
    shapes only (PM-13).

## 11. The shell (built before the crate)

What the shell built (PM-12), before the crate:

- The panel, its step bar, Next, and the foot row; the Prepare menu
  (Prepare for meshing, the four steps, Define patches, Pick tool, Auto,
  Clear all, Undo, Redo, Save surface file, Save surface file as…, Load
  patches…, Export STL…).
- The panel opens at Patches when an STL or a surface file opens, and
  closes when a volume mesh opens.
- The Patches step is the patch editor of [patches.md](patches.md); its
  Auto is `patch.rest` into `walls`.
- `prepare.status`, `prepare.auto` (patches, check, all; edges and
  small_features refused with PREP001), `prepare.undo`, `prepare.redo`
  (the patch editor gained a redo), `prepare.save` (format 1.0).
- Ctrl + Z, Ctrl + Shift + Z and Ctrl + S go to the panel while it is
  open on a surface model.
- Edges and Small features show a note and a greyed Auto; Check lists
  the patches, the two waiting steps and the surface file.

## 12. Edges and Small features (built on the crate, 2026-12-10)

- `mesh-features` from KoflCraft, pinned to commit c5fd430 (a tag once
  KoflCraft releases it). MurmelCraft calls `detect`, `propose`,
  `hand_marks` and `small_features` and mirrors KoflCraft's
  `mesh-engine/src/features.rs` around them: patch ids into detect, one
  cell size (`cell_size`, `min_size` a sixth unless given), borders
  always kept, a hand mark is origin 1 with reason 4 or 20 and the
  proposal runs again, a small feature relaxed by hand is carried to one
  of the same kind at the same place, `auto` drops the mark.
- The slider runs detect only while it moves (`edge.preview`), and
  detect plus propose when let go: one undo step.
- Line colours are tokens `edge_keep`, `edge_relax`, `edge_unmarked`,
  `edge_loose` in `[mesh.field]` of `assets/tokens.toml` (configurable as
  every colour), not a new `[prepare]` table. Keep lines are drawn
  3 px wide by a thick-line pass of the renderer (scaled with the line
  width in exports, hidden behind faces); relax lines are dashed and
  unmarked lines thin. A surface file's lines show as soon as it opens.
- Not built: a double-click selecting a chain; filter chips by kind (a
  switch shows only the features that stop the mesh); a drop-down to
  resolve a feature by hand (the user's ask was relax or automatic).

Still needed from the crate (for the KoflCraft project):

1. A tag, so the dependency does not hang on a commit of a branch.
2. The stored layout as crate types: the `feature_settings` and
   `small_features` JSON structs and the kind and action keys, so both
   tools serialise from one definition (MurmelCraft copies them now).
3. The hand-mark rules of KoflCraft's `features.rs` (propose again after
   a mark, carry a hand-relaxed small feature, `auto`) as crate calls,
   so MurmelCraft stops mirroring them.
4. The loose ends of stored lines (`End` exists in a detection, not for
   lines read back from a file); MurmelCraft finds them itself now.
5. Speed for the live slider on large surfaces (item 10 of section 10)
   and a cancel flag with progress for the long calls (item 11); not
   measured on 1 M triangles yet.
6. An answer for non-manifold surfaces: `Surface::new` refuses them
   (MurmelCraft PREP004), so a broken STL gets no lines at all.

## 13. Flow space (STEP files, 2026-12-23)

A STEP file has a step of its own before Heal (the maintainer's card of
2026-12-23; requirements FS-04 to FS-07 in
[requirements.md](requirements.md)); an STL and a surface file keep the
five steps above. It shows what the file holds, sets the resolution
(stage 1 of the flow space plan), and takes the flow space out of a solid
part (stage 2) or of several together (stage 3).

- **Facts:** the program that wrote the file, its length unit, bodies, CAD
  faces by kind, materials, bodies the file hides (shown all the same),
  and what could not be read, with the reason.
- **Resolution:** Coarse, Normal, Fine, or own values on top of a preset
  (distance and longest edge in millimetres, angle in degrees). The
  presets and the triangles are the crate `mesh-step`'s, shared with
  KoflCraft. A right-click saves the preset or the angle as the default
  (`[defaults.step]`).
- **The cut runs on a thread;** the panel says so meanwhile. The change is
  the tool `step.set_resolution`, one undo step of the panel. The undo
  steps before it keep the triangles they were made on.
- **What is carried over:** every CAD face goes whole to the patch that
  held most of its area, as KoflCraft does when it meshes; the feature
  lines are found again with their settings, and a mark or a small-feature
  action set by hand goes to the line at the same place, within twice the
  larger distance of the two resolutions. The result says which faces were
  split and how many marks found no line.
- **State:** done, or *look* when a part is missing or coarser than asked.
- **Saving:** the surface file keeps the file's name, SHA-256 and
  resolution (`step_*`), but no CAD faces, so its resolution can no longer
  change; the patch map (`patch.save` with a `.json` path) goes with the
  STEP file to KoflCraft.
- **Openings** (FS-09 to FS-14): Auto proposes them on the solid parts
  chosen; a click on a CAD edge or an end face marks one, Shift + click
  takes edges one by one until they close. Each has a name, a role
  (Closed fills the hole) and a straight duct. They are drawn over the
  picture, not into it.
- **Closed or open:** after every change the space is walked again over the
  CAD faces. A hole left open is named with its size, drawn, and marked or
  closed with a button; nothing is closed silently. Several spaces that do
  not touch each have a name and can be taken or left out.
- **Several parts** (FS-15, FS-16): parts that touch are cut along their
  contact and are one from there on. A gap wider than the file's tolerance
  and narrower than 0.3 % of the parts' size (or a width of your own) is
  listed with its two parts, its width and its place, and is closed or
  kept one by one (the maintainer's card 9). A gap the fluid gets to that
  nobody decided on is shown closed, and KoflCraft refuses the file. An
  opening carries the name of its space, so a way from the water to the
  air is a mistake that is shown, not a bigger space. Each part has a kind
  and a material, from the STEP file at first; its walls are a patch of
  their own (`PART_wall`) unless the switch is off.
- **Volumes** are measured on the exact CAD faces, on a thread of their
  own: seconds for free-form faces, and the panel shows them when they
  are there.
- **Use the flow space** swaps the model for the space, with the openings
  and the wall as patches (`flow.use`), so every later step works on it;
  back again is the same button, or Undo. Names and roles changed in the
  Patches step are those of the openings, and parts of the wall named
  there go into the file.
- **The file** is `part.flow.toml` beside the STEP file
  (`koflcraft.flow-space` 1.3, FS-18; 1.0 to 1.2 are read too), the Save of the panel once openings
  are marked. It holds the resolution, the parts, the gaps, the openings by
  CAD edge, the ducts and the named walls, and the BLAKE3 of the STEP file: a changed STEP file
  is refused until stage 4 (FS-19).
- The search, the caps, the walk and the file are KoflCraft's crate
  `mesh-flow` (FS-01); `kofl mesh part.flow.toml` makes the same space, with several of them the
  one `--space` names.

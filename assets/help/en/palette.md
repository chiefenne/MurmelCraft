+++
covers = ["window.palette", "search.*"]
related = ["shortcuts", "help", "panels"]
chapter = "getting-started"
+++
The search finds any command, a patch or zone of the tree, a saved view, a section of Settings or a help page, by a few letters typed in any order. Typos are forgiven. A command typed with its values runs at once: `slice z 0.3`.

<!-- more -->

## Finding

Press **S** (or Ctrl + K, which works in a text field too), or click *Search or ask* at the top. Type words in any order: "slice x" finds *Slice normal to X*, "slcie" finds it too. What you chose lately comes first. Arrows choose, Enter runs, F1 opens the help page of the row, Esc closes. A command that does not apply now (nothing selected) is shown grey.

A patch or zone found offers what to do with it: select it, fit the view to it, hide it, or show only it. A saved view goes there at once.

## Typed commands

Type a short verb and its values, and the top row runs it:

- `slice z 0.3` and `clip x 0.5`: a slice or clip plane normal to Z, at an offset
- `threshold 70`, `threshold 0.9 skewness`, `threshold none`
- `view top`, `zoom 2`, `rotate y 90`, `fit outlet`
- `hide outlet walls`, `isolate inlet`, `show all`
- `colour field p`, `render wire`, `iso 0.5 p`
- `open ~/case/foehncraft.vtkhdf`, `export ~/pictures/flow.png`

Any tool also runs by its id with `name=value` pairs: `slice.set axis=y count=3`. A word that fits no field is named under the field.

## The form

Tab on a row opens the form of its tool: every field, filled with the values used last time, the needed ones marked with *. Enter runs it, Esc goes back to the list.

## History

Arrow up on an empty field brings back the lines typed before. The last 200 lines and choices are kept in `search-history.toml` in the settings folder; File ▸ *Clear the search history* forgets them.

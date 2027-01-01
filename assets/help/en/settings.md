+++
covers = ["window.settings", "settings.set_theme*", "settings.set_view_cube*", "settings.set_colors*", "settings.set_agents", "settings.set_memory", "settings.get", "ui.view_cube_settings", "settings.set_tree", "settings.tree*", "settings.set_busy", "settings.busy*", "settings.set_units*", "settings.carry_over"]
related = ["shortcuts", "defaults"]
chapter = "getting-started"
+++
Settings holds the theme (dark, light or following the system), the mesh colours, where the view cube sits, the memory budget for large meshes, and whether agents may drive the window. Each change is saved to settings.toml at once.

<!-- more -->

## Settings

- **Theme**: dark (the default), light, or follow the system.
- **Colours**: the solid mesh colour, patch palette, role and cell-type colours, the quality ramp, clip handles and measurements, each per theme. *Reset colours* goes back to the built-in ones.
- **Units**: the unit each quantity shows in, on the colour bars, in pictures, probes, Properties and plots. Temperature starts in °C, everything else as the file has it. Files and tool calls stay in the units of the file (SI).
- **Model tree rows**: compact (22 points), normal (26, the default) or roomy (32).
- **Busy indicator**: a plain ring (the default) or a beer glass. It shows beside the pointer once work takes longer than half a second, and large in the empty view while a mesh opens. Where the progress is known, the ring or the glass is as full as the work is done; otherwise it turns, or fills, again and again. In the glass, done work gets a crown of foam; work that fails or is cancelled empties a full glass, and the beer turns red. Without *Moves* it stands still while the progress is not known.
- **View cube**: a corner, floating, hidden, or hidden until the pointer comes near.
- **Memory budget**: meshes that need more open as an overview.
- **Let agents drive the window**: `murmel mcp --live` can then call tools in this window, with a badge and a Stop button while one does.

Settings stay when you install another version: at its first start MurmelCraft asks whether to keep them or to start with the built-in ones, and leaves a copy of the old files beside them either way.

The settings folder is shown in the window; set `MURMEL_CONFIG_DIR` to use another.

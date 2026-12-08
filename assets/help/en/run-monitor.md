+++
covers = ["window.run_monitor", "window.runs_open", "window.runs_export", "runs.*"]
related = ["charts", "series", "defaults"]
chapter = "results"
+++
Plot what FoehnCraft runs write (residuals, steps, monitors such as torque, power or heat flow) and compare several runs, each with its own legend entry.

<!-- more -->

## Run monitor

The Run monitor is a window of its own (**Shift + L**, Window menu). It needs no mesh.

- **Open run…** (File menu, or the window's first button) asks for any file of a run: `run.jsonl`, `flow.log` or one of its CSV tables. The whole run folder opens, whichever file you pick. Dropping a run file or folder on the window opens it too.
- What is read: FoehnCraft's run record `run.jsonl` first. It gives the residuals, steps and energy balance of every iteration, written while the run goes on. The CSV tables give the rest (forces, monitors, heat). `flow.log` is read only when a folder has neither, so a log someone sends you opens as well. CSV tables whose `#` lines hold a TOML header and older ones with a `# units:` line are both read.
- A record with several solves (the levels of a grid study) lists each solve as a run of its own, such as *case · solve 2*. A solve that begins while you follow the run joins the list.
- **Runs** lists every run with its label (double-click to rename), a check box to show or hide it, and its own colour and dash.
- **Plots** are stacked on one x axis (iteration or step, or simulated time). Each line sits on the left or the right y axis; each axis is linear or log.
- **Compare runs**: a plot with one quantity colours each run; a plot with several colours each quantity and dashes each run.
- **Follow** reads what the runs append once a second (**F5** reads it now). The zoom stays while new points arrive.
- Drag over a plot to zoom the x range, double-click to show it all; the values under the pointer are listed below.
- **Save…** writes the plots as PNG, SVG or CSV.
- Right-click the plots to keep their layout as your default for the next run.

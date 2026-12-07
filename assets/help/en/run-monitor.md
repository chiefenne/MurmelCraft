+++
covers = ["window.run_monitor", "window.runs_open", "window.runs_export", "runs.*"]
related = ["charts", "series", "defaults"]
chapter = "results"
+++
Plot what FoehnCraft runs write (residuals, steps, monitors such as torque, power or heat flow) and compare several runs, each with its own legend entry.

<!-- more -->

## Run monitor

The Run monitor is a window of its own (**Shift + L**, Window menu). It needs no mesh.

- **Open a run…** reads an output folder, one of its tables or its `flow.log`. Tables are CSV files whose `#` lines hold a TOML header (format, case, and per column its unit and label); older CSV files with a `# units:` line and the text of `flow.log` are read too, so a log someone sends you opens as well.
- **Runs** lists every run with its label (double-click to rename), a check box to show or hide it, and its own colour and dash.
- **Plots** are stacked on one x axis (iteration or step, or simulated time). Each line sits on the left or the right y axis; each axis is linear or log.
- **Compare runs**: a plot with one quantity colours each run; a plot with several colours each quantity and dashes each run.
- **Follow** reads what the runs append once a second (**F5** reads it now). The zoom stays while new points arrive.
- Drag over a plot to zoom the x range, double-click to show it all; the values under the pointer are listed below.
- **Save…** writes the plots as PNG, SVG or CSV.
- Right-click the plots to keep their layout as your default for the next run.

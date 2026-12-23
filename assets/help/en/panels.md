+++
covers = ["window.tree", "window.properties", "window.filter", "window.next_region", "window.previous_region", "ui.tree", "ui.properties", "ui.status"]
related = ["selection", "visibility"]
chapter = "getting-started"
+++
The model tree on the left has three groups under tinted bands: **Model** (the case, added geometries, cutouts, zones, cell types, patches and clip planes), **Results** (slices and surfaces, regions) and **Inspect** (measurements, probes and saved views). Properties on the right shows what is selected; it stays hidden until you click the **i** button in the toolbar (or press P).

<!-- more -->

## Model tree and Properties

- **Show or hide the model tree** and **Show or hide the properties** toggle the panels.
- **Filter the model tree** finds items by name.
- A group's band and a section's header fold it away with a click; the chip counts its rows. The **+** at the end of a header adds to it: one action at once (Add clip plane, Save view), or a menu (slices, iso-surfaces, arrows, streamlines and more; regions; probes).
- Settings sets how tall the rows are: compact, normal or roomy.
- A click selects an item, a double-click fits it in the view, and the context menu (right-click) offers what fits the item: hide, isolate, colour, rename, remove.
- Properties shows counts, bounds, quality and field values of the selection, and of a picked cell or face.
- The status bar shows the cursor's coordinates, the frame time, the GPU and any message.

**Next region** and **Previous region** move the keyboard focus between the title bar, toolbar, model tree, viewport, Properties and status bar.

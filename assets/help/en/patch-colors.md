+++
covers = ["display.color_switch*", "settings.patch_colors*"]
related = ["color-by", "patches", "visibility"]
chapter = "display"
picture = "patch-colors.png"
shot = "shots/patch-colors.json"
+++
Every patch of a mesh has a colour swatch in the model tree. Click the swatch to switch that patch's colour off or on; double-click it to choose another colour. A patch keeps its colour by name, from the surface it was named on to the volume mesh made of it.

<!-- more -->

## Switch colours off

A large patch such as the walls can hide the small inlets and outlets. Click its swatch in the tree (or in the patch panel) to switch its colour off: the swatch turns hollow and the patch is drawn in the plain mesh colour (your mesh colour, else the solid colour), and it leaves the legend. Click again to switch it back on.

Right-click the **PATCHES** heading for **Colour off for all walls** and **All patch colours on**. The palette (Ctrl + K) has the same, and **Switch patch colour off or on** for the selected patches; give them keys in Shortcuts if you use them often.

## Change a colour

Double-click a swatch, or right-click the patch and choose **Colour…**. **Reset colour** goes back to the colour the patch started from.

## Colours by name

A mesh without results opens coloured by patch (right-click **Colour by** in the toolbar to start in another colouring). When a mesh opens, each patch takes:

1. the colour its surface file gives it,
2. else the colour remembered for a patch of that name,
3. else the next colour of the patch palette that no other patch took.

The patches of every surface model you open or edit, and every colour you set on a patch, are remembered by name in `patch-colors.toml` in the settings folder. So the inlet you coloured blue while naming the patches of the STL is blue again on the volume mesh KoflCraft made of it. **Forget remembered patch colours** in the palette clears the list; the patches open now keep their colours.

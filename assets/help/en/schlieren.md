+++
covers = ["schlieren.*"]
related = ["derived", "slices", "surface-values", "export"]
chapter = "results"
picture = "schlieren.png"
shot = "shots/schlieren.json"
+++
Show a compressible result as a schlieren system or a shadowgraph would see it: shocks, expansion fans, shear layers and hot or light gas stand out by their density gradients.

<!-- more -->

## Make the image

Results, Schlieren, **Schlieren image: show or hide** (**Alt + K**), or the tree's **Add schlieren image** button, makes the image. On a 3-D result it is made **along the line of sight**, through the whole volume, as an optical system sees the flow; on a 2-D result (one cell thick) it colours the plane, with the light across it. Press **Alt + K** again to show the field you had before, and once more to show the image again.

Light bends where the refractive index n changes, and in a gas n − 1 = K ρ (the Gladstone–Dale relation). The image shows the part of the density gradient across the light.

## Along the line of sight or on the planes

With **Line of sight** ticked (under the row, in its right-click menu, or **Alt + Shift + K**), each pixel is a ray of parallel light along the view, and the image shows how far the flow bends it: the density gradient across the ray, summed over its whole path through the cells. The view turns orthographic while the image shows, because the light is parallel, and goes back to its projection when you turn it off.

- While you turn or zoom the view, a preview is drawn on the graphics card from a grid of the cells' values.
- Once the view rests, the exact image follows: each ray is summed through every cell it crosses, with the cell's value and gradient, on all processor cores. Image and movie export always use the exact image.
- Walls the light passes on its way in and out, such as a test section's windows, let it through. A body inside the flow, a wall the ray meets between them, blocks it and shows as a black shadow.
- The image's scale is the 99th percentile over the whole flow seen from that direction, so zooming in or out keeps the exposure.
- It needs the cells of the volume: a surface model, or a large mesh open as an overview, shows why under the row (open a region of an overview).

Untick **Line of sight** to colour the walls, the slices, the iso-surfaces and the datum surfaces by the plane's own gradient instead, with the light along the view as a parallel beam. **Light along the view** takes the view's direction again after you turned it.

## What it is made from

- the **density** (density, rho);
- with FoehnCraft's species (`Y_…`), the mixture's K from each species' share: measured values for air, nitrogen, oxygen, hydrogen, helium, argon, carbon dioxide and methane, the others from their atoms;
- without a density, the **temperature** at atmospheric pressure (ρ = p₀ / (R T)), which fits a low-Mach result;
- without either, the field shown when it is a scalar;
- or any scalar field you choose under **Made from** in its right-click menu.

## The looks

- **Exponential** (Quirk and Karni, 1996): white where the flow is calm, darker where the gradient is large. It shows every wave, weak or strong.
- **Knife edge**: grey where the flow is calm, lighter on one side of a gradient and darker on the other, as a knife edge in a real schlieren system cuts the light. Its angle sets which direction shows.
- **Colour**: the hue is the direction of the gradient in the image and the brightness its size, as a colour filter in place of the knife edge shows it. The legend is a colour wheel.
- **Shadowgraph**: the change of the gradient, so a shock draws a dark line beside a bright one.

## Sensitivity

The **sensitivity** k under the row scales the image: larger shows weaker gradients. The gradient is measured against the 99th percentile over the cells, so one strong corner does not wash out the rest. Right-click the line of sight, the sensitivity, the angle or the row to save them as your default (Settings, Your defaults).

## Its own field

The image on the planes is a field named `schlieren`, between 0 and 1 (three components for the colour look); along the line of sight the picture is drawn over the view and the field stays for the planes. It follows the steps of a time series, session files keep how it was made, and image and movie export show it. The density gradient, its size and its Laplacian are also in **Derived fields…**, under Density.

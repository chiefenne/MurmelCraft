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

Results, Schlieren, **Schlieren image: show or hide** (**Alt + K**), or the tree's **Add schlieren image** button, makes the image and colours the walls, the slices, the iso-surfaces and the datum surfaces by it. On a 2-D result (one cell thick) the light goes across its plane; otherwise it goes along the view, as a parallel beam. **Light along the view** takes the view's direction again after you turned it. Press **Alt + K** again to show the field you had before, and once more to show the image again.

Light bends where the refractive index n changes, and in a gas n − 1 = K ρ (the Gladstone–Dale relation). The image shows the part of the density gradient across the light. On a plane it is that plane's own gradient; an image through a whole 3-D flow, summed along the light, is the next stage.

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

The **sensitivity** k under the row scales the image: larger shows weaker gradients. The gradient is measured against the 99th percentile over the cells, so one strong corner does not wash out the rest. Right-click the sensitivity, the angle or the row to save them as your default (Settings, Your defaults).

## Its own field

The image is a field named `schlieren`, between 0 and 1 (three components for the colour look). It follows the steps of a time series, session files keep how it was made, and image and movie export show it. The density gradient, its size and its Laplacian are also in **Derived fields…**, under Density.

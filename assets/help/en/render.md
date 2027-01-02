+++
covers = ["render.*", "window.render*", "window.sky_open"]
related = ["porous", "geometry", "export"]
chapter = "display"
picture = "render.png"
shot = "shots/render.json"
+++
How surfaces are lit and what they are made of: the head light, a studio, a soft box or the outdoors, with an exposure, and materials such as chrome, steel, gold, plastic, ceramic, water or glass for every surface or for one item.

<!-- more -->

## Render settings

- **Light**: the **Head light** keeps the flat look for reading meshes and results; materials show only their colour and opacity there. **Studio** (key, fill and rim soft boxes and a strip light in a grey room), **Soft box** (one large box above a light surround) and **Outdoor** (sky, ground and sun) shade surfaces physically: metal, roughness and a clear coat (GGX, the split sum of Karis 2013).
- **Your own sky…** lights the model with a panorama from a Radiance file (`.hdr`, twice as wide as high): its sky, clouds or room, and its sun with sharp shadows if it has one. It is brought to the brightness of the other lights and stays with the model; **Sun azimuth** turns it. **Show the sky behind the model** puts it in place of the background, in pictures, movies and behind water and glass too. Session files and your defaults remember the file.
- **Exposure** brightens or darkens in stops; **Lights follow the view** keeps them where they are on screen as you orbit, or leaves them with the model.
- **Sun and shadows** (not with the head light): the main light of each environment is a sun you can move, by **azimuth** (round the up axis, negative to the left) and **elevation** (above the horizon). It casts **shadows between the parts** with soft edges as wide as the light is large, and a **shadow on the ground** under the model's lowest point. **Ambient occlusion** darkens the surround's light where something near hides it (from 24 directions, fading with distance; drawn again only when what is shown changes). Shadows, the ground and the occlusion take in everything drawn, added geometries reaching past the mesh too. See-through faces and the porous preview cast no shadow; the porous structure shades its own walls. Results coloured by a field take no shadow.
- **Floor**: a visible floor under the model, across its **Up direction** (X, Y, Z or their opposites; it also sets where the ground and the sun's height are measured from). **Floor height** raises or lowers it, and the material list's **Floor** entry gives it any material. It takes the shadows, fades away seen from below, and is not picked, cut or part of Fit.
- **Smooth shading** (on unless switched off, with every light) blends the normal at each point from the faces meeting there, so a curved surface looks curved; its outline stays as meshed. **Sharp edges from** is the angle above which two faces keep an edge between them (30° unless changed).
- **Material of**: every surface, the porous structure, the geometry, an added geometry or a result with faces (slices, iso-surfaces, streamlines, surface values, datum surfaces, arrows). An item without its own takes every surface's; a change gives it its own. **Material…** in an item's right-click menu opens the panel on it.
- **Presets** give the usual materials in one click: metals and liquids (water, oil, fuel, syrup, milk, liquid metal) bring their own colour, the others keep the item's. **Own colour**, **Metal**, **Roughness**, **Clear coat** and **Opacity** change it further.
- **Clear: bends the light** makes water or glass of it: what lies behind is seen bent through it, the rim mirrors, and the colour deepens with the way through (**Colour depth**). The **Index of refraction** is 1.333 for water and 1.52 for glass. Not with the head light. The liquid of a two-phase result and of SPH particles are in the list too.
- **Ray traced** in Export image and Export movie makes a picture of the same scene with light followed ray by ray: true reflections, soft shadows and any number of clear bodies behind one another.
- Results coloured by a field stay matte, so their colours read as the colour bar says.
- **Save as my default** keeps the light, exposure, the sun and its shadows and the material of every surface for the next start (Settings lists them under the view).
- The panel docks at the right edge; **Detach** moves it into a window of its own, **Dock** or closing that window puts it back.

Tools: `render.set`, `render.material`, `render.status`.

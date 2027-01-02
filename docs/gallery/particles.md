# Gallery: Sprays, particles and liquids

Part of the [gallery](../gallery.md). Drops, particles without a mesh, and the surface of a liquid. How: [post-processing](../post-processing.md#sph-particles), [liquids](../liquid.md).

| # | Picture | How |
|---|---|---|
| 23 | [SPH particles](#sph-particles) | `particles.open` |
| 24 | [Spray parcels](#spray-parcels) | `parcels.open` |
| 25 | [Spray device](#spray-device) | `devices.open` |
| 26 | [Spray charts](#spray-charts) | `charts.open` |
| 27 | [Spray drops as water](#spray-as-water) | material `water` on `parcels`, `ray_traced` |
| 28 | [Liquid thinner than the cells](#thin-liquid) | `liquid.set` `thin` |

<a id="sph-particles"></a>
## 23. SPH particles

About a million particles with no mesh, coloured by speed, and the same particles cut to a slab and coloured by pressure (`particles.open`, `particles.set`; [recipe](../recipes/everyday.md#sph-particles)). The splash is a made-up shape from `murmel bench make --particles`, not a computed flow. Below them a computed one: a column of water that falls on a block, by FoehnCraft's SPH module, as the liquid's surface (`form`) and cut open at a section (`section`).

<p align="center"><a href="../../assets/readme/sph-particles.png"><img src="../../assets/readme/sph-particles.png" width="800" alt="A block of water made of about a million small spheres, seen from above and one side: seven tongues of a splash rise in a ring near its far end, green to yellow and fast at their tips, from a calm dark violet surface; no mesh, the colour bar at the upper left gives the speed up to 5 m/s"></a></p>

<p align="center"><a href="../../assets/readme/sph-slab.png"><img src="../../assets/readme/sph-slab.png" width="800" alt="A thin upright slab cut lengthwise through the same splash with two sharp crests, its particles coloured by pressure from dark blue at the free surface to orange at the bottom under the crests"></a></p>

<p align="center"><a href="../../assets/readme/sph-surface.png"><img src="../../assets/readme/sph-surface.png" width="800" alt="Water as one smooth surface, coloured by speed: a calm dark violet column at the left runs down into a fast green sheet, which hits a block, shoots up as a thin torn wall with threads and round drops above it, and flows on past both sides of the block"></a></p>

<p align="center"><a href="../../assets/readme/sph-section.png"><img src="../../assets/readme/sph-section.png" width="800" alt="The same water cut open lengthwise through its middle, coloured by pressure: dark at the free surface, orange along the floor and in the corner where the water meets the block"></a></p>

<a id="spray-parcels"></a>
## 24. Spray parcels

The droplets of a FoehnCraft spray as shaded spheres over a slice of the gas coloured by speed (`parcels.open`, `parcels.set`).

<p align="center"><a href="../../assets/readme/spray-parcels.png"><img src="../../assets/readme/spray-parcels.png" width="800" alt="Droplets of a FoehnCraft spray in a duct, seen from the top: a stream of small spheres enters at the upper left, slows from about 9 to 4 m/s (yellow to dark purple) and bends down towards the lower wall, over a slice of the gas coloured by speed"></a></p>

<a id="spray-device"></a>
## 25. Spray device

ECN Spray G at 0.4 ms: the injector tip, its hole axes and one plume of droplets (`devices.open`).

<p align="center"><a href="../../assets/readme/spray-device.png"><img src="../../assets/readme/spray-device.png" width="800" alt="ECN Spray G at 0.4 ms in MurmelCraft: a grey cylindrical injector tip at the left with the ring of eight holes on its domed end and short blue hole axes; from one hole a plume of droplets runs to the right inside the faint outline of the 22.5 degree sector mesh, yellow and fast near the tip, slowing through orange and red to dark purple at its wide head about 30 mm downstream"></a></p>

<a id="spray-charts"></a>
## 26. Spray charts

Charts and statistics of a spray run below the view: the liquid mass flow through six datums, with the statistics at the player's step (`charts.open`).

<p align="center"><a href="../../assets/readme/spray-charts.png"><img src="../../assets/readme/spray-charts.png" width="800" alt="The MurmelCraft window with a FoehnCraft spray in a duct seen from the top. Below the view, a chart of the liquid mass flow through six datums over time, each line rising as the spray reaches its datum and settling between 2 and 10 g/s, with a pink cursor at step 150; beside it the statistics at step 150: 7.50 g injected, 4.36 g in the flow, 2.25 g left the domain, 890 mg on walls, 1744 parcels, D32 in the flow 79.9 µm, penetration 760 mm"></a></p>

<a id="spray-as-water"></a>
## 27. Spray drops as water

Spray parcels drawn as true spheres of water, each bending the square
behind it. The cloud is made up to show the drawing. Sky by Poly Haven
(CC0). On `main` since 1.1.0, so it comes with the next release.

<p align="center"><a href="../../assets/readme/gallery/spray-as-water.jpg"><img src="../../assets/readme/gallery/spray-as-water.jpg" width="880" alt="About a hundred clear round drops of different sizes hang in the air over a city square; the buildings appear upside down in each"></a></p>

<a id="thin-liquid"></a>
## 28. Liquid thinner than the cells

The cells of a two-phase result do not say what shape a thread or a drop
thinner than about two cells has. MurmelCraft keeps its volume and, when
asked, paints it orange, so you know which part of the picture to trust.
The jet is a made-up shape. On `main` since 1.1.0, so it comes with the next release.

<p align="center"><a href="../../assets/readme/gallery/thin-liquid.jpg"><img src="../../assets/readme/gallery/thin-liquid.jpg" width="880" alt="A blue water jet breaks up over a blue pool inside a box outline; its smallest drops and threads are orange"></a></p>

# Gallery: Rides and movies

Part of the [gallery](../gallery.md). Time series, rides along the flow and the tour of the window. How: [the ride](../streamline-ride.md), [export](../export.md).

| # | Picture | How |
|---|---|---|
| 29 | [A ride through the junction](#ride) | Shift + F, `ride.set`, `ride.object` |
| 30 | [The splash as a movie](#splash-movie) | `series.open`, `export.movie` `motion` `series` |
| 31 | [Spray series](#spray-series) | `series.open`, `export.movie` |
| 32 | [Slideshow](#slideshow) | the tour |

<a id="ride"></a>
## 29. A ride through the junction

The view flies through the pipe along a streamline with a small jet ahead
of it, and you can stop and look around ([how it
works](../streamline-ride.md)). The movie is made by `export.movie` with
`motion` `ride`. FoehnCraft's run of the [quick start](../quickstart.md)'s pipe junction (a half model, hot water from the branch), coloured by temperature. On `main` since 1.1.0, so it comes with the next release.

<p align="center"><a href="../../assets/readme/gallery/ride.webp"><img src="../../assets/readme/gallery/ride.webp" width="880" alt="A movie from inside a pipe: a small jet plane flies ahead between coloured streamline tubes through a red pipe down into a blue and green one"></a></p>

<a id="splash-movie"></a>
## 30. The splash as a movie

The [water on a block](rendering.md#splash), 21 stored steps from 0.24 to
1 s. Drawn live, as in the window, in about two minutes without a graphics
card. On `main` since 1.1.0, so it comes with the next release.

<p align="center"><a href="../../assets/readme/gallery/splash.webp"><img src="../../assets/readme/gallery/splash.webp" width="880" alt="A movie: a tall column of clear blue water runs down a tank, hits a copper block and shoots up over it in a torn sheet with hundreds of drops, which reach the wall at the far end"></a></p>

<a id="spray-series"></a>
## 31. Spray series

The steps of a FoehnCraft spray run played as a time series (`series.open`, `series.play`).

<p align="center"><a href="../../assets/readme/spray-series.gif"><img src="../../assets/readme/spray-series.gif" width="800" alt="A movie of the FoehnCraft spray in a duct, seen from the top: the stream of droplets grows from the injector at the upper left across the duct towards the lower wall, step by step, over a slice of the gas coloured by speed"></a></p>

<a id="slideshow"></a>
## 32. Slideshow

The seven tour pictures below as one animated WebP, four seconds each.

<p align="center"><a href="../../assets/readme/tour.webp"><img src="../../assets/readme/tour.webp" width="880" alt="A slideshow of the MurmelCraft window, seven slides that change every four seconds, on a FoehnCraft result for KoflCraft's Manifold mesh: the mesh shaded with edges; cell types under a flat clip plane with its drag handles; streamline tubes from the inlet coloured by speed; three speed slices through the box with a smooth vorticity iso-surface; a sphere region of interest cut flat and coloured cell by cell by speed; wall shear stress with two measurements and a probe; banded pressure with contour lines in the light theme"></a></p>

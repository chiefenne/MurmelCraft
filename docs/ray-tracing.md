# Ray-traced pictures and movies

`export.image` with `ray_traced: true`, or *Ray traced* in the Export image
window, follows the light ray by ray in place of taking the live picture:
light from all sides, soft shadows, parts mirrored in one another, and
water, oil and glass as light goes through them, however many lie behind
one another. The picture shows what the window shows: the same view, cuts,
hidden parts, colours, lines, materials, lights, background and overlays.
So liquids and parts can be shown well without another program.

| Value | Default | Meaning |
|---|---|---|
| `ray_traced` | false | Follow the light ray by ray. |
| `rays` | 128 | The rays to each pixel, 1 to 4096. Four times as many halve the grain and take four times as long. 16 are enough for a look, 128 for most pictures, 500 and more for glass behind glass. |

Both can be saved as your default and in presets like every other value of
a picture. `supersample` is not used: every ray takes its own place in the
pixel, which smooths edges as well.

The window makes the picture beside itself: you can go on working, the
Export image window shows how far it is, about how long it still takes, and
*Stop*. An agent's call is answered when the picture is done. A stopped
picture is not written (`EXPORT006`), and a picture of that name from before
stays as it was. One picture is made at a time (`EXPORT007`).

Take a light other than the head light ([`render.set`](tools.md)): with the
head light, the picture is lit by the studio's lights.

## Movies

`export.movie` takes `ray_traced` and `rays` as well (*Ray traced* in the
Export movie window), with every motion: a turn, a clip sweep, a flight, a
ride, or the steps of a time series. A series shows its stored steps and
nothing else: no step is made up between two of them.

Such a movie can take hours, so it is kept frame by frame. A movie that was
stopped, or whose program ended, goes on where it stopped when the same
movie is started again: the same path, view, look and motion, and the same
files with the same content. The frames lie in `<movie>.frames` beside a
`.mp4` or `.gif` and are removed when the movie is whole; with PNG frames
they lie where you asked for them. `movie.json` beside them says what they
show. Is anything else asked for under that name, the movie starts anew and
its old frames go. The answer says with `kept` how many frames were there
already, and the window shows the time left.

## A sky of your own

`render.set` `sky`, or *Your own sky…* in the Render settings panel, lights
the model with a panorama from a Radiance file (`.hdr`, twice as wide as
high, the whole sphere of directions). It lights the live picture and the
ray-traced one alike, and both mirror it.

- **Brightness**: the sky is scaled so that its mean light is that of the
  other lights, since files come in any unit. `exposure` does the rest.
- **Direction**: `azimuth` turns the sky round the up axis until its
  brightest spot lies there. Its height is the file's own. The sky stays
  with the model; `follow_view` keeps it with the view instead.
- **Sun**: a small bright spot is taken out of the sky in the live picture
  and lights as a lamp of its own, with sharp shadows. Ray traced, the sky
  is taken as it is and its bright parts are looked at most often.
- **Shown behind the model** with `sky_behind`; a transparent background
  stays transparent.
- **Kept** by its path in session files and in your defaults. Is the file
  gone, the light is *Outdoor* and the answer names the file.
- Only the Radiance format is read, not OpenEXR. Convert such a file first.
  `SKY001` says what is wrong with a file.

Skies to download under an open licence: [Poly Haven](https://polyhaven.com/hdris)
(CC0), for one.

## What it shows

- **Surfaces** in their materials, as the live picture names them: matte,
  plastic, metal, clear coat, each with its roughness. What one part sends
  on lights the next, so a gold flange shows in itself and colours what
  stands beside it.
- **Clear bodies** (water, oil, glass: [liquid.md](liquid.md#the-look-water-oil-and-glass)):
  bent by Snell's law, mirrored by Fresnel's equations at every face, and
  coloured with the length of the way (Beer and Lambert's law). A liquid
  wets its wall, as in the live picture.
- **Results coloured by a field, and everything painted** (patch colours,
  zones, arrows, lines) in exactly the colours of the live
  picture, whatever the light, so that they read as the legend says. Seen
  through water they are seen through water.
- **Drops**: each spray parcel and SPH particle is a true ball in place of
  the facets of the live picture. In one colour they take a material, so
  drops can be water; coloured by a field they keep the colours of the
  legend.
- **Floor and ground**: the floor in its material; the ground takes the
  shadow and the light the model keeps from it, on a transparent
  background too.
- **Large pictures** are made in tiles without seams, up to 32768 pixels a
  side.

- **Flames, smoke and fog** made from the result's fields (the next part).

## Flames, smoke and fog

`gas.set` (Alt + G; *Add fire, smoke or fog…* in the model tree) shows what
a result says of its gas, in the window and ray traced. Four parts, each
made from one field:

| Part | What it does with light | Found by its name |
|---|---|---|
| fire | gives light in the colour of a glowing body at the temperature there (Planck's law): deep red at 1000 K, orange at 1800 K | `temperature` |
| glow | gives light in a colour of your own: a reaction rate, a flame front, a shock | `heat_release_rate` |
| smoke | takes light away, and sends a little of it on | `soot` |
| fog | sends light on, mostly ahead: drops, steam, mist | `fog` |

A part is absent where its field is at `from`, full at `to`, and grows
between them by `power`. `brightness` 1 (fire, glow) is the light of white
paper from a tenth of the model's longest side; `density` 1 (smoke, fog)
lets 37 % of the light through that length, and Properties
says how many metres that is for the density set (Smoke depth, Fog depth). Brightness and density are choices for
a picture: the result holds a temperature, not how many candles a flame
gives. Nothing else is made up: no flicker, no finer swirls, no smoke that
was not computed.

Limits:

- The gas is drawn from a grid of 2 million cells over the mesh's box, or 12
  million with `detail: fine`. What is finer than that grid is lost.
- Only a ray-traced picture shows the light that flames throw on what
  stands round them, light sent on more than once in thick smoke, and the
  shadow that smoke throws on a surface. The live picture follows light
  sent on once and counts the rest as an even light.
- A clear body inside a gas, or before it, is exact ray traced and close to
  it in the live picture.
- Flames as the only light of a dark scene need many rays (500 and more):
  light given by a gas is found by chance alone.
- Not on the overview of a large mesh (`GAS002`); a region of it works.

How it is done: both pictures follow the same law of emission, absorption
and scattering. The live one walks along each ray in equal steps through the
grid and looks up how much of each lamp's light reaches the place. The
ray-traced one draws where a ray meets the gas by one even upper limit of
its density over the whole grid and throws away the meetings with nothing
(Woodcock's method), then goes on in a direction drawn by Henyey and
Greenstein's formula; the lamps are found as at a surface. Light given is
added up at equal steps along the way. In a picture with fire or glow the
brightest colours fill up each by itself, as on film, so a hot flame turns
yellow and then white. Files: `crates/murmel-engine/src/gas.rs`,
`crates/murmel-render/src/gas.rs`, `gas.wgsl`, `gas_live.wgsl`, `trace.wgsl`.

## What it does not

- Light gathered by a lens or a mirror from a *lamp* on the things behind it
  (the bright lines under a glass) is not drawn: a shadow goes straight
  through a clear body, tinted by it. Bright lines thrown by metal are
  drawn, and are the last to lose their grain.
- See-through faces (an opacity below 1) let the share of rays through that
  they let through in the live picture, and throw that much less shadow.
- Not in the picture: the lines of the blocking editor, the porous
  structure, the marks of a selection and the quick previews while you
  drag. The image along the line of sight (schlieren) is no lit surface
  and comes out as always; the answer then says `ray_traced: false`.
- The live picture mirrors a sky of your own slightly softer than the
  ray-traced one near its sun: what rough metal mirrors of it can differ by
  a few hundredths of the brightness.
- There is no filter over the grain. More rays are the way to less of it.
- A model of more faces than the graphics card takes in one buffer says
  `RENDER007`. Hide the mesh's edges first: each is a shape of its own.

## The method

1. The surfaces the live picture draws, its lines and particles are put into
   a tree of boxes on the processor, with all its threads: each box is cut
   in two where the areas of both halves promise the fewest tests, of 15
   places along its longest side; at most four shapes in a leaf. The tree
   is made for each picture and is not changed afterwards.
2. A compute shader follows one path of light after another from the eye,
   each from its start to its end: at most 200 surfaces, ended by chance
   when it carries little. At each surface it looks for the lamps (soft
   boxes, sun) and goes on in a direction the material prefers, and the two
   ways of finding a lamp are weighed against each other.
3. The pixel's samples are spread over its area, the lamps and the
   directions of the first surface by a jittered grid, each for itself. The
   numbers are plain random numbers.
4. A clear face sends a ray on or back. The first faces send more back than
   the law says, and each counts for less, because a lamp in the mirror is
   far brighter than what lies behind.
5. The light of a pixel is brought to the screen by the same curve as the
   live picture's (Khronos PBR Neutral), the picture's own colours are not.

Calls to the graphics card are cut so that each takes about 60 ms, so the
screen stays alive and Stop is heard. Any graphics card that draws the
window can do it; ray tracing hardware is not used.

A sky of your own is looked up in two ways. For the ray-traced picture, a
direction is drawn from running sums over its rows and columns, so that
bright parts are drawn as often as they give light, and weighed against the
material's own directions. For the live picture, the light on matte surfaces
is nine numbers (spherical harmonics up to the second order), and rough
mirrors take it from six copies blurred beforehand.

Files: `crates/murmel-render/src/trace.rs`, `trace.wgsl`, `bvh.rs`,
`sky.rs`, `sky.wgsl`; `crates/murmel-engine/src/sky.rs`.

## What the tests hold

- Everything white in white light stays white to 0.3 % (the test allows
  1 %): matte, plastic, rough and polished metal, clear coat, glass, frosted
  glass and a floor, in the light of one another. So no light is lost or
  made.
- A glass ball before a grid of lines shows the lines where Snell's law puts
  them, computed for each pixel by itself: on 99 % of the pixels, with an
  index of 1.5 in perspective and of 1.333 in a parallel view. An index 0.1
  off agrees on 56 %.
- A field cut open has the live picture's colours, and a transparent
  background is empty off the model.
- Balls of every kind under a sky of your own, with and without a sun in it,
  are lit alike by the live and the ray-traced picture (within 12 of 255).
- A traced parcel fills the whole of its disc.
- An even gas takes and gives the light the law says, live and ray traced:
  within 1 % for light given and 8 % for smoke. White fog in white light
  stays white to 2 %, and thin fog is lit alike in both pictures (within
  a tenth).
- A stopped movie goes on with the frames it has, and a movie that differs
  in anything starts anew.
- Two halves of a picture are the picture, and a stopped one ends at once.

How long it takes: [performance.md](performance.md).

## Published work it rests on

- J. T. Kajiya, "The rendering equation", SIGGRAPH 1986: paths of light.
- R. L. Cook, T. Porter, L. Carpenter, "Distributed ray tracing", SIGGRAPH
  1984, and R. L. Cook, "Stochastic sampling in computer graphics", ACM
  Transactions on Graphics 5 (1), 1986: samples spread over a pixel, the
  lamps and the lobes by a jittered grid.
- J. Goldsmith, J. Salmon, "Automatic creation of object hierarchies for ray
  tracing", IEEE Computer Graphics and Applications 7 (5), 1987, and
  J. D. MacDonald, K. S. Booth, "Heuristics for ray tracing using space
  subdivision", The Visual Computer 6, 1990: where to cut a box.
  T. L. Kay, J. T. Kajiya, "Ray tracing complex scenes", SIGGRAPH 1986.
- T. Möller, B. Trumbore, "Fast, minimum storage ray/triangle
  intersection", Journal of Graphics Tools 2 (1), 1997.
- B. Walter and others, "Microfacet models for refraction through rough
  surfaces", EGSR 2007, and E. Heitz, "Sampling the GGX distribution of
  visible normals", JCGT 7 (4), 2018: rough metal and frosted glass.
- C. Kelemen, L. Szirmay-Kalos, "A microfacet based coupled specular-matte
  BRDF model with importance sampling", Eurographics 2001, and E. Turquin,
  "Practical multiple scattering compensation for microfacet models", 2019:
  the light facets would lose is given back.
- E. Veach, L. J. Guibas, "Optimally combining sampling techniques for Monte
  Carlo rendering", SIGGRAPH 1995: lamps found in two ways.
- G. Ward, "Real pixels", Graphics Gems II, 1991: the Radiance format.
- M. Pharr, G. Humphreys, "Physically based rendering", 2004, and its
  notes on infinite area lights: directions drawn from a panorama.
- R. Ramamoorthi, P. Hanrahan, "An efficient representation for irradiance
  environment maps", SIGGRAPH 2001: matte surfaces under a panorama.
- B. Karis, "Real shading in Unreal Engine 4", SIGGRAPH 2013 course: rough
  mirrors from copies blurred beforehand.
- J. Arvo, D. Kirk, "Particle transport and image synthesis", SIGGRAPH 1990:
  ending a path by chance.
- M. E. O'Neill, "PCG: a family of simple fast space-efficient
  statistically good algorithms for random number generation", 2014.

- J. T. Kajiya, B. P. Von Herzen, "Ray tracing volume densities", SIGGRAPH
  1984, and N. Max, "Optical models for direct volume rendering", IEEE
  Transactions on Visualization and Computer Graphics 1, 1995: the light in
  a gas.
- E. Woodcock and others, "Techniques used in the GEM code for Monte Carlo
  neutronics calculations", 1965, and M. Raab, D. Seibert, A. Keller,
  "Unbiased global illumination with participating media", 2008: where a
  ray meets a gas.
- L. G. Henyey, J. L. Greenstein, "Diffuse radiation in the galaxy", The
  Astrophysical Journal 93, 1941: the direction light is sent on.
- C. Wyman, P.-P. Sloan, P. Shirley, "Simple analytic approximations to the
  CIE XYZ color matching functions", JCGT 2 (2), 2013: the colour of a
  glowing body by Planck's law.

## Patents

Searched on 2027-01-02: path tracing on graphics cards, trees of boxes and
their traversal, samples for ray tracing, rough surfaces; for the sky:
directions drawn from a panorama, panoramas blurred beforehand, light as
spherical harmonics, a sun found in a panorama.

| Patent | State | What it needs | Here |
|---|---|---|---|
| [US 11,908,065](https://patents.justia.com/patent/11908065), traversal of a tree of boxes (AMD) | filed 2022 | when enough of the rays walked side by side have ended, the rest test more boxes at once | every ray walks alone to its end |
| [US 9,355,492](https://patents.justia.com/patent/9355492), path tracing in waves (NVIDIA) | filed 2013 | the stages of all paths in queues, their memory laid out by field, ended paths replaced by new ones | no queues and no waves: one call follows one path from start to end |
| [US 8,188,997](https://patents.justia.com/patent/8188997), ray tracing with trees of many branches (Mental Images) | filed 2009 | trees made flatter for processors that test several boxes at once, kept leaves, triangles cut for the tree | a tree of two branches; no triangle is cut |
| [US 12,456,251](https://patents.justia.com/patent/12456251), better trees of boxes (Imagination) | filed 2023; its summary read, not its claims | parts of a finished tree taken out and put in elsewhere, with a check for conflicts | the tree is not changed once built |
| [US 11,302,056](https://patents.justia.com/patent/11302056), traversal hardware (NVIDIA) | the claims could not be read | masks and operations in ray tracing hardware | no such hardware is used |
| [US 8,736,610](https://patents.justia.com/patent/8736610), ray tracing systems (Imagination) | the claims could not be read | a resource that collects rays and tests them in groups | rays are not collected |
| [US 11,030,800](https://patents.justia.com/patent/11030800) and [US 10,984,584](https://image-ppubs.uspto.gov/dirsearch-public/print/downloadPdf/10984584), modified multiple importance sampling (Chaos) | filed 2019 | several ways of drawing samples weighed together, one of whose distributions is changed to fit the others so that the whole has less variance | lamps and lobes are weighed as Veach and Guibas published in 1995, each with its own distribution, and none is fitted to another |
| [US 7,091,973](https://patents.justia.com/patent/7091973), light reflected from a distant surround | filed 2003-06-20, so its twenty years are over | samples drawn by the light and the surface together | not used |
| [US 7,952,583](https://patents.google.com/patent/US7952583), quasi-Monte Carlo light transport (Mental Images) | title only | number sequences of low discrepancy | plain random numbers in a jittered grid, as published in 1984 and 1986 |
| US 12,488,532, light probes for path tracing (Intel) | filed 2022 | probes in the scene whose directions are changed towards the light they found | no probes: one fixed table of the file's own brightness |
| US 10,949,956, mirrored light from a panorama and a camera (Google) | filed 2019; the claims could not be read | a part of the mirrored light from a camera's picture, blended with the panorama | no camera's picture |
| US 12,026,829, direction of the light in a picture | filed 2020 | the shadow of the camera's support in the picture | the brightest spot of the panorama |
| US 12,347,020, panoramas sampled by what is visible (NVIDIA) | the page was empty | not known | directions are drawn by brightness alone, never by what is visible |
| EP 1,347,419, light transfer computed beforehand over an object (Microsoft) | filed 2003-03-21, so its twenty years are over | transfer numbers for each point of the object | not used: the nine numbers belong to the sky alone |

US 10,957,095 could not be opened. Nothing was found for the sampling of
visible normals or for giving the facets' light back; both are published in
journals open to all.

For flames, smoke and fog, searched on 2027-01-02: meetings with nothing
and upper limits of a density, fire and glowing bodies in pictures, light
added up along a ray, fog in a live picture.

| Patent | What it needs | Here |
|---|---|---|
| US 10,269,172, split densities (Disney) | the density split into an even part and the rest, each drawn for itself | one density, never split |
| US 9,767,601, light through a gas by ratios (Disney) | the light let through estimated from ratios at random places, or from the rest beside an even part | added up at equal steps |
| US 8,872,826, decoupled walking (Sony Pictures Imageworks) | a table of the gas along each ray made first, then drawn from for the lamps | no table along a ray |
| US 9,262,860, places drawn by the angle to a lamp (Solid Angle) | places along a ray drawn by the angle under which a lamp sees them | places drawn by the density alone |
| US 9,007,393, clear layers and a gas (Mental Images) | the picture's clear layers kept with their depths and a gas walked through between them | no layers: one walk up to the nearest solid surface |
| US 7,245,301, fog from two distances (Microsoft) | fog as thick as the way between the front and the back of its body | the field's own density, step by step |
| US 8,289,327, fire in several stages (Lucasfilm) | a simulation of a fire refined in stages | no simulation |

No claim read covers what is done here. Must not be added without a new
search: an upper limit of a gas's density that changes from place to place,
light of a flame looked for where it is brightest, the methods in this last
table, a distribution of samples fitted to the others', a sky sampled by
what is visible or by what earlier samples found, queues of rays or stages, traversal that changes with how many rays
are left, trees with more than two branches or changed after they are
built, sequences of low discrepancy, and filters over the grain (many are
patented). This is a reading by the developers and no lawyer's opinion.

# Ray-traced pictures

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
  zones, parcels, arrows, lines) in exactly the colours of the live
  picture, whatever the light, so that they read as the legend says. Seen
  through water they are seen through water.
- **Floor and ground**: the floor in its material; the ground takes the
  shadow and the light the model keeps from it, on a transparent
  background too.
- **Large pictures** are made in tiles without seams, up to 32768 pixels a
  side.

## What it does not

- Movies are not ray traced yet (`EXPORT001`). The next step brings them.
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

Files: `crates/murmel-render/src/trace.rs`, `trace.wgsl`, `bvh.rs`.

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
- J. Arvo, D. Kirk, "Particle transport and image synthesis", SIGGRAPH 1990:
  ending a path by chance.
- M. E. O'Neill, "PCG: a family of simple fast space-efficient
  statistically good algorithms for random number generation", 2014.

## Patents

Searched on 2027-01-02: path tracing on graphics cards, trees of boxes and
their traversal, samples for ray tracing, rough surfaces.

| Patent | State | What it needs | Here |
|---|---|---|---|
| [US 11,908,065](https://patents.justia.com/patent/11908065), traversal of a tree of boxes (AMD) | filed 2022 | when enough of the rays walked side by side have ended, the rest test more boxes at once | every ray walks alone to its end |
| [US 9,355,492](https://patents.justia.com/patent/9355492), path tracing in waves (NVIDIA) | filed 2013 | the stages of all paths in queues, their memory laid out by field, ended paths replaced by new ones | no queues and no waves: one call follows one path from start to end |
| [US 8,188,997](https://patents.justia.com/patent/8188997), ray tracing with trees of many branches (Mental Images) | filed 2009 | trees made flatter for processors that test several boxes at once, kept leaves, triangles cut for the tree | a tree of two branches; no triangle is cut |
| [US 12,456,251](https://patents.justia.com/patent/12456251), better trees of boxes (Imagination) | filed 2023; its summary read, not its claims | parts of a finished tree taken out and put in elsewhere, with a check for conflicts | the tree is not changed once built |
| [US 11,302,056](https://patents.justia.com/patent/11302056), traversal hardware (NVIDIA) | the claims could not be read | masks and operations in ray tracing hardware | no such hardware is used |
| [US 8,736,610](https://patents.justia.com/patent/8736610), ray tracing systems (Imagination) | the claims could not be read | a resource that collects rays and tests them in groups | rays are not collected |
| [US 7,952,583](https://patents.google.com/patent/US7952583), quasi-Monte Carlo light transport (Mental Images) | title only | number sequences of low discrepancy | plain random numbers in a jittered grid, as published in 1984 and 1986 |

US 10,957,095 could not be opened. Nothing was found for the sampling of
visible normals or for giving the facets' light back; both are published in
journals open to all.

No claim read covers what is done here. Must not be added without a new
search: queues of rays or stages, traversal that changes with how many rays
are left, trees with more than two branches or changed after they are
built, sequences of low discrepancy, and filters over the grain (many are
patented). This is a reading by the developers and no lawyer's opinion.

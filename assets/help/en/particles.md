+++
covers = ["window.particles*", "particles.*"]
related = ["series", "parcels", "clip"]
chapter = "results"
+++
Particles of an SPH run (smoothed particle hydrodynamics): millions of spheres coloured by speed, pressure or any other field, with or without a mesh.

<!-- more -->

## SPH particles

- **Open SPH particles…** reads one step, `sph/particles_<step>.vtkhdf`. **Open time series…** on the run's folder plays them all.
- **Which**: the fluid, the walls or all; one body alone.
- **Size** 1 makes neighbours touch: the radius is half the particle spacing.
- **Slab** keeps a slice of particles between two planes. It works without a mesh; with one, the clip planes cut the particles too.
- **Fluid as** Surface shows the liquid as a closed, smooth skin that keeps the volume of the particles, in threads, sheets and drops too. The panel states both volumes and the number of pieces. **Detail** makes it finer and slower. Walls stay spheres.
- **Tell thin liquid apart** colours liquid thinner than two particles: its volume is right, its shape is a guess.
- **Material…** makes the surface water, oil, milk or metal, with a solid colour and a light other than the head light (Render settings).
- **Fluid**: of a run with several fluids, the one that shows. Left at all, the liquid is the densest.
- **Section** colours a plane through the liquid with the values between the particles, and takes away one side.
- **Range**: fix it before you play a series, so a colour means the same at every step.

The surface and the section need a three-dimensional run.

With the mesh of a coupled run open, the particles show inside it.

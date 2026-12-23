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
- **Fluid as** Surface shows the liquid as one closed, smooth skin and gives its volume. **Detail** makes it finer and slower. Walls stay spheres.
- **Section** colours a plane through the liquid with the values between the particles, and takes away one side.
- **Range**: fix it before you play a series, so a colour means the same at every step.

The surface and the section need a three-dimensional run.

With the mesh of a coupled run open, the particles show inside it.

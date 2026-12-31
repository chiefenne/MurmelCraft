# The ride along a streamline

The view flies through the mesh along a line the flow takes, stops where
you say and looks around there. Decided by the maintainer on 2026-12-30
(eleven cards); built in three stages: the ride in the window, an object
in front, the movie with a readout.

## Where the method comes from

Published work only:

| Part | Source |
|---|---|
| The eye moves along a streamline and looks at a point further on | MathWorks, *Moving the Camera Through a Scene* ("fly-through" along a stream line of the wind data), in the MATLAB documentation since release 6: <https://www.mathworks.com/help/matlab/creating_plots/example-moving-the-camera-through-a-scene.html>, 2005 copy: <https://atmos.washington.edu/~brodzik/for_yuter/20050614_opt/matlab6/help/techdoc/visualize/chview8.html> |
| Tours through a flow that stop at views | J. Ma, J. Walker, C. Wang, S. Kuhl, C.-K. Shene, *FlowTour: An Automatic Guide for Exploring Internal Flow Features*, IEEE PacificVis 2014: <https://www3.nd.edu/~cwang11/research/pvis14-flowtour.pdf> |
| The frame carried along the way without twist | W. Wang, B. Jüttler, D. Zheng, Y. Liu, *Computation of Rotation Minimizing Frames*, ACM Transactions on Graphics 27(1), 2008 |
| The line | our own streamlines ([post-processing](post-processing.md)) |
| The curve through your own points | E. Catmull, R. Rom, *A class of local interpolating splines*, Computer Aided Geometric Design, 1974; P. J. Barry, R. N. Goldman, *A recursive evaluation algorithm for a class of Catmull-Rom splines*, SIGGRAPH 1988; the centripetal parameter: C. Yuksel, S. Schaefer, J. Keyser, *Parameterization and applications of Catmull-Rom curves*, Computer-Aided Design 43(7), 2011 |
| A camera flown along a spline through set points | NAG, IRIS Explorer reference, 1996 (key cameras as control points, a Catmull-Rom spline between): <https://sites.cc.gatech.edu/scivis/iris/doc/ref/stan/x1622x.htm>; ParaView's camera animation *Follow Path*: <https://docs.paraview.org/en/v5.11.0/Tutorials/ClassroomTutorials/advancedAnimations.html> |
| How far the wall opposite is | J. C. Hart, *Sphere tracing*, The Visual Computer 12, 1996 |

The rest is arithmetic of our own: a Gaussian over the line, held within
the room to the nearest wall; the flow's speed with a floor and a limit on
how fast the view turns; even acceleration between two places.

## What it does

- **The way.** The line at 2000 even steps, smoothed over part of the
  passage width (twice the median distance to the nearest wall). Smoothing
  and the lift of the eye move no point further than 80 % of the way to
  the nearest wall, so the eye stays in the ball round the line that holds
  no wall. Nothing searches the passage for a way: the flow gives it.
- **The pace.** The flow's speed, at least 30 % of the line's mean,
  stretched to the seconds asked for. Where the view would turn faster
  than 90 degrees a second it slows down; a line with many tight bends
  then takes longer than asked for, and the ride says so.
- **The horizon.** Level (the start) or banking. In a vertical passage
  there is no level: the view keeps the frame it came with, carried along
  without twist, and is drawn level again after it.
- **Stops.** A place on the line, the views kept there, each with its
  seconds, and full turns. The head turns, the eye stays; or, a switch of
  each stop, the eye goes round the place.

- **The object in front.** It lies at the place the ride has come to, its
  nose along the way, and leans into the bends by the same angle as the
  view with a banking horizon (at most 37 degrees), also while the horizon
  stays level. The ball round it takes a fifth of the passage width as its
  radius, times the size set; at most 90 % of the room to the nearest
  wall, so no part of it reaches one, and at most 60 % of the way to the
  eye. Its triangles stay on the GPU; a matrix places them, so nothing is
  built again while it flies. The five objects are ours, made from
  formulas (`assets/riders/models.py`).

- **The readout.** The flow's speed, the distance come from the start of
  the line and the value of a field at the place the ride has come to,
  read along the line as its colours are. The field is the one the mesh or
  the line is coloured by; when that is the speed, the pressure, else the
  file's first scalar; or the one you choose. Units are the file's.
- **The movie.** `export.movie` with motion `ride` draws the ride as it is
  set, from its start to its end, the first frame at the one and the last
  at the other. Each stop takes its seconds, also when the ride waits for
  you at the stops in the window. It uses the same timeline as the window,
  so the movie shows what you flew.

## A path of your own

Decided by the maintainer on 2026-12-31 (one card): four kinds, built one
after the other: points you set, ready-made shapes, a curve from a file, a
recorded flight. All four are here.

- **The curve** goes through every point; between two of them it makes no
  loop and no cusp, and moving one bends it only as far as its second
  neighbours. A closed one has no seam. It is flown as it is: nothing
  smooths it, and nothing moves it away from a wall.
- **A click** on a slice, a cut, an inlet or an outlet puts the point
  there. On a wall it goes off it at a right angle, by the share of the
  mesh's size you set, at most two fifths of the way to the wall straight
  opposite. Behind a see-through wall the next solid thing counts; with
  none the point goes just inside the wall.
- **Walls.** The places where the path touches or goes through a wall are
  found at 2000 even steps and marked; nothing is changed for you.
  Nothing proposes a way through a passage either.
- **The pace** is the flow's speed at each place, read in the cells there.
  Outside the mesh, on an overview and without a result the ride goes on
  at the mean, and the readout tells no speed there.
- **The view** follows as on a streamline. The width that sets how far
  behind it is and how large the object gets is the room round the path,
  at most 15 % of the path's length.

### Ready-made shapes

- **A straight line**, **a circle** and **a spiral** are a few values that
  set the points: 2 for a line, 24 for each turn of the others. The curve
  through them is the one above; it stays within two ten-thousandths of the
  radius of a true circle.
- **Their first size.** A circle and a spiral start round everything that
  is there, at 1.9 times the radius of the ball round it, so the ride's
  field of view of 65 degrees holds all of it. A line goes from the middle
  of the first inlet to the middle of the first outlet, or through the
  middle of the model along an axis. It is straight and looks for no way:
  in a bent passage it goes through the wall, and the place is marked.
- **Looking at one place.** The view can look at one place all the way
  instead of ahead: the centre of the shape, or any other. The eye moves as
  it does without it, and the limit on how fast the view turns holds too,
  so a flight close past the place slows down there.

### A path from a file

- **For the same flight again.** `route.save` writes the points as CSV in
  full precision, `route.load` reads them: through another design, or the
  same one next month, the flight is the same to the last bit. A shape is
  written as its points. Stops belong to the ride and are not in the file.
- **A list of points** needs x, y and z in each row. Commas, semicolons,
  tabs or blanks may stand between them, the decimals may have a comma, and
  a row of names picks the columns, as ParaView, Fluent and spreadsheets
  write them. MurmelCraft's own files say the rest in a TOML header, as the
  run tables do.
- **The unit** is the one you give, else the one the file says, else the
  mesh's. A path of quite another size than the model, or far from it, is
  loaded and told (ROUTE005), with the unit that would fit.
- **A CAD curve** is a curve of a STEP file that belongs to no face: a
  sketch or a wire of lines, arcs and splines. Pieces whose ends meet are
  one curve; where three or more meet it ends, as nothing says which way
  goes on. The longest is taken, or the one you choose. It is read exactly
  and becomes points: its ends and corners, then the middle of each piece
  until the path keeps within 0.02 % of its length (the refinement of
  Douglas and Peucker, 1973, with the path's curve in place of the chord).
  A corner of the drawing is rounded by no more than that.

### A recorded flight

- **What is recorded** is where the view is looked at from and the way it
  looks, 30 times a second at most, for up to 10 minutes. You fly as you
  always turn, move and zoom the view: mouse, keys, SpaceMouse, or a click
  on the view cube.
- **The unsteady hand** is taken out of both by a Gaussian over time (0.4
  seconds, a setting; 0 leaves it out), as noise is taken out of any
  measured curve. Towards the start and the end it reaches less far, so
  both stay where they were. More smoothing cuts a tight turn; the flight
  as it was flown is kept in the window until its points change, so another
  value starts from it, not from the smoothed one.
- **Points** are then chosen as for a CAD curve above: the ends and the
  corners, and the middle of each piece until the path keeps within 0.1 %
  of its length. A piece is also halved while the way you looked is more
  than 3 degrees off an even turn from its one end to its other. So a long
  straight flight has few points, and each can be moved like any other.
- **The ride looks as you did.** Each point keeps the way you looked there,
  and between two points it turns evenly. The limit on how fast the view
  turns holds here too. *Look at* changes to the way ahead, the centre or a
  place, and back. A point added later looks as its neighbours do, one
  added with A as the view does.

## Limits

- Of a recorded flight the way is kept, not the time: the ride flies it at
  the flow's pace or evenly, and slows down at a stop, not where you did.
- Turning on the spot leaves one point, with the way you looked last. A
  stop with kept views looks around there.
- The field of view is the ride's, 65 degrees at first and so wider than
  the window's 30: everything looks smaller than when you flew it. *Ride
  settings* changes it.
- The tilt of the horizon is not recorded: it is level or banks, as the
  ride is set.
- A CSV file has places alone, so a recorded flight read back from one
  looks ahead. The session file keeps the ways you looked.
- Where an assembly places its parts is not followed for the curves of a
  STEP file: export the path from the part it is drawn in, or from an
  assembly in which that part lies at the origin.
- A curve that is an edge of a solid is not offered as a path.
- The walls that are marked are those of the open mesh, not of geometries
  added beside it.
- The line of the path is drawn over the picture in the window; pictures
  and movies leave it out.

- The movie keeps the time step shown: it flies through the flow of one
  moment, and does not play a time series meanwhile.
- Pictures (`export.image`, `view.screenshot`) have no readout.
- The object is only for show: it is not picked, measured, cut or part of
  Fit, gives no result and throws no shadow. A file of your own has at
  most 500,000 triangles.

- In a time series the ride follows the line of the step shown (a
  streamline, not the path of a particle through time).
- The room is measured to the wall patches of the mesh, not to geometries
  added beside it.
- On a mesh open as an overview, a line of a streamline set can be ridden,
  a line through a point cannot; the flow's speed is known there only when
  the set is coloured by its own magnitude.

## Patent search (2026-12-30)

Rule: AGENTS.md, "no patented methods". Searched with a web search and
Google Patents; the independent claims were read there to see what is
taken, never for a design. This is an engineer's search, not a legal
opinion. The states are Google Patents' own on that day.

Searches: camera along a streamline; flow visualisation, viewpoint moving
with a particle; virtual endoscopy and vessel fly-through, with flow;
third-person camera following an object with a limit on its turn; tours
with waypoints, stop times and saved views; leaving a camera path to look
round and coming back; flight simulator views, bank and horizon.

| Patent | State | What its independent claims need | Here |
|---|---|---|---|
| [US 7,623,900](https://patents.google.com/patent/US7623900B2/en), camera along a lumen | active to 2028 | a way of segments, each pointed along the group of rays cast to the wall with the largest mean length | no rays, no search for a way: the line of the flow is the way |
| [US 7,853,058](https://patents.google.com/patent/US7853058B2/en), viewpoint in a lumen | expired (fee) | in an endoscopy image of a body: the camera's first direction from the shape of the lumen, turned towards a set direction by a part of the angle between them that varies with the first direction | no body, no image data, no direction from the passage's shape: the direction is the flow's; the horizon alone is levelled, about the view's own axis |
| [US 7,933,395](https://patents.google.com/patent/US7933395B1/en), tours of paths on a map | active to 2029 | in a geographic information system: a path the user defines, thinned to points, the camera's azimuth set at each | no map, no user's path, nothing thinned |
| [US 9,230,365](https://patents.google.com/patent/US9230365B2/en), tours on a map | active to 2031 | in a geographic information system: a geographic markup file parsed into fly-to actions, each with its own time | no map, no markup file |
| [US 8,302,007](https://patents.google.com/patent/US8302007B2/en), its parent | expired | the same with KML | |
| [US 10,564,798](https://patents.google.com/patent/US10564798B2/en), [US 2009/0079731](https://patents.google.com/patent/US20090079731A1/en), navigation wheels | active to 2031 and 2032 | an up/down slider with a rewind control; a round tracking menu with a rewind tool | neither |
| [US 2004/0085335](https://patents.google.com/patent/US20040085335A1/en), spatial and temporal navigation | expired | one drag that leaves a camera surface and then drives a transition | |
| [US 2015/0170403](https://patents.google.com/patent/US20150170403A1/en), flyby of GPS tracks | expired | a moving object placed by GPS data on a map | |
| [US 10,066,956](https://patents.google.com/patent/US10066956B2/en), city navigation | expired | an interest value of buildings | |
| [US 7,470,195](https://patents.google.com/patent/US7470195B1/en), third-person game camera | expired | switching views on game events | |
| [US 2018/0204343](https://patents.google.com/patent/US20180204343A1/en), trajectory in a scene | abandoned | points of free space chosen by the pose of an object in the image | |
| [WO 2020/097343](https://patents.google.com/patent/WO2020097343A1/en), simulation data in VR | ceased | surface textures and a grid for queries | |

Searched again on 2026-12-31 for the object in front: a model carried
along a streamline, its bank from the bend of the way, a chase view behind
an aircraft, an object sized by the room round it.

| Patent | State | What its independent claims need | Here |
|---|---|---|---|
| [US 5,308,022](https://patents.google.com/patent/US5308022A/en), view from a pseudo chase aircraft | expired | tracking data of a real aircraft, delayed in time | |
| [US 7,912,596](https://patents.google.com/patent/US7912596B2/en), vehicle trajectory visualization | active to 2030 | position and speed received from a vehicle, icons of its trajectory and waypoints | no vehicle, no trajectory predicted |
| [US 8,626,434](https://patents.google.com/patent/US8626434B1/en), camera of a navigation system | expired (fee) | the camera's distance from a vehicle's speed and look-ahead | the distance is a setting |
| [US 9,508,002](https://patents.google.com/patent/US9508002B2/en), flyby of GPS tracks | expired (fee) | a moving object placed by GPS data on a map | |
| [US 9,684,993](https://patents.google.com/patent/US9684993B2/en), flight path correction | expired (fee) | a second motion path for an object whose direction is off its first | the object lies along the line as it is |
| [US 12,114,099](https://patents.google.com/patent/US12114099B2/en), camera views in a virtual environment | active to 2042 | a video conference with a camera for each person | |

Searched a third time on 2026-12-31 for the movie and the readout: a
camera's flight along a streamline written as a video, values shown at the
place of the view, a recorded tour that pauses to look round. Two hits
name fluids and animation, [US 11,270,490](https://patents.google.com/patent/US11270490B2/en)
and [US 11,417,043](https://patents.google.com/patent/US11417043B2/en)
(their claims simulate thin films of fluid on an object); the tours are
the map patents above. The readout is a line of text over the picture and
the movie the ride's own frames, so neither brings a method of its own.

No claim read covers a view that moves along a computed streamline.

Searched a fourth time on 2026-12-31 for paths of your own through points:
camera path from control points, spline through key cameras, user-defined
fly-through of a model, editing a camera path, points picked on a surface.

| Patent | State | What its independent claims need | Here |
|---|---|---|---|
| [US 7,933,395](https://patents.google.com/patent/US7933395B1/en), tours of paths on a map | active to 2029 | in a geographic information system: a path the user defines, thinned to points, the camera's azimuth set at each | no map; no azimuth is set at a point |
| [US 11,057,609](https://patents.google.com/patent/US11057609B2/en), virtual viewpoint | active | key frames of a viewpoint made from the images of several real cameras, the way between chosen by a condition | no images of cameras |
| [US 9,070,402](https://patents.google.com/patent/US9070402B2/en), 3D model presentation | active to 2030 | an author's shot along a path, and deciding whether a point another person selects is relevant to it | one person, no such decision |
| [US 9,007,379](https://patents.google.com/patent/US9007379B1/en), preview of a camera path | active to 2032 | an analog device changes how fast images already shown along a path come, then they are rendered again | no such device |
| [US 10,217,282](https://patents.google.com/patent/US10217282B2/en), path on a sphere | active to 2029 | segmented image data, a path on a virtual sphere round it | neither |
| [US 11,250,617](https://patents.google.com/patent/US11250617B1/en), virtual camera device | active to 2039 | the physical place and path of a device you hold | no tracked device |
| [US 10,902,676](https://patents.google.com/patent/US10902676B2/en), path in a video scene | active | control points from events in the video of several cameras | none |
| [US 11,831,852](https://patents.google.com/patent/US11831852B2/en), virtual viewpoint | active | telling how fast the view changes between key frames at different times | no key frames in time |
| [US 10,063,790](https://patents.google.com/patent/US10063790B2/en), cameras along a track | active to 2036 | a row of real cameras | none |
| [US 8,098,245](https://patents.google.com/patent/US8098245B2/en), guided traversal | active to 2030 | a potential field that leads the way | nothing leads: you set the points |
| [US 11,494,984](https://patents.google.com/patent/US11494984B2/en), anatomical atlas | active to 2036 | a flight path in an atlas of the body | none |
| [US 8,902,233](https://patents.google.com/patent/US8902233B1/en), animation splines | active to 2029 | knots of coupled animation variables | none |
| [US 10,373,376](https://patents.google.com/patent/US10373376B2/en), [US 6,154,723](https://patents.google.com/patent/US6154723A/en) | expired | | |

Searched a fifth time on 2026-12-31 for ready-made shapes: a camera on a
circle or a helix round a model, turntable animations, a view that keeps
looking at one place while it moves.

| Patent | State | What its independent claims need | Here |
|---|---|---|---|
| [US 8,686,995](https://patents.google.com/patent/US8686995B2/en), path planning at street level | active to 2031 | a path along a series of points where panoramic photos were taken, along a street, round the models of buildings in the way, the camera facing the target | no photos, no street, nothing in the way is avoided |
| [US 6,384,820](https://patents.google.com/patent/US6384820B2/en), moving scenes for depth | claims read in the Patent Office's copy | two views a small offset apart, shown in turn so that depth is seen | no switching between two views |
| [US 8,384,713](https://patents.google.com/patent/US8384713B1/en), lightweight 3D display | claims read in the Patent Office's copy | a series of pictures of a model with mark-up code that turns them, handed to another application | neither |

Orbits and turntables are common in CAD and rendering programs, a circle
and a helix are school geometry, and looking at a fixed point is the
"look at" transform of every graphics library.

Searched a sixth time on 2026-12-31 for paths from files: importing a
camera path, a CAD curve as a camera path, one path flown through several
designs.

| Patent | State | What its independent claims need | Here |
|---|---|---|---|
| [US 11,622,099](https://image-ppubs.uspto.gov/dirsearch-public/print/downloadPdf/11622099), camera path information | claims read in the Patent Office's copy | a camera path with the position, the view direction and the time of a moving image for each frame, made from its key frames and handed to another apparatus, or taken from one, for pictures of a virtual viewpoint | a list of places: no direction, no time, no frames, no key frames |
| [US 8,350,848](https://image-ppubs.uspto.gov/dirsearch-public/print/downloadPdf/8350848), lightweight 3D display | claims read in the Patent Office's copy | pictures of a model taken at points round it and stored, to be shown in turn | neither |

A path from a file is common: Autodesk InfraWorks 2016 imports points
[as a camera path](https://help.autodesk.com/cloudhelp/2016/ENU/InfraWorks-UserHelp/files/GUID-206B0288-4795-47B7-8F9A-2EC3DCB8788A.htm),
and animation programs let a camera follow an imported curve. The file has
places alone, on purpose: see the first row.

US 7,623,900 above stays away as before: no path is searched for. US
[10,685,679](https://patentimages.storage.googleapis.com/0d/cb/48/32a8dc321c5b9f/US10685679.pdf)
came up in several searches: its claims need a template, chosen among
several, of how the view changes its place about a target that itself moves
along a path; here the place looked at stands still. No claim read covers a curve through points a person sets, flown
with the ride above.

Searched a seventh time on 2026-12-31 for the recorded flight: recording a
walk or flight through a model and playing it back, smoothing a recorded
camera path, a camera path from the movement of the view.

| Patent | State | What its independent claims need | Here |
|---|---|---|---|
| [US 6,480,191](https://patents.google.com/patent/US6480191B1/en), [RE39,830](https://patents.google.com/patent/USRE39830E1/en), recorded walkthrough narratives | expired | electronic documents shown in a three-dimensional environment and a recorded narrative of them, stored for playback | |
| [US 10,289,289](https://patents.google.com/patent/US10289289B2/en), authoring of views and paths | active to 2036 | an authoring panel with indicators and a navigation panel with thumbnails beside the main window, an authored view made automatically | neither panel, no thumbnails |
| [US 10,030,979](https://patents.google.com/patent/US10030979B2/en), [US 10,655,969](https://patents.google.com/patent/US10655969B2/en), navigation path | active to 2036 | a way through a captured model of a building, determined between two places from waypoints and their views | nothing is found: the way is the one you flew |
| [US 9,786,097](https://patents.google.com/patent/US9786097B2/en), modes of navigation | active to 2033 | orbit, floor plan and walking, and a transition between them that speeds up and slows down | no such modes |
| [EP 2 391 990](https://patents.google.com/patent/EP2391990A2/en), model from a portable device | ceased | a 3D model made from what a carried device recorded | the model is there already |
| [US 11,622,099](https://image-ppubs.uspto.gov/dirsearch-public/print/downloadPdf/11622099), camera path information | see above | position, direction and time for each frame, made from key frames and handed to another apparatus | no time and no frames are kept, there are no key frames, and the file written has places alone |

[US 9,007,379](https://patents.google.com/patent/US9007379B1/en) (new times
for images already shown, set with an analog device) and
[US 11,250,617](https://patents.google.com/patent/US11250617B1/en) (the
physical path of a device you hold) came up again and stay away for the
reasons above: nothing is timed anew, and a SpaceMouse does not travel.
Recording how the view moves is old and common: Autodesk Navisworks
[records navigation in real time](https://help.autodesk.com/cloudhelp/2015/ENU/Navisworks/files/GUID-CDD4DCEF-AE0B-4727-A24A-03A9C662F1AE.htm),
Cinema 4D [records a virtual walkthrough](https://help.maxon.net/c4d/r21/us/html/TOOLVW-VW_RECORD.html).
A Gaussian over time is textbook signal processing. No claim read covers a
smoothed recording of the view's own movement.

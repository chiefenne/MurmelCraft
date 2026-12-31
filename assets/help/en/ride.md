+++
covers = ["ride.*", "window.ride"]
related = ["route", "streamlines", "views", "spacemouse"]
chapter = "results"
+++
Fly through the mesh along a streamline, stop where you like and look around there. The view stays off the walls, because the flow leads the way.

<!-- more -->

## Get on and off

- **Shift+F** rides the longest line of the current streamlines; without any, a set is added first. **Esc** gets off and brings your earlier view back.
- Right-click a streamline and choose **Fly along this line**, or right-click a slice or an opening and choose **Fly through this point**.
- For a way of your own, set its points in the **Flight path** window (**Alt+F**).
- The ride has a bar under the view: fly or stand, a slider along the way with a mark for every stop, the speed and the views.

## Look around

- Drag in the view to turn your head, also while it flies; let go and it turns back. The SpaceMouse turns the head too.
- **V** changes between the view from behind and the one from the nose, **B** between a level horizon and leaning into the bends.

## Stops

1. Fly to the place and press **X** (**Stop here**).
2. Turn your head and press **K** (**Keep this view**). Keep as many as you like; each has its own seconds.
3. **U** adds a full turn.

The ride turns from view to view, back to the way ahead, and goes on by itself. **Space** stands still at any time. Tick **Wait at every stop** in the ride's settings to go on only when you press **Space**. A stop can also circle the place instead of turning on the spot.

Drag a stop's mark along the slider to move it; right-click it for its seconds, its views and to remove it.

## The object in front

A small jet flies ahead of you. **Object** in the bar changes it: another of the five, its size, colour and material, or **Choose a file…** for an STL or STEP file of your own. A new file asks once which way its nose points and which way is up. **O** shows or hides the object; from the nose it is never drawn.

Files in the folder `riders` of the settings folder are listed by themselves.

## Readout and movie

- The line below the view tells the speed of the flow, the distance come and a field's value there. **N** shows or hides it; **Ride settings** chooses the field.
- **Ride settings ▸ Movie of the ride…** opens the movie window with the motion **Along a streamline**. The movie flies the whole ride with its stops, each for its seconds, and the window tells how long it gets.

## Good to know

- The object fits the passage: it gets smaller where the walls come close. It is only for show, so it is never picked, measured or cut, and it throws no shadow.

- The ride goes as fast as the flow, never below 30 % of its mean, stretched to the seconds you set. Tight bends slow it down.
- The walls look as you set them. Solid walls show the shape of the passage best.
- The ride and its stops are kept in the session file. In a time series it follows the line of the step shown.

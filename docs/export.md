# Exporting pictures and movies

Pictures of the view for reports, slides and posters, and movies: the
view rendered offscreen at the size you choose, with the colour legend
and the axis triad drawn over it. Decided by the maintainer on cards
(2026-11-24): the legend and the axes are each optional, the background
can be transparent, lines, legend and text grow with the scale so a 2x
picture looks like the window ("same look as on screen"), PNG frames and
GIF are written by MurmelCraft itself and MP4 by the system `ffmpeg`, and
a flight through saved views eases into each view and can hold there.
A movie of a time series (motion `series`, D268) plays the steps of the
series opened with `series.open`, the camera still.

| Where | How |
|---|---|
| Window | File, "Export image…" (Ctrl + Shift + E, Cmd + Shift + E on macOS): size, resolution, legend, axes, transparent background, then Export… asks for the file. "Export movie…" (Ctrl + Shift + M): motion, length, frame rate, format, size and overlays; the movie is made in the background with a progress bar and Cancel. |
| CLI | `murmel call export.image --input '{"path": "view.png", "scale": 2}'` after opening a mesh in the same session (`murmel run --script`), see below; `export.movie` the same way. |
| MCP | the same tools; the files must lie below a write root ([mcp.md](mcp.md)). Over the live bridge a movie is made in the window's background and must end within two minutes (`LIVE002`); the headless server has no such limit. |

## `export.image`

| Field | Default | Meaning |
|---|---|---|
| `path` | (required) | The PNG to write. |
| `scale` | 1, or the height over the viewport's height | Pixels per point of the window. Without `width` and `height` the picture is the viewport times the scale. Lines, legend and text are drawn this many times their size in the window. 0.25 to 8. |
| `width`, `height` | the viewport times the scale | Pixels, up to 32768 a side (past 8192 drawn in tiles, below; a movie's frames up to 8192). One side alone keeps the viewport's aspect. The camera frames the view by its height, so a wider picture shows more at the sides. |
| `legend` | true | The colour legend, top left: the swatches of patches, roles, cell types or zones, or the colour bar of quality (later field values) with nice ticks (Heckbert, Graphics Gems 1990). |
| `axes` | true | The axis triad, bottom left, X red, Y green, Z blue. |
| `time` | false (`export.movie`: true for motion `series`) | The time and step of the open time series' step shown, bottom right in a panel like the legend's: `t = 0.25 s · step 50`, or `Step 50` when the run gives no time. Nothing without a series. The window's export windows show the box while a series is open, on by default. |
| `background` | `theme` | `theme`: the theme's viewport gradient, as in the window. `transparent`: no background, alpha 0 where nothing is drawn; the silhouette's soft edge keeps the faces' colour. `solid`: one colour, `color`. `gradient`: your own gradient from `top` to `bottom`, turned by `angle`. |
| `color` | `#FFFFFF` (the `[export] solid` token) | `background: solid`: its colour, `#RRGGBB`. |
| `top`, `bottom` | the theme's viewport gradient | `background: gradient`: the first and the last colour. |
| `angle` | 0 | `background: gradient`: its direction in degrees, clockwise from top to bottom (90: left to right, 45: top left to bottom right corner). |
| `transparent` | – | The older spelling: `true` is `background: "transparent"`; `false` turns a transparent default or preset back to the theme's gradient. |
| `preset` | none | One of your presets (`export.preset_save`), laid over your defaults and under this call's own values. |
| `line_width` | the scale (at least 1) | Edge width in pixels, 1 to 32. |
| `dpi` | none (300 with a print size) | Resolution stored in the PNG (pHYs), so a 3000-pixel picture at 300 dpi prints 10 inches wide. |
| `supersample` | 1 | 2 or 3: each pixel is the mean of 2 × 2 or 3 × 3 rendered pixels, taken in linear light, for smoother edges and thin lines (on top of the renderer's 4x multisampling). The picture keeps its size; it takes 4 or 9 times the rendering. |
| `ray_traced` | false | Follow the light ray by ray in place of the live picture ([ray-tracing.md](ray-tracing.md)); `export.image` only, `supersample` is not used then. |
| `rays` | 128 | `ray_traced`: the rays to each pixel, 1 to 4096. |
| `paper` | none | A print size by name: `a5`, `a4`, `a3`, `a2`, `letter`, `tabloid` pages, or `column` (85 mm) and `two_columns` (178 mm), the widths journals print figures at, with the view's aspect. |
| `landscape` | false | `paper` turned, wider than high. |
| `format` | png | `png`, `jpeg`, `tiff` or `webp`: the file type when `path` has no picture extension (the type's extension is added: `view` becomes `view.tif`). The extension of `path` wins: `.png`, `.jpg` or `.jpeg`, `.tif` or `.tiff`, `.webp`, in any case. |
| `jpeg_quality` | 90 | 1 to 100, the quality of a JPEG. |
| `recipe` | true | Keep the recipe (this look, the view and the mesh's file name) in the file, for `export.restore_view`. |
| `print_width`, `print_height`, `print_unit` | none, none, `mm` | Your own print size in `mm` or `in` (1 to 2000 mm); a missing side keeps the view's aspect. |
| `theme` | the session's | `dark`, `light` or `system` for this picture only. |
| `title` | none | A title over the picture, without a panel; the placeholders below are filled in. |
| `title_at`, `title_size` | `top`, 18 | Where the title sits and its size in points. |
| `texts` | none | Up to 16 texts of your own: `{"text": "Re 167\nlaminar", "at": "right", "size": 12, "color": "#000000", "opacity": 0.8, "panel": true}`; only `text` is needed. A text may hold several lines. |
| `timestamp` | false | The date and time of the export, in the computer's time zone, in a panel. |
| `timestamp_format` | `iso` | `iso` 2026-12-13 14:05, `long` 13 December 2026, 14:05, `date` 2026-12-13, or `custom` with `timestamp_pattern`. |
| `timestamp_pattern` | none | `timestamp_format: custom`: a strftime pattern such as `%d.%m.%Y %H:%M` (jiff's, see below). A pattern that cannot be written says `EXPORT001` before anything renders. |
| `timestamp_at` | `bottom_right` | Where the timestamp sits. |
| `legend_at`, `axes_at`, `time_at` | `top_left`, `bottom_left`, `bottom_right` | Where the legend, the axis triad and the series' time sit. |
| `legend_orientation` | `vertical` | `horizontal` lays the colour bars down, 200 points long with the ticks under them, and stacks the legends; categories go in one row. |
| `logo` | none | A PNG or SVG file drawn as a logo. SVG text is not drawn (convert it to paths); pictures an SVG names by path are not read. Up to 64 MB; `EXPORT010` when it cannot be read. |
| `logo_at`, `logo_size`, `logo_opacity` | `top_right`, 12, 1 | Where the logo sits, its width in percent of the picture's width (1 to 50; the height keeps its aspect), its opacity. |
| `watermark` | none | A watermark's text, with the placeholders below. |
| `watermark_logo` | false | The logo is the watermark (and is not drawn at `logo_at`). |
| `watermark_mode` | `diagonal` | `diagonal`: repeated across the picture, turned 30 degrees, under every other overlay; `corner`: once at `watermark_at`, stacked like the other overlays. |
| `watermark_at`, `watermark_size`, `watermark_opacity`, `watermark_color` | `bottom_right`, 48, 0.15, the theme's text | The corner watermark's place; the text's size in points; the opacity; the text's colour. |
| `overlay_scale` | 1 | The size of the legend, the triad and every text, times the scale: 0.5 to 3. |

The view, the colouring, the clip planes and the hidden items are the
session's; the export changes nothing (it is no undo step).

### Print sizes, tiles and supersampling

Decided by the maintainer on cards (2026-12-13, "Print size plus
presets", "Tiles up to 32768 px", "1x, 2x, 3x choice"). A print size
(`paper` or `print_width`) sets the pixels in place of `width` and
`height`: millimetres / 25.4 × dpi, with 300 dpi when no `dpi` is given,
and the scale becomes dpi / 72 unless given, so a 12-point legend prints
12 points high. A5 at 300 dpi is 1748 × 2480 pixels.

A picture larger than one render (8192 pixels a side, or 8192 / k when
supersampled) is drawn in tiles: bands of 512 rows, each in tiles of at
most one render. Every tile renders the whole view through an off-axis
projection of its part, the background gradient runs over the whole
picture, and the overlays are laid out for the whole picture and drawn
on each band, so the tiles meet without a seam (a render test lays four
tiles side by side and compares them with the whole picture). The bands
are streamed into the PNG, so memory stays at one band (32768 × 512
pixels, 64 MB) whatever the picture's size. The result says how many
renders it took (`tiles`).

### File types and the recipe

Decided by the maintainer on cards (2026-12-13, "PNG, JPEG, TIFF, WebP"
and "Recipe + restore view").

| Type | Sizes | Transparent | Written | Recipe kept in |
|---|---|---|---|---|
| PNG | up to 32768 px a side | yes | band by band | an iTXt chunk `murmelcraft-recipe` |
| TIFF | up to 32768 px a side (a file stays under 4 GB, else `RENDER004`: write a PNG) | yes (RGBA, unassociated alpha); an opaque picture is RGB | band by band, one strip a band, Deflate with the horizontal predictor | `ImageDescription` (non-ASCII as JSON `\u` escapes) |
| JPEG | up to 16383 px a side | no (`EXPORT001`: pick a background, or another type) | whole, in memory; `jpeg_quality`, dpi in the JFIF header | COM segments after the JFIF header |
| WebP | up to 16383 px a side (WebP's limit) | yes | whole, in memory, lossless | its XMP, as `murmel:recipe` |

The size and transparency are checked before anything is drawn. The
recipe is JSON: `format` `murmelcraft.picture-recipe`, `version` 1,
`program`, `made` (the export time with its offset), `mesh` (the file
name), `pixels`, `look` (the values that differ from the built-in ones;
the logo by its file name) and `camera` (target, distance, yaw, pitch,
roll, projection, field of view). It holds no folder: a picture shared
with others does not tell where your files are. `recipe: false` leaves
it out.

`export.restore_view` (`path`) reads the recipe of a picture, sets the
camera as it was, and answers with the look (ready for `export.image`
or the window, without the logo: pick it again), `logo` (its file name),
`mesh` and `same_mesh` (whether that mesh is open now). In the window:
File ▸ Export ▸ Restore view from picture…, which also opens Export image
with the picture's look. `EXPORT011` when the file holds no recipe (not
exported by MurmelCraft, exported with `recipe: false`, or changed by a
program that dropped it). An undo step, like `view.set_camera`.

### Preview, frame guide and quick commands

Decided by the maintainer on cards (2026-12-13, "Frame guide + thumbnail"
and "Both commands").

- **Thumbnail.** The Export image window shows the picture its look makes,
  at most 240 points a side: the same view, background, overlays, texts,
  logo and watermark, all scaled down with the picture so each keeps its
  share of it. It is drawn again when the look, the view or the viewport
  change (at most five times a second) and every two seconds. Print size
  gives only its pixels, and supersampling is left out. Agents get the
  same picture from `export.preview` (`max_side` 16 to 1024, 320 by
  default; a PNG in base64, `png_base64`, with the full picture's size).
- **Frame guide.** While the window is open the viewport outlines the
  part of the view the picture shows. A picture frames the view by its
  height, as the viewport does, so a narrower picture shows the middle
  and the sides are dimmed; a wider one shows more at the sides than the
  viewport, and a note says so.
- **Export again** (File ▸ Export, Ctrl + Alt + E; Cmd + Option + E on
  macOS) writes the last picture exported from the window once more,
  with the window's look as it is now, beside the last file: `name-2.png`,
  `name-3.png`, never over a file. Before any export it opens the window.
- **Copy the view with the export look** (Edit, Ctrl + Alt + C) puts the
  picture of the window's look on the clipboard at its size, up to 8192
  pixels a side (larger looks are scaled down). Your defaults are the
  look until the window has been opened. The plain Copy view (Ctrl +
  Shift + C) stays as it was.
- Both keys can be changed in Shortcuts, with the usual clash warning.

### Texts, timestamp and places

Decided by the maintainer on cards (2026-12-13, "Title + text with fields",
"Export time, formats" and "Anchors, legend turn, size"). The eight places
are `top_left`, `top`, `top_right`, `left`, `right`, `bottom_left`,
`bottom`, `bottom_right`. Overlays at one place stack away from its edge,
16 points in from the picture's edges, in this order from the top: the
title, your texts, the timestamp, the legend, the time, the triad (at a
bottom place the last of them sits at the edge, so the triad keeps its
corner). A stack in the middle of the top or bottom edge moves clear of
the corner stacks it would cover. Without any of these values a picture
looks as before: legend top left, triad bottom left, time bottom right.

A logo is read once per picture or movie: a PNG of any colour type is
resampled to its width with a box filter in premultiplied alpha (so no
dark fringe), an SVG is drawn at that width by resvg (Apache-2.0 OR MIT,
tiny-skia BSD-3-Clause). Over MCP (`murmel mcp`) the logo comes from the
call's own `logo` only, checked against the read roots: a logo your
defaults or a preset name is a path in settings.toml the server cannot
check, so it is left out.

A title, text or watermark takes these placeholders, filled in for each picture (each
frame of a movie):

| Placeholder | What |
|---|---|
| `{date}`, `{time}`, `{datetime}` | The export's date, time and both (2026-12-13, 14:05). |
| `{file}` | The mesh file's name. |
| `{field}` | The legend's title: the field or measure shown. |
| `{step}`, `{sim_time}` | The step of the open time series and its simulated time. |

Other braces stay as written. The time zone and the timestamp's patterns
come from jiff (Unlicense OR MIT): `%Y` year, `%m` month, `%d` day, `%-d`
day without a leading zero, `%B` month name, `%H:%M` hours and minutes,
`%Z` the time zone's abbreviation. In the window the section "Texts and
layout" holds all of these, with a preview of the timestamp.

### Defaults and presets

Decided by the maintainer on cards (2026-12-13): every value of the look
above (size, background and its colours, theme, legend, axes, time, dpi,
line width, texts, timestamp, places, overlay size, logo, watermark,
print size and supersampling) can be your default, and named presets keep whole looks. A
picture's look is laid together from four layers, each replacing what the
one below says: the built-in values, your defaults (`[defaults.export]`,
`settings.set_default {"kind": "export", "values": {…}}`, or right-click
any value in the Export image or Export movie window, "Save as default"),
the preset the call names (`preset`), then the call's own values.

| Tool | What |
|---|---|
| `export.preset_save` | `{"name": "Paper 300 dpi", "values": {"background": "solid", "dpi": 300, "width": 3508}}` keeps a preset in settings.toml as `[export_presets."Paper 300 dpi"]`; a preset of the same name is replaced; at most 64. Values out of range are refused (`EXPORT001`). |
| `export.preset_list` | Your presets with their values. |
| `export.preset_delete` | `{"name": "…"}`; `EXPORT009` when there is none. |

Both export windows list the presets (picking one fills the window with
its values), keep the window's look under a new name, and delete the one
picked. The windows start from your defaults when they first open.

A 4K picture of a session from the command line:

```sh
cat > shot.json <<'JSON'
[
  {"tool": "session.load", "input": {"path": "rotor.murmel"}},
  {"tool": "export.image", "input": {"path": "rotor-4k.png", "width": 3840, "height": 2160, "dpi": 300}}
]
JSON
murmel run --script shot.json
```

## `export.movie`

With `ray_traced` and `rays` each frame is a ray-traced picture, and a
stopped movie goes on where it stopped
([ray-tracing.md](ray-tracing.md#movies)).

Every frame is rendered as `export.image` renders a picture, with the same
`width`, `height`, `scale`, `background` (with `color`, `top`, `bottom`,
`angle`), `legend`, `axes`, `time`, `transparent`, `line_width`, `theme`
and `preset`, laid over your defaults the same way (an MP4 has no
transparent background); `time` is on by default for motion `series`, so
each frame names its step. The camera, the clip planes and the theme go back as they
were; the movie is no undo step.

| Field | Default | Meaning |
|---|---|---|
| `path` | (required) | A `.mp4` or `.gif` file, or a folder for PNG frames (`frame-00001.png`, …), made if missing. |
| `format` | from the path | `mp4`, `gif` or `png`. |
| `motion` | (required) | `orbit`: the camera turns about the vertical axis through its target. `clip`: a clip plane sweeps through the mesh. `views`: the camera flies through saved views. `series`: the steps of the open time series one after the other (`series.open`), the camera still; the step shown before the movie is shown again after it. `ride`: the ride along a streamline as `ride.set`, `ride.stop`, `ride.keep` and `ride.object` say ([streamline-ride.md](streamline-ride.md)), from its start to its end, each stop for its seconds; without a ride `RIDE001`. Its length is the ride's own (`seconds_total` of `ride.set`). |
| `fps` | 30 | Frames a second, 1 to 60. A GIF times frames in hundredths of a second, so it plays at most 50 (the result says the rate it plays at). |
| `seconds` | 6 | `orbit` and `clip`: the length. At most 36000 frames (20 minutes at 30). |
| `degrees` | 360 | `orbit`: the angle. A whole turn leaves out the last frame, which equals the first, so a looping movie does not stutter. |
| `plane` | the current one | `clip`: the plane, counted from 1; it is switched on for the movie. |
| `from`, `to` | the ends of the plane's slider | `clip`: offsets along the plane's normal from the centre of the mesh's bounds, from where the plane cuts nothing to where it cuts everything. `series`: the first and the last step (default the series' first and last; `to` before `from` plays backwards); a step the series lacks is refused (`SERIES003`). |
| `views` | all, in the order they were saved | `views`: the names of two saved views or more. |
| `hold` | 0.5 | `views`: seconds at each view (at least one frame). `series`: seconds each step shows, default one step at the player's rate (4 steps a second: 0.25 s). |
| `travel` | 2 | `views`: seconds of each flight; it eases out of one view and into the next (smoothstep in time, shortest-arc rotation, as the window's view flights). |
| `readout` | as the ride says | `ride`: draw the speed, the distance come and the field's value there, bottom centre. |

The fields of another motion are refused (`TOOL002`), so a mistyped call
is not silently another movie.

| Format | Written by | Notes |
|---|---|---|
| PNG frames | MurmelCraft (`png`, MIT OR Apache-2.0) | Lossless; for editing or your own encoder. Transparency kept. |
| GIF | MurmelCraft (`gif`, MIT OR Apache-2.0, with `color_quant`, MIT) | Loops; up to 256 colours a frame (NeuQuant when a frame has more); transparency is one bit (soft edges become solid). |
| MP4 | the `ffmpeg` installed on the machine | H.264 (x264 at CRF 18, else Apple's VideoToolbox, else ffmpeg's MPEG-4 part 2), yuv420p tagged BT.709, the index at the front so it plays while it loads. No transparency; an odd side loses one pixel (H.264 needs even sides). |

MurmelCraft neither links nor ships ffmpeg; it runs the program and pipes
the frames to it. It looks for `MURMEL_FFMPEG` (the path of the program),
then `ffmpeg` on the PATH, in `/opt/homebrew/bin` and in `/usr/local/bin`
(a Mac app started from the Finder does not see the shell's PATH). Without
one the call fails with `EXPORT002`; on macOS `brew install ffmpeg`.

A turn, a flight and a time series from the command line:

```sh
cat > movie.json <<'JSON'
[
  {"tool": "session.load", "input": {"path": "rotor.murmel"}},
  {"tool": "export.movie", "input": {"path": "rotor-turn.mp4", "motion": "orbit", "seconds": 8, "width": 1920, "height": 1080}},
  {"tool": "export.movie", "input": {"path": "rotor-tour.gif", "motion": "views", "hold": 1, "travel": 2, "fps": 25, "scale": 1}},
  {"tool": "series.open", "input": {"path": "output/spray_duct"}},
  {"tool": "export.movie", "input": {"path": "spray.mp4", "motion": "series", "hold": 0.1, "fps": 30}}
]
JSON
murmel run --script movie.json
```

| Code | Meaning |
|---|---|
| `EXPORT001` | A setting is out of range: frame rate, length, frame count, a transparent MP4. |
| `EXPORT002` | MP4 without ffmpeg. |
| `EXPORT003` | ffmpeg failed; the message ends with what it said. A half-written MP4 is removed. |
| `EXPORT004` | A movie file or frame could not be written. |
| `EXPORT005` | Nothing to move: no clip plane, fewer than two saved views, or an unknown view name. |
| `EXPORT006` | Cancelled. A half-written MP4 or GIF is removed; PNG frames written stay, and the message says how many. A ray-traced movie keeps all its frames: start the same movie again and it goes on. |
| `EXPORT007` | The window makes one movie at a time. |
| `EXPORT009` | No export preset has this name. |

Time steps of field results come later, when MurmelCraft reads them.

## How it is drawn

The mesh is drawn by the same wgpu renderer as the window, into an
offscreen texture of the picture's size (4x multisampling). Lines wider
than one pixel are drawn as screen-aligned quads (`vs_wide` in
`crates/murmel-render/src/mesh.wgsl`); one-pixel lines keep the line list,
so the window is unchanged. With a transparent background the GPU's edge
pixels are premultiplied in linear light; they are divided by alpha before
the PNG is written. The legend, the triad and the texts are drawn on the CPU with
vello_cpu (Apache-2.0 OR MIT, the renderer egui itself uses) in Inter
(SIL OFL), from the engine's legend model (`murmel_engine::legend`), which
the window's legend reads too. A movie renders all its frames on one
offscreen renderer and writes each as it is made, so memory stays at one
frame whatever the length.

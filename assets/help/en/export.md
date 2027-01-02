+++
covers = ["window.export_image", "window.restore_view", "window.export_again", "window.copy_export_look", "window.export_movie", "window.screenshot", "window.copy_image", "export.*", "view.screenshot"]
related = ["series", "views"]
chapter = "export"
+++
Turn the view into a picture or a movie. **Export image…** writes a PNG at any size, with an optional legend, axis triad and transparent background. **Copy the view as an image** puts the view on the clipboard as it is shown.

<!-- more -->

## Pictures and movies

- **Export image…**: size in pixels, legend and axes each on or off. Lines and text scale with the picture, so a large export does not look thin.
- **Print size and Supersampling**: pick a page (A5 to A2, Letter, Tabloid) or a journal column width and the picture gets the pixels for it at the chosen resolution (300 dpi unless set). Pictures up to 32768 pixels a side are drawn in tiles. Supersampling 2× or 3× smooths edges and thin lines.
- **Ray traced**: follows the light ray by ray in place of the live picture, for water, glass and metal as light shows them. Results keep the colours of their legend. **Rays per pixel** sets the grain: 16 for a look, 128 for most pictures, 500 and more for glass behind glass. It takes from seconds to many minutes; you can go on working, and **Stop** leaves no file. A movie can be ray traced too: a cancelled one keeps its frames, and the same movie started again goes on where it stopped. Choose a light other than the head light in Render settings first.
- **Background**: the theme's gradient, transparent, a solid colour (white for papers) or your own gradient with an angle. **Theme** picks dark or light for this picture only.
- **Texts and layout**: a title, texts of your own and the date and time of the export (four formats, or your own pattern). Texts take fields such as `{file}`, `{field}`, `{step}`, `{sim_time}` and `{date}`. Put the legend, the axis triad, the time and each text at any of eight places, lay the colour bar down, and make all overlays larger or smaller.
- **Logo and watermark**: a PNG or SVG logo at any place, its width a share of the picture's. A watermark is a text or the logo, faint and repeated across the picture or once at a place.
- **File type**: PNG, JPEG (with a quality slider), TIFF or WebP. PNG and TIFF go up to 32768 pixels a side, JPEG and WebP up to 16383. JPEG has no transparency.
- **Recipe and Restore view from picture…**: each picture keeps its recipe (the look, the view and the mesh's file name, never folders). **File ▸ Export ▸ Restore view from picture…** brings that view back and opens Export image with the picture's look. Pick the logo again, because the recipe keeps only its name.
- **Preview and frame guide**: while Export image is open, a thumbnail shows the picture with its background, overlays, texts and logo, and the viewport outlines the part of the view the picture shows (the rest dimmed).
- **Export again** (Ctrl + Alt + E) writes the last picture once more with the window's look, beside the last file (name-2.png, name-3.png, never over it). **Copy the view with the export look** (Ctrl + Alt + C) puts that picture on the clipboard. Both keys can be changed in Shortcuts.
- **Presets**: pick a preset to fill the window with its look, or type a name and **Save preset** to keep the window's look. Right-click any value and choose **Save as default** so new exports start from it.
- **Export movie…**: an orbit, a clip plane's sweep, a flight between saved views, the steps of a time series, or the ride along a streamline with its stops. GIF is built in. MP4 needs `ffmpeg` on your system.
- **Save a screenshot…** writes the view as it is, at the window's size.
- **Copy the view as an image** renders the view at the viewport's size in pixels and puts it on the clipboard, ready to paste into a report.

The time label of a series step can go into pictures and movies.

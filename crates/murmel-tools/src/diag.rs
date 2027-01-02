//! The registry of diagnostic codes. A code names one meaning forever and
//! is never reused. Mesh and render codes come from their crates.

use std::sync::OnceLock;

use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Error,
    Warning,
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct Code {
    pub code: &'static str,
    pub severity: Severity,
    pub meaning: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fix: Option<&'static str>,
}

const OWN: &[Code] = &[
    Code {
        code: "TOOL001",
        severity: Severity::Error,
        meaning: "No tool has this id.",
        fix: Some("Run `murmel commands` for the ids."),
    },
    Code {
        code: "TOOL002",
        severity: Severity::Error,
        meaning: "The input does not match the tool's input schema.",
        fix: Some("Compare the input with the schema in `murmel commands`."),
    },
    Code {
        code: "TOOL003",
        severity: Severity::Error,
        meaning: "The call was cancelled in the window before it was done; nothing changed.",
        fix: Some("Call it again, or ask why it was cancelled."),
    },
    Code {
        code: "TOOL004",
        severity: Severity::Error,
        meaning: "The call stopped unexpectedly while it ran beside the window; nothing changed.",
        fix: Some("Report it with the file and the call; the session is as it was before."),
    },
    Code {
        code: "VIEW001",
        severity: Severity::Error,
        meaning: "The tool reads the open mesh and none is open, or it needs something to show and nothing is open.",
        fix: Some(
            "Call mesh.open first, or pass `mesh` to view.screenshot. Clip planes, cutouts, pictures and the view also work on a porous structure, particles, an added geometry, parcels or devices alone.",
        ),
    },
    Code {
        code: "VIEW002",
        severity: Severity::Error,
        meaning: "No item of the open mesh has this id.",
        fix: Some(
            "Use `mesh`, `zone:<name>`, `kind:<cell type>` or `patch:<name>`; mesh.info lists the names.",
        ),
    },
    Code {
        code: "VIEW003",
        severity: Severity::Error,
        meaning: "No saved view of the open mesh has this name.",
        fix: Some("views.list names the saved views."),
    },
    Code {
        code: "VIEW004",
        severity: Severity::Error,
        meaning: "The view name is empty, longer than 64 characters, holds control characters, or another saved view has it.",
        fix: Some("Choose another name, or delete the other view first."),
    },
    Code {
        code: "CLIP001",
        severity: Severity::Error,
        meaning: "No clip plane has this number.",
        fix: Some("Clip planes count from 1 (clip:1); the clips list of the result names them."),
    },
    Code {
        code: "CLIP002",
        severity: Severity::Error,
        meaning: "The display has the most clip planes it holds (8).",
        fix: Some("Remove a clip plane with clip.clear, or change one with clip.set."),
    },
    Code {
        code: "SLICE001",
        severity: Severity::Error,
        meaning: "No slice has this number.",
        fix: Some("Slices count from 1 (slice:1); the slices list of the result names them."),
    },
    Code {
        code: "SLICE002",
        severity: Severity::Error,
        meaning: "The display has the most slices it holds (8; a series counts once).",
        fix: Some(
            "Remove a slice with slice.clear, change one with slice.set, or make a series (count).",
        ),
    },
    Code {
        code: "SLICE004",
        severity: Severity::Error,
        meaning: "The slice's table could not be written to the file given.",
        fix: Some("Give a path in a folder that exists and can be written."),
    },
    Code {
        code: "SLICE003",
        severity: Severity::Error,
        meaning: "A series has a count outside 1 to 64 or a spacing that is not positive.",
        fix: Some(
            "Give count 1 to 64, and a positive spacing or none (the planes then spread through the mesh).",
        ),
    },
    Code {
        code: "ISO001",
        severity: Severity::Error,
        meaning: "No iso-surface has this number.",
        fix: Some("Iso-surfaces count from 1 (iso:1); the isos list of the result names them."),
    },
    Code {
        code: "ISO002",
        severity: Severity::Error,
        meaning: "The display has the most iso-surfaces it holds (8).",
        fix: Some("Remove one with iso.clear, or change one with iso.set."),
    },
    Code {
        code: "SURF001",
        severity: Severity::Error,
        meaning: "No surface values have this number.",
        fix: Some(
            "Surface values count from 1 (surface:1); the surfaces list of the result names them.",
        ),
    },
    Code {
        code: "SURF002",
        severity: Severity::Error,
        meaning: "The display has the most surface values it holds (8).",
        fix: Some("Remove some with surface.clear, or change them with surface.set."),
    },
    Code {
        code: "GEOM001",
        severity: Severity::Error,
        meaning: "No geometry has the id given.",
        fix: Some(
            "Name one geometry.list lists; the case's mesh is geometry:case (or mesh), added ones geometry:1 on.",
        ),
    },
    Code {
        code: "GEOM002",
        severity: Severity::Error,
        meaning: "As many geometries as allowed are added already (16).",
        fix: Some("Remove one with geometry.remove first."),
    },
    Code {
        code: "GEOM003",
        severity: Severity::Error,
        meaning: "The file has no boundary faces to draw.",
        fix: Some(
            "Add a surface or a mesh with a boundary (an STL, a surface file, a volume mesh).",
        ),
    },
    Code {
        code: "CUT001",
        severity: Severity::Error,
        meaning: "No cutout has the number given, or there is none.",
        fix: Some(
            "Name one cutout.list lists (cutout:1 is the first), or add one with cutout.set new.",
        ),
    },
    Code {
        code: "CUT002",
        severity: Severity::Error,
        meaning: "As many cutouts as allowed are set already (8).",
        fix: Some("Remove one with cutout.clear first."),
    },
    Code {
        code: "CUT003",
        severity: Severity::Error,
        meaning: "The targets name something that cannot be cut.",
        fix: Some(
            "Give all, geometry, results or a list of ids: geometry:case, geometry:<n>, slice:<n>, iso:<n>, surface:<n>, stream:<n>, arrows, parcels, devices.",
        ),
    },
    Code {
        code: "CUT004",
        severity: Severity::Error,
        meaning: "The cutout's size or axis makes no shape.",
        fix: Some("Give sizes above zero and an axis that is not zero."),
    },
    Code {
        code: "BLOCKING001",
        severity: Severity::Error,
        meaning: "The file cannot be read as a block topology of KoflCraft's block mesher (koflcraft.block-topology 1.0 or 1.1), nor as the 2D blocks of a section (koflcraft.section-blocks) with their settings.json.",
        fix: Some(
            "Open a topo.json that kofl mesh reads, or a blocks.json with the settings.json kofl wrote beside it; the message says what is wrong with it.",
        ),
    },
    Code {
        code: "BLOCKING002",
        severity: Severity::Error,
        meaning: "No blocking is open in the Blocking editor.",
        fix: Some("Open one with block.open."),
    },
    Code {
        code: "BLOCKING003",
        severity: Severity::Warning,
        meaning: "A wall surface the blocking names was not read: a missing or unreadable file, a patch it does not have, a patch map or STEP faces (not read by MurmelCraft yet).",
        fix: Some(
            "Put the STL or surface file beside the topology under the name it gives; the check lists what it refuses without the wall.",
        ),
    },
    Code {
        code: "BLOCKING004",
        severity: Severity::Error,
        meaning: "No corner, edge, face or block of the open blocking has this id.",
        fix: Some(
            "Use corner:<n>, edge:<a>-<b>, face:<a>-<b>-<c>-<d> or block:<n>, numbered as in the file from 0; of 2D blocks corner:<n> or block:<n>, numbered from 1; block.info lists the counts.",
        ),
    },
    Code {
        code: "BLOCKING005",
        severity: Severity::Error,
        meaning: "The blocking cannot be written.",
        fix: Some("Check the folder and its permissions."),
    },
    Code {
        code: "BLOCKING006",
        severity: Severity::Error,
        meaning: "The blocking names no STL wall that exists, and no mesh is open to show it on (or to build a new blocking on).",
        fix: Some(
            "Open the geometry first (File, Open, or Import, STL surface), then the blocking.",
        ),
    },
    Code {
        code: "BLOCKING007",
        severity: Severity::Error,
        meaning: "The shared crate refuses the edit: it would break the file itself (a corner that does not exist, a corner used by a block removed, a weld that puts two corners of one block on one point, a tie that is not whole). Nothing changed.",
        fix: Some(
            "Read the reason in the message; what the check finds (a left-handed block, a face without a patch) never refuses an edit.",
        ),
    },
    Code {
        code: "BLOCKING008",
        severity: Severity::Error,
        meaning: "There is no edit of the blocking to undo, or no undone edit to redo.",
        fix: None,
    },
    Code {
        code: "BLOCKING009",
        severity: Severity::Error,
        meaning: "Nothing to place a corner on or move it to under the point: no corner, no work plane and no wall there.",
        fix: Some(
            "Point at the wall, a corner or the work plane (a clip plane that cuts), or type the coordinates.",
        ),
    },
    Code {
        code: "BLOCKING010",
        severity: Severity::Error,
        meaning: "The open blocks are the 2D blocks of a section, and the tool works on a 3D blocking.",
        fix: Some("Open a topo.json with block.open for it."),
    },
    Code {
        code: "BLOCKING011",
        severity: Severity::Error,
        meaning: "A change of the 2D blocks cannot be made: a block would fold or get poor cells, the cells asked for do not go together, or a number names no block or corner. The blocks stay as they were.",
        fix: Some("Make a smaller change; the message says what is in the way."),
    },
    Code {
        code: "DATUM001",
        severity: Severity::Error,
        meaning: "No datum surface has the number given, or there is none.",
        fix: Some(
            "Name one datum.list lists (datum:1 is the first), or add one with datum.set new.",
        ),
    },
    Code {
        code: "DATUM002",
        severity: Severity::Error,
        meaning: "As many datum surfaces as allowed are set already (8).",
        fix: Some("Remove one with datum.clear first."),
    },
    Code {
        code: "DATUM003",
        severity: Severity::Error,
        meaning: "The geometry named is not one added beside the case.",
        fix: Some("Name one geometry.list lists as geometry:<n>, or add one with geometry.add."),
    },
    Code {
        code: "DATUM004",
        severity: Severity::Error,
        meaning: "The datum surface's size or axis makes no shape.",
        fix: Some("Give sizes above zero and an axis that is not zero."),
    },
    Code {
        code: "LIQUID001",
        severity: Severity::Error,
        meaning: "No field of the result is named as the liquid's share of the cells.",
        fix: Some(
            "Name the field with liquid.set field (field.list lists them), or open a two-phase result with volume_fraction.",
        ),
    },
    Code {
        code: "LIQUID002",
        severity: Severity::Error,
        meaning: "The liquid cannot be made from this: the field is missing, has several components or values outside 0 to 1, or the mesh has no cells (a surface, or the overview of a large mesh).",
        fix: Some(
            "Name a field with the liquid's share of each cell, 0 to 1, on a mesh with cells (a region of an overview has them).",
        ),
    },
    Code {
        code: "LIQUID003",
        severity: Severity::Error,
        meaning: "There is no liquid to take away.",
        fix: Some("Show it with liquid.set."),
    },
    Code {
        code: "GAS001",
        severity: Severity::Error,
        meaning: "No field of the result is named as this part of the gas is made from (temperature, heat_release_rate, soot, fog).",
        fix: Some(
            "Name the field with gas.set field (field.list lists them), or calculate one with field.calculate.",
        ),
    },
    Code {
        code: "GAS002",
        severity: Severity::Error,
        meaning: "Flames, smoke or fog cannot be made from this: the field has values on the boundary only, the range is empty, a number is out of its limits, or the mesh has no cells (a surface, or the overview of a large mesh).",
        fix: Some(
            "Name a field in the cells or at the nodes and two different numbers for from and to, on a mesh with cells (a region of an overview has them).",
        ),
    },
    Code {
        code: "GAS003",
        severity: Severity::Error,
        meaning: "There are no flames, no smoke and no fog to take away.",
        fix: Some("Show them with gas.set."),
    },
    Code {
        code: "SCHL001",
        severity: Severity::Error,
        meaning: "The schlieren image cannot be made: the result has no density or temperature field, the field named in source is not a scalar in the cells or at the nodes, or a value is out of range.",
        fix: Some(
            "Name the field to make it from with source (field.list lists the fields), or open a result with a density.",
        ),
    },
    Code {
        code: "SCHL002",
        severity: Severity::Error,
        meaning: "A setting of the schlieren image makes no sense: an unknown look, a sensitivity outside 0.001 to 1000, an angle outside -360 to 360, or a light without a direction.",
        fix: Some(
            "Give a look exponential, knife_edge, colour or shadowgraph, and the values in range.",
        ),
    },
    Code {
        code: "SCHL003",
        severity: Severity::Error,
        meaning: "There is no schlieren image to change or take away.",
        fix: Some("Make one with schlieren.set."),
    },
    Code {
        code: "SCHL004",
        severity: Severity::Error,
        meaning: "The schlieren image along the line of sight cannot be made here: the mesh is a surface without cells, it is open as an overview of a larger mesh, or a perspective view was asked for while the image shows (it is made with parallel light).",
        fix: Some(
            "Open the volume mesh (or a region of an overview), or show the image on planes with schlieren.set line_of_sight false.",
        ),
    },
    Code {
        code: "GEOM005",
        severity: Severity::Error,
        meaning: "The STEP file could not be read.",
        fix: Some("Export it again from the CAD system as STEP AP214 or AP242."),
    },
    Code {
        code: "GEOM006",
        severity: Severity::Warning,
        meaning: "Some CAD faces of a STEP file could not be read or triangulated and are not drawn.",
        fix: Some("Export the STEP file again, or give the geometry as an STL."),
    },
    Code {
        code: "GEOM007",
        severity: Severity::Error,
        meaning: "The scale factor of an added geometry is out of range.",
        fix: Some("Give a factor between 1e-9 and 1e9, such as 0.001 or 1000."),
    },
    Code {
        code: "GEOM008",
        severity: Severity::Error,
        meaning: "The open model is a surface already, so it has no other surface to show.",
        fix: Some("Use geometry.set for its look; geometry.surface is for a volume mesh."),
    },
    Code {
        code: "GEOM004",
        severity: Severity::Error,
        meaning: "The case's geometry cannot be removed or made scenery: it is the open mesh.",
        fix: Some("Hide it with geometry.set shown false, or open another mesh."),
    },
    Code {
        code: "ARROW001",
        severity: Severity::Error,
        meaning: "Arrows need a vector field (one with x, y and z components), and the field named or the open mesh has none.",
        fix: Some(
            "Name a vector field (field.list shows each field's components), or open a result with velocity.",
        ),
    },
    Code {
        code: "REGION001",
        severity: Severity::Error,
        meaning: "No region of interest has this number.",
        fix: Some("Regions count from 1 (region:1); region.list names them."),
    },
    Code {
        code: "REGION002",
        severity: Severity::Error,
        meaning: "The region's shape is broken (a size, radius or thickness that is not positive, a zero normal, too many rings) or names a zone, patch or cell the mesh does not have.",
        fix: Some(
            "mesh.info lists the zones and patches; cells count from 0 to the cell count minus one; sizes must be positive.",
        ),
    },
    Code {
        code: "REGION003",
        severity: Severity::Error,
        meaning: "The display has the most regions it holds (16).",
        fix: Some("Remove a region with region.clear, or change one with region.set."),
    },
    Code {
        code: "BLOCK007",
        severity: Severity::Warning,
        meaning: "The mesh is not a blocked VTKHDF file and its whole read needs more memory than the budget; it opened whole.",
        fix: Some(
            "Convert it once with blocks.make (the window offers to, and settings.set_memory convert_large does it without asking) to a blocked copy that opens as an overview, or raise the memory budget.",
        ),
    },
    Code {
        code: "REGION004",
        severity: Severity::Error,
        meaning: "On a mesh open as an overview, regions are boxes, spheres and slabs: each reads the blocks it touches. A zone, patch or cell region needs the cells read whole.",
        fix: Some(
            "Draw a box, sphere or slab around what you need, or open the mesh whole (mesh.open with mode whole) if the memory allows.",
        ),
    },
    Code {
        code: "ARROW002",
        severity: Severity::Error,
        meaning: "The arrows' density is outside 4 to 200, or their scale is not above 0 and up to 100.",
        fix: Some(
            "Give density 4 to 200 (arrows across the mesh's largest extent) and a scale above 0, up to 100.",
        ),
    },
    Code {
        code: "PARCEL001",
        severity: Severity::Error,
        meaning: "No parcels are open.",
        fix: Some(
            "Open a parcel file (FoehnCraft's spray/parcels_<step>.vtkhdf) with parcels.open.",
        ),
    },
    Code {
        code: "PARCEL002",
        severity: Severity::Error,
        meaning: "The parcel file has no field of this name (to colour by, to size by diameter or to filter by diameter or injector).",
        fix: Some(
            "The message lists the fields of the file; parcels.open's result lists them too.",
        ),
    },
    Code {
        code: "PARCEL003",
        severity: Severity::Error,
        meaning: "A parcel setting is out of range: a scale not above 0 or above 100, a diameter range not 0 <= min <= max, an unknown colour map or a fixed range not min < max.",
        fix: Some(
            "Give a scale above 0 up to 100, diameters in metres with min <= max, a map of field.style's list or auto, and min < max.",
        ),
    },
    Code {
        code: "DEVICE001",
        severity: Severity::Error,
        meaning: "No injector devices are open.",
        fix: Some(
            "Open FoehnCraft's spray/devices.vtu with devices.open, or a series whose series.json lists it under static.devices (series.open).",
        ),
    },
    Code {
        code: "SERIES001",
        severity: Severity::Error,
        meaning: "The time series cannot be read: the path does not exist, the manifest is not foehncraft.series 1 or names a step twice or a step without files, or the folder holds no numbered files.",
        fix: Some(
            "Give FoehnCraft's series.json or its output folder (fields_<step>.vtkhdf, spray/parcels_<step>.vtkhdf).",
        ),
    },
    Code {
        code: "SERIES002",
        severity: Severity::Error,
        meaning: "No time series is open.",
        fix: Some("Open a series.json or an output folder with series.open."),
    },
    Code {
        code: "SERIES003",
        severity: Severity::Error,
        meaning: "The series has no such step, index or time, or the rate is outside 0.1 to 60 steps a second.",
        fix: Some("series.open's result gives the count, the first and last step and the times."),
    },
    Code {
        code: "SERIES004",
        severity: Severity::Error,
        meaning: "The colour range over the steps was not read: the field is not one of the open mesh's, or the reading was cancelled.",
        fix: Some("Colour by a field of the open mesh (field.list) and read the range again."),
    },
    Code {
        code: "CHART001",
        severity: Severity::Error,
        meaning: "The tables of a run cannot be read: the path does not exist, the folder has neither datums.csv nor spray.csv, or a table is not of its format version 1 (foehncraft-datums, foehncraft-spray), has no header or a short row before its last.",
        fix: Some(
            "Give the output folder of a transient FoehnCraft run with [[datum]] or [spray] (or a file in it); the message names the table and what is wrong.",
        ),
    },
    Code {
        code: "CHART002",
        severity: Severity::Error,
        meaning: "No run is charted.",
        fix: Some(
            "Open an output folder with charts.open; series.open opens the charts of its folder too.",
        ),
    },
    Code {
        code: "CHART003",
        severity: Severity::Error,
        meaning: "The chart cannot be drawn as asked: an unknown datum, injector or column, more series than the six hues, columns of different units on one axis, a histogram of several datums or none, a size or scale out of range, or a file that is not .png or .svg.",
        fix: Some(
            "The message lists what the run has; charts.open's result lists datums, injectors and tables. Chart quantities of other units apart.",
        ),
    },
    Code {
        code: "RUNS001",
        severity: Severity::Error,
        meaning: "A run cannot be opened in the Run monitor: the path does not exist, the folder has no FoehnCraft table (a CSV with a TOML or version-1 format header) and no table in flow.log, or a table is over 1 GB.",
        fix: Some(
            "Give a FoehnCraft output folder, a table in it or its flow.log; the message names the path and what is missing.",
        ),
    },
    Code {
        code: "RUNS002",
        severity: Severity::Error,
        meaning: "No run is open in the Run monitor.",
        fix: Some("Open a run with runs.open (an output folder, a CSV table or a flow.log)."),
    },
    Code {
        code: "RUNS003",
        severity: Severity::Error,
        meaning: "The Run monitor cannot do this: an unknown run or column, more than four plots, six traces in a plot or six runs shown, a hue, width, range or size out of bounds, a label used twice, or a file that is not .png, .svg or .csv.",
        fix: Some(
            "The message lists what the runs have; runs.open's result lists every table and column.",
        ),
    },
    Code {
        code: "STREAM001",
        severity: Severity::Error,
        meaning: "No streamline set has this number, or the display has the most it holds (8).",
        fix: Some(
            "Sets count from 1 (stream:1); the streams list of the result names them. Remove one with stream.clear to add another.",
        ),
    },
    Code {
        code: "STREAM002",
        severity: Severity::Error,
        meaning: "A streamline setting is out of range (count outside 1 to 1000, a length or radius not above 0, a line of one point, a zero normal), names a patch the mesh does not have, or belongs to another seed shape than the set's.",
        fix: Some(
            "Give count 1 to 1000 and positive lengths; mesh.info lists the patches; name the shape with seed to change it (line: from, to; sphere: centre, radius; patch: patch; plane: origin, normal).",
        ),
    },
    Code {
        code: "STREAM003",
        severity: Severity::Error,
        meaning: "Streamlines follow a vector field (one with x, y and z components), and the field named or the open mesh has none.",
        fix: Some(
            "Name a vector field (field.list shows each field's components), or open a result with velocity.",
        ),
    },
    Code {
        code: "RIDE001",
        severity: Severity::Error,
        meaning: "No ride is set, or it is not under way.",
        fix: Some("Set one with ride.set, get on it with ride.go or ride.play."),
    },
    Code {
        code: "RIDE002",
        severity: Severity::Error,
        meaning: "A value of the ride is out of range (seconds, field of view, distance behind, a stop's place or seconds, a view's angles, the object's size, or its nose and top along one line), it has no such stop, view or line, or it has the most stops (64) or views of a stop (32) it holds.",
        fix: Some("The message gives the range or the count; ride.set's result lists the stops."),
    },
    Code {
        code: "RIDE003",
        severity: Severity::Error,
        meaning: "The line cannot be ridden: the point is outside the mesh or the flow stands still there, the set is not traced, the mesh has no vector field, the mesh is an overview and the ride goes through a point, or the flight path is not there or has fewer than two points.",
        fix: Some(
            "Choose a line of a streamline set that shows (stream.set), a point inside the flow, or a flight path of two points or more (route.point).",
        ),
    },
    Code {
        code: "RIDE004",
        severity: Severity::Error,
        meaning: "The file of the object in front of the ride cannot be read, has nothing to draw, or has more than 500,000 triangles.",
        fix: Some(
            "Choose an STL or a STEP file, a coarser one, or one of the built-in shapes (ride.object).",
        ),
    },
    Code {
        code: "ROUTE001",
        severity: Severity::Error,
        meaning: "There is no such flight path, or it has no such point.",
        fix: Some(
            "display.state lists the paths and their points, counted from 1; route.point adds a point.",
        ),
    },
    Code {
        code: "ROUTE002",
        severity: Severity::Error,
        meaning: "A value of a flight path is out of range (its points, its height, a value of its shape), its inputs contradict each other or do not fit its shape, or there are the most paths (16) or points (10,000) it holds.",
        fix: Some("The message gives the range or the count."),
    },
    Code {
        code: "ROUTE003",
        severity: Severity::Error,
        meaning: "Nothing is drawn where the point of the flight path was to go.",
        fix: Some(
            "Choose a place on the model, a slice or an opening, or give the coordinates (at).",
        ),
    },
    Code {
        code: "ROUTE004",
        severity: Severity::Error,
        meaning: "The file cannot be read as a flight path: it is no list of points, a row lacks a number, or the STEP file is broken or has no curve of its own.",
        fix: Some(
            "The message names the line or the reason. A list needs x, y and z in each row; from CAD, export the sketch or wire of the path as STEP, not only the solid.",
        ),
    },
    Code {
        code: "ROUTE005",
        severity: Severity::Warning,
        meaning: "The flight path was read, but it lies far from the model or is of another order of size, as numbers in another unit are.",
        fix: Some("Load it again with the unit of its numbers (unit: mm, cm, m or in)."),
    },
    Code {
        code: "ROUTE006",
        severity: Severity::Error,
        meaning: "The flight path could not be written to the file given.",
        fix: Some("Give a path in a folder that exists and can be written."),
    },
    Code {
        code: "MCP001",
        severity: Severity::Error,
        meaning: "The MCP server refused a path outside its read or write roots.",
        fix: Some(
            "Use a path below a --read-root (files read) or a --write-root (files written), or start the server with more roots.",
        ),
    },
    Code {
        code: "MCP002",
        severity: Severity::Error,
        meaning: "The MCP server could not resolve a path (it does not exist, or its folder does not).",
        fix: Some("Check the path; relative paths resolve from the first --write-root."),
    },
    Code {
        code: "LIVE001",
        severity: Severity::Error,
        meaning: "No MurmelCraft window listens for agents (none is open, agents are switched off in its Settings, or the platform has no live bridge yet).",
        fix: Some(
            "Open MurmelCraft and switch on Settings > Agents > Let agents drive this window, or start the MCP server without --live for a headless session.",
        ),
    },
    Code {
        code: "LIVE002",
        severity: Severity::Error,
        meaning: "The window did not answer the call: the person stopped the agents, the window closed, or it took longer than two minutes.",
        fix: Some("Check the window; the next call connects again."),
    },
    Code {
        code: "LIVE003",
        severity: Severity::Error,
        meaning: "The window could not listen for agents: another window listens already, or the socket folder is not private.",
        fix: Some(
            "Close the other window, or make the socket folder private (chmod 700); MURMEL_LIVE_SOCKET names another socket.",
        ),
    },
    Code {
        code: "CHAT001",
        severity: Severity::Error,
        meaning: "The chat has no assistant of that name, or it cannot be used on this computer.",
        fix: Some("Choose one of the assistants chat.list names (settings.set_chat)."),
    },
    Code {
        code: "CHAT002",
        severity: Severity::Error,
        meaning: "The line was not sent: the assistant is still answering the last one, the line is empty, or the turn could not start.",
        fix: Some("Wait for the answer or stop it (chat.stop), then send again."),
    },
    Code {
        code: "CHAT003",
        severity: Severity::Error,
        meaning: "No chat with that id, or no question about that call is open.",
        fix: Some("chat.list names the chats and the call waiting for an answer."),
    },
    Code {
        code: "CHAT004",
        severity: Severity::Warning,
        meaning: "The call was allowed, but the rule could not be written to murmel-agents.toml; it holds for this session only.",
        fix: Some("Save the session in a folder you can write to."),
    },
    Code {
        code: "CHAT005",
        severity: Severity::Error,
        meaning: "murmel-agents.toml beside the session could not be read: it is not TOML or names an unknown kind or rule.",
        fix: Some(
            "Fix or delete the file; kinds are look, write, overwrite, long, outside; rules allow, ask, refuse.",
        ),
    },
    Code {
        code: "CHAT006",
        severity: Severity::Error,
        meaning: "No local model server answers, or it has no model.",
        fix: Some(
            "Start Ollama or LM Studio's server and download a model, or name your server with settings.set_chat local_url.",
        ),
    },
    Code {
        code: "CHAT007",
        severity: Severity::Error,
        meaning: "The system's keychain cannot keep or give the API key, or the environment variable hides a kept key.",
        fix: Some(
            "Unlock the keychain (on Linux start a Secret Service such as GNOME Keyring or KWallet), or set ANTHROPIC_API_KEY / OPENAI_API_KEY instead.",
        ),
    },
    Code {
        code: "CHAT008",
        severity: Severity::Error,
        meaning: "The chat's project folder or its list of readable folders and files cannot change: there is no project folder yet, or the path is no folder (the list also takes a file).",
        fix: Some(
            "Choose a project folder (chat.set_project), save the session or open a mesh; name a path that exists.",
        ),
    },
    Code {
        code: "SET001",
        severity: Severity::Error,
        meaning: "A settings file could not be written, or no config folder is known.",
        fix: Some("Set MURMEL_CONFIG_DIR to a writable folder."),
    },
    Code {
        code: "SET002",
        severity: Severity::Error,
        meaning: "The navigation bindings bind one input to two actions.",
        fix: Some("Give each gesture, button and modifier combination one action."),
    },
    Code {
        code: "SET003",
        severity: Severity::Error,
        meaning: "A value cannot be a default: its kind has no such value, it does not fit, or it belongs to one mesh or field.",
        fix: Some("settings.get lists the values each kind can keep as a default (defaultable)."),
    },
    Code {
        code: "SET004",
        severity: Severity::Error,
        meaning: "A keyboard shortcut is taken by another command, or is Tab, which moves the keyboard focus.",
        fix: Some(
            "Pass replace: true to move the key, or choose another; settings.get lists your keys.",
        ),
    },
    Code {
        code: "EXPORT001",
        severity: Severity::Error,
        meaning: "An export setting is out of range (scale, line width, dpi).",
        fix: Some(
            "Use a scale of 0.25 to 8, a line width of 1 to 32 pixels and a dpi of 1 to 10000 (a PDF page: 72 to 600 dpi and a margin up to 50 mm); a movie 1 to 60 frames a second and at most 36000 frames, an MP4 without transparency.",
        ),
    },
    Code {
        code: "EXPORT008",
        severity: Severity::Error,
        meaning: "A PDF page could not be written, or the page to print could not be opened.",
        fix: Some("Check that the folder exists and is writable, and the free space."),
    },
    Code {
        code: "EXPORT002",
        severity: Severity::Error,
        meaning: "An MP4 needs ffmpeg, and none was found (MURMEL_FFMPEG, PATH, /opt/homebrew/bin, /usr/local/bin).",
        fix: Some(
            "Install ffmpeg (macOS: brew install ffmpeg), set MURMEL_FFMPEG to its path, or write a GIF or PNG frames.",
        ),
    },
    Code {
        code: "EXPORT003",
        severity: Severity::Error,
        meaning: "ffmpeg could not be started or failed while writing the MP4; the message ends with what it said.",
        fix: Some("Check the path and the free space; try another ffmpeg with MURMEL_FFMPEG."),
    },
    Code {
        code: "EXPORT004",
        severity: Severity::Error,
        meaning: "A movie file or a frame could not be written.",
        fix: Some("Check that the folder exists and is writable, and the free space."),
    },
    Code {
        code: "EXPORT005",
        severity: Severity::Error,
        meaning: "The movie has nothing to move: no clip plane to sweep, fewer than two saved views, or a view name that is not saved.",
        fix: Some("Add a clip plane (clip.set) or save views (views.save); views.list names them."),
    },
    Code {
        code: "EXPORT006",
        severity: Severity::Error,
        meaning: "The movie or the ray-traced picture was cancelled; a half-written MP4, GIF or picture is removed (a picture of that name from before stays), PNG frames written stay.",
        fix: None,
    },
    Code {
        code: "EXPORT007",
        severity: Severity::Error,
        meaning: "The window is making a movie or a ray-traced picture already; it makes one at a time.",
        fix: Some("Wait for it, or cancel it in the window it was started from."),
    },
    Code {
        code: "EXPORT009",
        severity: Severity::Error,
        meaning: "No export preset has this name.",
        fix: Some("export.preset_list names your presets; export.preset_save keeps one."),
    },
    Code {
        code: "EXPORT010",
        severity: Severity::Error,
        meaning: "The logo file could not be read (missing, larger than 64 MB, not a PNG or SVG).",
        fix: Some("Name a PNG or SVG file in logo; text in an SVG must be converted to paths."),
    },
    Code {
        code: "EXPORT011",
        severity: Severity::Error,
        meaning: "The picture holds no MurmelCraft recipe (not exported by MurmelCraft, exported with recipe off, or changed by another program that dropped it).",
        fix: Some(
            "Pick a PNG, JPEG, TIFF or WebP picture exported by MurmelCraft with recipe on (the default).",
        ),
    },
    Code {
        code: "MEAS001",
        severity: Severity::Error,
        meaning: "Nothing of the mesh lies under the screen point, so there is no point to measure from.",
        fix: Some(
            "Point at a face of the mesh, or give typed coordinates (point), a node, a face or a cell.",
        ),
    },
    Code {
        code: "MEAS002",
        severity: Severity::Error,
        meaning: "The open mesh has no node, face or cell with this number.",
        fix: Some("mesh.info gives the counts; numbers start at 0."),
    },
    Code {
        code: "MEAS003",
        severity: Severity::Error,
        meaning: "The name of a measurement or probe is empty, longer than 64 characters or holds control characters.",
        fix: None,
    },
    Code {
        code: "PROBE001",
        severity: Severity::Error,
        meaning: "No probe history can be read: no probe lies inside the mesh, the open mesh has no cell or node fields, or a probe named is not inside the mesh.",
        fix: Some(
            "Place a probe inside the mesh (probe.add) on a mesh with results; measure.list gives the probes.",
        ),
    },
    Code {
        code: "PROBE002",
        severity: Severity::Error,
        meaning: "The probe history was cancelled before every step was read.",
        fix: Some("Read it again; the steps already read are not kept."),
    },
    Code {
        code: "PROBE003",
        severity: Severity::Error,
        meaning: "The probe history's CSV file cannot be written.",
        fix: Some("Give a path in a folder that exists and can be written."),
    },
    Code {
        code: "HELP001",
        severity: Severity::Error,
        meaning: "No help page explains this id.",
        fix: Some(
            "Pass a command id (murmel keys), a tool id (murmel commands) or a page name (assets/help/en).",
        ),
    },
    Code {
        code: "SESS001",
        severity: Severity::Error,
        meaning: "A session file could not be read, or it is not a MurmelCraft session (format murmelcraft.session 1.x) with valid values.",
        fix: Some("Check the path; save the session again with session.save."),
    },
    Code {
        code: "SESS002",
        severity: Severity::Error,
        meaning: "A session file could not be written.",
        fix: Some("Choose a writable folder."),
    },
    Code {
        code: "SESS003",
        severity: Severity::Warning,
        meaning: "The session's mesh changed since the session was saved (its digest differs).",
        fix: Some("Check the view; save the session again to accept the new mesh."),
    },
    Code {
        code: "SESS004",
        severity: Severity::Warning,
        meaning: "Items the session names are not in the mesh; they were skipped.",
        fix: Some("Save the session again to drop them."),
    },
    Code {
        code: "FIELD001",
        severity: Severity::Error,
        meaning: "The open mesh has no fields: it was read without results.",
        fix: Some("Open a result: FoehnCraft's fields.vtkhdf, or a .vtu with cell or point data."),
    },
    Code {
        code: "FIELD002",
        severity: Severity::Error,
        meaning: "The open mesh has no field of this name, or no field is chosen.",
        fix: Some("field.list names the fields; pass `field`."),
    },
    Code {
        code: "FIELD003",
        severity: Severity::Error,
        meaning: "A component (x, y, z) was asked of a scalar field.",
        fix: Some("Leave `component` out, or give `magnitude`, for a scalar."),
    },
    Code {
        code: "FIELD004",
        severity: Severity::Error,
        meaning: "A field style value is out of range: bands outside 2 to 64, contour lines outside 1 to 64, an unknown colour map, or a fixed range whose min is not below its max.",
        fix: Some("field.list names the colour maps; give finite min < max."),
    },
    Code {
        code: "FIELD005",
        severity: Severity::Error,
        meaning: "A derived field's input is missing: no field of the name given, or none found by its name (velocity: velocity, U or u; pressure: pressure, p or static_pressure).",
        fix: Some(
            "Name the input field (velocity, pressure); field.catalogue lists the candidates.",
        ),
    },
    Code {
        code: "FIELD006",
        severity: Severity::Error,
        meaning: "A derived field's input has the wrong shape or place: the velocity needs three components, the pressure one, the vortex quantities a velocity in the cells or at the nodes, the total pressure a velocity where the pressure is.",
        fix: Some("field.catalogue lists the fields that fit each input."),
    },
    Code {
        code: "FIELD007",
        severity: Severity::Error,
        meaning: "A reference value is out of range: the density and the velocity must be above 0, every value finite and at most 1e12 in size.",
        fix: Some("Give reference density, pressure and velocity in range."),
    },
    Code {
        code: "FIELD008",
        severity: Severity::Error,
        meaning: "The result's file already has a field of the derived quantity's name; it is not computed again.",
        fix: Some("Colour by the file's field with display.color_by."),
    },
    Code {
        code: "FIELD009",
        severity: Severity::Error,
        meaning: "No derived or calculated field of this name: none was made with field.derive or field.calculate, or the field is the file's own.",
        fix: Some("field.catalogue says which fields are derived and calculated."),
    },
    Code {
        code: "FIELD010",
        severity: Severity::Error,
        meaning: "The derived or calculated field is in use: an iso-surface, the arrows, a streamline set or another derived or calculated field is made from it (or it would change between scalar and vector under them).",
        fix: Some(
            "Remove or change the items and fields named (iso.clear, arrows.clear, stream.clear, field.calculate remove), then remove or change the field.",
        ),
    },
    Code {
        code: "FIELD011",
        severity: Severity::Error,
        meaning: "The formula cannot be read: a character it does not know, a bracket not closed, something missing or too much; the message says the column. Or it is empty, longer than 2000 characters or nested more than 64 deep.",
        fix: Some("Mend the formula at the column given; field.calculate describes the grammar."),
    },
    Code {
        code: "FIELD012",
        severity: Severity::Error,
        meaning: "A name in the formula is no field of the result, no built-in name (x, y, z, pos, pi) and no function.",
        fix: Some(
            "The message lists the fields; quote a field name with spaces or dots (\"p rgh\"). field.catalogue lists the functions.",
        ),
    },
    Code {
        code: "FIELD013",
        severity: Severity::Error,
        meaning: "The formula's types or places do not fit: a vector where a scalar goes (or the other way), a function given the wrong number of arguments, a field with neither 1 nor 3 components, or fields with no place in common (one only on the boundary faces, one only in the cells).",
        fix: Some(
            "Take a component (U.x) or the magnitude (mag(U)), or use dot or cross; the message says which argument.",
        ),
    },
    Code {
        code: "FIELD014",
        severity: Severity::Error,
        meaning: "A formula's field cannot have this name (it must start with a letter or _, then letters, digits and _, at most 64 long, and not be a derived quantity's field), or its unit is longer than 64 characters.",
        fix: Some("Choose another name, such as speed or p_rel."),
    },
    Code {
        code: "FIELD015",
        severity: Severity::Error,
        meaning: "The formula reads its own field, or a field made from it, so it would go round in a circle.",
        fix: Some(
            "Read the fields it is made from instead, or remove the field made from it first.",
        ),
    },
    Code {
        code: "FIELD016",
        severity: Severity::Error,
        meaning: "The turning zones of a turbomachinery quantity cannot be used: an axis of length 0, a speed or axis point that is not finite, a zone the mesh does not have, a frame that is not one of the zones, or more than 16 zones.",
        fix: Some(
            "Give each zone a cell zone of the mesh (field.catalogue lists them under rotation.mesh_zones) or none for every cell, an axis that is not zero and a finite rpm.",
        ),
    },
    Code {
        code: "FIELD017",
        severity: Severity::Error,
        meaning: "The wall distance has no wall face to measure to: no patch is a wall (by the result's case or the patch role), a named patch is not one of the mesh's, or the patches have no face.",
        fix: Some(
            "Name the wall patches with walls (field.catalogue lists the mesh's patches under walls.mesh_patches).",
        ),
    },
    Code {
        code: "FIELD018",
        severity: Severity::Error,
        meaning: "FoehnCraft's foehn was not found: MURMEL_FOEHN names no file, or there is no foehn on PATH, in ~/.cargo/bin, /opt/homebrew/bin or /usr/local/bin.",
        fix: Some(
            "Install FoehnCraft (cargo install, or its release), or set MURMEL_FOEHN to the foehn program.",
        ),
    },
    Code {
        code: "FIELD019",
        severity: Severity::Error,
        meaning: "The open result is not a FoehnCraft run that foehn post derive can take up: it is no fields(_N).vtkhdf or derived(_N).vtkhdf, or its restart file or its case is not beside it.",
        fix: Some(
            "Open the fields.vtkhdf of a FoehnCraft run whose folder still has restart.h5 and run.jsonl (or case.resolved.toml).",
        ),
    },
    Code {
        code: "FIELD020",
        severity: Severity::Error,
        meaning: "foehn post derive could not be started or failed, wrote no file, or wrote a file of another mesh.",
        fix: Some(
            "Read the lines foehn printed (in the message); run the command shown in the Derived fields window yourself to see all of them.",
        ),
    },
    Code {
        code: "FIELD021",
        severity: Severity::Error,
        meaning: "A derived quantity asked of the mean flow (mean = true) reads a field the statistics do not average: only the quantities of the velocity, the pressure and k are taken of the mean flow.",
        fix: Some("Leave out mean, or pick a quantity field.catalogue lists with averages = true."),
    },
    Code {
        code: "PATCH001",
        severity: Severity::Error,
        meaning: "The patches read from a file do not belong to the open model or do not give every facet exactly one patch: another STL (source_sha256), another facet count, a bad index, an empty or repeated patch (KoflCraft BC-06).",
        fix: Some(
            "Load the patch map written for this STL (patch.export_stl writes one beside its STL), or open the STL the map was made for.",
        ),
    },
    Code {
        code: "PATCH002",
        severity: Severity::Error,
        meaning: "The model has no patch of this name.",
        fix: Some("patch.list names the patches."),
    },
    Code {
        code: "PATCH003",
        severity: Severity::Error,
        meaning: "A patch name is not 1 to 64 ASCII letters, digits, `_` or `-` (a FoehnCraft boundary name), or another patch has it.",
        fix: Some("Choose another name; patch.merge joins two patches."),
    },
    Code {
        code: "PATCH004",
        severity: Severity::Error,
        meaning: "The patch edit selects no facets or changes nothing, so nothing changed.",
        fix: Some("Pick another facet, widen angle_deg or tolerance, or check within."),
    },
    Code {
        code: "PATCH005",
        severity: Severity::Error,
        meaning: "Patch edits need an open surface model (an STL or a MurmelCraft surface file); the open mesh has volume cells, is an overview or has no facets.",
        fix: Some("Open the STL (mesh.open); a volume mesh's patches are the mesher's."),
    },
    Code {
        code: "PATCH006",
        severity: Severity::Error,
        meaning: "There is no patch edit to undo.",
        fix: Some("patch.list gives the undo steps left."),
    },
    Code {
        code: "PATCH007",
        severity: Severity::Error,
        meaning: "The selection's input is out of range: a facet past the last, a point or plane that is not finite, a zero normal, an angle outside 0 to 30 degrees, a negative tolerance, a screen point over no facet, or both or neither of seed and plane.",
        fix: Some(
            "Give a seed (facet, point or ndc) or a plane (point and normal), with angle_deg 0 to 30 and a tolerance of 0 or more.",
        ),
    },
    Code {
        code: "PATCH008",
        severity: Severity::Error,
        meaning: "The patch file cannot be written or read (missing folder, no room, read-only), or the STL and its map were given the same path.",
        fix: Some("Write to another path; the patch map needs its own file beside the STL."),
    },
    Code {
        code: "PATCH009",
        severity: Severity::Error,
        meaning: "There is no undone patch edit to redo: nothing was undone, or an edit since then dropped the undone steps.",
        fix: Some("prepare.status gives the redo steps left."),
    },
    Code {
        code: "FLOW001",
        severity: Severity::Error,
        meaning: "A flow space is taken out of a solid part of a STEP file, and there is none: another kind of file is open, the STEP file holds surfaces only, or a part named is no solid part of it.",
        fix: Some("Open the STEP file (mesh.open); flow.status lists its solid parts."),
    },
    Code {
        code: "FLOW002",
        severity: Severity::Error,
        meaning: "Nothing there can be marked: no CAD edge or face, an edge inside a wall, a face without a hole, the name of an opening, a part or a space that does not exist, or no likely opening at all.",
        fix: Some(
            "flow.find lists every opening of the part with its CAD edges; flow.at says what one points at.",
        ),
    },
    Code {
        code: "FLOW003",
        severity: Severity::Error,
        meaning: "The opening cannot be: it is marked already, shares an edge with another one, its name is taken or no patch name, or the part itself passes through its cap or its duct. Nothing changed.",
        fix: Some(
            "The message says which; choose the edge of the hole rather than the outside of the end face, or a shorter duct.",
        ),
    },
    Code {
        code: "FLOW004",
        severity: Severity::Error,
        meaning: "The openings make no closed space, or none is marked: there is no flow space to show or to save.",
        fix: Some(
            "flow.status says why (problem) and lists the holes still open: mark each as an opening, or with the role wall to close it.",
        ),
    },
    Code {
        code: "FLOW005",
        severity: Severity::Error,
        meaning: "The flow space file cannot be read or written: it belongs to another STEP file, the STEP file changed on disk, the path is not beside it or does not end in .flow.toml, or a file is there that was not written here.",
        fix: Some("The message says which; overwrite true replaces a file that is there."),
    },
    Code {
        code: "FLOW006",
        severity: Severity::Error,
        meaning: "A gap between two parts cannot be decided on like that: its number is not in the list, it cannot be closed because its two sides are no parallel faces, or the widest gap to list is no length.",
        fix: Some(
            "flow.status lists the gaps with what can be done about each; one that cannot be closed is kept, or closed in the CAD tool.",
        ),
    },
    Code {
        code: "PREP001",
        severity: Severity::Error,
        meaning: "Auto of the Edges or Small features step needs the cell size the mesh will have, and none is stored yet.",
        fix: Some(
            "Give it once: edge.propose with cell_size (the Edges step's Cell size box); later Autos use the stored one.",
        ),
    },
    Code {
        code: "PREP002",
        severity: Severity::Error,
        meaning: "The surface model has no surface file yet, so prepare.save needs a path.",
        fix: Some("Give path, a .vtkhdf file; later saves go to it."),
    },
    Code {
        code: "PREP003",
        severity: Severity::Error,
        meaning: "The surface has no feature lines yet, so no line can be marked.",
        fix: Some("Find them first: edge.detect, or edge.propose with the cell size."),
    },
    Code {
        code: "PREP004",
        severity: Severity::Error,
        meaning: "The surface cannot carry feature lines: a facet is not a triangle, or an edge has more than two facets (not manifold).",
        fix: Some(
            "Repair the STL so every edge has one or two triangles; mesh.info lists its warnings (MESH023 non-manifold).",
        ),
    },
    Code {
        code: "PREP005",
        severity: Severity::Error,
        meaning: "A value for the feature lines is out of range: a cell size or min size that is not positive (or a min size above the cell size), an angle not between 0 and 180 degrees (or a weak angle above the strong one), a line or small feature number that does not exist, or a selection that holds no line.",
        fix: Some(
            "edge.list gives the line and small feature numbers; feature.small the small features.",
        ),
    },
    Code {
        code: "PREP006",
        severity: Severity::Error,
        meaning: "The line is an open border of the surface or a border between two patches: such lines are always kept and cannot be relaxed (requirement PM-02).",
        fix: Some("Merge the two patches (patch.merge) to give the border up."),
    },
    Code {
        code: "PREP007",
        severity: Severity::Error,
        meaning: "The surface lists no small features: no proposal has run yet.",
        fix: Some("Run edge.propose with the cell size first."),
    },
    Code {
        code: "PREP008",
        severity: Severity::Error,
        meaning: "The feature settings or the small features stored in the surface file cannot be read (their JSON is broken).",
        fix: Some("Find the lines again (edge.detect) and propose again (edge.propose)."),
    },
    Code {
        code: "PREP009",
        severity: Severity::Error,
        meaning: "The option cannot be taken for this problem zone now: the crate does not cap the gap (it caps only dead-end gaps narrower than one cell), smaller cells are offered only for a gap that stops the mesh, or the option (resolve with a size of your own, close it in the CAD) has not arrived yet.",
        fix: Some("zone.list gives each zone's options with a note on why one is not available."),
    },
    Code {
        code: "PREP010",
        severity: Severity::Error,
        meaning: "There is no small feature with that number, so no problem zone either.",
        fix: Some("zone.list gives the zones by number; numbers change after a proposal."),
    },
    Code {
        code: "PREP011",
        severity: Severity::Error,
        meaning: "The Heal step cannot do this: the check has no item of that number, the repair does not mend the item or would leave no triangle, points must be joined first, or the model is a STEP file, whose triangles are cut from the CAD faces.",
        fix: Some(
            "heal.check gives the items by number with their repairs; numbers change after a repair. Mend a STEP file in the CAD program, or save it as a surface file (prepare.save) and heal that.",
        ),
    },
    Code {
        code: "PREP012",
        severity: Severity::Error,
        meaning: "The slice of solid and distance cannot be made: a facet is no triangle, or its place is not a number.",
        fix: Some(
            "Open an STL, a STEP or a surface file and give the place in the units of the model.",
        ),
    },
    Code {
        code: "PREP013",
        severity: Severity::Error,
        meaning: "The model was cut from a STEP file, which says its unit itself; the model is in metres.",
        fix: Some(
            "Leave the unit as it is. To change the size of a part, change it in the CAD program.",
        ),
    },
    Code {
        code: "LOOK001",
        severity: Severity::Error,
        meaning: "A render setting or a material is refused: an environment, preset or colour that does not exist, a value outside its limits, or an item that takes no material of its own.",
        fix: Some(
            "render.status lists the environments and presets; values are 0 to 1, the opacity 0.05 to 1, the exposure -3 to 3 stops.",
        ),
    },
    Code {
        code: "LOOK002",
        severity: Severity::Error,
        meaning: "Fifteen items have materials of their own already, the most one picture draws.",
        fix: Some(
            "Reset one (render.material with reset true), or give several items the look of every surface.",
        ),
    },
    Code {
        code: "SKY001",
        severity: Severity::Error,
        meaning: "The sky's file cannot be read: it is not there, no Radiance picture (.hdr), cut short, black, or no panorama of all directions.",
        fix: Some(
            "Give a panorama twice as wide as high in the Radiance format (.hdr). A picture in another format (EXR, for one) must be converted first.",
        ),
    },
    Code {
        code: "SPH001",
        severity: Severity::Error,
        meaning: "No SPH particles are open.",
        fix: Some(
            "Open a particle file (FoehnCraft's sph/particles_<step>.vtkhdf) with particles.open.",
        ),
    },
    Code {
        code: "SPH002",
        severity: Severity::Error,
        meaning: "The particle file has no field of this name (to colour by, or to filter by kind or body).",
        fix: Some(
            "The message lists the fields of the file; particles.open's result lists them too.",
        ),
    },
    Code {
        code: "SPH003",
        severity: Severity::Error,
        meaning: "A particle setting is out of range: a scale not above 0 or above 100, a slab or section without a direction, a slab without a thickness above 0, a detail other than 1, 2 or 4, an unknown colour map or a fixed range not min < max.",
        fix: Some(
            "Give a scale above 0 up to 100, a slab's axis or normal with a thickness above 0, a map of field.style's list or auto, and min < max.",
        ),
    },
    Code {
        code: "SPH004",
        severity: Severity::Error,
        meaning: "The particles lie in one plane: a two-dimensional SPH run has no liquid surface and no section.",
        fix: Some("Show them as spheres (particles.set form spheres, section null)."),
    },
    Code {
        code: "PORO001",
        severity: Severity::Error,
        meaning: "The porous structure is refused: KoflCraft's check of the file (koflcraft.porous) or its reading of the housing found problems, listed with where they are.",
        fix: Some(
            "Change what the message names (docs/porous.md of KoflCraft); a change refused leaves the structure as it was.",
        ),
    },
    Code {
        code: "PORO002",
        severity: Severity::Error,
        meaning: "No porous structure is open.",
        fix: Some("Start one with porous.new or open a file with porous.open."),
    },
    Code {
        code: "PORO003",
        severity: Severity::Error,
        meaning: "The exact surface was not made: the grid would be too large, or a number is out of range.",
        fix: Some(
            "Lower the resolution or the cells shown; in a housing, larger cells or a smaller housing.",
        ),
    },
    Code {
        code: "PORO004",
        severity: Severity::Error,
        meaning: "A porous structure file could not be read or written.",
        fix: Some("Check the path and that the folder exists and is writable."),
    },
    Code {
        code: "PORO005",
        severity: Severity::Error,
        meaning: "There is no surface to take as the housing: nothing open came from an STL or a STEP file.",
        fix: Some("Give path, or open the housing's STL or STEP file first."),
    },
];

/// Every code: the tools' own, then the mesh and render codes.
pub fn codes() -> &'static [Code] {
    static ALL: OnceLock<Vec<Code>> = OnceLock::new();
    ALL.get_or_init(|| {
        let mut v = OWN.to_vec();
        for (code, meaning, fix) in murmel_mesh::CODES.iter().chain(murmel_render::CODES) {
            let severity = if murmel_mesh::WARNINGS.contains(code) {
                Severity::Warning
            } else {
                Severity::Error
            };
            v.push(Code {
                code,
                severity,
                meaning,
                fix: Some(fix),
            });
        }
        v
    })
}

pub fn code(id: &str) -> Option<&'static Code> {
    codes().iter().find(|c| c.code == id)
}

#!/usr/bin/env python3
"""Make the pictures of docs/gallery/ with `murmel run`, without a window.

    make_gallery.py --murmel target/release/murmel --data DATA --out OUT [name ...]

DATA is the folder the recipes read from (README.md says what belongs in it).
Each shot is a list of the same tool calls the window makes.
"""

import argparse
import json
import pathlib
import subprocess
import sys
import tempfile
import time

TJ = "t-junction/run_fine/fields.vtkhdf"
FINS = "finned-pipe-result.vtkhdf"
BUBBLE = "fields.vtkhdf"
STEP = "test-fixtures/step/"


def call(tool, **values):
    return {"tool": tool, "input": values}


def field(name, **style):
    """Colour by a field, in the style given."""
    calls = [call("display.color_by", by="field", field=name)]
    if style:
        calls.append(call("field.style", field=name, **style))
    return calls


def opened(path):
    return [call("mesh.open", path=path), call("display.render_mode", mode="shaded")]


def camera(target, distance, yaw, pitch, **more):
    return [call("view.set_camera", target=target, distance=distance,
                 yaw_deg=yaw, pitch_deg=pitch, **more)]


def fit(view="iso", zoom=None, turn=None):
    calls = [call("view.standard", view=view)]
    if turn:
        calls.append(call("view.orbit", yaw_deg=turn[0], pitch_deg=turn[1]))
    calls.append(call("view.fit"))
    if zoom:
        calls.append(call("view.zoom", factor=zoom))
    return calls


def picture(**more):
    return [call("export.image", **{"width": 1600, "height": 1000, **more})]


def render(environment, **more):
    return [call("render.set", environment=environment, **more)]


def material(item, preset, **more):
    return [call("render.material", item=item, preset=preset, **more)]


PLAIN = {"legend": False, "axes": False}


def traced(rays=200, **more):
    return picture(ray_traced=True, rays=rays, **{**PLAIN, "width": 1280, "height": 720, **more})


def splash(step, **more):
    """FoehnCraft's water column on a block, as water on a pale floor."""
    return [call("series.open", path="splash", step=step),
            call("particles.set", form="surface", color="solid", detail=2),
            call("geometry.add", path="tank.stl"), call("geometry.add", path="block.stl"),
            call("display.sides", item="geometry:1", on=False),
            call("display.sides", item="geometry:2", on=False)] \
        + render("outdoor", exposure=0.2, **more) + material("particles", "water") \
        + material("geometry:1", "ceramic", color="#8C97A3") + material("geometry:2", "copper") \
        + camera([1.2, 0.5, 0.3], 3.75, 215, 17)


TJ_VIEW = camera([0.05, 0.12, 0.05], 0.62, -38, 26)

SHOTS = {
    # --- meshes -------------------------------------------------------------
    "prism-layers": [call("mesh.open", path=TJ), call("display.color_by", by="solid")]
    + camera([0.0, 0.018, 0.027], 0.055, 0, 0, projection="orthographic") + picture(**PLAIN),
    "cell-quality": [call("mesh.open", path=TJ),
                     call("display.color_by", by="quality", metric="non_orthogonality")]
    + camera([0.0, 0.01, 0.03], 0.16, 35, 22) + picture(),
    "inside-colour": opened(STEP + "flanged_elbow.step")
    + [call("display.color_by", by="solid"), call("clip.set", axis="y", mode="flat")]
    + fit("iso", 0.75) + picture(**PLAIN),
    # --- results ------------------------------------------------------------
    "temperature-section": opened(TJ) + field("temperature", mode="banded", lines=True)
    + [call("geometry.set", look="faces")]
    + camera([0.0, 0.115, 0.045], 0.66, 0, 0, projection="orthographic") + picture(),
    "mixing-streamlines": opened(TJ) + field("temperature")
    + [call("stream.set", seed="patch", patch="inlet_hot", count=60, look="tubes",
            color="field", color_field="temperature"),
       call("stream.set", new=True, seed="patch", patch="inlet_cold", count=40, look="tubes",
            color="field", color_field="temperature")]
    + TJ_VIEW + picture(),
    "vortices": opened(TJ) + field("temperature")
    + [call("field.derive", quantity="q-criterion"),
       call("iso.set", field="q_criterion", value=300, color="field"),
       call("geometry.set", look="outline")]
    + camera([0.02, 0.055, 0.015], 0.28, -38, 26) + picture(),
    "wall-values": opened(TJ) + [call("surface.set", patches=["walls"], field="wall_shear_stress"),
                                 call("geometry.set", look="outline")]
    + camera([0.02, 0.08, 0.03], 0.4, 40, 24) + picture(),
    "schlieren": opened("h2_bubble/" + BUBBLE)
    + [call("view.standard", view="top"), call("schlieren.set", look="exponential"),
       call("view.fit"), call("view.zoom", factor=0.72)] + picture(height=640, **PLAIN),
    "calculator": opened(FINS) + [call("field.calculate", name="heat_gradient",
                                       formula="mag(grad(temperature))"),
                                  call("slice.set", axis="z", offset=0.0)]
    + field("heat_gradient", map="inferno", range="fixed", min=0, max=30000)
    + [call("geometry.set", shown=False)]
    + camera([0.018, 0, 0.03], 0.19, -90, 90) + picture(),
    "datum-surface": opened(TJ) + field("temperature")
    + [call("geometry.set", look="outline"),
       call("datum.set", shape="cylinder", radius=0.02, length=0.5,
            centre=[0, 0.15, 0], axis=[0, 1, 0])]
    + camera([0.0, 0.08, 0.03], 0.42, -38, 26) + picture(),
    "cutout": [call("geometry.add", path=f"hx/{part}.stl", fit=True)
               for part in ("housing", "tubes", "plates")]
    + [call("cutout.set", shape="box", centre=[100, 150, 60], size=[200, 300, 120],
            targets=["geometry:1"])]
    + render("studio", ground=True) + material("geometry:2", "copper")
    + fit("iso", 0.7) + picture(**PLAIN),
    "ride": opened(TJ) + field("temperature")
    + [call("stream.set", seed="patch", patch="inlet_hot", count=30, look="tubes",
            color="field", color_field="temperature"),
       call("geometry.set", look="faces"),
       call("ride.set", seconds=20, horizon="level"), call("ride.object", shape="jet"),
       call("export.movie", motion="ride", width=900, height=506, fps=15, legend=False,
            axes=False)],
    # --- materials and light --------------------------------------------------
    # --- from CAD to mesh -----------------------------------------------------
    "glass-exchanger": [call("geometry.add", path=f"hx/{part}.stl", fit=True)
                        for part in ("housing", "tubes", "plates")]
    + render("soft_box", floor=True) + material("geometry:1", "glass")
    + material("geometry:2", "copper") + material("geometry:3", "steel")
    + fit("iso", 0.64, turn=(25, -12)) + traced(120),
    "splash": splash(2377) + traced(300),
    "splash-movie": splash(0) + [call("export.movie", motion="series", **{"from": 728}, hold=0.125,
                                      width=900, height=506, fps=8, supersample=3, **PLAIN)],
    "materials": [call("geometry.add", path=f"elbows/{n}.stl", fit=True) for n in range(6)]
    + render("studio", floor=True)
    + [c for n, m in enumerate(("chrome", "gold", "copper", "brushed_steel", "ceramic", "glass"))
       for c in material(f"geometry:{n + 1}", m)
       + [call("display.sides", item=f"geometry:{n + 1}", on=False)]]
    + fit("iso", 0.92, turn=(-40, 6)) + traced(120),
    "gyroid": [call("porous.new", family="tpms"),
                      call("porous.set", type="gyroid", cell=5.0, wall=0.5, cells=[8, 4, 4]),
                      call("porous.grade", thickness={"x": {"kind": "linear", "over": [0, 40],
                                                            "from": 0.7, "to": 2.6}},
                           cell={"z": {"kind": "smooth", "over": [0, 20], "from": 1, "to": 0.6}})]
    + render("studio") + material("porous", "copper") + fit("iso", 0.85) + picture(**PLAIN),
    "honeycomb": [call("porous.new", family="honeycomb"),
                  call("porous.set", shape="hexagon", wall=0.25, cells=[8, 8, 2])]
    + render("soft_box", exposure=0.4) + material("porous", "ceramic")
    + fit("iso", 0.85, turn=(0, 20)) + picture(**PLAIN),
    "gyroid-in-can": opened("test-fixtures/porous/can.stl")
    + [call("porous.new", family="tpms"), call("porous.set", cell=10.0, wall=1.0),
       call("porous.house"), call("porous.set", show="solid"),
       call("clip.set", axis="y")]
    + render("studio") + material("porous", "aluminium") + fit("iso", 0.8) + picture(**PLAIN),
}


def main():
    ask = argparse.ArgumentParser(description=__doc__)
    ask.add_argument("--murmel", default="target/release/murmel")
    ask.add_argument("--data", default=".")
    ask.add_argument("--out", default="gallery-pictures")
    ask.add_argument("--small", action="store_true", help="a quick look: half size, few rays")
    ask.add_argument("names", nargs="*")
    given = ask.parse_args()
    out = pathlib.Path(given.out).resolve()
    out.mkdir(parents=True, exist_ok=True)
    murmel = pathlib.Path(given.murmel).resolve()
    failed = []
    for name in given.names or SHOTS:
        calls = json.loads(json.dumps(SHOTS[name]))
        last = calls[-1]["input"]
        movie = calls[-1]["tool"] == "export.movie"
        last.setdefault("path", str(out / f"{name}.{'mp4' if movie else 'png'}"))
        if given.small:
            last["width"] //= 2
            last["height"] //= 2
            if last.get("ray_traced"):
                last["rays"] = 24
        with tempfile.NamedTemporaryFile("w", suffix=".json") as script:
            json.dump(calls, script)
            script.flush()
            start = time.time()
            done = subprocess.run([murmel, "run", "--script", script.name], cwd=given.data,
                                  capture_output=True, text=True)
        print(f"{name}: {'ok' if done.returncode == 0 else 'FAILED'} {time.time() - start:.0f} s",
              flush=True)
        if done.returncode:
            failed.append(name)
            for step in json.loads(done.stdout or "{}").get("calls", []):
                for said in step.get("diagnostics", []):
                    if said.get("severity") == "error":
                        print(f"  {step.get('tool')}: {said['message']} {said.get('fix', '')}")
            if done.stderr:
                print(" ", done.stderr[-500:])
    sys.exit(bool(failed))


if __name__ == "__main__":
    main()

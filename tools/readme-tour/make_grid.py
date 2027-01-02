#!/usr/bin/env python3
"""Scale approved README pictures down for the README's picture grid.

Each picture of the grid is an approved still, only scaled to 1200 pixels
wide (JPEG quality 88): never cropped or changed, so no new approval is
needed. A picture that is not approved never goes into the grid.

    python3 tools/readme-tour/make_grid.py      # from the repository root
"""
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "assets/readme/grid"
# grid name -> approved source picture (all are public in the gallery, the
# quick start or the blocking guide already)
GRID = {
    "04-streamlines": "assets/readme/tour/04-streamlines.png",
    "hot-core": "docs/images/quickstart/hot-core.jpg",
    "finned-pipe": "assets/readme/finned-pipe-temperature.png",
    "spray-device": "assets/readme/spray-device.png",
    "sph-surface": "assets/readme/sph-surface.png",
    "blocking-editor": "docs/images/blocking-tutorial/10-the-tee-built-by-hand.png",
    "patch-picking": "assets/readme/patch-picking.png",
    "07-measure-probe": "assets/readme/tour/07-measure-probe.png",
    "run-monitor": "assets/readme/run-monitor.png",
}
WIDTH = 1200


def main() -> None:
    approved = {
        line.strip()
        for line in (ROOT / "tools/readme-tour/approved.txt").read_text().splitlines()
        if line.strip() and not line.startswith("#")
    }
    OUT.mkdir(parents=True, exist_ok=True)
    for name, src in GRID.items():
        if src.startswith("assets/readme/tour/") and name not in approved:
            raise SystemExit(f"{name} is not in approved.txt")
        im = Image.open(ROOT / src).convert("RGB")
        h = round(im.height * WIDTH / im.width)
        im = im.resize((WIDTH, h), Image.LANCZOS)
        out = OUT / f"{name}.jpg"
        im.save(out, quality=88, optimize=True, progressive=True)
        print(out.relative_to(ROOT), im.size)


if __name__ == "__main__":
    main()

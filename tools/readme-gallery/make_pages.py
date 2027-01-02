#!/usr/bin/env python3
"""Write docs/gallery.md's entries from the category pages in docs/gallery/.

    python3 tools/readme-gallery/make_pages.py [--check]

An entry is written once, on its category page. The gallery page shows all of
them below its contents; everything after its marker line is made here, in
the order of the table of categories above the marker.
"""

import pathlib
import re
import sys

DOCS = pathlib.Path(__file__).resolve().parents[2] / "docs"
INDEX = DOCS / "gallery.md"
MARK = "<!-- below: made by tools/readme-gallery/make_pages.py from docs/gallery/ -->"


def up(text):
    """Paths as seen from docs/ instead of docs/gallery/."""
    text = re.sub(r"\]\([a-z]+\.md#", "](#", text)  # another category: on this page too
    return re.sub(r'(\]\(|(?:src|href)=")\.\./', r"\1", text)


def page(path):
    """A category page's name, its table rows and its entries."""
    text = path.read_text()
    table, entries = text.split('\n<a id="', 1)
    title = re.search(r"^# Gallery: (.+)$", table, re.M)[1]
    rows = re.findall(r"^\| \d.*$", table, re.M)
    return title, rows, '<a id="' + entries.rstrip()


def main():
    old = INDEX.read_text()
    head = old.split(MARK)[0].rstrip()
    pages = [page(DOCS / link) for link in re.findall(r"^\| \*\*\[[^]]+\]\((gallery/[a-z]+\.md)\)", head, re.M)]
    out = [head, "", MARK, "", "## Contents", "", "| # | Picture | How |", "|---|---|---|"]
    for title, rows, _ in pages:
        out += [f"| | **{title}** | |"] + [up(row) for row in rows]
    for title, _, entries in pages:
        entries = re.sub(r"^## ", "### ", up(entries), flags=re.M)
        out += ["", f"## {title}", "", entries]
    new = "\n".join(out) + "\n"
    if "--check" in sys.argv:
        sys.exit("docs/gallery.md is not what its pages give" if new != old else 0)
    INDEX.write_text(new)


if __name__ == "__main__":
    main()

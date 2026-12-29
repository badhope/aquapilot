#!/usr/bin/env python3
"""Inline web/src/* sources into the single embedded console index.html.

The console is shipped as one offline HTML file (embedded in the Rust binary
via include_str!). Edit files under web/src/ and run this script; CI runs
`--check` to guarantee index.html stays in sync with its sources.
"""

from __future__ import annotations

import argparse
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
SRC = HERE / "src"
DEFAULT_OUTPUT = HERE / "index.html"
PARTS = [
    ("/*__AQUAPILOT_APP_CSS__*/", "app.css"),
    ("/*__AQUAPILOT_VENDOR_D3_DSV_JS__*/", "vendor-d3-dsv.js"),
    ("/*__AQUAPILOT_VENDOR_CYTOSCAPE_JS__*/", "vendor-cytoscape.js"),
    ("/*__AQUAPILOT_APP_JS__*/", "app.js"),
    ("/*__AQUAPILOT_VENDOR_THREE_JS__*/", "vendor-three.js"),
    ("/*__AQUAPILOT_VENDOR_CANNON_JS__*/", "vendor-cannon.js"),
    ("/*__AQUAPILOT_SCENE3D_JS__*/", "scene3d.js"),
]


def render() -> str:
    template = (SRC / "index.template.html").read_text(encoding="utf-8")
    for placeholder, filename in PARTS:
        count = template.count(placeholder)
        if count != 1:
            raise RuntimeError(f"{filename}: placeholder must appear exactly once, got {count}")
        template = template.replace(placeholder, (SRC / filename).read_text(encoding="utf-8"))
    return template


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="verify index.html matches web/src without writing")
    parser.add_argument("--output", type=Path, default=DEFAULT_OUTPUT)
    args = parser.parse_args()
    rendered = render()
    if args.check:
        if not args.output.exists():
            print(f"missing {args.output}", file=sys.stderr)
            return 1
        current = args.output.read_text(encoding="utf-8")
        if current != rendered:
            print("index.html is out of sync with web/src; run web/build.py", file=sys.stderr)
            return 1
        print(f"web console sources in sync ({len(rendered.encode('utf-8'))} bytes)")
        return 0
    args.output.write_text(rendered, encoding="utf-8")
    print(f"wrote {args.output} ({len(rendered.encode('utf-8'))} bytes)")
    return 0


if __name__ == "__main__":
    sys.exit(main())

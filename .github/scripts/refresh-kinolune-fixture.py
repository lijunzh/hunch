#!/usr/bin/env python3
"""Rebuild tests/fixtures/kinolune.jsonl from a Kinolune checkout.

Usage: refresh-kinolune-fixture.py <kinolune checkout>

Keeps each group's file names and, for labelled files, the title, year,
season and episode in the name. The output is under Kinolune's MPL-2.0
license; see tests/fixtures/ATTRIBUTION.md. Afterwards, update the commit
there and run:

    HUNCH_UPDATE_WRONG=1 cargo test --test labelled_names
"""

import json
import pathlib
import re
import sys


def numbers(*values):
    """The whole numbers in the first of `values` that has any."""
    for value in values:
        items = value if isinstance(value, list) else [value]
        found = {int(float(v)) for v in items if re.fullmatch(r"\d+(\.\d+)?", str(v))}
        if found:
            return sorted(found)
    return []


def labelled(path, label):
    title = label.get("title")
    fields = {
        "path": path,
        "title": title[0] if isinstance(title, list) else title,
        "year": numbers(label.get("year")),
        "season": numbers(label.get("season"), label.get("seasons")),
        "episode": numbers(label.get("episodes"), label.get("absolute")),
    }
    return {k: v for k, v in fields.items() if v}


corpus = pathlib.Path(sys.argv[1]) / "tools/recognition-eval/corpus/v0"
out = pathlib.Path(__file__).parents[2] / "tests/fixtures/kinolune.jsonl"
lines = []
for split in ("train", "dev", "test"):
    for line in (corpus / f"{split}.jsonl").read_text(encoding="utf-8").splitlines():
        case = json.loads(line)
        labels = {f["path"]: f.get("parse") for f in case["labels"]["files"]}
        files = [
            labelled(f["path"], labels[f["path"]]) if labels.get(f["path"]) else f["path"]
            for f in case["input"]["files"]
        ]
        lines.append(json.dumps({"id": case["id"], "files": files}, ensure_ascii=False, separators=(",", ":")))
out.write_text("\n".join(lines) + "\n", encoding="utf-8")
print(f"{len(lines)} groups written to {out}")

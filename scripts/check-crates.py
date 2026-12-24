# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (C) 2026 Waseem Anjum

"""Ask the public OSV database about every crate in Cargo.lock that ships on Windows.

Only names and versions of public crates are sent."""
import json, re, subprocess, urllib.request, pathlib
root = pathlib.Path(__file__).resolve().parent.parent / "src-tauri"
tree = subprocess.run(["cargo", "tree", "--target", "x86_64-pc-windows-msvc", "-e", "normal,build", "--prefix", "none"],
                      cwd=root, capture_output=True, text=True, check=True).stdout
crates = sorted({m.groups() for l in tree.splitlines() if (m := re.match(r"(\S+) v(\d\S*)", l))})
found = 0
for i in range(0, len(crates), 500):
    part = crates[i:i + 500]
    body = {"queries": [{"package": {"name": n, "ecosystem": "crates.io"}, "version": v} for n, v in part]}
    r = urllib.request.Request("https://api.osv.dev/v1/querybatch", json.dumps(body).encode(), {"Content-Type": "application/json"})
    for (n, v), a in zip(part, json.load(urllib.request.urlopen(r, timeout=60))["results"]):
        for x in a.get("vulns", []):
            found += 1
            print(n, v, x["id"])
print(f"{len(crates)} crates asked, {found} notices")

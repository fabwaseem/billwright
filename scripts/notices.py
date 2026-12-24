# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (C) 2026 Waseem Anjum

"""Write src-tauri/THIRD-PARTY-NOTICES.txt: every crate, npm package and font that ships, with its licence text.

Run after changing dependencies: python scripts/notices.py. It covers
Windows, Linux and macOS together. Cargo may fetch sources of crates for the other systems."""
import json, pathlib, re, subprocess
root = pathlib.Path(__file__).resolve().parent.parent
tauri = root / "src-tauri"
NAMES = re.compile(r"^(licen[cs]e|copying|notice|unlicense|copyright)", re.I)


def run(args, cwd, shell=False):
    return subprocess.run(args, cwd=cwd, capture_output=True, text=True, encoding="utf-8", check=True, shell=shell).stdout


def texts(folder):
    return [f.read_text("utf-8", "replace").replace("\r\n", "\n").strip()
            for f in sorted(folder.iterdir()) if f.is_file() and NAMES.match(f.name)]


items, authors = [], {}
tree = run(["cargo", "tree", "--target", "all", "-e", "normal", "--prefix", "none", "-f", "{p}"], tauri)
used = {m.groups() for l in tree.splitlines() if (m := re.match(r"(\S+) v(\d\S*)", l))}
meta = json.loads(run(["cargo", "metadata", "--format-version", "1"], tauri))
for p in meta["packages"]:
    if (p["name"], p["version"]) in used and p["name"] != "billwright":
        items.append((p["name"], p["version"], p["license"] or "see text", p["repository"] or "",
                      texts(pathlib.Path(p["manifest_path"]).parent)))
        authors[p["name"], p["version"]] = p["authors"]
npm = json.loads(run("pnpm licenses list --prod --json", root, True))
for licence, packs in npm.items():
    for p in packs:
        for path, version in zip(p["paths"], p["versions"]):
            items.append((p["name"], version, licence, p.get("homepage") or "", texts(pathlib.Path(path))))
tw = root / "node_modules/tailwindcss"
j = json.loads((tw / "package.json").read_text("utf-8"))
items.append((j["name"], j["version"], j["license"], j["homepage"], texts(tw)))
items.append(("Libertinus fonts", "bundled", "OFL-1.1", "https://github.com/alerque/libertinus",
              [(tauri / "assets/fonts/OFL-Libertinus.txt").read_text("utf-8").strip()]))
items.append(("EN 16931 code lists", "1.3.17", "EUPL-1.2", "https://github.com/ConnectingEurope/eInvoicing-EN16931",
              [(tauri / "assets/codelists/EUPL-1.2.txt").read_text("utf-8").strip()]))
items.sort(key=lambda x: x[0].lower())

# A few crates name a licence without shipping its text. The same standard text is taken from another package here,
# and for MIT the crate's own authors are put in the copyright line.
MIT = next(t for i in items for t in i[4] if i[2] == "MIT" and "Permission is hereby granted" in t)
MIT = MIT[MIT.index("Permission is hereby granted"):]
MPL = next(t for i in items for t in i[4] if "Mozilla Public License Version 2.0" in t)
BSD = next(i[4] for i in items if i[0] == "alloc-no-stdlib")
for n, i in enumerate(items):
    if not i[4]:
        who = ", ".join(re.sub(r"\s*<[^>]*>", "", a) for a in authors.get(i[:2], [])) or f"the {i[0]} authors"
        t = [MPL] if "MPL" in i[2] else BSD if "BSD-3" in i[2] else [f"MIT License\n\nCopyright (c) {who}\n\n{MIT}"]
        assert t and ("MIT" in i[2] or "MPL" in i[2] or "BSD-3" in i[2]), i
        print("standard text used for", i[0], i[2], "|", who)
        items[n] = (*i[:4], t)

groups = {}
for i in items:
    for t in i[4]:
        groups.setdefault(t, []).append(f"{i[0]} {i[1]}")
out = ["Billwright contains the following software and fonts made by others.",
       "Each stays under its own licence. The licence texts follow the list.", ""]
out += [f"{n} {v}\n    {l}{'  ' + r if r else ''}" for n, v, l, r, _ in items]
for t, who in sorted(groups.items(), key=lambda g: -len(g[1])):
    out += ["", "=" * 78, "For: " + ", ".join(dict.fromkeys(who)), "=" * 78, "", t]
(tauri / "THIRD-PARTY-NOTICES.txt").write_text("\n".join(out) + "\n", "utf-8")
print(len(items), "entries,", len(groups), "texts")
print("licences:", sorted({i[2] for i in items}))
print("no text in the package:", [(i[0], i[2]) for i in items if not i[4]])

#!/usr/bin/env python3
"""Prepares what the game's Downloads screen offers: the files to attach to
the release «descargas» and the list that the game reads (docs/descargas.md).

    descargas.py WORK OUT [--from LIST] [--game FOLDER --build N]

WORK/descargas.json is a list of items as the game wants them, but for what
this program works out: instead of `picture` a file of WORK, instead of
`files` either `zips` (archives ready, by their path) or nothing, and then
the item's `places` are taken from WORK/ReTzar and packed.

--from takes the list already published (its address or a file) and changes
in it only what WORK/descargas.json brings, by `id`, and the game's files
given; the rest stays as it is, and OUT holds only what is to be uploaded.
Without WORK/descargas.json only the game changes.

--address says where the list will be from now on, its full address, the best
first; repeat it for others to try when that one fails. Games remember them.

--game adds the version of the game itself: the paths given with --game-file
are read from FOLDER, a Windows build, each in a ZIP of its own. N is the
number in src/downloads/update.rs, which must go up with every version."""
import argparse
import hashlib
import json
import pathlib
import re
import shutil
import urllib.request
import zipfile


def sha(path):
    with open(path, "rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def described(path):
    """Addresses are relative to the list's own."""
    return {"url": path.name, "size": path.stat().st_size, "sha256": sha(path)}


def pack(out, root, places):
    """Always the same bytes for the same files, so that a list made again
    does not make anybody download again."""
    with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as z:
        for place in places:
            top = root / place
            if not top.exists():
                raise SystemExit(f"{top} is missing")
            files = [top] if top.is_file() else sorted(p for p in top.rglob("*") if p.is_file())
            for file in files:
                info = zipfile.ZipInfo(file.relative_to(root).as_posix(), (2026, 1, 1, 0, 0, 0))
                info.compress_type = zipfile.ZIP_DEFLATED
                info.external_attr = 0o644 << 16
                z.writestr(info, file.read_bytes())
    return out


def main():
    a = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    a.add_argument("work", type=pathlib.Path)
    a.add_argument("out", type=pathlib.Path)
    a.add_argument("--from", dest="published")
    a.add_argument("--address", action="append", default=[])
    a.add_argument("--game", type=pathlib.Path)
    a.add_argument("--game-file", action="append", default=[])
    a.add_argument("--build", type=int)
    a.add_argument("--system", default="windows")
    a = a.parse_args()
    a.out.mkdir(parents=True, exist_ok=True)
    listed = {"format": 1, "items": []}
    if a.published:
        if "://" in a.published:
            listed = json.load(urllib.request.urlopen(a.published))
        else:
            listed = json.loads(pathlib.Path(a.published).read_text("utf-8"))
    described_by = a.work / "descargas.json"
    if not a.published or described_by.exists():
        items = json.loads(described_by.read_text("utf-8"))
    else:
        items = []
    for item in items:
        if name := item.pop("picture", None):
            source = a.work / name
            to = a.out / (item["id"] + source.suffix)
            shutil.copyfile(source, to)
            item["picture"] = described(to)
        zips = []
        for ready in item.pop("zips", []):
            source = pathlib.Path(ready)
            to = a.out / source.name
            if not to.exists() or to.stat().st_size != source.stat().st_size:
                shutil.copyfile(source, to)
            zips.append(to)
        zips = zips or [pack(a.out / f"{item['id']}.zip", a.work / "ReTzar", item["places"])]
        item["files"] = [described(z) for z in zips]
    new = {i["id"]: i for i in items}
    listed["items"] = [new.pop(i["id"], i) for i in listed["items"]] + list(new.values())
    if a.game:
        # Who comes from an older version needs what changed before this one too.
        before = listed.setdefault("game", {}).get(a.system, {"build": 0, "files": []})
        if not a.build or a.build <= before["build"] or a.build < 2:
            raise SystemExit("--build must be higher than every version published")
        files = [f for f in before["files"] if f["path"] not in a.game_file]
        for path in a.game_file:
            safe = re.sub(r"[^A-Za-z0-9]+", "-", path).strip("-").lower()
            to = pack(a.out / f"juego-{a.build}-{safe}.zip", a.game, [path])
            files.append({"path": path, "sha256": sha(a.game / path), "zip": described(to)})
        listed["game"][a.system] = {"build": a.build, "files": files}
    if a.address:
        if not all(x.startswith("https://") for x in a.address):
            raise SystemExit("--address takes https:// addresses")
        listed["direcciones"] = a.address
    (a.out / "catalogo.json").write_text(json.dumps(listed, ensure_ascii=False, indent=1) + "\n", "utf-8")
    for f in sorted(a.out.iterdir()):
        print(f"{f.stat().st_size:>12}  {f.name}")


main()

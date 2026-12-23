"""Bind supplemental notices, preferred sources and embedded assets to reviewed bytes."""
from pathlib import Path
import re
import tarfile
import urllib.request

from audit_licenses import POLICY, ROOT, read, sha

BASE = POLICY.parent
SUPPLEMENT = BASE/"supplement.json"


def check_assets(root=ROOT):
    base = root/"docs/operations/licensing"
    assets = read(base/"assets.json")
    for name, row in assets.items():
        path = root/name
        if not path.resolve().is_relative_to(root) or path.is_symlink() or sha(path.read_bytes()) != row["sha256"]:
            raise ValueError("asset drift: "+name)
    image = read(base/"distroless.json")
    line = "FROM gcr.io/distroless/static-debian12:nonroot@sha256:"+image["index"]
    if (root/"cms/deploy/docker/Dockerfile").read_text().splitlines().count(line) != 1:
        raise ValueError("base image drift")


def supplement(cache):
    dest = cache/"supplement"
    dest.mkdir(exist_ok=True, parents=True)
    for name, row in read(SUPPLEMENT).items():
        if not re.fullmatch(r"[A-Za-z0-9_-]+(?:\.tar\.gz|\.tgz|\.ttf|\.txt)", name):
            raise ValueError(name)
        file = dest/name
        if file.is_symlink():
            raise ValueError(name)
        if file.exists():
            body = file.read_bytes()
        else:
            url = row["url"]
            if not url.startswith(("https://raw.githubusercontent.com/", "https://codeload.github.com/",
                                   "https://registry.npmjs.org/")):
                raise ValueError(url)
            with urllib.request.urlopen(url, timeout=90) as resp:
                body = resp.read()
        if sha(body) != row["sha256"]:
            raise ValueError("supplement drift: "+name)
        if not file.exists():
            file.write_bytes(body)
        yield name, body


def extra_notices(cache):
    for name, body in supplement(cache):
        if name.endswith(".txt"):
            yield name, body
        elif name.endswith((".tar.gz", ".tgz")):
            with tarfile.open(cache/"supplement"/name) as tar:
                for f in tar:
                    if f.isfile() and re.match(r"^(license|copying|notice)([.-]|$)", Path(f.name).name, re.I):
                        yield name+"/"+f.name, tar.extractfile(f).read()
    for archive, member, limit in [
        ("bech32-0.9.1", "src/lib.rs", 19),
        ("r-efi-6.0.0", "AUTHORS", None),
        ("io_tee-0.1.1", "README.md", None),
    ]:
        with tarfile.open(cache/(archive+".crate")) as tar:
            data = tar.extractfile(archive+"/"+member).read()
            yield archive+"/"+member, b"".join(data.splitlines(True)[:limit])
    yield "io_tee and Apache-2.0 selections", (BASE/"texts/Apache-2.0.txt").read_bytes()
    mit = (BASE/"texts/MIT.txt").read_bytes()
    yield "libwebp-sys 0.9.6 binding, Cargo.toml.orig", (
        b"Authors: XianYou, Kornel Lesi\xc5\x84ski\nMIT License\n\n"+mit[mit.index(b"Permission is hereby granted"):])


def selection_table():
    rights = read(BASE/"rights.json")
    rows = ["OpenDash CMS third-party materials", "",
            "Component | declared terms | selection | notice reference | source archive path"]
    for key, item in sorted(rights["records"].items()):
        rows.append(" | ".join([key, item["declared"], item["selected"], item["evidence"], item["preferred_source"]]))
    rows.extend(["", "Supplemental material in the matching source archive"])
    for name, item in read(SUPPLEMENT).items():
        rows.append(f"vendor/supplement/{name} | {item['url']} | SHA-256 {item['sha256']}")
    return ("\n".join(rows)+"\n\n").encode()


def validate_decisions(rights, root=ROOT):
    base = root/"docs/operations/licensing"
    extra = read(base/"supplement.json")
    archives = read(root/"docs/verification/open-source-foundation-v1/archive-inventory.json")
    known = {"vendor/"+v["archive"] for v in archives.values()}
    known.update("vendor/supplement/"+n for n in extra)
    for key, row in rights["records"].items():
        declared = row["declared"]
        selected = row["selected"]
        if declared == "(MIT OR Apache-2.0) AND Unicode-3.0":
            allowed = {"MIT AND Unicode-3.0"}
        elif key == "npm:node_modules/tinymce@8.11.1" and declared == "SEE LICENSE IN license.md":
            allowed = {"GPL-2.0-or-later"}
        elif key == "cargo:self_cell@1.3.0":
            allowed = {"Apache-2.0"}
        else:
            allowed = set(re.split(" OR |/", declared))
        if selected not in allowed or row["preferred_source"] not in known:
            raise ValueError("unreviewed selection or source: "+key)
        ref = row["evidence"]
        if ref.startswith("supplement.json#"):
            ok = key in extra[ref.split("#")[1]]["package"]
        elif ref.startswith("archive-inventory.json#"):
            other = ref.split("#")[1]
            ok = bool(archives[other]["notices"]) and (key == other or
                (key.startswith("cargo:sqlx-") and other == "cargo:sqlx@"+key.rsplit("@", 1)[1]) or
                (key.startswith("npm:node_modules/@") and
                 other == "npm:node_modules/"+key.split("/")[1][1:]+"@"+key.rsplit("@", 1)[1]) or
                (key.startswith("npm:node_modules/lightningcss-") and
                 other == "npm:node_modules/lightningcss@"+key.rsplit("@", 1)[1]))
        else:
            ok = ref.startswith("vendor/"+archives[key]["archive"]+"#") and key in {
                "cargo:r-efi@6.0.0", "cargo:io_tee@0.1.1", "cargo:bech32@0.9.1", "cargo:libwebp-sys@0.9.6"}
        if not ok:
            raise ValueError("mismatched evidence: "+key)

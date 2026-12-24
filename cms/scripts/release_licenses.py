"""Source and notice staging. Local previews never grant rights or authorize publication."""
import argparse
import gzip
import io
import json
import os
import re
import subprocess
import sys
import tarfile
import tempfile
from pathlib import Path, PurePosixPath

from audit_licenses import ROOT, read, sha
from license_inputs import collect
from license_evidence import check_assets, extra_notices, selection_table, supplement

FILES = ("LICENSE", "NOTICE", "THIRD_PARTY_NOTICES.txt", "SOURCE.md")
# Public entry points and reviewed media needed by the offline audits.
PUBLIC_INPUTS = frozenset({
    "SECURITY.md", "CONTRIBUTING.md", "CODE_OF_CONDUCT.md", "docs/ROADMAP.md",
    ".github/PULL_REQUEST_TEMPLATE.md", ".github/ISSUE_TEMPLATE/bug.yml",
    ".github/ISSUE_TEMPLATE/feature.yml",
    *(f"docs/verification/performance-media/vi-{tab}-{width}.png"
      for tab in ("cache", "diagnostics", "images", "videos") for width in (390, 1440)),
})
TEXTS = ROOT / "docs/operations/licensing/texts"
URL = "https://github.com/OpenDash-CMS/opendash-cms/releases"
TAG = re.compile(r"v\d+\.\d+\.\d+(?:-[a-zA-Z0-9.-]+)?")


def require(condition, message):
    if not condition:
        raise ValueError(message)


def digest(path):
    import hashlib
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def revision(root=ROOT):
    if (root / "SOURCE-REVISION.json").exists():
        rev = read(root / "SOURCE-REVISION.json")
        require(re.fullmatch("[0-9a-f]{40}", rev["commit"]) and rev["commit"] == os.environ.get("OPENDASH_SOURCE_SHA")
                and rev["tag"] == os.environ.get("OPENDASH_SOURCE_TAG"), "source revision mismatch")
        if not (root / ".git").exists():
            return rev["commit"]
        require(rev["commit"] == git(root, "rev-parse", "HEAD"), "checkout mismatch")
    return git(root, "rev-parse", "HEAD")


def git(root, *args):
    return subprocess.check_output(["git", *args], cwd=root).decode().strip()


def safe(name, data):
    p = PurePosixPath(name)
    require(not p.is_absolute() and ".." not in p.parts and "\\" not in name and ":" not in name
            and p.parts[0] not in ("database", "runtime") and not set(p.parts) & {".git", "node_modules", ".env", "target"}
            and p.suffix.lower() not in {".pk8", ".pem", ".key", ".sqlite", ".sqlite3", ".age"}, name)
    if re.search(rb"-----BEGIN (?:[A-Z0-9]+ )?PRIVATE KEY-----|gh[pousr]_[A-Za-z0-9]{36,}", data):
        raise ValueError("sensitive source material: "+name)


def packed(out, entries, timestamp):
    seen = set()
    with out.open("xb") as raw, gzip.GzipFile(filename="", fileobj=raw, mode="wb", mtime=0, compresslevel=1) as gz:
        with tarfile.open(mode="w|", fileobj=gz) as tar:
            for name, data, mode in entries:
                safe(name, data)
                require(name.casefold() not in seen, "duplicate path")
                seen.add(name.casefold())
                entry = tarfile.TarInfo(name)
                entry.mtime, entry.mode, entry.size = timestamp, mode, len(data)
                tar.addfile(entry, io.BytesIO(data))


def source(tag, out, cache):
    require(TAG.fullmatch(tag), "invalid tag")
    require(not git(ROOT, "status", "--porcelain"), "dirty checkout")
    commit = revision()
    stamp = int(git(ROOT, "show", "-s", "--format=%ct", commit))
    meta = dict(commit=commit, tree=git(ROOT, "rev-parse", "HEAD^{tree}"), tag=tag)
    check_assets()
    rows = collect(cache)
    if (ROOT/"LICENSE").is_file():
        terms(ROOT)
        require((ROOT/FILES[2]).read_bytes() == notices(rows, cache), "notice drift before archive")
    def files():
        yield "SOURCE-REVISION.json", json.dumps(meta, sort_keys=True).encode(), 0o644
        for line in git(ROOT, "ls-tree", "-rz", commit).strip("\0").split("\0"):
            header, path = line.split("\t", 1)
            if not (path.startswith(("cms/", "docs/operations/licensing/", "LICENSES/", ".github/workflows/"))
                    or path in PUBLIC_INPUTS or path in (*FILES, "README.md", "README.vi.md", "dev.py")):
                continue
            if path in ("cms/fixtures/baseline_0001.sqlite", "cms/crates/opendash-engine/src/smtp/smtp_tests.rs"):
                continue  # Test-only database, never a build input.
            require(header.split()[0] in ("100644", "100755"), path)
            f = ROOT / path
            require(f.is_file() and not f.is_symlink(), path)
            yield path, f.read_bytes(), int(header.split()[0], 8) & 0o777
        for name, body in supplement(cache):
            yield "vendor/supplement/"+name, body, 0o644
        for name in ("archive-inventory.json", "rust.tsv", "npm.tsv"):
            path = "docs/verification/open-source-foundation-v1/"+name
            yield path, (ROOT/path).read_bytes(), 0o644
        manifest = {}
        for key, name, checksum, _ in rows:
            if name not in manifest:
                data = (cache/name).read_bytes()
                require(sha(data) == checksum, key)
                yield "vendor/"+name, data, 0o644
                manifest[name] = dict(input=key, sha256=checksum)
        yield "vendor/index.json", json.dumps(manifest, sort_keys=True).encode(), 0o644
    out.mkdir(parents=True, exist_ok=True)
    dest = out / f"opendash-source-{tag}.tar.gz"
    with tempfile.TemporaryDirectory(dir=out) as tmp:
        path = Path(tmp)/dest.name
        packed(path, files(), stamp)
        require(path.stat().st_size < 2**31, "archive exceeds release asset limit")
        if dest.exists():
            require(digest(path) == digest(dest), "existing source differs")
        else:
            path.rename(dest)
    return dest


def format_notices(data):
    """Normalize the generated report only. Keep original vendor files byte-for-byte."""
    lines = data.replace(b"\r\n", b"\n").split(b"\n")
    return b"\n".join(line.rstrip(b" \t") for line in lines).rstrip(b"\n") + b"\n"


def notices(rows, cache):
    texts = {}
    for key, _, _, licenses in rows:
        for name, data in licenses.items():
            texts.setdefault(data, []).append(key+" / "+name)
    for name, body in extra_notices(cache):
        texts.setdefault(body, []).append("Supplement: "+name)
    for pattern in ("admin/public/assets/licenses/*", "icons/LICENSE*", "crates/*/src/builtin_themes/*/assets/fonts/FONT-LICENSES.txt"):
        for f in sorted((ROOT / "cms").glob(pattern)):
            texts.setdefault(f.read_bytes(), []).append(f.relative_to(ROOT).as_posix())
    report = selection_table()+b"\n".join(("\n".join(names)+"\n").encode()+body+b"\n" for body, names in texts.items())
    return format_notices(report)


def terms(root, preview=False):
    if preview:
        return {"LICENSE": b"LOCAL VALIDATION ONLY. No license grant. Do not distribute.\n",
                "NOTICE": b"Local packaging test only. See the release rights review.\n"}
    for name in FILES[:3]:
        require((root/name).is_file() and (root/name).stat().st_size, "missing reviewed "+name)
    require((root/"LICENSE").read_bytes() == (TEXTS/"GPL-2.0-only.txt").read_bytes(), "GPL text mismatch")
    gpl3 = (TEXTS/"GPL-3.0-only.txt").read_bytes()
    require((root/"LICENSES/GPL-3.0.txt").read_bytes() == gpl3 and
            (root/"NOTICE").read_bytes().endswith(gpl3), "combined license mismatch")
    return {name: (root/name).read_bytes() for name in FILES[:2]}


def documents(src, cache, preview=False):
    with tarfile.open(src, "r:gz") as t:
        first = t.next()
        require(first and first.name == "SOURCE-REVISION.json" and first.isfile(), "missing source metadata")
        meta = json.load(t.extractfile(first))
    tag = meta["tag"]
    require(TAG.fullmatch(tag) and src.name == f"opendash-source-{tag}.tar.gz" and
            meta["commit"] == revision() and tag == os.environ.get("OPENDASH_SOURCE_TAG", tag), "wrong source")
    h = digest(src)
    require(h == os.environ.get("OPENDASH_SOURCE_DIGEST", h if preview else ""), "source digest mismatch")
    files = terms(ROOT, preview)
    files["THIRD_PARTY_NOTICES.txt"] = notices(collect(cache, ROOT), cache)
    if not preview:
        require(files[FILES[2]] == (ROOT/FILES[2]).read_bytes(), "reviewed notice drift")
    files["SOURCE.md"] = (f"# Corresponding source for {tag}\n\n{URL}/download/{tag}/{src.name}\n\n"
                          f"Commit {meta['commit']}\n\nSHA-256 {h}\n\nSee README.md for build instructions.\n").encode()
    return files


def verify_checksums(folder, commit):
    checks = folder/"checksums.txt"
    entries = {}
    for path in folder.rglob("*"):
        require(not path.is_symlink(), "unexpected symlink")
        if path.is_file() and path != checks:
            entries[path.relative_to(folder).as_posix()] = digest(path)
    recorded = {}
    for line in checks.read_text(encoding="utf8").splitlines():
        checksum, name = line.split("  ", 1)
        require(name not in recorded, "duplicate checksum")
        recorded[name] = checksum
    require(recorded == entries and set(FILES) <= entries.keys(), "bundle checksum mismatch")
    manifest = read(folder/"release-manifest.json")
    binary = "opendash.exe" if "windows" in manifest["target"] else "opendash"
    require(manifest["source_sha"] == commit and binary in entries and
            entries[binary] == manifest["binary_sha256"], "manifest drift")


def stage(src, folder, cache, check=False, preview=False):
    for name, data in documents(src, cache, preview).items():
        f = folder/name
        require(not f.is_symlink(), name)
        if check:
            require(f.is_file() and f.read_bytes() == data, "missing or changed "+name)
        else:
            f.write_bytes(data)
            f.chmod(0o644)
    if check:
        verify_checksums(folder, revision())


def stage_env(folder):
    if value := os.environ.get("OPENDASH_SOURCE_ARCHIVE"):
        stage(Path(value), folder, Path(os.environ.get("OPENDASH_VENDOR_CACHE", "vendor")),
              preview=os.environ.get("OPENDASH_LOCAL_PREVIEW") == "1")


def main():
    ap = argparse.ArgumentParser()
    sub = ap.add_subparsers(dest="command", required=True)
    create = sub.add_parser("source")
    create.add_argument("--tag", required=True)
    create.add_argument("--out", type=Path, required=True)
    for cmd in ("stage", "verify"):
        action = sub.add_parser(cmd)
        action.add_argument("--source", type=Path, required=True)
        action.add_argument("--bundle", type=Path, required=True)
        action.add_argument("--preview", action="store_true")
    args = ap.parse_args()
    cache = Path(os.environ.get("OPENDASH_VENDOR_CACHE", str(Path.home()/".cache/opendash-vendor")))
    if args.command == "source":
        print(digest(source(args.tag, args.out, cache)))
    else:
        stage(args.source, args.bundle, cache, args.command == "verify", args.preview)

if __name__ == "__main__":
    try:
        main()
    except (ValueError, KeyError, TypeError) as error:
        sys.exit(str(error))
    except (OSError, tarfile.TarError, subprocess.CalledProcessError) as error:
        print(error, file=sys.stderr)
        sys.exit(2)

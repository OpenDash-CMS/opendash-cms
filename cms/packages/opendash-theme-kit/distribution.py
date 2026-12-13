"""OpenDash Theme Kit release and standalone project installer (Python 3.11+)."""
import argparse
import hashlib
import io
import json
import os
from pathlib import Path
import re
import shutil
import stat
import subprocess
import sys
import tempfile
import uuid
import zipfile
from contextlib import contextmanager

KIT = "opendash-theme-kit"
SKILLS = sorted("opendash-" + s for s in (
    "theme", "theme-design", "theme-authoring", "theme-qa", "theme-release",
    "plugin-authoring", "stitch-to-theme"))
BASE = {"plugin.json", "README.md", "pack-plugin.py", "rules/AGENTS.md"}
MIB = 1024 * 1024
META, ZIP, COUNT, MEMBER, TOTAL = MIB, 65*MIB, 256, 16*MIB, 64*MIB


def require(ok, message):
    if not ok:
        raise ValueError(message)


def digest(data):
    return hashlib.sha256(data).hexdigest()


def encode(obj):
    return (json.dumps(obj, sort_keys=True, indent=2, allow_nan=False) + "\n").encode()


def decode(data):
    def unique(pairs):
        require(len(dict(pairs)) == len(pairs), "duplicate JSON keys")
        return dict(pairs)
    return json.loads(data.decode("utf-8"), object_pairs_hook=unique)


def version(value):
    require(re.fullmatch(r"(?:0|[1-9][0-9]{0,8})(?:\.(?:0|[1-9][0-9]{0,8})){2}", value),
            "invalid kit version")
    return tuple(map(int, value.split(".")))


def check_hash(value):
    require(re.fullmatch("[0-9a-f]{64}", value), "expected SHA-256 in lowercase hex")


def check_path(path):
    for part in path.parts:
        require(part != "..", "ambiguous filesystem path")
    for item in [*reversed(path.parents), path]:
        try:
            info = item.lstat()
        except FileNotFoundError:
            break
        require(not stat.S_ISLNK(info.st_mode) and not getattr(info, "st_file_attributes", 0)
                & stat.FILE_ATTRIBUTE_REPARSE_POINT, f"linked path: {item}")
    return path


def read(path, limit):
    require(check_path(path).is_file() and path.stat().st_size <= limit, f"invalid file: {path}")
    with path.open("rb") as stream:
        data = stream.read(limit + 1)
    require(len(data) <= limit, f"oversized file: {path}")
    return data


def inventory(names, package=True):
    require(0 < len(names) <= COUNT and len(set(n.lower() for n in names)) == len(names),
            "invalid inventory size or duplicate path")
    roots = set(BASE) if package else set()
    prefix = "skills/" if package else ""
    required = roots | {prefix + s + "/SKILL.md" for s in SKILLS}
    require(required <= set(names), "incomplete kit")
    aliases = {}
    for name in names:
        if name in roots:
            continue
        parts = name.removeprefix(prefix).split("/")
        require(name.startswith(prefix) and len(parts) >= 2 and parts[0] in SKILLS,
                "unknown skill root")
        for i, part in enumerate(parts):
            require(re.fullmatch(r"[A-Za-z0-9_-][A-Za-z0-9_.-]*", part) and not part.endswith(".")
                    and not re.fullmatch(r"(?i:con|prn|aux|nul|com[0-9]|lpt[0-9])", part.split(".")[0]),
                    f"unsafe component: {part}")
            key = "/".join(parts[:i+1])
            entry = (key, i == len(parts)-1)
            require(aliases.setdefault(key.lower(), entry) == entry, "conflicting filenames")


def bounds(sizes):
    require(0 < len(sizes) <= COUNT and all(0 <= n <= MEMBER for n in sizes)
            and sum(sizes) <= TOTAL, "kit size limits exceeded")


def artifacts(files, commit):
    inventory(files)
    bounds(list(map(len, files.values())))
    v = decode(files["plugin.json"])["version"]
    version(v)
    stem = f"{KIT}-{v}"
    stream = io.BytesIO()
    with zipfile.ZipFile(stream, "w") as bundle:
        for name, data in sorted(files.items()):
            info = zipfile.ZipInfo(f"{KIT}/{name}", (1980, 1, 1, 0, 0, 0))
            info.create_system = 3
            info.external_attr = (stat.S_IFREG | 0o644) << 16
            bundle.writestr(info, data, compress_type=zipfile.ZIP_STORED)
    archive = stream.getvalue()
    meta = encode(dict(format=1, version=v, source_commit=commit, archive=stem+".zip",
                       size=len(archive), sha256=digest(archive), skills=SKILLS,
                       files={k: digest(v) for k, v in files.items()}))
    return {stem+".zip": archive, stem+".json": meta,
            "SHA256SUMS": checksums(stem, meta, archive)}


def checksums(stem, meta, archive):
    return f"{digest(meta)}  {stem}.json\n{digest(archive)}  {stem}.zip\n".encode()


def verify(path, pin):
    check_hash(pin)
    raw = read(path, META)
    require(digest(raw) == pin, "metadata digest mismatch")
    m = decode(raw)
    version(m["version"])
    stem = KIT + "-" + m["version"]
    require(set(m) == set("format version source_commit archive size sha256 skills files".split())
            and type(m["format"]) is int and m["format"] == 1 and m["skills"] == SKILLS
            and re.fullmatch("[0-9a-f]{40}", m["source_commit"])
            and path.name == stem+".json" and m["archive"] == stem+".zip"
            and type(m["size"]) is int and isinstance(m["files"], dict), "invalid release metadata")
    inventory(m["files"])
    data = read(path.with_name(m["archive"]), ZIP)
    require(len(data) == m["size"] and digest(data) == m["sha256"], "ZIP digest or size mismatch")
    require(read(path.with_name("SHA256SUMS"), 1024) == checksums(stem, raw, data), "bad SHA256SUMS")
    files = {}
    with zipfile.ZipFile(io.BytesIO(data)) as bundle:
        entries = bundle.infolist()
        bounds([i.file_size for i in entries])
        require(sorted(i.orig_filename for i in entries) == sorted(KIT+"/"+n for n in m["files"]),
                "unexpected archive members")
        for item in entries:
            require(item.filename == item.orig_filename and item.compress_type == zipfile.ZIP_STORED
                    and item.compress_size == item.file_size and item.flag_bits == 0
                    and stat.S_ISREG(item.external_attr >> 16), "invalid ZIP member")
            key = item.filename[len(KIT)+1:]
            with bundle.open(item) as src:
                content = src.read(MEMBER + 1)
            require(len(content) == item.file_size and digest(content) == m["files"][key],
                    f"file mismatch: {key}")
            files[key] = content
    plugin = decode(files["plugin.json"])
    require(plugin["name"] == KIT and plugin["version"] == m["version"], "bad plugin identity")
    return m, {k[7:]: v for k, v in files.items() if k.startswith("skills/")}


def source_files(root, kit, commit):
    def git(*args):
        return subprocess.check_output(["git", *args], cwd=root)
    def blob(path):
        relative = path.relative_to(root).as_posix()
        entry = git("ls-tree", commit, "--", relative)
        require(entry.startswith((b"100644 blob ", b"100755 blob ")), f"untracked input: {relative}")
        content = git("cat-file", "blob", commit+":"+relative)
        require(read(path, MEMBER) == content, f"dirty input or wrong line endings: {relative}")
        return content

    names = decode(blob(kit/"distribution-files.json"))
    inventory(names)
    skills = root/".agents/skills"
    for folder, prefix in [(kit/"rules", "rules/"), *((skills/s, "skills/"+s+"/") for s in SKILLS)]:
        check_path(folder)
        for path in folder.rglob("*"):
            check_path(path)
            if path.is_dir() or path.name == ".DS_Store" or (
                    path.parent.name == "__pycache__" and path.suffix == ".pyc"):
                continue
            require(prefix+path.relative_to(folder).as_posix() in names, "unexpected public input")
    return {n: blob(kit/n if n in BASE else root/".agents"/n) for n in names}


def build(out):
    require(sys.version_info[:2] == (3, 11) and sys.implementation.name == "cpython"
            and sys.platform in ("darwin", "linux"), "build requires macOS/Linux CPython 3.11")
    kit = Path(__file__).resolve().parent
    root = kit.parents[2]
    require(not out.resolve().is_relative_to(root) and not out.exists(), "use new output outside repo")
    def git(*args):
        return subprocess.check_output(["git", *args], cwd=root, text=True).strip()
    commit = git("rev-parse", "HEAD")
    require(not git("status", "--porcelain"), "commit all changes before building")
    files = source_files(root, kit, commit)
    subprocess.run([sys.executable, kit/"check_contract.py", "--check"], cwd=root, check=True)
    require(not git("status", "--porcelain") and git("rev-parse", "HEAD") == commit,
            "checkout changed during build")
    output = artifacts(files, commit)
    name = next(n for n in output if n.endswith(".json"))
    pin = digest(output[name])
    out.mkdir()
    try:
        for key, data in output.items():
            (out/key).write_bytes(data)
        verify(out/name, pin)
    except BaseException:
        shutil.rmtree(out)
        raise
    print(name, pin, commit)

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="action", required=True)
    commands.add_parser("build").add_argument("--out", type=Path, required=True)
    verify_cmd = commands.add_parser("verify")
    verify_cmd.add_argument("--metadata", type=Path, required=True)
    verify_cmd.add_argument("--sha256", required=True)
    args = parser.parse_args()
    if args.action == "build":
        build(args.out.absolute())
    else:
        print("Verified", verify(args.metadata.absolute(), args.sha256)[0]["version"])


if __name__ == "__main__":
    try:
        main()
    except (ValueError, KeyError, TypeError, OSError, subprocess.CalledProcessError,
            zipfile.BadZipFile, RuntimeError) as error:
        sys.exit(f"Theme Kit: {error}")

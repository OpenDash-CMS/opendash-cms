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
    require(re.fullmatch("[0-9a-f]{40}", commit), "invalid commit SHA")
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


def check_tag(v, tag):
    version(v)
    expected = "theme-kit-v" + v
    require(tag is None or tag == expected, f"release tag must be {expected}")
    return expected


def verify(path, pin, tag=None):
    check_hash(pin)
    raw = read(path, META)
    require(digest(raw) == pin, "metadata digest mismatch")
    m = decode(raw)
    check_tag(m["version"], tag)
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


def build(out, tag=None):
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
    expected_tag = check_tag(decode(files["plugin.json"])["version"], tag)
    subprocess.run([sys.executable, kit/"check_contract.py", "--check"], cwd=root, check=True)
    require(not git("status", "--porcelain") and git("rev-parse", "HEAD") == commit,
            "checkout changed during build")
    output = artifacts(files, commit)
    name = next(n for n in output if n.endswith(".json"))
    pin = digest(output[name])
    check_path(out).mkdir()
    try:
        for key, data in output.items():
            (out/key).write_bytes(data)
        verify(out/name, pin)
    except BaseException:
        shutil.rmtree(out)
        raise
    print(name, pin, commit, expected_tag)


def atomic(path, obj):
    with tempfile.NamedTemporaryFile(dir=path.parent, delete=False) as stream:
        stream.write(encode(obj))
        stream.flush()
        os.fsync(stream.fileno())
    os.replace(stream.name, path)


@contextmanager
def locked(state):
    path = check_path(state/"lock")
    with path.open("a+b") as handle:
        handle.seek(0)
        try:
            if os.name == "nt":
                import msvcrt
                msvcrt.locking(handle.fileno(), msvcrt.LK_NBLCK, 1)
            else:
                import fcntl
                fcntl.flock(handle, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except OSError as exc:
            raise ValueError("another kit operation holds the lock") from exc
        yield


def record(value):
    require(isinstance(value, dict) and isinstance(value.get("files"), dict), "invalid receipt")
    require(set(value) == {"version", "metadata", "files"}, "invalid managed record")
    version(value["version"])
    check_hash(value["metadata"])
    inventory(value["files"], False)
    for h in value["files"].values():
        check_hash(h)
    return value


def receipt(obj):
    require(set(obj) == {"schema", "id", "current", "previous"} and obj["schema"] == 1
            and re.fullmatch("[a-f0-9]{32}", obj["id"]), "bad receipt")
    record(obj["current"])
    if obj["previous"] is not None:
        record(obj["previous"])
    return obj


def inspect_tree(path, expected):
    """Refuse untracked files and directories, including empty ones."""
    require(check_path(path).is_dir(), f"missing directory: {path}")
    wanted = {parent.as_posix() for key in expected for parent in Path(key).parents}
    actual = {}
    for item in path.rglob("*"):
        check_path(item)
        key = item.relative_to(path).as_posix()
        if item.is_dir():
            require(key in wanted, f"unmanaged directory: {item}")
        else:
            require(key in expected, f"unmanaged file: {item}")
            actual[key] = digest(read(item, MEMBER))
    require(actual == expected, f"modified managed files: {path}")


def subset(item, skill):
    prefix = skill + "/"
    return {k[len(prefix):]: v for k, v in item["files"].items() if k.startswith(prefix)}


def inspect_live(live, current):
    for skill in SKILLS:
        path = check_path(live/skill)
        if current:
            inspect_tree(path, subset(current, skill))
        else:
            require(not path.exists(), f"unmanaged existing skill: {path}")


def previous(state, obj):
    folder = check_path(state/obj["id"])
    require({p.name for p in folder.iterdir()} == {"old", "new"}, "unexpected transaction files")
    inspect_tree(folder/"new", {})
    inspect_tree(folder/"old", obj["previous"]["files"] if obj["previous"] else {})
    return folder/"old"


def recover(state, live, saved):
    journal = check_path(state/"journal.json")
    if not journal.exists():
        return saved
    tx = decode(read(journal, META*4))
    before = receipt(tx["before"]) if tx["before"] is not None else None
    after = receipt(tx["after"])
    old = before["current"] if before else None
    require(saved in (before, after) and after["previous"] == old
            and (not before or before["id"] != after["id"]), "ambiguous journal")
    folder = check_path(state/after["id"])
    require({p.name for p in folder.iterdir()} == {"old", "new"}, "unexpected staging content")
    if before:
        previous(state, before)
    if saved == after:
        inspect_live(live, after["current"])
        previous(state, after)
        journal.unlink()
        if before:
            shutil.rmtree(state/before["id"])
        return saved

    # Validate all intermediate states before reversing even one move.
    for name in ("new", "old"):
        require({p.name for p in check_path(folder/name).iterdir()} <= set(SKILLS),
                "unexpected staged directory")
    moves = []
    for skill in SKILLS:
        dest = check_path(live/skill)
        backup = check_path(folder/"old"/skill)
        pending = check_path(folder/"new"/skill)
        moved = backup.exists()
        installed = not pending.exists()
        require(not moved or old, "unexpected backup")
        require(not (installed and old and not moved), "missing backup")
        inspect_tree(dest if installed else pending, subset(after["current"], skill))
        if old:
            inspect_tree(backup if moved else dest, subset(old, skill))
        if not installed and (moved or not old):
            require(not dest.exists(), "unexpected live edits")
        if installed:
            moves.append((dest, pending))
        if moved:
            moves.append((backup, dest))
    for src, dst in moves:
        src.rename(dst)
    inspect_live(live, old)
    journal.unlink()
    shutil.rmtree(folder)
    return before


def transact(state, live, before, item, files):
    old = before["current"] if before else None
    after = receipt(dict(schema=1, id=uuid.uuid4().hex, current=item, previous=old))
    folder = state/after["id"]
    folder.mkdir()
    staged = folder/"new"
    staged.mkdir()
    (folder/"old").mkdir()
    for key, data in files.items():
        path = staged/key
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(data)
    inspect_tree(staged, item["files"])
    inspect_live(live, old)
    atomic(state/"journal.json", dict(before=before, after=after))
    for skill in SKILLS:
        if old:
            (live/skill).rename(folder/"old"/skill)
        (staged/skill).rename(live/skill)
    inspect_live(live, item)
    previous(state, after)
    atomic(state/"receipt.json", after)
    return recover(state, live, after)


def manage(project, action, candidate=None):
    require(check_path(project).is_dir(), "project must exist")
    live = check_path(project/".agents/skills")
    state = check_path(project/".agents"/KIT)
    if action != "install":
        require(state.is_dir(), "no managed kit")
    state.mkdir(parents=True, exist_ok=True)
    with locked(state):
        path = check_path(state/"receipt.json")
        saved = receipt(decode(read(path, META*2))) if path.exists() else None
        saved = recover(state, live, saved)
        if not saved:
            require(action == "install", "no managed kit")
        else:
            previous(state, saved)
        current = saved["current"] if saved else None
        inspect_live(live, current)
        if action == "status":
            return current
        if action == "rollback":
            item = saved["previous"]
            require(item, "no previous version")
            folder = previous(state, saved)
            files = {k: read(folder/k, MEMBER) for k in item["files"]}
        else:
            item, files = candidate
            if current == item:
                return item
            if current:
                require(action == "update" and version(item["version"]) > version(current["version"]),
                        "use update with a newer version or rollback")
        live.mkdir(parents=True, exist_ok=True)
        require(live.stat().st_dev == state.stat().st_dev, "staging must share filesystem")
        return transact(state, live, saved, item, files)["current"]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="action", required=True)
    builder = commands.add_parser("build", allow_abbrev=False)
    builder.add_argument("--out", type=Path, required=True)
    builder.add_argument("--tag", help="assert the intended theme-kit-vX.Y.Z release tag")
    for action in ("verify", "install", "status", "update", "rollback"):
        command = commands.add_parser(action, allow_abbrev=False)
        if action in ("verify", "install", "update"):
            command.add_argument("--metadata", type=Path, required=True)
            command.add_argument("--sha256", required=True)
            command.add_argument("--tag", help="assert the expected theme-kit-vX.Y.Z release tag")
        if action != "verify":
            command.add_argument("--project", type=Path, required=True)
    args = parser.parse_args()
    if args.action == "build":
        return build(args.out.absolute(), args.tag)
    candidate = None
    if hasattr(args, "metadata"):
        meta, files = verify(args.metadata.absolute(), args.sha256, args.tag)
        if args.action == "verify":
            print("Verified", meta["version"], meta["source_commit"], meta["sha256"])
            return
        candidate = dict(version=meta["version"], metadata=args.sha256,
                         files={k: digest(data) for k, data in files.items()}), files
    result = manage(args.project.absolute(), args.action, candidate)
    print("Managed", result["version"], result["metadata"])



if __name__ == "__main__":
    try:
        main()
    except (ValueError, KeyError, TypeError, AttributeError, OSError, subprocess.CalledProcessError,
            zipfile.BadZipFile, RuntimeError) as error:
        sys.exit(f"Theme Kit: {error}")

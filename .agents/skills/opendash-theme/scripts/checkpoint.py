"""Offline continuity checks. No networking, credential handling or deployment."""
import hashlib
import json
import os
import re
import stat
import sys
import tempfile
from pathlib import Path

PHASES = "connect discover brief design architecture foundation home build verify release".split()
INTENTS = "create convert redesign extend customize audit repair resume release".split()
SCALARS = ("target", "theme", "active", "transport", "runtime", "commerce")
GROUPS = ("capabilities", "blocks", "fields", "sets", "icons", "overrides", "resources")
KEYS = {"version", "phase", "intent", *SCALARS, *GROUPS}


def require(condition):
    if not condition:
        raise ValueError


def unique(pairs):
    obj = dict(pairs)
    require(len(obj) == len(pairs))
    return obj


def canonical(value):
    return json.dumps(value, sort_keys=True, ensure_ascii=False, separators=(",", ":"),
                      allow_nan=False).encode("utf-8")


def digest(value):
    return hashlib.sha256(canonical(value)).hexdigest()


def is_hash(value):
    return isinstance(value, str) and re.fullmatch("[0-9a-f]{64}", value)


def text(value):
    return isinstance(value, str) and value.strip() == value and bool(value)


def header(obj):
    require(isinstance(obj, dict) and set(obj) == KEYS)
    require(type(obj["version"]) is int and obj["version"] == 1)
    require(obj["phase"] in PHASES and obj["intent"] in INTENTS)


def snapshot(obj):
    header(obj)
    require(obj["transport"] in ("mcp", "rest", "stdio"))
    require(type(obj["commerce"]) is bool)
    require(all(text(obj[k]) for k in ("target", "theme", "active", "runtime")))
    result = {k: obj[k] for k in ("version", "phase", "intent")}
    result.update({k: digest([k, obj[k]]) for k in SCALARS})
    for group in GROUPS:
        items = obj[group]
        require(isinstance(items, dict))
        if group not in ("icons", "overrides"):
            require(items)
        for key, revision in items.items():
            require(text(key))
            if group in ("blocks", "fields", "sets") and isinstance(revision, list):
                require(revision and all(text(item) for item in revision))
            else:
                require(text(revision))
        result[group] = sorted(digest([group, key, rev]) for key, rev in items.items())
    return result


def validate_saved(obj):
    header(obj)
    require(all(is_hash(obj[key]) for key in SCALARS))
    for key in GROUPS:
        hashes = obj[key]
        require(isinstance(hashes, list) and all(map(is_hash, hashes)))
        require(hashes == sorted(set(hashes)))
        require(hashes or key in ("icons", "overrides"))


def compare(before, after):
    changes = {}
    for key in sorted(KEYS - {"version"}):
        if before[key] == after[key]:
            continue
        if key in GROUPS:
            old, new = set(before[key]), set(after[key])
            changes[key] = {"added": len(new - old), "removed": len(old - new)}
        else:
            changes[key] = {"changed": True}
    return changes


def private(path, directory):
    info = path.lstat()
    require(info.st_uid == os.getuid() and not info.st_mode & 0o077)
    if directory:
        require(stat.S_ISDIR(info.st_mode))
    else:
        require(stat.S_ISREG(info.st_mode) and info.st_nlink == 1)


def load(path):
    try:
        private(path, False)
    except FileNotFoundError:
        return []
    history = json.loads(path.read_bytes().decode("utf-8"), object_pairs_hook=unique)
    require(isinstance(history, list) and history)
    previous = "none"
    for record in history:
        require(isinstance(record, dict) and set(record) == {"base", "snapshot", "id"})
        saved = record["snapshot"]
        validate_saved(saved)
        require(record["base"] == previous)
        require(saved["target"] == history[0]["snapshot"]["target"])
        require(record["id"] == digest([previous, saved]))
        previous = record["id"]
    return history


def commit(path, history):
    with tempfile.NamedTemporaryFile(dir=path.parent, delete=False) as stream:
        tmp = Path(stream.name)
        try:
            stream.write(canonical(history))
            stream.flush()
            os.fsync(stream.fileno())
            stream.close()
            os.replace(tmp, path)
        finally:
            tmp.unlink(missing_ok=True)


def run(args):
    require(args)
    cmd = args[0]
    require(cmd in ("snapshot", "diff", "history", "accept"))
    require(len(args) == {"snapshot": 1, "history": 2, "diff": 2, "accept": 4}[cmd])
    if cmd != "history":
        observed = snapshot(json.loads(sys.stdin.buffer.read().decode("utf-8"),
                                       object_pairs_hook=unique))
        token = digest(observed)
        if cmd == "snapshot":
            return 0, {"snapshot": observed, "observation": token}

    # Only use history on systems with verifiable private POSIX storage.
    require(os.name == "posix")
    import fcntl
    directory = Path(args[1]).absolute()
    require(directory.resolve(strict=True) == directory)
    private(directory, True)
    for parent in (directory, *directory.parents):
        require(not os.path.lexists(parent / ".git"))
        require(not ((parent / "HEAD").exists() and (parent / "objects").is_dir()))
    path = directory / "history.json"
    fd = os.open(directory, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW)
    try:
        fcntl.flock(fd, fcntl.LOCK_EX if cmd == "accept" else fcntl.LOCK_SH)
        records = load(path)
        base = records[-1]["id"] if records else "none"
        if cmd == "history":
            return (0 if records else 1), {"base": base, "history": records}
        changes = (compare(records[-1]["snapshot"], observed) if records
                   else {"baseline": {"missing": True}})
        result = {"base": base, "observation": token, "changes": changes}
        if cmd == "diff":
            return int(bool(changes)), result
        require(args[2] == "none" or is_hash(args[2]))
        require(is_hash(args[3]))
        if args[2:] != [base, token] or "target" in changes:
            return 1, {"accepted": False}
        if changes:
            new_id = digest([base, observed])
            records.append({"base": base, "snapshot": observed, "id": new_id})
            commit(path, records)
            base = new_id
        return 0, {"accepted": True, "base": base}
    finally:
        os.close(fd)


if __name__ == "__main__":
    try:
        code, output = run(sys.argv[1:])
        print(json.dumps(output, sort_keys=True))
    except (ValueError, KeyError, TypeError, OSError, RecursionError, OverflowError, ImportError):
        print("Invalid input, unsafe storage or unavailable history", file=sys.stderr)
        code = 2
    sys.exit(code)


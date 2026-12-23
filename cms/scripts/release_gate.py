"""Validate release assets and reconcile version pointers using immutable preflight evidence."""
import argparse
import hashlib
import json
import os
import subprocess
import tempfile
from pathlib import Path
from release_licenses import TAG, digest, require, read

HELPERS = {"install.sh", "install.ps1", "compose.yml", "compose.local.yml", "env.example", "Caddyfile"}
TARGETS = {"x86_64-unknown-linux-musl", "aarch64-unknown-linux-musl", "aarch64-apple-darwin",
           "x86_64-apple-darwin", "x86_64-pc-windows-msvc"}


def validate(folder, tag):
    require(TAG.fullmatch(tag), "bad tag")
    src = f"opendash-source-{tag}.tar.gz"
    index = read(folder/"release-index.json")
    require(index["tag"] == tag and set(index["targets"]) == TARGETS, "wrong target set")
    expected = {f"opendash-{tag}-{t}."+("zip" if "windows" in t else "tar.gz") for t in TARGETS}
    expected |= HELPERS | {src, "release-index.json"}
    require({p.name for p in folder.iterdir()} == expected | {"SHA256SUMS.txt"}, "unexpected asset set")
    require(set(index["assets"]) == HELPERS | {src}, "unexpected index assets")
    hashes = {}
    for line in (folder/"SHA256SUMS.txt").read_text().splitlines():
        h, name = line.split("  ")
        require(name in expected and name not in hashes, "unexpected or duplicate checksum")
        f = folder/name
        require(f.is_file() and not f.is_symlink() and f.stat().st_size and digest(f) == h, name)
        hashes[name] = h
    require(set(hashes) == expected, "missing checksum")
    for target, row in index["targets"].items():
        name = f"opendash-{tag}-{target}."+("zip" if "windows" in target else "tar.gz")
        require(row["archive"] == name and row["sha256"] == hashes[name] and
                row["size_bytes"] == (folder/name).stat().st_size, "target mismatch")
    for name, row in index["assets"].items():
        require(row["sha256"] == hashes[name] and row["size_bytes"] == (folder/name).stat().st_size, name)
    hashes["SHA256SUMS.txt"] = digest(folder/"SHA256SUMS.txt")
    return hashes


def run(*args):
    return subprocess.check_output(args, text=True).strip()


def api(path, *args):
    return json.loads(run("gh", "api", "repos/"+os.environ["GITHUB_REPOSITORY"]+"/"+path, *args))


def image_digest(ref):
    return "sha256:" + hashlib.sha256(subprocess.check_output(
        ["skopeo", "inspect", "--raw", "docker://"+ref])).hexdigest()


def pointers(image):
    latest = api("releases/latest")
    return [latest["id"], latest["tag_name"], image_digest(image+":latest")]


def next_step(old, new, now):
    require(tuple(map(int, new[1][1:].split("."))) > tuple(map(int, old[1][1:].split("."))), "not a forward release")
    for state, action in [(new, "done"), (new[:2]+old[2:], "image"), (old, "github")]:
        if now == state:
            return action
    raise ValueError("stable drift, stop for review")


def snapshot(tag, dest):
    assets = validate(Path("release-assets"), tag)
    image = "ghcr.io/"+os.environ["GITHUB_REPOSITORY"].lower()
    layout = Path("layout.tar")
    sha = run("git","rev-parse","HEAD")
    record = dict(tag=tag, sha=sha, image=image, assets=assets, layout=digest(layout),
                  manifest=Path("layout.digest").read_text().strip(), old=pointers(image))
    dest.write_text(json.dumps(record, sort_keys=True))


def publish(record):
    tag, image, manifest = record["tag"], record["image"], record["manifest"]
    repo = os.environ["GITHUB_REPOSITORY"]
    assets = Path("release-assets")
    require(image == "ghcr.io/"+repo.lower() and record["assets"] == validate(assets, tag)
            and digest(Path("layout.tar")) == record["layout"], "receipt mismatch")
    require(run("git", "rev-parse", "HEAD") == record["sha"] == api("commits/"+tag)["sha"], "tag drift")
    old = record["old"]
    releases = api("releases?per_page=100")
    match = next((r for r in releases if r["tag_name"] == tag), None)
    if not match:
        require(pointers(image) == old, "drift before staging")
        run("gh","release","create",tag,"--draft","--verify-tag","--title","OpenDash CMS "+tag,
            "--notes",f"Corresponding source: opendash-source-{tag}.tar.gz. See SOURCE.md in each download.",
            *[str(assets/n) for n in record["assets"]])
        match = next(r for r in api("releases?per_page=100") if r["tag_name"] == tag)
    rid = match["id"]
    remote = api(f"releases/{rid}/assets?per_page=100")
    require({r["name"]: r.get("digest") for r in remote} ==
            {n:"sha256:"+h for n,h in record["assets"].items()}, "remote bytes differ, never overwrite")
    if match["draft"]:
        require(pointers(image) == old, "drift before publication")
        api(f"releases/{rid}", "-X","PATCH","-F","draft=false","-F","prerelease="+str("-" in tag).lower(),
            "-f","make_latest=false")
    with tempfile.TemporaryDirectory() as tmp:
        for name, checksum in record["assets"].items():
            dest = Path(tmp)/name
            run("curl","-q","--proto","=https","--proto-redir","=https","-fsSL","--retry","3",
                f"https://github.com/{repo}/releases/download/{tag}/{name}","-o",str(dest))
            require(digest(dest) == checksum, "public asset mismatch")
    if tag not in json.loads(run("skopeo","list-tags","docker://"+image))["Tags"]:
        require(pointers(image) == old, "drift before version tag")
        run("skopeo","copy","--all","--preserve-digests","oci-archive:layout.tar","docker://"+image+":"+tag)
    require(image_digest(image+":"+tag) == manifest, "version digest mismatch")
    for arch in ("amd64","arm64"):
        require(json.loads(run("skopeo","--override-arch",arch,"inspect","docker://"+image+"@"+manifest))["Architecture"] == arch, arch)
    if "-" in tag:
        return
    new = [rid,tag,manifest]
    for _ in range(3):
        action = next_step(old, new, pointers(image))
        if action == "done":
            return
        if action == "github":
            api(f"releases/{rid}", "-X","PATCH","-f","make_latest=true")
        else:
            run("skopeo","copy","--all","--preserve-digests","docker://"+image+"@"+manifest,"docker://"+image+":latest")
    raise ValueError("incomplete promotion, retain source and stop")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("command", choices=["snapshot","validate","publish"])
    parser.add_argument("tag")
    args = parser.parse_args()
    receipt = Path("receipt.json")
    if args.command == "snapshot":
        snapshot(args.tag, receipt)
    elif args.command == "validate":
        validate(Path("release-assets"), args.tag)
    else:
        data = read(receipt)
        require(data["tag"] == args.tag, "receipt tag mismatch")
        publish(data)

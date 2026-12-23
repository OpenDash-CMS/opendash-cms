"""Read pinned dependency archives without executing installers or extracting files."""
import base64
import concurrent.futures
import hashlib
import io
import re
import tarfile
import urllib.request
from pathlib import Path
from audit_licenses import inventory, ROOT, sha


def load(key, metadata, cache):
    origin, digest, *_ = metadata
    name, version = key.split(":")[1].rsplit("@", 1)
    if key.startswith("cargo:"):
        filename = f"{name}-{version}.crate"
        url = f"https://static.crates.io/crates/{name}/{filename}"
        local = next((Path.home()/".cargo/registry/cache").glob("*/"+filename), None)
    else:
        if not origin.startswith("https://registry.npmjs.org/"):
            raise ValueError(key)
        filename = hashlib.sha256(origin.encode()).hexdigest()+".tgz"
        local = None
        url = origin
    dest = cache / filename
    if dest.exists() or local:
        data = (dest if dest.exists() else local).read_bytes()
    else:
        with urllib.request.urlopen(url, timeout=60) as resp:
            data = resp.read()
    observed = ("sha512-"+base64.b64encode(hashlib.sha512(data).digest()).decode()
                if key.startswith("npm:") else sha(data))
    if observed != digest:
        raise ValueError(f"archive digest mismatch {key}")
    notices = {}
    with tarfile.open(fileobj=io.BytesIO(data), mode="r:gz") as tar:
        for entry in tar:
            if entry.isfile() and ("/LICENSES/" in entry.name or re.match(r"^(licen[sc]e|copying|patents|notice|copyright|unlicense)", Path(entry.name).name, re.I)):
                if entry.size > 4_000_000:
                    raise ValueError(entry.name)
                notices[entry.name] = tar.extractfile(entry).read()
    if not dest.exists():
        dest.write_bytes(data)
    return key, filename, sha(data), notices


def collect(cache, root=ROOT):
    cache.mkdir(exist_ok=True, parents=True)
    inputs = inventory(root)
    with concurrent.futures.ThreadPoolExecutor(6) as pool:
        return list(pool.map(lambda k: load(k, inputs[k], cache), sorted(inputs)))


if __name__ == "__main__":
    import sys
    import json
    rows = collect(Path(sys.argv[1]))
    report = {key: {"archive": filename, "digest": digest,
                    "notices": {path: sha(text) for path, text in notices.items()}}
              for key, filename, digest, notices in rows}
    print(json.dumps(report, sort_keys=True, indent=2))

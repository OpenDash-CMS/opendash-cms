"""Build a private, unapproved licensing overlay outside Git. Never edits the checkout."""
import argparse
import json
from pathlib import Path
from release_licenses import ROOT, TEXTS, notices, collect, require

NOTICE = """OpenDash CMS
Copyright 2026 OpenDash CMS contributors

The original OpenDash CMS code, accompanying original documentation and original
tools are free software under the GNU General Public License, version 2 or
(at your option) any later version. See LICENSE. There is no warranty to the
extent permitted by law. The combined executable incorporating Apache-2.0
components is distributed under GPL version 3. The text follows below.

The plugin SDK remains under MIT OR Apache-2.0. Bundled third-party code, fonts,
images and data retain their respective terms. See THIRD_PARTY_NOTICES.txt.
This notice does not grant rights to third-party marks, independent extensions,
content on user sites or privately operated services. See SOURCE.md in the
distribution for the matching source.
"""


def prepare(out, cache):
    require(not out.resolve().is_relative_to(ROOT) and not out.exists(), "choose a new private directory")
    out.mkdir(mode=0o700, parents=True)
    def write(path, data):
        f = out/path
        f.parent.mkdir(parents=True, exist_ok=True)
        f.write_bytes(data)
    gpl = (TEXTS/"GPL-3.0-only.txt").read_bytes()
    write("LICENSE", (TEXTS/"GPL-2.0-only.txt").read_bytes())
    write("LICENSES/GPL-3.0.txt", gpl)
    write("NOTICE", NOTICE.encode()+b"\n"+gpl)
    for path in (ROOT/"cms/crates").glob("opendash-*/Cargo.toml"):
        if path.parent.name == "opendash-plugin-sdk":
            for kind, name in [("MIT","MIT"), ("Apache-2.0","APACHE")]:
                body = (TEXTS/(kind+".txt")).read_text().replace("<year> <copyright holders>", "2026 OpenDash CMS contributors")
                write(path.parent.relative_to(ROOT)/("LICENSE-"+name),body.encode())
        else:
            data = path.read_text().replace("[package]\n", '[package]\nlicense = "GPL-2.0-or-later"\n',1)
            write(path.relative_to(ROOT),data.encode())
    for name in ("package.json","package-lock.json"):
        path = ROOT/"cms/admin"/name
        data = json.loads(path.read_bytes())
        (data if name == "package.json" else data["packages"][""])["license"] = "GPL-2.0-or-later"
        write(path.relative_to(ROOT),(json.dumps(data, ensure_ascii=False, indent=2)+"\n").encode())
    rows = collect(cache)
    write("THIRD_PARTY_NOTICES.txt", notices(rows))
    write("REVIEW-ONLY.md", ("# Private proposal only\n\nDo not publish. Review all notices, source rights and missing files.\n\n"+
                             "".join("- "+k+"\n" for k,_,_,n in rows if not n)).encode())


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--cache", type=Path, required=True)
    args = parser.parse_args()
    prepare(args.out, args.cache)

"""Build a private, unapproved licensing overlay outside Git. Never edits the checkout."""
import argparse
import json
from pathlib import Path
from license_evidence import check_assets
from release_licenses import ROOT, TEXTS, notices, collect, require

NOTICE = """OpenDash CMS
Copyright 2026 OpenDash CMS contributors

The original OpenDash CMS code, accompanying original documentation and original
tools are free software under the GNU General Public License, version 2 or
(at your option) any later version. See LICENSE. There is no warranty to the
extent permitted by law. The combined executable incorporating Apache-2.0
components is distributed under GPL version 3. The text follows below.

These terms apply from the approved source revision forward. They do not
relicense older tags. Original media in docs/verification/performance-media,
cms/fixtures/m7/*.mp4 and the two built-in theme screenshots are covered by
the original-work grant above. The plugin SDK in cms/crates/opendash-plugin-sdk
remains under MIT OR Apache-2.0. Its two license files apply there.

cms/icons retains Lucide ISC and Feather MIT terms. The renamed OpenDash Sans,
Display and Mono font subsets in the Starter theme remain under OFL-1.1.
TinyMCE uses its GPL-2.0-or-later option. Source material for the editor,
build dependencies, icons and fonts is in vendor/supplement in the source
archive. See docs/operations/licensing/supplement.json for exact upstreams.
Native libraries include libwebp (COPYING and PATENTS), SQLite and ring.
Root certificate data and Unicode data retain their accompanying conditions.
No ownership of those materials is claimed. Bundled third-party code, fonts,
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
    for name, text in (
        ("README.md", "OpenDash CMS is free and open-source software. You may use, study, modify and share the original Core under [GPL version 2 or later](LICENSE). The combined executable is distributed under [GPL version 3](LICENSES/GPL-3.0.txt). The plugin SDK remains MIT OR Apache-2.0. See [scope and exceptions](NOTICE) and [third-party notices](THIRD_PARTY_NOTICES.txt). Check older versions separately."),
        ("README.vi.md", "OpenDash CMS là phần mềm tự do và mã nguồn mở. Bạn có thể sử dụng, nghiên cứu, sửa đổi và chia sẻ mã Core gốc theo [GPL phiên bản 2 trở lên](LICENSE). Bản thực thi kết hợp được phân phối theo [GPL phiên bản 3](LICENSES/GPL-3.0.txt). Plugin SDK giữ MIT OR Apache-2.0. Xem [phạm vi và ngoại lệ](NOTICE) và [thông báo bên thứ ba](THIRD_PARTY_NOTICES.txt). Các phiên bản cũ có điều khoản riêng.")):
        body = (ROOT/name).read_text(encoding="utf8").rstrip().rsplit("\n",1)[0]
        write(name,(body+"\n"+text+"\n").encode())
    check_assets()
    rows = collect(cache)
    write("THIRD_PARTY_NOTICES.txt", notices(rows, cache))
    write("REVIEW-ONLY.md", b"# Private license candidate\n\nDo not publish without separate approval of the exact tree. See the external review record.\n")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--cache", type=Path, required=True)
    args = parser.parse_args()
    prepare(args.out, args.cache)

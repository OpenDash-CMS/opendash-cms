"""Check public entry points without a network connection."""
import argparse
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
CONTACT = "https://opendashcms.com/contact-us"
REPO = "https://github.com/OpenDash-CMS/opendash-cms"
REQUIRED = {"CONTRIBUTING.md", "CODE_OF_CONDUCT.md", "SECURITY.md", "docs/ROADMAP.md",
            "docs/operations/licensing/README.md", REPO, REPO+"/releases/latest",
            "https://playground.opendashcms.com/", "cms/deploy/QUICKSTART.md"}


def check(en, vi, security, templates):
    links = []
    for text in (en, vi):
        items = set(re.findall(r"\]\(([^)]+)\)", text)) - {"README.md", "README.vi.md"}
        if REQUIRED - items:
            raise ValueError(str(REQUIRED-items))
        for item in items:
            if "://" not in item and not (ROOT/item.split("#")[0]).is_file():
                raise ValueError(item)
        links.append(items)
    if links[0] != links[1] or CONTACT not in security or "latest stable" not in security:
        raise ValueError("locale or disclosure mismatch")
    for form in templates:
        if re.search(r"agent|internal issue|EGM|Design Spec", form, re.I):
            raise ValueError("internal field in public template")


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("--self-test", action="store_true")
    ap.add_argument("--check", action="store_true")
    args = ap.parse_args()
    en, vi, security, *forms = [(ROOT/p).read_text(encoding="utf8") for p in (
        "README.md","README.vi.md","SECURITY.md",".github/PULL_REQUEST_TEMPLATE.md",
        ".github/ISSUE_TEMPLATE/bug.yml",".github/ISSUE_TEMPLATE/feature.yml")]
    check(en,vi,security,forms)
    if args.self_test:
        for case in [(vi.replace(REPO,"wrong"),security,forms), (vi.replace("CONTRIBUTING.md",""),security,forms),
                     (vi,"",forms), (vi,security,forms+["required agent"])]:
            try:
                check(en,*case)
            except ValueError:
                continue
            raise AssertionError("accepted invalid docs")
    print("PASS public docs")

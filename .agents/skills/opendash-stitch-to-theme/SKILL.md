---
name: opendash-stitch-to-theme
description: Import a Google Stitch project, selected screens or Stitch HTML exports into the shared OpenDash theme conversion workflow. Compatibility entry point for existing Stitch requests.
---

# Import Google Stitch

1. Read [extraction rules](references/stitch-extraction-rules.md). Use available Stitch tools read-only on authorized screens. If unavailable, request HTML or screenshots. Keep credentials and signed links out of files and reports.
2. Inspect HTML as text only. With local tools optionally run `python3 scripts/audit_stitch_html.py --html <export> --json` from this skill. The [analyzer](scripts/audit_stitch_html.py) provides hints, never security clearance. Drop unreviewed scripts, event handlers, frames, tracking and executable links. Record selected screens, viewport, reviewed copy, visual tokens, responsive gaps and permitted assets.
3. Pass this sanitized brief and [mapping candidates](references/ia-mapping-matrix.md) once to [opendash-theme](../opendash-theme/SKILL.md) in convert mode. If already inside that workflow, return the brief directly. Design and deployment stay in the shared flow.

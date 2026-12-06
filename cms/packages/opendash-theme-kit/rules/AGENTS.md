---
trigger: model_decision
description: Activate when converting Google Stitch designs into OpenDash CMS themes, authoring/validating/QA-testing Theme Format V1 packages, or building OpenDash Plugin V1-V4 packages.
---

# OpenDash Theme, Plugin & Stitch Conversion Routing Rules

1. **Google Stitch → OpenDash Theme:** Activate the `opendash-stitch-to-theme` skill first, run `audit_stitch_html.py` on exported Stitch HTML, map tokens to `design_tokens` (and `"tailwind": "runtime"` for offline Tailwind CSS v4), and reuse the 59 built-in `core/*` Token-First blocks (discoverable via compact `list_blocks` + `get_block_schema`) before creating custom `blocks/<slug>/` components.
2. **Theme Authoring & Customization:** Activate `opendash-theme-authoring`, probe live host contracts (`opendash docs --ai` / `opendash://docs/ai`), keep sample content separated in `blueprint.json`, place custom HTML templates in `blocks/<slug>/*.html` and plugin overrides in `templates/plugins/<plugin_id>/`, avoid Studio override drift (`reset_theme_studio_overrides`), and validate with `check_theme_quality.py` + `opendash check theme`.
3. **Browser & Studio Verification:** Activate `opendash-theme-qa` and run `visual_qa_runner.py` on an isolated temporary site across `1440×900`, `1024×768`, `390×844`, and `320×568` viewports before activation.
4. **Plugin Authoring & Extensibility:** Activate `opendash-plugin-authoring`, verify live `manifest_schema` `1..=4` + capability rules via `opendash docs --ai` / `opendash://docs/ai`, keep host ops (`od.db`, `od.content`, `od.taxonomy`, `od.http`, `od.jobs`) inside exported runtime callbacks (`od.route`, `od.action`, `od.filter`, `od.on`, `od.onJob`) rather than top-level evaluation, and validate with `check_plugin_quality.py` + `opendash check plugin`.

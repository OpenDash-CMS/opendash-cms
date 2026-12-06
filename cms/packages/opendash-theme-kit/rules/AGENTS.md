---
trigger: model_decision
description: Activate when converting Google Stitch designs into OpenDash CMS themes, authoring/validating/QA-testing Theme Format V1 packages, or building OpenDash Plugin V1-V4 packages.
---

# OpenDash Theme, Plugin & Stitch Conversion Routing Rules

1. **Google Stitch → OpenDash Theme:** Activate `opendash-stitch-to-theme` first, run `audit_stitch_html.py` on exported Stitch HTML, map tokens to singular `--od-{color,font,radius,spacing,shadow}-*` `design_tokens` (`tailwind: "runtime"`), and reuse the 59 built-in `core/*` blocks (discoverable via compact `list_blocks` + `get_block_schema`) before creating custom `blocks/<slug>/` components.
2. **Theme Authoring & Remote Live Assembly (`full_stack_developer`):** Activate `opendash-theme-authoring`, follow `references/remote-site-assembly.md` for `/mcp` + `/api/v1/*` workflows (`OPENDASH_TOKEN`), keep sample content separated in `blueprint.json` (`POST /api/v1/blueprint/apply` + `media[].{media_id,data_base64}` + Contact Forms CRUD), write `languages/*.po` for auto `.mo` compilation, clear Studio overrides (`reset_theme_studio_overrides`), and validate with `check_theme_quality.py` + `opendash check theme`.
3. **Browser & Studio Verification:** Activate `opendash-theme-qa` and run `visual_qa_runner.py` (using `--preview-theme <slug>` + `OPENDASH_TOKEN` for non-active remote preview QA, or an isolated temp site locally) across `1440×900`, `1024×768`, `390×844`, and `320×568` before owner-approved activation.
4. **Plugin Authoring & Runtime Ops:** Activate `opendash-plugin-authoring`, verify `manifest_schema` `1..=4`, use `content_base64` on Schema-4 `assets/*` (never `.svg`/`.html`/`plugin.wasm`/`.mo` remotely), keep Host Ops inside exported runtime callbacks, operate installed plugins via `/api/v1/plugins/{slug}/{settings,logs,jobs,actions}` (`version >= 1`, no `content_restore`/`content_purge`), and validate with `check_plugin_quality.py` + `opendash check plugin`.

# Open Plugin & Theme DX Skills Suite V2 (`open-plugin-and-theme-skills-v2`)

**Status:** Implemented
**Author:** Nova / Elephant
**Created:** 2026-12-05
**Last Updated:** 2026-12-05
**Approved By:** Owner (thientran)
**Approval Evidence:** Owner replied "duyệt" in chat on 2026-12-05 approving the Goldfish-reviewed EGM V2 spec.
**Goldfish Review:** Round 1 completed & resolved (`egm-codebase-details` + `egm-implementation-readiness` · 2026-12-05 · `origin/main@90c5808c` · `0` remaining Blocker/Major — see report *(lịch sử review trong Git)*)
**SQL Migrations:** 0 (`0` net `sqlite_schema` objects)
**New Dependencies:** 0 (pure Markdown/JSON + Python 3.11+ stdlib)
**Target Branch / Worktree:** `feat/open-plugin-and-theme-skills-v2` (`../worktrees/nova-open-plugin-and-theme-skills-v2`)

---

## 1. Overview & Context

Đặc tả này triển khai **Pha 2** đã được dự kiến tại Non-Goal #4 của [`stitch-to-theme-skills.md`](stitch-to-theme-skills.md) trên nền mã nguồn `origin/main` (`90c5808c`, sau khi toàn bộ **Open Theme & Plugin Packages 1–4** và **PR #697 `open-theme-dx-unblock`** đã hoàn tất):

1. **Đồng bộ trọn vẹn 3 Theme/Stitch Skills (`opendash-theme-authoring`, `opendash-stitch-to-theme`, `opendash-theme-qa`) với Gói 3–4 + PR #697:**
   - Sửa ví dụ `functions.js` bị lệch cú pháp trong [`.agents/skills/opendash-theme-authoring/references/assets-js-and-functions.md`](https://github.com/OpenDash-CMS/opendash-cms/blob/c8d1b21440616cc28432a03db0f7373ccaebb087/.agents/skills/opendash-theme-authoring/references/assets-js-and-functions.md) và bổ sung năng lực **Gói 3–4** cho Theme (`od_customer()`, `templates/plugins/<plugin_id>/*.html` + `PluginFallback`, `HookSubscriptionDecl` `priority`, `od.emit` / `od.applyFilters`, `od.customer.*`, `od.media.*`, `od.taxonomy.*`, `od.content.list`).
   - Mở rộng trình kiểm tra tĩnh [`.agents/skills/opendash-theme-authoring/scripts/check_theme_quality.py`](https://github.com/OpenDash-CMS/opendash-cms/blob/c8d1b21440616cc28432a03db0f7373ccaebb087/.agents/skills/opendash-theme-authoring/scripts/check_theme_quality.py) để bao phủ toàn bộ quy tắc mới của PR #697 (bỏ qua tệp bị `is_ignored_theme_entry` loại trừ, kiểm tra va chạm đường dẫn ASCII không phân biệt hoa/thường, JSON `.gltf`/`.webmanifest`/`.map`, chặn XSS SVG trong `assets/*.svg`, `icons/*.svg` `128 KiB`, `.svg`/`.webmanifest` `512 KiB`, `functions.js` `2 MiB`, polyglot HTML trong binary gồm `.jpeg`, quy ước `blocks/<slug>/<helper>.html`, và `templates/plugins/<plugin_id>/*.html`).
   - Đồng bộ [`.agents/skills/opendash-stitch-to-theme/SKILL.md`](https://github.com/OpenDash-CMS/opendash-cms/blob/c8d1b21440616cc28432a03db0f7373ccaebb087/.agents/skills/opendash-stitch-to-theme/SKILL.md), [`ia-mapping-matrix.md`](https://github.com/OpenDash-CMS/opendash-cms/blob/c8d1b21440616cc28432a03db0f7373ccaebb087/.agents/skills/opendash-stitch-to-theme/references/ia-mapping-matrix.md) và [`.agents/skills/opendash-theme-qa/`](https://github.com/OpenDash-CMS/opendash-cms/blob/c8d1b21440616cc28432a03db0f7373ccaebb087/.agents/skills/opendash-theme-qa/SKILL.md) về ghi file nhị phân `content_base64`, cảnh báo `shadowed_by_studio_override` / `reset_theme_studio_overrides`, `od_customer()` / tài khoản khách hàng, override template plugin, `od_query_page`, và `blocks/<slug>/*.html`.
2. **Bổ sung Skill thứ 4 — `.agents/skills/opendash-plugin-authoring/`:**
   - Cung cấp sổ tay kiến trúc + quy trình hai chế độ (Local CLI / `@opendash/sdk` test harness và Remote `/mcp` UTF-8 text + REST `/api/v1/plugins/*`) cho nền tảng **Open Plugin V1–V4** ([ADR-0021](../decisions/ADR-0021-open-plugin-platform-and-isolated-plugin-db.md), [ADR-0022](../decisions/ADR-0022-plugin-admin-ui-customer-isolation-and-templates.md), [ADR-0023](../decisions/ADR-0023-open-extensibility-hooks-media-and-jobs.md)):
     - Đầy đủ hợp đồng `manifest.json` (`20` trường struct `PluginManifest` + `3` khóa cấp gốc `public_assets`, `admin_extensions`, `field_groups` = `23` khóa), `25` trường `PluginPermissions`, và ma trận cổng `manifest_schema` `1..=4` + `min_host_version`.
     - Warm Worker Pool (`--persistent` / `ODIPC3`), Boa script mode, DB SQLite cô lập `od.db.*` (`database/plugins/<id>.db`), `od.jobs.{enqueue,status}` + `od.onJob`, `cron` + `od.onCron`, `od.emit`/`od.applyFilters` + `priority`, `od.customer.*`, `od.media.{get,upload,delete}`, `od.taxonomy.*`, `od.crypto.*`, `od.mail.send`, `od.http.request` (SSRF + wildcard `80`/`443`).
     - HTTP routes (`max 32`, `mount: "root"|"scoped"`, `:param`, `accepts_multipart`, auth cookie redaction, `OdRouteResponse`), 3-tier `templates/**/*.html` + `od.renderTemplate` + `PluginFallback`, `admin_extensions` (`columns`, `dashboard_widgets`, `admin_pages` `iframe`/`declarative`), và `editor_panels` (`action` & `metabox`), cùng validator Python `.agents/skills/opendash-plugin-authoring/scripts/check_plugin_quality.py` và mở rộng `sync_contract_check.py`.
3. **Đóng gói thống nhất trong `cms/packages/opendash-theme-kit/`:**
   - Giữ một bộ đóng gói Antigravity Plugin duy nhất (`opendash-theme-kit` v`1.1.0`) đóng gói trọn cả **4** skill (`opendash-stitch-to-theme`, `opendash-theme-authoring`, `opendash-theme-qa`, `opendash-plugin-authoring`) với `0` bản sao trùng lặp trong Git và `0` liên kết gãy.

---

## 2. Problem Statement & Verified Gaps on `main` (`90c5808c`)

Sau khi đối chiếu trực tiếp mã nguồn Rust tại `90c5808c` và [`cms/sdk/js/opendash.d.ts`](../../cms/sdk/js/opendash.d.ts) với 3 skill hiện có, 4 nhóm khoảng trống sau cần được hoàn thiện:

### 2.1. Sai lệch & thiếu sót Gói 3–4 trong `opendash-theme-authoring`
1. **Ví dụ `functions.js` & chữ ký callback bị sai/thiếu thực tế ([`assets-js-and-functions.md#L55-L66`](https://github.com/OpenDash-CMS/opendash-cms/blob/c8d1b21440616cc28432a03db0f7373ccaebb087/.agents/skills/opendash-theme-authoring/references/assets-js-and-functions.md#L55-L66)):**
   - Tài liệu hiện viết `od.on("content.after_save", async (ctx) => { await od.kv.set("last_saved_slug", ctx.slug); });` và `od.addFilter("seo.title", (title, ctx) => ...)`.
   - Trong codebase thực tế ([`cms/crates/opendash-core/src/hooks.rs#L71-L139`](../../cms/crates/opendash-core/src/hooks.rs#L71-L139), [`cms/crates/opendash-server/src/plugin/js_runtime/bootstrap_js.rs#L65-L185`](../../cms/crates/opendash-engine/src/plugin/js_runtime/bootstrap_js.rs#L65-L185), [`bootstrap_js.rs#L446-L516`](../../cms/crates/opendash-engine/src/plugin/js_runtime/bootstrap_js.rs#L446-L516), [`cms/sdk/js/opendash.d.ts#L13-L61`](../../cms/sdk/js/opendash.d.ts#L13-L61)):
     - Tên sự kiện lõi dùng dấu `/` (`"content/after_save"`, `"filter:seo/head"`), **không** phải dấu chấm `"."`.
     - Toàn bộ Host Ops (`od.kv.*`, `od.content.*`, `od.emit`, `od.applyFilters`, `od.db.*`, ...) chạy **đồng bộ** qua `_rawHostCall`.
     - **Phân biệt chữ ký callback chính xác theo `kind` trong `bootstrap_js.rs#L446-L516`:**
       - `od.on(event, (env) => ...)` (`hooks`), `od.addAction`, `od.addRoute`, `od.onCron`, và **core filters** nằm trong `_CORE_FILTERS` (`filter:content/prepare_save`, `filter:contact/before_submit`, `filter:seo/head`, `filter:entry/view`, `filter:render/head`, `filter:render/footer`, `filter:render/slot` — lưu ý `bootstrap_js.rs#L114` còn chuỗi lịch sử `"filter:excerpt/generate"` không có trong `HookEvent`) nhận **`(env)`** là `OdEnvelope` (`env.payload`, `env.principal`, `env.locale`, `env.dispatch_depth`).
       - **Custom filters** (`filter:<namespace>/<event>` gọi qua `od.applyFilters`, không thuộc `_CORE_FILTERS`) nhận **3 tham số `(value, context, env)`** (`h(out, p.context, env)` tại `bootstrap_js.rs#L496`; ghi chú rõ `cms/sdk/js/opendash.d.ts#L496-L500` hiện mới khai báo kiểu 1 tham số `handler: (env) => TResult`).
       - `od.onJob(jobName, (payload, env) => ...)` nhận **2 tham số `(payload, env)`** (`bootstrap_js.rs#L459`).
     - `ThemeFunctionsSpec` ([`manifest.rs#L43-L67`](../../cms/crates/opendash-core/src/theme/manifest.rs#L43-L67), [`enqueue.rs#L252-L287`](../../cms/crates/opendash-core/src/theme/enqueue.rs#L252-L287)) hỗ trợ `HookSubscriptionDecl` (`priority`), custom hooks/filters (tự nâng runtime `manifest_schema` lên `4`), `od.customer.*`, `od.media.{get,upload,delete}`, `od.taxonomy.*`, `od.mail.send`, `od.crypto.*`, nhưng cấm `content_trash_read`, `content_restore`, `content_purge`, `od.db.*` (`host_read.rs#L440-L442`), `cron` (luôn rỗng ở `enqueue.rs#L285`), và `admin_extensions.admin_pages`.
2. **Thiếu tài liệu Gói 3 về Plugin Templates & Customer Session:**
   - [`cms/crates/opendash-server/src/storage/plugin_templates.rs#L1-L40`](../../cms/crates/opendash-engine/src/storage/plugin_templates.rs#L1-L40), [`theme/auto_discover.rs#L136-L157`](../../cms/crates/opendash-engine/src/theme/auto_discover.rs#L136-L157), [`routes/public_content/types.rs#L394-L437`](../../cms/crates/opendash-server/src/routes/public_content/types.rs#L394-L437) (`TemplateResolution::PluginFallback`) và [`template_sec/policy/trusted_loader.rs#L295-L304`](../../cms/crates/opendash-template-sec/src/template_sec/policy/trusted_loader.rs#L295-L304) cho phép Theme ghi đè từng template của plugin tại `templates/plugins/<plugin_id>/<rel>.html` (Tier 1) và định tuyến CPT của plugin qua `PluginFallback`, đồng thời loại `templates/plugins/` khỏi custom block loader (`block_files.rs#L54-L72`). `theme-contract.md` chưa liệt kê cấu trúc này.
   - [`cms/crates/opendash-server/src/storage/template_queries/bridge.rs#L364-L374`](../../cms/crates/opendash-engine/src/storage/template_queries/bridge.rs#L364-L374) đã cấp hàm MiniJinja toàn cục `od_customer()`, nhưng `templates-and-helpers.md` chưa có.

### 2.2. Khoảng trống đồng bộ PR #697 trong `check_theme_quality.py`, `opendash-stitch-to-theme`, `studio-blocks-catalog.md` & `opendash-theme-qa`
1. **`check_theme_quality.py`:** Docstring dòng 11 còn ghi nhầm `"all 23 ThemePattern-disallowed"` (dù hằng số là 22); chưa kiểm tra:
   - lọc bỏ các tệp root bị [`theme/auto_discover.rs#L64-L136`](../../cms/crates/opendash-engine/src/theme/auto_discover.rs#L64-L136) `is_ignored_theme_entry` bỏ qua (`README.md`, `*.md`, `*.txt`, `license*`, tệp ẩn `.DS_Store`, v.v.) trước khi kiểm tra va chạm tên đường dẫn không phân biệt hoa/thường (`check_case_folding_collisions` trong [`theme/package_limits.rs#L21-L37`](../../cms/crates/opendash-engine/src/theme/package_limits.rs#L21-L37)),
   - trần kích thước chuyên biệt trong [`theme/package_limits.rs#L40-L120`](../../cms/crates/opendash-engine/src/theme/package_limits.rs#L40-L120) & [`cms/crates/opendash-server/src/package.rs#L17-L24`](../../cms/crates/opendash-engine/src/package.rs#L17-L24): `2 MiB` template text/`theme.json`/`block.json`/`patterns/*.json`/`assets/*.txt`/`functions.js` (`MAX_WASM_BYTES`), `8 MiB` asset code (`css/js/mjs/json/map/gltf`), `512 KiB` (`MAX_ACTIVE_ASSET_BYTES`) cho `assets/*.{svg,webmanifest}`, `128 KiB` & tối đa `1024` SVG icon cho `icons/*.svg` (`theme/types.rs#L490`), và `16 MiB` binary media (`png/jpg/jpeg/webp/gif/avif/ico/woff2/woff/ttf/otf/mp4/webm/mp3/wav/ogg/glb/pdf`),
   - JSON hợp lệ cho `assets/*.gltf`, `.json`, `.webmanifest`, `.map` ([`theme/asset_validation.rs#L110-L122`](../../cms/crates/opendash-engine/src/theme/asset_validation.rs#L110-L122)),
   - chặn `<script>`, `</script`, `<foreignObject>`, `javascript:`, `vbscript:`, inline `on*=`, NUL/rỗng trên `assets/*.svg` (`<= 512 KiB`, `asset_validation.rs#L38-L61`), và polyglot HTML prefix (`<!doctype`, `<html`, `<script`, `<iframe`, `<body`) trên asset nhị phân (`asset_validation.rs#L7-L33`),
   - quy ước tên tệp bên trong `blocks/<slug>/` (`parse_block_leaf_path` & `is_valid_block_helper_html` trong [`theme/block_files.rs#L14-L45`](../../cms/crates/opendash-engine/src/theme/block_files.rs#L14-L45): quét đệ quy để cấm thư mục con hoặc file CSS/JS/hình ảnh lạc chỗ; chỉ cho phép `block.json`, `render.html`, `<helper>.html` dạng `[a-z0-9_-]+\.html`),
   - đường dẫn `templates/plugins/<plugin_id>/<rel>.html` (`validate_package_id(plugin_id)`, đường dẫn con `.html` chữ thường an toàn, `<= 2 MiB`, không chứa CDN ngoài và **không** chứa `<!-- od:layout -->`).
2. **`opendash-theme-authoring/{SKILL.md, references/studio-blocks-catalog.md}`:** Cập nhật ghi chú `"opendash schema block"` đã khớp V1 từ PR #697 (chỉ cảnh báo khi kết nối host CMS cũ; đồng thời lưu ý trường `category` trong `schemas.rs#L68` liệt kê `["layout","content","media","marketing","data","template"]` hơi khác enum `BlockCategory` thực tế `["layout","media","interactive","content","marketing","template","plugin"]`).
3. **`opendash-stitch-to-theme` (`SKILL.md#L33`, `ia-mapping-matrix.md`):** Sửa ghi chú `SKILL.md#L33` cho khớp `content_base64` (`<= 2.5 MiB` MCP, `<= 16 MiB` binary / `24 MiB` REST), bổ sung mapping Customer Account (`od_customer()`, `/api/customer/*`), `templates/plugins/<id>/*.html`, `od_query_page`, `blocks/<slug>/<helper>.html`, và `reset_theme_studio_overrides` khi bị Studio override che.
4. **`opendash-theme-qa` (`SKILL.md`, `visual-qa-checklist.md`):** Bổ sung kiểm tra `templates/plugins/*`, customer session isolation (`od_customer()`, `Vary: Cookie`), audio/3D/PDF assets (`nosniff`, PDF không `sandbox`), và xử lý `shadowed_by_studio_override`.

### 2.3. Thiếu Skill tác giả Plugin (`opendash-plugin-authoring`) & Contract Sync cho Plugin
- Hệ thống đã hỗ trợ đầy đủ Plugin (`plugin.js` / `plugin.wasm`) với **10 công cụ MCP** ([`routes/mcp_http/dispatch.rs#L244-L249`](../../cms/crates/opendash-server/src/routes/mcp_http/dispatch.rs#L244-L249)) và **REST v1 `/api/v1/plugins/*`** ([`routes/api_v1/plugins.rs#L35-L51`](../../cms/crates/opendash-server/src/routes/api_v1/plugins.rs#L35-L51)), nhưng Agent dễ mắc các lỗi sau nếu thiếu skill & validator:
  - Nhầm `manifest_schema` `1`/`2`/`3`/`4` hoặc thiếu `min_host_version` cho v2/v3/v4 ([`permissions_validate.rs#L374-L466`](../../cms/crates/opendash-core/src/plugin/permissions_validate.rs#L374-L466), [`routes_actions.rs#L135-L240`](../../cms/crates/opendash-core/src/plugin/routes_actions.rs#L135-L240), [`public_assets.rs#L40-L62`](../../cms/crates/opendash-core/src/plugin/public_assets.rs#L40-L62)).
  - Nhầm định dạng `manifest.id`: [`id.rs#L109-L126`](../../cms/crates/opendash-core/src/id.rs#L109-L126) `validate_package_id` **cấm dấu gạch dưới `_`** (`3..=64` `[a-z0-9-]`, không `core`/`legacy`, không `-` đầu/cuối), **và** khi plugin khai báo `blocks/` thì [`theme/package.rs#L129`](../../cms/crates/opendash-engine/src/theme/package.rs#L129) + [`theme/block_files.rs#L118-L124`](../../cms/crates/opendash-engine/src/theme/block_files.rs#L118-L124) (`max_owner_len = 32`) yêu cầu **cả `manifest.id` lẫn block slug đều `<= 32` kebab-case**.
  - Nhầm mô hình chỉnh sửa từ xa: khác với theme, `write_plugin_file(s)` ([`tools_plugin.rs#L169-L234`](../../cms/crates/opendash-server/src/routes/mcp_http/tools_plugin.rs#L169-L234)) và `/api/v1/plugins/{slug}/files/*` ([`editor_ops/mod.rs#L30-L34`](../../cms/crates/opendash-engine/src/storage/plugin/editor_ops/mod.rs#L30-L34), [`mutations.rs#L251-L261`](../../cms/crates/opendash-engine/src/storage/plugin/editor_ops/mutations.rs#L251-L261)) **chỉ hỗ trợ văn bản UTF-8 `content`** (không có `content_base64`; giới hạn `512 KiB`/file, `50` files / `4 MiB`/batch); muốn đưa asset nhị phân `public_assets` (schema 4) hoặc `plugin.wasm` cần đóng gói Local Folder / ZIP.
  - Nhầm capability allowlist (**29** action capabilities ở `permissions_validate.rs#L172-L200` vs **26** route capabilities ở `#L326-L353` không có `content_trash_read`/`content_restore`/`content_purge`) và ngữ nghĩa mảng rỗng: `actions[].capabilities: []` truyền `Some(&[])` nên từ chối mọi op cần capability ([`actions.rs#L389`](../../cms/crates/opendash-engine/src/plugin/manager/owner_action/actions.rs#L389)); còn `routes[].capabilities: []` biến thành `None` ([`lifecycle.rs#L250-L254`](../../cms/crates/opendash-engine/src/plugin/manager/subscriptions/lifecycle.rs#L250-L254)) — bị từ chối với 4 ops P4 (`custom_hooks`, `media_write`, `taxonomy_write`, `jobs` tại `types_ext.rs#L154-L166`) nhưng fallback về manifest `permissions` với ops pre-P4.
  - Nhầm trần gói ([`plugin/package.rs#L18-L79`](../../cms/crates/opendash-engine/src/plugin/package.rs#L18-L79)): `MAX_PLUGIN_FILES = 104` cho **cả gói** (`128` là trần đọc dir riêng của `read_templates_dir_bounded` tại [`storage/plugin_templates.rs#L112`](../../cms/crates/opendash-engine/src/storage/plugin_templates.rs#L112)), `public_assets` giới hạn 14 đuôi (`css|js|mjs|png|jpg|jpeg|webp|gif|avif|ico|woff2|woff|ttf|otf`, **không có `.svg`**) & `<= 5` phân đoạn (`<= 2 MiB` text, `<= 8 MiB` binary), và `README.md` `<= 10 MiB`.

### 2.4. Đồng bộ `sync_contract_check.py` sang Plugin Contracts
- `sync_contract_check.py#L56-L81` đang dùng regex `"{kind}"\s*=>\s*Some\(json!\((\{[\s\S]*?\})\)\)` nên thất bại trên match arm dạng block `{ let routes_schema = ...; Some(json!({ ... })) }` của `"plugin"` trong [`schemas.rs#L55-L237`](../../cms/crates/opendash-core/src/schemas.rs#L55-L237). Cần sửa sang balanced-brace scanning và mở rộng kiểm tra `23` khóa `manifest.json` + `25` khóa `PluginPermissions` mà giữ 100% tương thích JSON với kiểm tra Theme/Block hiện có.

---

## 3. Scope, Non-Goals & Parallel Safety

### Goals
1. Cập nhật đồng bộ 3 skill hiện có (`opendash-theme-authoring`, `opendash-stitch-to-theme`, `opendash-theme-qa`) theo đúng code thật tại `90c5808c` (Gói 3–4 + PR #697).
2. Thêm skill thứ 4: `.agents/skills/opendash-plugin-authoring/` kèm 3 tài liệu tham chiếu mô-đun và công cụ kiểm tra tĩnh `scripts/check_plugin_quality.py` (Python 3.11+ stdlib, `--self-test`).
3. Mở rộng `sync_contract_check.py` kiểm tra đối chiếu tự động cho cả **Theme** lẫn **Plugin** (`cms/crates/opendash-core/src/plugin/{permissions.rs,routes_actions.rs,public_assets.rs}` và `cms/crates/opendash-core/src/schemas.rs` `"plugin"`).
4. Mở rộng `cms/packages/opendash-theme-kit/` (`pack-plugin.py`, `plugin.json`, `README.md`, `rules/AGENTS.md`), `.agents/scripts/check-agent-artifacts.py` (`ACTIVE_SKILLS`), và `.agents/skills/README.md` để đóng gói trọn bộ 4 skill sạch sẽ với `0` liên kết gãy.

### Non-Goals
- **0 thay đổi Rust (`cms/crates/`), 0 thay đổi Admin (`cms/admin/`), 0 SQL migration, 0 dependency mới.**
- **Không** đưa các block/helper của **PR #698 (`feat/opendash-commerce-core`)** (`core/{product-grid,product-gallery,product-buy-box,cart-badge,mini-cart}`, `od_products`, `od_product`, `od_cart`, `od_money`) vào bộ skill trong PR này vì PR #698 chưa merge vào `main`; sau khi PR #698 merge chỉ cần chạy `sync_contract_check.py` để bổ sung 5 block + storefront helpers ở lượt cập nhật nhỏ tiếp theo.
- **0 xung đột với PR #698:** Đã kiểm chứng `gh pr view 698 --json files` chạm `0` file trong `.agents/` và `0` file trong `cms/packages/`.

---

## 4. Architecture & File Ownership Matrix

```mermaid
flowchart LR
    subgraph Contracts["Rust & SDK Truth (cms/)"]
        T["theme/declarations.rs + package_limits.rs + bridge.rs"]
        B["block_schema/mod.rs + builtin_blocks/*"]
        P["plugin/{permissions,permissions_validate,routes_actions,public_assets}.rs + opendash.d.ts"]
        S["schemas.rs (theme/block/plugin)"]
    end

    subgraph Skills[".agents/skills/ (Single Source of Truth)"]
        S1["opendash-stitch-to-theme\n(Stitch MCP + audit_stitch_html.py)"]
        S2["opendash-theme-authoring\n(check_theme_quality.py + sync_contract_check.py)"]
        S3["opendash-theme-qa\n(visual_qa_runner.py + 4-viewport & Customer/Studio QA)"]
        S4["opendash-plugin-authoring [NEW]\n(check_plugin_quality.py + 3 Modular References)"]
    end

    Kit["cms/packages/opendash-theme-kit/\n(pack-plugin.py -> Bundles All 4 Skills)"]

    T & B -->|"sync_contract_check.py"| S2
    P -->|"sync_contract_check.py"| S4
    S -.->|"--report-core-drift"| S2
    S1 & S2 & S3 & S4 -->|"pack-plugin.py --verify"| Kit
```

### Target Files to Create / Modify (Zero Conflicts with `PR #698`)

| Slice | File Path | Action | Purpose |
| --- | --- | --- | --- |
| Spec | `docs/designs/open-plugin-and-theme-skills-v2.md` | Create | Đặc tả EGM V2 này |
| Spec | `docs/designs/SITEMAP.md` | Modify | Đăng ký đặc tả ở đầu bảng mục lục |
| Spec | `docs/designs/reviews/open-plugin-and-theme-skills-v2/goldfish_review_report.md` | Create | Biên bản Goldfish Round 1 |
| `S01` | `.agents/skills/opendash-theme-authoring/SKILL.md` | Modify | Cập nhật note `schema block`, `templates/plugins/`, `od_customer()` |
| `S01` | `.agents/skills/opendash-theme-authoring/references/theme-contract.md` | Modify | Thêm `templates/plugins/<plugin_id>/*.html`, quy tắc kế thừa & caps `functions.js`/`icons`/`svg` |
| `S01` | `.agents/skills/opendash-theme-authoring/references/studio-blocks-catalog.md` | Modify | Cập nhật note `opendash schema block` đã khớp từ PR #697 & note `category` drift |
| `S01` | `.agents/skills/opendash-theme-authoring/references/templates-and-helpers.md` | Modify | Bổ sung `od_customer()`, `PluginFallback`, `templates/plugins/` base inheritance |
| `S01` | `.agents/skills/opendash-theme-authoring/references/assets-js-and-functions.md` | Modify | Sửa ví dụ `functions.js`, chữ ký `OdEnvelope` / custom filter `(value, context, env)`, Gói 4 & giới hạn theme |
| `S01` | `.agents/skills/opendash-theme-authoring/scripts/check_theme_quality.py` | Modify | Sửa `22`, `is_ignored_theme_entry`, case-collision, `.gltf`, SVG XSS, polyglot binary (gồm `.jpeg`), `blocks/<slug>/*.html`, `templates/plugins/`, caps exact |
| `S01` | `.agents/skills/opendash-stitch-to-theme/SKILL.md` | Modify | Cập nhật `content_base64` MCP (`2.5 MiB`)/REST (`24 MiB`), `reset_theme_studio_overrides`, customer & plugin template awareness |
| `S01` | `.agents/skills/opendash-stitch-to-theme/references/ia-mapping-matrix.md` | Modify | Thêm Customer Account (`od_customer()`), Plugin Template Override (`templates/plugins/`), `od_query_page`, `blocks/<slug>/<helper>.html` |
| `S01` | `.agents/skills/opendash-theme-qa/SKILL.md` | Modify | Thêm bước QA guest vs customer session & `reset_theme_studio_overrides` |
| `S01` | `.agents/skills/opendash-theme-qa/references/visual-qa-checklist.md` | Modify | Thêm checklist `templates/plugins/*`, `Vary: Cookie`, audio/3D/PDF assets |
| `S02` | `.agents/skills/opendash-plugin-authoring/SKILL.md` | Create | Tài liệu điều phối Plugin Authoring (`<= 150` dòng, Step 0 Probe, Local CLI + Remote UTF-8 only) |
| `S02` | `.agents/skills/opendash-plugin-authoring/references/plugin-manifest-and-packaging.md` | Create | Cấu trúc gói, trần `5 MiB`/`104` files/`32` blocks (`id <= 32`), `<!-- contract:plugin-* -->` (`23` + `25`), ma trận `manifest_schema` `1..=4` + `min_host_version` |
| `S02` | `.agents/skills/opendash-plugin-authoring/references/js-runtime-db-and-jobs.md` | Create | Boa script mode & Warm Worker Pool, chữ ký hooks/core-filter/custom-filter/`onJob`, `od.db.*` + `sql_guard`, toàn bộ `od.*` API & SSRF |
| `S02` | `.agents/skills/opendash-plugin-authoring/references/routes-templates-and-admin-ui.md` | Create | HTTP routes (`mount: root|scoped`, `accepts_multipart`, `26` route vs `29` action caps & empty-cap semantics), 3-tier `templates/*.html`, `admin_extensions`, `editor_panels` |
| `S02` | `.agents/skills/opendash-plugin-authoring/scripts/check_plugin_quality.py` | Create | Validator Python 3.11+ stdlib (`--json`, `--opendash-bin`, `--self-test`) kiểm tra toàn diện plugin |
| `S03` | `.agents/skills/opendash-theme-authoring/scripts/sync_contract_check.py` | Modify | Sửa parser block-arm `schemas.rs` + giữ khóa Theme/Block + thêm Plugin (`23`/`25` + advisory `23`) & `_SelfTests` |
| `S04` | `.agents/scripts/check-agent-artifacts.py` | Modify | Thêm `.agents/skills/opendash-plugin-authoring/SKILL.md` vào `ACTIVE_SKILLS` |
| `S04` | `.agents/skills/README.md` | Modify | Bổ sung `opendash-plugin-authoring` vào bảng danh mục Active Skills |
| `S04` | `cms/packages/opendash-theme-kit/plugin.json` | Modify | Giữ `"name": "opendash-theme-kit"`, đặt `"version": "1.1.0"`, mô tả bao gồm Plugin Authoring |
| `S04` | `cms/packages/opendash-theme-kit/rules/AGENTS.md` | Modify | Bổ sung quy tắc kích hoạt cho `opendash-plugin-authoring` |
| `S04` | `cms/packages/opendash-theme-kit/README.md` | Modify | Bổ sung hướng dẫn 4 skill + lệnh xuất kit |
| `S04` | `cms/packages/opendash-theme-kit/pack-plugin.py` | Modify | Mở rộng `SKILL_NAMES` thành tuple 4 skill + assert ZIP `opendash-plugin-authoring/SKILL.md` trong `_SelfTests` |
| `S05` | `.agents/skills/*/{scripts/*.py,SKILL.md}` & `cms/packages/opendash-theme-kit/pack-plugin.py` | Modify | Vá hậu kiểm tra V2: `sys.stdout`/`stderr` UTF-8 trên Windows (`cp1252`), hỗ trợ `.zip` ở `check_{theme,plugin}_quality.py`, nhận diện workspace WASM & ABI whitelist |
| `S05` | `.agents/skills/opendash-theme-authoring/references/blueprint-and-seed.md` | Modify | Đồng bộ 100% `SiteBlueprintV1` (`content_type`, `terms[]`, `fields`, `menus[].{key,title}`, `contact_forms[].schema`, `media[].alt`, `$media:`/`$form:`, `blueprint_apply`) |

---

## Detailed Implementation Plan

### Slice S01: Sync Theme, Stitch & QA Skills to Packages 3–4 and PR #697
- **Dependencies:** None (`origin/main` @ `90c5808c`).
- **File Ownership:** `.agents/skills/opendash-theme-authoring/SKILL.md`, `.agents/skills/opendash-theme-authoring/references/theme-contract.md`, `.agents/skills/opendash-theme-authoring/references/studio-blocks-catalog.md`, `.agents/skills/opendash-theme-authoring/references/templates-and-helpers.md`, `.agents/skills/opendash-theme-authoring/references/assets-js-and-functions.md`, `.agents/skills/opendash-theme-authoring/scripts/check_theme_quality.py`, `.agents/skills/opendash-stitch-to-theme/SKILL.md`, `.agents/skills/opendash-stitch-to-theme/references/ia-mapping-matrix.md`, `.agents/skills/opendash-theme-qa/SKILL.md`, `.agents/skills/opendash-theme-qa/references/visual-qa-checklist.md`.
- **Implementation Notes:**
  1. **`assets-js-and-functions.md`:** Sửa ví dụ `functions.js` dùng tên event gạch chéo (`"content/after_save"`, `"filter:seo/head"`, chữ ký `(env)` đọc `env.payload`, gọi đồng bộ `od.kv.set(...)` — không `async`/`await`). Liệt kê đủ `12` hook + `7` filter lõi ([`hooks.rs#L71-L139`](../../cms/crates/opendash-core/src/hooks.rs#L71-L139)), giải thích rõ: custom filter (`od.applyFilters` / `filter:<ns>/<event>`) truyền **`(value, context, env)`** (`bootstrap_js.rs#L496`), core filter truyền **`(env)`**, top-level registration only, `HookSubscriptionDecl` `priority`, `od.emit`/`od.applyFilters`, `od.customer.*`, `od.media.*`, `od.taxonomy.*`, và giới hạn Theme (cấm `od.db.*`, `cron`, `admin_extensions.admin_pages`, `content_trash_read`, `content_restore`, `content_purge`).
  2. **`theme-contract.md` & `templates-and-helpers.md`:** Thêm `templates/plugins/<plugin_id>/<rel>.html` vào cây thư mục + trần `functions.js` (`2 MiB`) / `.svg` & `.webmanifest` (`512 KiB`) / `icons/*.svg` (`128 KiB`, `<= 1024` icon). Tài liệu hóa 3-tier template resolution, `PluginFallback` (`single-<cpt>.html`/`archive-<cpt>.html`), quy tắc kế thừa `trusted_loader.rs#L295-L304` (file trong `templates/plugins/` chỉ bỏ qua kiểm tra tồn tại base nếu target không bắt đầu bằng `layouts/`/`partials/`/`macros/`/`__part/`), loại trừ `templates/plugins/` khỏi custom block loader (`block_files.rs#L54-L72`), và hàm MiniJinja `od_customer()` (`bridge.rs#L364-L374`).
  3. **`opendash-theme-authoring/SKILL.md` & `studio-blocks-catalog.md`:** Cập nhật Bước 0 (`opendash schema block` đã khớp V1 từ PR #697 — chỉ cảnh báo drift cho host cũ; ghi chú `category` enum thực tế gồm `"layout"|"media"|"interactive"|"content"|"marketing"|"template"|"plugin"` trong khi `schemas.rs#L68` ghi `"data"` thay `"interactive"`/`"plugin"`), và bổ sung gợi ý `od_customer()` + `templates/plugins/`.
  4. **`opendash-stitch-to-theme/{SKILL.md, references/ia-mapping-matrix.md}` & `opendash-theme-qa/{SKILL.md, references/visual-qa-checklist.md}`:**
     - Sửa `opendash-stitch-to-theme/SKILL.md#L33` ghi rõ MCP `write_theme_file(s)` hỗ trợ cả `content_base64` (`<= 2.5 MiB`) và REST `/api/v1/themes/{slug}/files/*` hỗ trợ tối đa `16 MiB` binary / `24 MiB` HTTP body + `reset_theme_studio_overrides` khi bị Studio override che.
     - Bổ sung vào `ia-mapping-matrix.md` cách ánh xạ UI đăng nhập/tài khoản khách (`od_customer()` + `/api/customer/*`), giao diện cửa hàng/plugin mở rộng (`templates/plugins/<id>/*.html`), `od_query_page`, và `blocks/<slug>/<helper>.html`.
     - Bổ sung vào `opendash-theme-qa/{SKILL.md, visual-qa-checklist.md}` kiểm tra khách vãng lai vs khách hàng đăng nhập (`Vary: Cookie`), `templates/plugins/*`, asset audio/3D/PDF (`nosniff`, PDF không `sandbox`), và xử lý `shadowed_by_studio_override`.
     - Toàn bộ liên kết Markdown trong mỗi skill phải giữ nội bộ trong thư mục skill đó.
  5. **`check_theme_quality.py`:**
     - Sửa docstring `23` → `22` `ThemePattern`-disallowed.
     - Lọc bỏ tệp khớp `is_ignored_theme_entry` (`auto_discover.rs#L64-L136`, ví dụ root `README.md`, `*.md`, `*.txt`, `license*`) khi quét va chạm case-folding ASCII (`package_limits.rs#L21-L37`), đồng thời kiểm tra tổng file `<= 4096` và tổng byte `<= 128 MiB`.
     - Áp trần exact per-file từ `package_limits.rs`: `functions.js` `<= 2 MiB`; template/JSON/`patterns/*.json`/`assets/*.txt`/`languages/*` `<= 2 MiB`; `assets/*.{css,js,mjs,json,map,gltf}` `<= 8 MiB`; `assets/*.{svg,webmanifest}` `<= 512 KiB`; `icons/*.svg` `<= 128 KiB` (tối đa `1024` icon, không chứa `<script>`/`on*`/`javascript:`/`<foreignObject>`); binary media `png/jpg/jpeg/webp/gif/avif/ico/woff2/woff/ttf/otf/mp4/webm/mp3/wav/ogg/glb/pdf` `<= 16 MiB`.
     - Kiểm tra JSON hợp lệ cho `.gltf`, `.json`, `.webmanifest`, `.map`; kiểm tra SVG XSS (`<script`, `</script`, `<foreignobject`, `javascript:`, `vbscript:`, inline `on*=`, NUL/rỗng) trên `assets/*.svg`; kiểm tra HTML polyglot prefix (`<!doctype`, `<html`, `<script`, `<iframe`, `<body`) trên binary assets (kể cả `.jpeg`).
     - Quét `blocks/` bằng `rglob`: mọi file trong `blocks/<slug>/` phải khớp `parse_block_leaf_path` (`block.json`, `render.html`, `[a-z0-9_-]+\.html`), cấm thư mục con hoặc file CSS/JS/ảnh lạc chỗ.
     - Kiểm tra `templates/plugins/<plugin_id>/<rel>.html`: `plugin_id` hợp lệ `validate_package_id` (`3..=64` `[a-z0-9-]`), `rel` `.html` chữ thường an toàn, `<= 2 MiB`, không CDN ngoài và **không** chứa `<!-- od:layout -->`.
     - Bổ sung unit tests trong `_SelfTests` cho các rule mới.
- **Acceptance Criteria:**
  - `python3 .agents/skills/opendash-theme-authoring/scripts/check_theme_quality.py --self-test` PASS (`exit 0`).
  - `check_theme_quality.py` chạy trên `cms/examples/themes/opendash-starter-theme` và `cms/examples/themes/opendashcms-theme` đều đạt `ok: true` (`0` errors).
  - Không có liên kết Markdown trỏ ra ngoài thư mục skill trong bất kỳ tệp `.md` nào dưới `.agents/skills/opendash-*/`.
- **Rollback:** `git checkout HEAD -- .agents/skills/opendash-theme-authoring .agents/skills/opendash-stitch-to-theme .agents/skills/opendash-theme-qa`.

### Slice S02: Author `opendash-plugin-authoring` Skill & Static Validator (`check_plugin_quality.py`)
- **Dependencies:** Slice S01.
- **File Ownership:** `.agents/skills/opendash-plugin-authoring/SKILL.md`, `.agents/skills/opendash-plugin-authoring/references/plugin-manifest-and-packaging.md`, `.agents/skills/opendash-plugin-authoring/references/js-runtime-db-and-jobs.md`, `.agents/skills/opendash-plugin-authoring/references/routes-templates-and-admin-ui.md`, `.agents/skills/opendash-plugin-authoring/scripts/check_plugin_quality.py`.
- **Implementation Notes:**
  1. **`SKILL.md`:** YAML frontmatter 1 dòng (`name: opendash-plugin-authoring`, `description:` `>= 21` ký tự), tổng độ dài `<= 150` dòng. Gồm **Step 0 — Runtime Contract Probe** (`opendash docs --ai`, `opendash schema plugin`, MCP `opendash://docs/ai`, `opendash://schemas/plugin`), bản đồ nạp tham chiếu, **A. Local CLI / `@opendash/sdk`** (`opendash new/check/pack plugin`), và **B. Remote Live CMS (`/mcp` `plugin_code:write` / REST `/api/v1/plugins/*`)** nêu đủ 10 MCP tools và cảnh báo rõ: trình soạn thảo plugin từ xa **chỉ nhận UTF-8 `content` (`<= 512 KiB`/file, `<= 50` files / `<= 4 MiB`/batch, không có `content_base64`)**; nếu đóng gói `plugin.wasm` hoặc `public_assets` nhị phân (schema 4) phải dùng Local Folder / ZIP. Mọi liên kết Markdown giữ nội bộ trong `.agents/skills/opendash-plugin-authoring/`, không đặt thư mục tên cấm (`secrets`, `credentials`, `tokens`, `runtime`, `cache`, `logs`) hay file `.db`/`.sqlite`/`.log`.
  2. **`references/plugin-manifest-and-packaging.md`:**
     - Cây thư mục chuẩn `plugins/<slug>/`, trần gói [`plugin/package.rs#L18-L79`](../../cms/crates/opendash-engine/src/plugin/package.rs#L18-L79) (`5 MiB` ZIP, `10 MiB` giải nén, `104` tổng số file trong gói — phân biệt với `128` là trần đọc dir `read_templates_dir_bounded` ở [`storage/plugin_templates.rs#L112`](../../cms/crates/opendash-engine/src/storage/plugin_templates.rs#L112), độ sâu `4`, cấm entry ẩn `.` và symlink; `64 KiB` `manifest.json`, `2 MiB` `plugin.js`/`plugin.wasm`, `10 MiB` `README.md`, `256 KiB` `blocks/*` / `templates/*.html` / `languages/*`, `public_assets` schema 4 tối đa `2 MiB` text (`css/js/mjs`) và `8 MiB` raster/font).
     - Quy tắc ID: `manifest.id` phải qua `validate_package_id` (`id.rs#L109-L126`: `3..=64` `[a-z0-9-]`, cấm `_`, không `core`/`legacy`, không `-` đầu/cuối), và nếu `blocks/` không rỗng thì **cả `manifest.id` lẫn block slug đều bị siết `<= 32` kebab-case** (`theme/package.rs#L129`, `block_files.rs#L118-L124`, tối đa `32` blocks `csec`, cấm helper partials `<helper>.html` trong plugin `blocks/<slug>/`), tất cả 7 giá trị `BlockCategory` (`layout|media|interactive|content|marketing|template|plugin`).
     - Bên trong `<!-- contract:plugin-manifest-fields:start/end -->` (`23` khóa: `20` trường struct + `public_assets`, `admin_extensions`, `field_groups`) và `<!-- contract:plugin-permissions-fields:start/end -->` (`25` trường `PluginPermissions`), chỉ viết dòng bảng có tên khóa chính thức ở cột đầu (`| `<key>` |`) để `sync_contract_check.py` đọc chính xác.
     - Bảng cổng `manifest_schema` `1..=4` + `min_host_version` đầy đủ từ `permissions_validate.rs#L374-L466`, `routes_actions.rs#L135-L240`, `public_assets.rs#L4-L62`:
       - **Schema 2:** `field_groups`, `editor_panels`, `admin_extensions` (`columns`/`dashboard_widgets`), `content_read_private` / `content_write_private` (bắt buộc `min_host_version`, cấm duplicate root `field_groups` vs `declarations.field_groups`).
       - **Schema 3 (+ bắt buộc `min_host_version`, trừ `admin_extensions.admin_pages` chỉ kiểm `schema >= 3`):** `plugin.js`, `filters`, `routes`, `settings_schema`, `cron`, `render_cache != "by_route"`, `content_read_all_public`, `taxonomy_read`, `media_read`, `site_options_read`, `plugin_settings_read`, `customer_read`/`customer_write`, `plugin_secrets_read`, `content_delete`, `declarations.options_pages`, `editor_panels` `mode: "metabox"`, bất kỳ hook nào ngoài `page/after_save`, `content/before_save`, `content/after_save`; các quyền `content_trash_read` / `content_restore` / `content_purge` bắt buộc `min_host_version >= 0.1.1`.
       - **Schema 4 (+ bắt buộc `min_host_version` vô điều kiện):** `public_assets` (`assets/*`, 14 đuôi `css|js|mjs|png|jpg|jpeg|webp|gif|avif|ico|woff2|woff|ttf|otf`, **không `.svg`**, `<= 5` phân đoạn, `manifest_schema == 4`), `permissions.custom_hooks_emit`, `permissions.media_write`, `permissions.taxonomy_write`, `permissions.jobs_enqueue`, wildcard `permissions.http` (`"*"` / `"https://*"`), `HookSubscriptionDecl` `priority` hoặc custom hooks/filters, `routes[].accepts_multipart`, capability `"custom_hooks"`/`"media_write"`/`"taxonomy_write"`/`"jobs"`; cấm `blocks.json`/`admin-extensions.json` ở schema 4 và bắt buộc `consistent_package_paths`.
  3. **`references/js-runtime-db-and-jobs.md`:** Warm Worker Pool (`--persistent` / `ODIPC3`), fresh `Context` per call, Boa script mode (cấm `export`/`import`, cấm gọi Host Ops ở top-level), chữ ký dispatch chính xác (`od.on`/`od.addAction`/`od.addRoute`/`od.onCron` & core filters `(env)`, custom filters `(value, context, env)`, `od.onJob` `(payload, env)`), `od.db.*` + `sql_guard` (`query_only` ở GET/filter, cấm `ATTACH`/`DETACH`/`PRAGMA`/multi-statement), `od.kv.*`, `od.content.*` (`MAX_STAGED_CONTENT_COMMANDS = 16` tổng các lệnh `save`/`delete`/`restore`/`purge` + bộ lọc `list`), `od.taxonomy.*`, `od.media.*` (`upload_token`), `od.customer.*`, `od.crypto.*`, `od.mail.send`, `od.http.request` (SSRF + wildcard `80`/`443`), `od.emit`/`od.applyFilters`, `od.jobs.{enqueue,status}` + `od.onJob`, `manifest.json` `cron` (`<= 8`) + `od.onCron`, `od.i18n.*`, `od.log.*`, `od.escapeHtml`/`escapeAttr`.
  4. **`references/routes-templates-and-admin-ui.md`:**
     - `routes` (`<= 32`, `GET|POST|PUT|PATCH|DELETE`, `access`, `mount`, `:param`, cấm `"/"` ở `root` và `is_reserved_system_root`, `accepts_multipart` trên `POST|PUT|PATCH` non-webhook, cookie redaction, `OdRouteResponse`), allowlist **`29` action capabilities vs `26` route capabilities** (làm rõ hành vi mảng rỗng: `actions[].capabilities: []` khóa toàn bộ op cần cap, còn `routes[].capabilities: []` -> `None` chỉ khóa 4 op P4 và fallback về manifest `permissions` cho op pre-P4; khuyến nghị luôn khai báo explicit least-privilege), ràng buộc `content_restore`/`content_purge`.
     - 3-tier `templates/**/*.html` + `od.renderTemplate` + `PluginFallback`; `admin_extensions` (`columns` `<= 16`, `dashboard_widgets` `<= 8`, `admin_pages` `<= 16`, `iframe` bắt buộc `route_id` Scoped GET Admin/Session không `:param`, `window.__OD_ADMIN__`, CSP `frame-ancestors 'self'`, `parent_menu` nesting tối đa 1 cấp); `editor_panels` (`<= 16`, `action` vs `metabox`, `<= 32` fields, kiểm role & `local_key` không trùng `field_groups`).
  5. **`scripts/check_plugin_quality.py`:** Python 3.11+ stdlib (`<plugin_dir>`, `--opendash-bin <path>`, `--json`, `--self-test`), xuất JSON chuẩn `{"ok", "plugin_id", "plugin_dir", "manifest_schema", "errors", "warnings", "cli_check"}` (cùng exit code `0`/`1`):
     - Kiểm tra cấu trúc gói & giới hạn (`104` files, depth `4`, cấm entry ẩn `.`, không có cả `plugin.js` lẫn `plugin.wasm`; kiểm `plugin.wasm` bắt đầu bằng `\x00asm` `<= 2 MiB`; `manifest.json` `<= 64 KiB`, `templates/` `<= 256 KiB`, `README.md` `<= 10 MiB`, case-folding collision + `consistent_package_paths`).
     - Kiểm tra `manifest.json` (`23` top-level keys, `25` `permissions` keys, `validate_package_id`, `public_assets` schema-4 + 14 extensions + `<= 5` segments + `2 MiB`/`8 MiB` + files exist, root `field_groups` vs `declarations.field_groups`, full schema `2`/`3`/`4` + `min_host_version` + `0.1.1` lifecycle gates, `network` scope grants, `content_*_private` grants, `routes`, `actions` `29` caps vs `routes` `26` caps, `admin_extensions` + `action_id`/`route_id`/`parent_menu`/`required_role`, `editor_panels` + `local_key`/`field_groups` collision/`save_action_id`/`render_route_id`/roles, `cron` `<= 8`).
     - Phân tích tĩnh `plugin.js`: cấm ES `export`/`import`, tách comment/string + theo dõi độ sâu `{ ... }` (brace-depth `0` cho hàm đăng ký `od.{on,addFilter,addAction,addRoute,onCron,onJob,escapeHtml,escapeAttr}` được phép ở top-level; lời gọi `od.<other>.*` ở depth `0` báo `error` khớp `top_level_host_call_forbidden`; `await od.` báo `warning`).
     - Kiểm tra `blocks/` của plugin: `<= 32` blocks, cả `manifest.id` & block slug `<= 32` `[a-z0-9-]`, `BlockSchema` V1 (`7` categories, 4 reserved keys, `loop_item` rules), và báo `error` nếu có helper partial `<helper>.html` trong `blocks/<slug>/`.
     - Chạy `--opendash-bin` (`opendash check plugin <dir>`) khi truyền tham số.
- **Acceptance Criteria:**
  - `python3 .agents/skills/opendash-plugin-authoring/scripts/check_plugin_quality.py --self-test` PASS (`exit 0`) gồm plugin schema-4 hợp lệ đầy đủ và bộ negative tests bắt trọn schema/version gate/`manifest.id <= 32` with blocks/`public_assets`/top-level & `export` JS/cross-ref/helper-partial errors.
  - `python3 .agents/skills/opendash-plugin-authoring/scripts/check_plugin_quality.py cms/examples/plugins/plugin-js-example` PASS (`ok: true`, `0` errors).
- **Rollback:** Xóa `.agents/skills/opendash-plugin-authoring/`.

### Slice S03: Extend `sync_contract_check.py` to Cover Plugin & Theme Contracts
- **Dependencies:** Slice S01, Slice S02.
- **File Ownership:** `.agents/skills/opendash-theme-authoring/scripts/sync_contract_check.py`.
- **Implementation Notes:**
  1. Giữ nguyên `100%` khóa JSON hiện có (`ok`, `counts.{theme_manifest_fields, block_schema_fields, builtin_core_blocks}`, `skill_reference_diffs.{theme_manifest_*, block_schema_*, core_blocks_*}`, `core_schemas_rs_advisory.{theme_*, block_*}`).
  2. Bổ sung khóa JSON cố định cho Plugin:
     - `counts`: thêm `plugin_manifest_fields` (`23`) và `plugin_permissions_fields` (`25`).
     - `skill_reference_diffs`: thêm `plugin_manifest_missing_in_skill`, `plugin_manifest_extra_in_skill`, `plugin_permissions_missing_in_skill`, `plugin_permissions_extra_in_skill`.
     - `core_schemas_rs_advisory` (khi bật `--report-core-drift`): thêm `plugin_missing_in_schemas_rs`, `plugin_obsolete_in_schemas_rs` so sánh `schemas.rs` `"plugin"` properties với tập **23** khóa `manifest.json` (không ảnh hưởng `ok: true`).
  3. Trích xuất tập trường thực tế từ Rust (`cms/crates/opendash-core/src/plugin/`):
     - `PluginManifest` + `PluginPermissions` từ `permissions.rs`;
     - kiểm tra rõ ràng 3 khóa top-level ngoại biên: `"public_assets"` trong `public_assets.rs:take_public_assets` + `obj.remove("admin_extensions")` và `obj.remove("field_groups")` trong `routes_actions.rs` (ném `ValueError` nếu thiếu trong nguồn Rust).
     - đối chiếu với `<!-- contract:plugin-manifest-fields:start/end -->` và `<!-- contract:plugin-permissions-fields:start/end -->` trong `.agents/skills/opendash-plugin-authoring/references/plugin-manifest-and-packaging.md`.
  4. Sửa `extract_core_schemas_rs_keys(schemas_rs, kind)`: tìm `"{kind}" =>`, bỏ qua khoảng trắng và hỗ trợ **cả** expression arm (`Some(json!({ ... }))`) lẫn block arm (`{ ... Some(json!({ ... })) }`), định vị `Some(json!({` trả về cuối block và đếm cân bằng dấu `{` / `}` để trích xuất `"properties": { ... }`.
  5. Cập nhật `_SelfTests` bổ sung fixture tối thiểu `plugin/{permissions.rs, public_assets.rs, routes_actions.rs}`, block-arm `"plugin"` trong `schemas.rs`, và `opendash-plugin-authoring/references/plugin-manifest-and-packaging.md` kiểm tra khớp + lệch cả Theme lẫn Plugin.
- **Acceptance Criteria:**
  - `python3 .agents/skills/opendash-theme-authoring/scripts/sync_contract_check.py --self-test` PASS (`exit 0`).
  - `python3 .agents/skills/opendash-theme-authoring/scripts/sync_contract_check.py --json` và `--report-core-drift` PASS (`ok: true`, toàn bộ `skill_reference_diffs` `[]`, `counts` `32/13/49/23/25`).
- **Rollback:** `git checkout HEAD -- .agents/skills/opendash-theme-authoring/scripts/sync_contract_check.py`.

### Slice S04: Update Portable Kit (`opendash-theme-kit`) & Active Skill Governance
- **Dependencies:** Slice S01, Slice S02, Slice S03.
- **File Ownership:** `.agents/scripts/check-agent-artifacts.py`, `.agents/skills/README.md`, `cms/packages/opendash-theme-kit/plugin.json`, `cms/packages/opendash-theme-kit/rules/AGENTS.md`, `cms/packages/opendash-theme-kit/README.md`, `cms/packages/opendash-theme-kit/pack-plugin.py`.
- **Implementation Notes:**
  1. Thêm `".agents/skills/opendash-plugin-authoring/SKILL.md": "opendash-plugin-authoring"` vào `ACTIVE_SKILLS` trong `.agents/scripts/check-agent-artifacts.py`.
  2. Cập nhật `.agents/skills/README.md`: thêm `opendash-plugin-authoring` vào bảng Active Project Skills và cập nhật mô tả `opendash-theme-authoring` / `opendash-stitch-to-theme` / `opendash-theme-qa` sau PR #697.
  3. Cập nhật `cms/packages/opendash-theme-kit/`:
     - `plugin.json`: giữ `"name": "opendash-theme-kit"`, thêm `"version": "1.1.0"`, mô tả bao phủ Stitch, Theme Format V1 và Open Plugin authoring.
     - `rules/AGENTS.md` và `README.md`: giữ `trigger: model_decision`, bổ sung hướng dẫn kích hoạt `opendash-plugin-authoring` và mọi liên kết trong `README.md`/`AGENTS.md` chỉ trỏ nội bộ trong `cms/packages/opendash-theme-kit/`.
     - `pack-plugin.py`: thêm `"opendash-plugin-authoring"` vào `SKILL_NAMES` (4 skill) và cập nhật `_SelfTests` kiểm tra cả `"opendash-theme-kit/skills/opendash-plugin-authoring/SKILL.md"` trong ZIP xuất ra.
- **Acceptance Criteria:**
  - `python3 .agents/scripts/check-agent-artifacts.py` PASS (`exit 0`).
  - `python3 cms/packages/opendash-theme-kit/pack-plugin.py --self-test` và `--verify` PASS (`exit 0`, đóng gói đủ 4 skill, `0` broken links).
- **Rollback:** `git checkout HEAD -- .agents/scripts/check-agent-artifacts.py .agents/skills/README.md cms/packages/opendash-theme-kit`.

### Slice S05: Post-Merge Audit Fixes (`fix/skills-v2-audit-fixes`)
- **Dependencies:** Slice S01, Slice S02, Slice S03, Slice S04 (`main` @ `7c0fb8fa`, PR #699).
- **File Ownership:** `.agents/skills/opendash-stitch-to-theme/scripts/audit_stitch_html.py`, `.agents/skills/opendash-theme-authoring/{SKILL.md,references/blueprint-and-seed.md,scripts/check_theme_quality.py,scripts/sync_contract_check.py}`, `.agents/skills/opendash-plugin-authoring/{SKILL.md,references/plugin-manifest-and-packaging.md,scripts/check_plugin_quality.py}`, `.agents/skills/opendash-theme-qa/scripts/visual_qa_runner.py`, `cms/packages/opendash-theme-kit/pack-plugin.py`.
- **Implementation Notes:**
  1. Reconfigure `sys.stdout` và `sys.stderr` sang `encoding="utf-8", errors="replace"` trong `main()` của cả 6 script Python (`audit_stitch_html.py`, `check_theme_quality.py`, `sync_contract_check.py`, `check_plugin_quality.py`, `visual_qa_runner.py`, `pack-plugin.py`) và truyền `encoding="utf-8", errors="replace"` khi gọi `--opendash-bin`; bổ sung test `cp1252` trong `_SelfTests`.
  2. Cập nhật `.agents/skills/opendash-theme-authoring/references/blueprint-and-seed.md` khớp chính xác `SiteBlueprintV1`, `FormSchema`, placeholder `$media:<key>` / `$form:<slug>`, và tên MCP tool `blueprint_apply`.
  3. Bổ sung kiểm tra `.zip` có kiểm soát (`64 MiB` / `5 MiB`, `100x` ratio, chống duplicate/symlink/traversal) vào `check_theme_quality.py` và `check_plugin_quality.py`, kèm phát hiện thư mục build WASM (`target/`, `node_modules/`, `Cargo.toml`, `asconfig.json`, ...) và ABI file allowlist trong `check_plugin_quality.py` (tương thích `cms/examples/plugins/sample-plugin/sample-plugin.zip`).
- **Acceptance Criteria:**
  - Tất cả 6 `--self-test` PASS (bao gồm test Windows `cp1252` UTF-8 và test `.zip`/WASM workspace).
  - `check_plugin_quality.py cms/examples/plugins/sample-plugin/sample-plugin.zip` PASS (`ok: true`, `errors: []`).
  - `check-plans.py` và `pack-plugin.py --verify` PASS (`0` broken links).
- **Rollback:** `git checkout HEAD -- .agents/skills cms/packages/opendash-theme-kit/pack-plugin.py docs/designs/open-plugin-and-theme-skills-v2.md`.

---

### Verification Plan

Thực thi một đợt sau khi hoàn thành `S01`–`S04` trong worktree `../worktrees/nova-open-plugin-and-theme-skills-v2` (theo [`AGENTS.md`](../../AGENTS.md)):

```bash
python3 cms/scripts/check-standards.py
python3 cms/scripts/check-standards.py --self-test
python3 cms/scripts/check-plans.py
python3 cms/scripts/check-plans.py --self-test
python3 .agents/scripts/check-agent-artifacts.py

python3 .agents/skills/opendash-stitch-to-theme/scripts/audit_stitch_html.py --self-test
python3 .agents/skills/opendash-theme-authoring/scripts/check_theme_quality.py --self-test
python3 .agents/skills/opendash-theme-authoring/scripts/sync_contract_check.py --self-test
python3 .agents/skills/opendash-plugin-authoring/scripts/check_plugin_quality.py --self-test
python3 .agents/skills/opendash-theme-qa/scripts/visual_qa_runner.py --self-test
python3 cms/packages/opendash-theme-kit/pack-plugin.py --self-test
python3 cms/packages/opendash-theme-kit/pack-plugin.py --verify

python3 .agents/skills/opendash-theme-authoring/scripts/check_theme_quality.py cms/examples/themes/opendash-starter-theme
python3 .agents/skills/opendash-theme-authoring/scripts/check_theme_quality.py cms/examples/themes/opendashcms-theme
python3 .agents/skills/opendash-plugin-authoring/scripts/check_plugin_quality.py cms/examples/plugins/plugin-js-example
python3 .agents/skills/opendash-plugin-authoring/scripts/check_plugin_quality.py cms/examples/plugins/sample-plugin/sample-plugin.zip
python3 .agents/skills/opendash-theme-authoring/scripts/sync_contract_check.py --json
python3 .agents/skills/opendash-theme-authoring/scripts/sync_contract_check.py --report-core-drift

cargo fmt --manifest-path cms/Cargo.toml --all --check
python3 cms/scripts/run-tests.py --changed
git diff --check
```

# Zero-Workaround Offline Seeding, `SiteBlueprintV1` v1.1 & Theme QA Lazy-Image Hardening (`blueprint-offline-seeding-v2`)

**Status:** Verified
**Author:** Nova / Elephant
**Created:** 2026-12-07
**Last Updated:** 2026-12-07
**Baseline SHA:** `fc51a498`
**Approved By:** Owner (thientran2359)
**Approval Evidence:** Owner chat approval ("duyệt", 2026-12-07T00:53:42+07:00)
**SQL Migrations:** `1` (`0081_blueprint_menus_and_post_excerpt.sql`, `+0` net `sqlite_schema` objects)
**New Dependencies:** `0` (sử dụng thuần workspace dependencies hiện có; giữ nguyên 1 binary `--release` `opendash` và `opendash-core` thuần `{serde, serde_json, url}`)
**Target Branch / Worktree:** `feat/blueprint-offline-seeding-v2` (`../worktrees/nova-blueprint-offline-seeding-v2`)
**Goldfish Review:** Round 1 & Round 2 completed (`egm-structural`, `egm-design`, `egm-implementation-readiness`, `egm-codebase-details` — `0` Blocker / `0` Major remaining after post-Round-2 cleanup; see report *(lịch sử review trong Git)*)
**Related Contracts:** [Product Requirements](../product/PRODUCT_REQUIREMENTS.md), [Core Foundation](../contracts/CORE_FOUNDATION.md), [M8 Writer & Recovery Inventory](../contracts/M8_WRITER_INVENTORY.md), [Unified Field Schema](../contracts/UNIFIED_FIELD_SCHEMA.md)

---

## Overview

Qua quá trình xây dựng và kiểm chứng đồng thời **10 showcase themes** (46 màn hình) ở repo đối ứng `../opendash-themes/docs/2026-12-06-cms-feedback-and-theme-dev-retrospective.md`, hệ thống `Theme Format V1` + `59` `core/*` blocks + singular `design_tokens` (`--od-*`) + `"tailwind": "runtime"` đã đạt tỷ lệ tái sử dụng `94.2%` block core. Tuy nhiên, luồng khởi tạo và nạp dữ liệu mẫu offline bằng CLI (`opendash init` + `opendash blueprint apply` / `opendash seed`) hiện vẫn phải chạy kèm một script bù (`../opendash-themes/.stitch-cache/_tools/post_seed_sync.py`, 238 dòng) qua HTTP Admin API để vá 5 khoảng trống thực tế: đồng bộ route claims + FTS5, sửa lệch `site_general_settings_locales` + locale mặc định `vi`, hỗ trợ đường dẫn nội bộ `/...` và `>= 2` menus trong `blueprint.json`, giữ nguyên excerpt của `post`, và kích hoạt ảnh `loading="lazy"` trước khi đo/chụp trong `visual_qa_runner.py`.

Để xử lý triệt để toàn bộ phản hồi thực tế theo ranh giới kiến trúc sạch (`1 Feature = 1 Worktree = 1 PR`), lộ trình tổng thể được tách thành **3 Đợt (Feature PR) độc lập**:

### Lộ trình Tổng thể 3 Đợt (Overall 3-Wave Roadmap)

| Đợt | Feature Slug & Nhánh | Migrations | Phạm vi Cốt lõi | Ranh giới Kiến trúc |
| :--- | :--- | :--- | :--- | :--- |
| **Đợt 1 (Spec này)** | `blueprint-offline-seeding-v2` (`feat/blueprint-offline-seeding-v2`) | `0081` (`+0` objects) | **Zero-Workaround Offline Seeding, `SiteBlueprintV1` v1.1 & QA Lazy-Image:** Tự động đồng bộ permalink route claims & rebuild FTS5 cuối transaction `apply_blueprint`; đồng bộ `site_general_settings_locales`, thêm `site.{content_language,cms_locale}` + `opendash init --lang/--title`, sửa cascade `seo_profiles`; hỗ trợ root-relative `/...` + `entry_slug`/`term_slug` + cây `children` trong `menus[]` và đổi unique index `(origin_provenance, menu_key)` (`>= 2` menus); bật `ContentSupport::Excerpt` cho `post` + giữ nguyên explicit excerpt trên `EntryView`; cuộn trang kích hoạt `loading="lazy"` trong `visual_qa_runner.py` & đồng bộ `opendash-theme-kit` `v1.3.0`. | Rust (`opendash-migrations`, `opendash-core`, `opendash-engine`, `opendash-server`) + Python QA (`opendash-theme-kit`). Không sửa React Admin UI hay `core/*` block. |
| **Đợt 2** | `studio-tailwind-and-blueprint-import` (`feat/studio-tailwind-and-blueprint-import`) | `0` | **Studio `srcdoc` Tailwind & Admin Blueprint Import UX:** (1) Biên dịch tĩnh Tailwind CSS từ HTML/tokens ngay ở parent window rồi bơm `<style>` vào sandbox `about:srcdoc` (`BuilderPreviewFrame.tsx` + `previewScriptBridge.ts`) cho theme `"tailwind": "runtime"` (0 console warning, giữ nguyên sandbox không `allow-same-origin`); (2) Luồng **Import Demo Blueprint** chuẩn `ADMIN_UI_STYLE_A.md` trong Admin Themes (`cms/admin/src/features/themes/`) với bước `dry_run` preview và nạp 1 chạm qua `POST /api/admin/blueprint/apply`. | Thuần `cms/admin/` + `cms/l10n/` (+ E2E Studio/Admin). Không đụng `0081` hay Rust blueprint engine. |
| **Đợt 3** | `core-blocks-v3-and-studio-route` (`feat/core-blocks-v3-and-studio-route`) | `0` | **Mở rộng `core/*` Blocks & Đánh giá `/studio`:** (1) Prop bật thanh taxonomy filter pills (`All` + active term) ngay trong `core/archive-loop`; (2) Props `prefix`, `suffix`, `fallback` và badge/pill mode trên `core/entry-field` trong `core/loop-item`; (3) Props ghi đè nhãn đơn vị trên `core/countdown` (`days_label`..`seconds_label`) và `<select>` placeholder trên `core/contact-form`; (4) Rà soát routing/redirect/an toàn để mở khóa đường dẫn public `/studio` ra khỏi `RESERVED_SYSTEM_ROOTS` (Admin Studio chạy ở `/admin/#/studio/...`). | `builtin_blocks/`, `page/`, `opendash-core::{id,builder}`, `cms/admin/` block inspector & `sync_contract_check.py`. |

**Phạm vi của đặc tả này là toàn bộ Đợt 1**, đảm bảo chạy duy nhất `opendash init --lang en --title "..."` + `opendash blueprint apply ...` (hoặc `opendash seed ...`) cho các theme thật ở `../opendash-themes` mà **không cần** `post_seed_sync.py`.

---

## The Problem

Đối chiếu trực tiếp từ mã nguồn tại `fc51a498` (kiến trúc 7 crates sau Gói 2B):

1. **Blueprint apply chưa đồng bộ Permalink Route Claims, FTS5, runtime caches/`ui_locale`, và còn chạy `activate_folder_theme` ngoài preflight:**
   - [storage/blueprint/mod.rs](../../cms/crates/opendash-engine/src/storage/blueprint/mod.rs#L136-L282) ghi `content_types`, `taxonomies`, `terms`, `entries`, `menus` và `site_reading_settings` trong `BEGIN IMMEDIATE`, nhưng **không gọi** [`permalinks::sync_claims_in_tx`](../../cms/crates/opendash-engine/src/storage/permalinks/claims_sync.rs#L32-L36), trong khi [entries.rs](../../cms/crates/opendash-engine/src/storage/blueprint/entries.rs#L226-L228) chỉ gọi lẻ `sync_entry_search_index_in_conn` giữa vòng lặp.
   - Preflight tại [`storage/blueprint/preflight.rs`](../../cms/crates/opendash-engine/src/storage/blueprint/preflight.rs#L59-L92,#L181-L197) và [`entries.rs`](../../cms/crates/opendash-engine/src/storage/blueprint/entries.rs#L93-L100) thiếu kiểm tra `AND trashed_at IS NULL`, chưa tính `effective_default_locale` sau khi đổi `content_language`, và chưa chạy hết validation (`timezone`, explicit `locale` FK, `menus`) trước `dry_run` và trước [`activate_folder_theme`](../../cms/crates/opendash-engine/src/storage/blueprint/mod.rs#L166-L184).
   - Ở HTTP/MCP, [`routes/operations/blueprint.rs`](../../cms/crates/opendash-server/src/routes/operations/blueprint.rs#L38-L60) chỉ nhận `State(db)` (bỏ qua `refresh_active_theme_runtime`), còn [`routes/api_v1/blueprint.rs`](../../cms/crates/opendash-server/src/routes/api_v1/blueprint.rs#L109-L130) và [`routes/mcp_http/tools_design.rs`](../../cms/crates/opendash-server/src/routes/mcp_http/tools_design.rs#L408-L428) chưa cập nhật `state.ui_locale` khi `cms_locale` thay đổi.

2. **Lệch bảng lưu `site_title`/`tagline`, mặc định locale `'vi'`, và thiếu `ON UPDATE CASCADE` trên `seo_profiles`:**
   - [storage/blueprint/mod.rs](../../cms/crates/opendash-engine/src/storage/blueprint/mod.rs#L192-L208) chỉ `UPDATE site_general_settings`, trong khi runtime đọc `site_title` và `tagline` từ `site_general_settings_locales` qua [`get_general_in_conn_for_locale_with_policies`](../../cms/crates/opendash-engine/src/storage/settings/general.rs#L189-L220) (được [`0047`](../../cms/migrations/0047_multilingual_content_and_theme_l10n.sql#L266-L268) khởi tạo sẵn `'OpenDash'`).
   - [`0025_site_public_settings.sql`](../../cms/migrations/0025_site_public_settings.sql#L10-L11) và [`0047`](../../cms/migrations/0047_multilingual_content_and_theme_l10n.sql#L32-L45) khởi tạo `content_language = 'vi'` và `site_locales.code = 'vi'`. [`BlueprintSiteSpec`](../../cms/crates/opendash-core/src/blueprint/mod.rs#L81-L89) chưa có `content_language` / `cms_locale`, [`run_init_inner`](../../cms/crates/opendash-server/src/cli_setup/mod.rs#L261-L299) chưa có `--lang` / `--title`, khiến site tiếng Anh bị lọt chuỗi mặc định tiếng Việt từ [`core_l10n`](../../cms/crates/opendash-engine/src/content_render/l10n.rs#L116-L141) (`-- Chọn --`, `Ngày/Giờ/Phút/Giây`, `bài viết`, `phút đọc`).
   - Khi đổi locale trên single-locale site ([`public_site.rs`](../../cms/crates/opendash-engine/src/storage/settings/public_site.rs#L176-L192)), `13` bảng con FK từ `0047` (trong đó `2` bảng được rebuild lại ở `0061`) đã có `ON UPDATE CASCADE`, nhưng bảng thứ `14` — `seo_profiles` trong [`0071`](../../cms/migrations/0071_seo_editor_mcp_foundation.sql#L4-L13) — khai báo `REFERENCES site_locales(code)` **không có `ON UPDATE CASCADE`**, và `theme_option_media_refs` (`0061#L597-L606`) giữ cột `locale` không FK; nếu tồn tại row `seo_profiles`, `UPDATE site_locales` sẽ lỗi `FOREIGN KEY constraint failed`.

3. **Menu từ Blueprint bị khóa URL tuyệt đối `http(s)://` và giới hạn tối đa 1 menu:**
   - [`0019_site_menus.sql`](../../cms/migrations/0019_site_menus.sql#L10-L12) tạo `idx_site_menus_origin_provenance` chỉ trên `(origin_provenance)`, làm `blueprint.json` khai báo `>= 2` menus với `origin_provenance = 'blueprint'` đụng lỗi SQLite `2067`.
   - [`validate_external_url`](../../cms/crates/opendash-engine/src/storage/menu/resolve_and_write.rs#L57-L83) từ chối `/` root-relative paths (đồng thời không chặn `char::is_whitespace` như [`valid_safe_url`](../../cms/crates/opendash-core/src/field_schema/spec/canonicalize.rs#L59-L82)), và [`resolve_and_build_menu_view_for_locale`](../../cms/crates/opendash-engine/src/storage/menu/types/resolve_and_build_menu_view.rs#L124-L180) luôn gán `is_external = true`. Ngoài ra [`BlueprintMenuItemSpec`](../../cms/crates/opendash-core/src/blueprint/mod.rs#L168-L171) chưa hỗ trợ `entry_slug`/`term_slug` hay `children`, còn `menu.key` bị khóa `valid_snake_key` chặt hơn `validate_menu_key` (không cho `-`).

4. **`post` thiếu `ContentSupport::Excerpt`, lệch `core_descriptor_label`, và `EntryView.excerpt` cắt ngắn 200 ký tự:**
   - [`ContentTypeSettings::builtin_publication()`](../../cms/crates/opendash-core/src/content/editor_projection/types.rs#L235-L241) và [`0038_content_type_settings.sql`](../../cms/migrations/0038_content_type_settings.sql#L14) chỉ đặt `["editor", "featured_image"]` (thiếu `"excerpt"`), còn `effective_schema.rs#L138` giới hạn `max_chars = 1000` (lệch với `2000` của blueprint).
   - Trong [`core_descriptor_label`](../../cms/crates/opendash-engine/src/l10n/metadata_references.rs#L31-L78), hàng `'post'` trong DB được [`0008`](../../cms/migrations/0008_post_page_publication.sql#L24) seed với `"label": "Bài viết"`, trong khi [`builtin_definition("post")`](../../cms/crates/opendash-engine/src/storage/content/builtins/contenttypeapiitem.rs#L50-L72) đặt `"label": "Posts"`. Nếu `0081` thêm `"excerpt"` vào DB `'post'` mà không cho `core_descriptor_label` khớp cả nhãn gốc `"Bài viết"`/`"Trang"`, thì `'post'` hậu `0081` không khớp cả `builtin_definition` lẫn [`core-descriptors-baseline.json`](../../cms/crates/opendash-engine/src/l10n/references/core-descriptors-baseline.json#L25-L42), làm lọt `"Bài viết"` ra giao diện tiếng Anh.
   - Tại [`build_entry_view_with_defs`](../../cms/crates/opendash-engine/src/content_render/entry_view.rs#L150-L163), `excerpt_plain` tường minh vẫn qua [`truncate_excerpt`](../../cms/crates/opendash-engine/src/content_render/entry_view_helpers.rs#L31-L54) bị cắt ở `200` ký tự + `"..."`.

5. **`visual_qa_runner.py` chưa kích hoạt tải ảnh `loading="lazy"` trước khi kiểm tra và chụp `full_page=True`:**
   - [`run_browser_qa`](https://github.com/OpenDash-CMS/opendash-cms/blob/c8d1b21440616cc28432a03db0f7373ccaebb087/.agents/skills/opendash-theme-qa/scripts/visual_qa_runner.py#L356-L408) đo `naturalWidth === 0` và chụp `full_page=True` ngay tại scroll `(0, 0)`, khiến ảnh `loading="lazy"` dưới fold bị báo lỗi giả.

---

## Goals & Non-Goals

### Goals
- **Offline seeding 0-workaround:** Sau `opendash init --lang en --title "..."` + `opendash blueprint apply ...` (hoặc `opendash seed ...`), mọi route trang, CPT single/archive, taxonomy archive và `/?s=...` hoạt động ngay `100%` khi bật server mà không cần `post_seed_sync.py`.
- **Đồng bộ tên site, locale sạch & tương thích `seo_profiles`/`ui_locale`:** `core/site-brand` hiển thị đúng tên site & tagline đã cấu hình; site khởi tạo hoặc apply với `--lang en` / `site.content_language: "en"` không bị rò chuỗi tiếng Việt mặc định; single-locale rename chạy sạch ngay cả khi đã có `seo_profiles` / `theme_option_media_refs` và cập nhật `AppState.ui_locale` + theme/content cache trên HTTP/MCP.
- **Portable Blueprint Menus v1.1 (`>= 2` menus, `/` paths, internal targets, nested children):** Cho phép một `blueprint.json` nạp nhiều menu (`primary`, `footer`, `legal`..., chấp nhận kebab-case `menu_key`), dùng đường dẫn tương đối `/work`, `/locations#appointment-form`, `/?s=...` (render `is_external = false`, có `is_active`, không gắn `target="_blank"`), hoặc liên kết `entry_slug` / `term_slug` và cây `children` (`depth <= 8`, `<= 200` items/menu).
- **Chuẩn hóa `post` `Excerpt` & `EntryView.excerpt`:** Bật `ContentSupport::Excerpt` cho built-in `post` qua migration `0081` (`+0` net `sqlite_schema` objects), bảo toàn mapping `"Bài viết"` → `"Posts"` trong `core_descriptor_label`, và giữ nguyên toàn bộ văn bản explicit excerpt (`values_json["excerpt"]`) trên `EntryView.excerpt` (chỉ rút gọn ở `200` ký tự khi fallback).
- **QA ảnh `loading="lazy"` chuẩn xác:** Nâng cấp `visual_qa_runner.py` cuộn tức thời qua toàn trang để kích hoạt lazy media, đợi decode, đưa scroll về `(0, 0)` trước khi đo `naturalWidth` & chụp ảnh, và đồng bộ `opendash-theme-kit` `v1.3.0`.
- **Tương thích ngược & tuân thủ ranh giới lõi:** `0` dependency mới, `opendash-core` thuần Rust, `100%` SQL trong `opendash-engine/src/storage/`, mọi file mới/sửa `<= 600` LOC, và giữ nguyên bất biến `opendash init` không tạo/ghi đè DB sớm.

### Non-Goals
- **Không** triển khai biên dịch Tailwind CSS cho Studio `about:srcdoc` (`BuilderPreviewFrame.tsx`) hoặc giao diện **Import Demo Blueprint** trong Admin UI (thuộc **Đợt 2**).
- **Không** mở rộng props cho `core/archive-loop`, `core/entry-field`, `core/countdown`, `core/contact-form` hoặc mở khóa route public `/studio` (thuộc **Đợt 3**).
- **Không** thêm `target_kind = 'archive'` (`post_type_archive`) vào DDL `site_menu_items` (tránh đổi schema & Studio UI không cần thiết; đường dẫn root-relative `/<cpt-base>` qua `url` đã giải quyết gọn và portable).
- **Không** cho phép `blueprint.site.content_language` tự động đổi `default_locale` trên site đã bật đa ngôn ngữ (`multilingual_enabled = 1` hoặc `> 1` active locales) — fail-closed với `409 Conflict`.
- **Không** ghi trực tiếp/tạo file SQLite trong `opendash init` (giữ nguyên hợp đồng của [`cli_setup_test.rs`](../../cms/crates/opendash-server/tests/ops/cli_setup_test.rs#L141-L204)).

---

## Critical User Journeys (CUJs)

1. **CUJ-1 (Seed offline hoàn chỉnh không cần script bù):**
   - *Given* một site mới khởi tạo bằng `opendash init <dir> --port 18910 --lang en --title "Kien Architects"` và có theme thật trong `<dir>/themes/kien-architects/`.
   - *When* developer chạy duy nhất `opendash --site <dir> blueprint apply blueprint.json --assets-dir <assets>` (hoặc `opendash seed`) rồi khởi động `opendash serve --site <dir>`.
   - *Then* tất cả route `/`, trang tĩnh (`/practice`), CPT archive/single (`/projects`, `/projects/lotus-pond-pavilion`), taxonomy archive (`/project-type/residential`), single post (`/breathing-lime-and-weathered-timber`), và tìm kiếm `/?s=basalt` đều trả HTTP `200` ngay lập tức; `core/site-brand` hiển thị `"Kien Architects"` và HTML public không chứa chuỗi tiếng Việt mặc định (`-- Chọn --`, `Ngày`, `phút đọc`, `bài viết`).

2. **CUJ-2 (Đổi `content_language` / `cms_locale` & đồng bộ `site_title`/`tagline` từ `blueprint.site`):**
   - *Given* một site single-locale mặc định (`vi`, chưa bật `multilingual_enabled`, kể cả khi có sẵn dòng `seo_profiles`) và một `blueprint.json` khai báo `"site": { "title": "Aura Dental", "tagline": "Gentle Care", "timezone": "UTC", "content_language": "en", "cms_locale": "en" }`.
   - *When* chạy `opendash blueprint apply` (CLI offline) hoặc `POST /api/v1/blueprint/apply` / `POST /api/admin/blueprint/apply` / MCP `blueprint_apply`.
   - *Then* preflight kiểm chứng trước single-locale & `timezone` (`dry_run = true` và live đều phát hiện sớm trước khi kích hoạt theme), transaction thực thi đổi default locale `vi -> en` (kèm `ON UPDATE CASCADE` trên cả `seo_profiles` và cập nhật `theme_option_media_refs`), đồng bộ `site_general_settings` + `site_general_settings_locales['en']`, đồng bộ `AppState.ui_locale` & theme/content runtime trên server đang chạy. Nếu site đã bật `multilingual_enabled = 1`, trả `409 Conflict` mà không chạm active theme.

3. **CUJ-3 (Đa menu portable `/` + liên kết nội bộ trong `blueprint.json`):**
   - *Given* một `blueprint.json` khai báo `>= 2` menus (`primary` gán slot `primary` với các URL `/treatments`, `/locations#appointment-form`, `/?s=implant`; `footer` gán slot `footer` với `entry_slug: "privacy"` và mục con `children`; `social` dùng `https://...`).
   - *When* chạy `blueprint apply`.
   - *Then* tất cả menu được ghi vào `site_menus` với `origin_provenance = 'blueprint'` không đụng lỗi `2067`, các slot của active theme được gán và tăng `site_menu_slot_versions`; khi truy cập `/treatments`, link `/treatments` có `is_active = true`, `is_external = false` (không gắn `target="_blank"`), link `/?s=implant` không đánh dấu nhầm `is_active = true` ở `/`, và link `https://...` giữ `is_external = true`.

4. **CUJ-4 (Bảo toàn Excerpt đã biên tập cho `post` & CPT):**
   - *Given* một bài `post` được seed từ `blueprint.json` (hoặc lưu qua Admin Editor với `ContentSupport::Excerpt`) có `"excerpt"` dài 260 ký tự (`<= 2000`) và `"body"` dài 1200 ký tự.
   - *When* render template `single.html` hoặc `archive.html` bằng `{{ entry.excerpt }}` hoặc đọc `entry.fields.excerpt`.
   - *Then* cả `entry.excerpt` và `entry.fields.excerpt` trả về trọn vẹn 260 ký tự gốc không bị cắt ở 200 ký tự hay nối `"..."`, trong khi bài không có `excerpt` vẫn fallback `summary` → `body` với rút gọn `<= 200` ký tự + `"..."`.

5. **CUJ-5 (`visual_qa_runner.py` kiểm định theme dùng `loading="lazy"`):**
   - *Given* một trang theme dài có ảnh dưới fold mang `loading="lazy"` (kể cả khi theme bật CSS `scroll-behavior: smooth`).
   - *When* chạy `visual_qa_runner.py` qua 4 viewports (`1440×900`, `1024×768`, `390×844`, `320×568`).
   - *Then* runner cuộn tức thời (`behavior: 'instant'`) từng bước xuống cuối trang để trình duyệt tải hết ảnh lazy, đợi decode, đưa scroll về `(0, 0)` rồi mới kiểm tra `naturalWidth > 0` và chụp `full_page=True`, không báo lỗi ảnh giả.

---

## Technical Plan (Architecture)

### 1. Kiến trúc Luồng Dữ liệu & Tách Module (7 Crates + `<= 600 LOC`)

```text
CLI (`opendash init --lang --title`)
  └─> config/site.json (`PortableRuntimeConfigV1.bootstrap_{content_language,site_title}`)
        │
        ▼ (khi fresh_site ở `cli.rs` hoặc `cli_main.rs`; non-mutating nếu `--dry-run`)
`storage_layout::initialize_new_layout_with_bootstrap` (1 `BEGIN IMMEDIATE` tx)
  ├─> áp `bootstrap_content_language` / `cms_locale` / `bootstrap_site_title`
  └─> (bỏ qua fast calendar/template pre-seed khi `has_bootstrap_overrides() == true`)

`apply_blueprint_with_options` (CLI offline / `/api/v1/blueprint/apply` / `/api/admin/blueprint/apply` / MCP)
  ├─ 1. `SiteBlueprintV1::validate()` (pure `opendash-core::blueprint::validate`)
  ├─ 2. Media preflight/ingest (`media.rs`, ngoài tx)
  ├─ 3. Pre-activation Preflight (`preflight.rs` — TRƯỚC `if dry_run` và TRƯỚC `activate_folder_theme`):
  │      ├─ tính `(current_default_locale, effective_default_locale)` & kiểm single-locale switch
  │      ├─ kiểm `site.timezone` (`is_current_timezone`), `site.cms_locale` (`find_cms_locale`)
  │      ├─ kiểm mọi explicit `locale` (`terms`, `entries`, `menus[].items[]`) thuộc post-switch `site_locales`
  │      ├─ kiểm `reading.home_page_slug` & `menus[].items[].{entry_slug,term_slug}` (`trashed_at IS NULL`)
  │      └─ kiểm `CreateOnly` conflicts (bao gồm `menus[].key` và pre-rename entries)
  ├─ 4. `if dry_run` → trả ngay `BlueprintApplyReport` (0 thay đổi DB/theme)
  ├─ 5. Ghi nhận `prev_selection` → `activate_folder_theme` (nếu có `theme.activate`)
  ├─ 6. `BEGIN IMMEDIATE` tx (`storage/blueprint/{mod,site_and_menus,entries,forms}.rs`)
  │      ├─ a) `apply_site_settings_in_tx`: đổi `content_language` (nếu single-locale) + upsert `site_general_settings` & `site_general_settings_locales`
  │      ├─ b) `apply_theme_options_in_tx`
  │      ├─ c) `content_types`, `field_groups`, `taxonomies`, `terms` (`effective_default_locale`)
  │      ├─ d) `entries::upsert_entries_in_tx` (`trashed_at IS NULL` fence; bỏ `sync_entry_search_index_in_conn` lẻ)
  │      ├─ e) `apply_menus_in_tx` (topo DFS `children`, `/...` + `entry_slug` + `term_slug`, `(origin_provenance, menu_key)`, `bump_slot_version_for_locale_in_tx` trên mọi slot gắn `menu_id`)
  │      ├─ f) `apply_reading_settings_in_tx` (`AND trashed_at IS NULL`)
  │      ├─ g) `permalinks::sync_claims_in_tx(&mut *tx)`
  │      ├─ h) `search::rebuild_search_index_in_conn(&mut *tx)`
  │      └─ i) `tx.commit()` (nếu `tx` lỗi sau `activate_folder_theme`, bù khôi phục `prev_selection`)
  └─ 7. HTTP/MCP `finalize_blueprint_http_apply`: `SiteCacheEpoch::bump()`, `refresh_active_theme_runtime`, cập nhật `*state.ui_locale.write()`
```

---

### 2. SQL Migration `0081_blueprint_menus_and_post_excerpt.sql` (`+0` net objects)

Tạo `cms/migrations/0081_blueprint_menus_and_post_excerpt.sql` (đăng ký trong [`cms/migrations/README.md`](../../cms/migrations/README.md)):

1. **Mở khóa đa menu Blueprint trên `site_menus` (`-1 + 1 = +0` objects):**
   ```sql
   DROP INDEX IF EXISTS idx_site_menus_origin_provenance;
   CREATE UNIQUE INDEX IF NOT EXISTS idx_site_menus_origin_provenance
       ON site_menus (origin_provenance, menu_key)
       WHERE origin_provenance IS NOT NULL;
   ```
   - `site_menus` đã có `menu_key TEXT NOT NULL UNIQUE`, nên `(origin_provenance, menu_key)` đảm bảo nhiều menu cùng `origin_provenance = 'blueprint'` vẫn hợp lệ miễn khác `menu_key`.
   - Trong [`create_menu_in_tx`](../../cms/crates/opendash-engine/src/storage/menu/types/max_menu_items.rs#L80-L92): với `origin == "blueprint"` kiểm trùng `(origin_provenance, menu_key)`; với provenance đơn lẻ legacy (`"theme-a:sample:primary"`) giữ nguyên kiểm `WHERE origin_provenance = ?` để bảo toàn [`site_menus_bounds_cycles_urls_cas_and_cross_menu_parent`](../../cms/crates/opendash-engine/src/storage/menu/tests/tests.rs#L50-L60).

2. **Bổ sung `ON UPDATE CASCADE ON DELETE RESTRICT` cho `seo_profiles.locale` (`-4 + 4 = +0` objects):**
   - Trong [`0071`](../../cms/migrations/0071_seo_editor_mcp_foundation.sql#L4-L13), `seo_profiles.locale` thiếu `ON UPDATE CASCADE`. Migration `0081` rebuild bảng theo chuẩn `0047`/`0061`:
     - `CREATE TABLE seo_profiles_0081 (... locale TEXT NOT NULL REFERENCES site_locales(code) ON UPDATE CASCADE ON DELETE RESTRICT, ... PRIMARY KEY(scope_kind,scope_key,locale)) WITHOUT ROWID;`
     - Copy toàn bộ dữ liệu từ `seo_profiles`, `DROP TABLE seo_profiles` (tự xóa 3 triggers gắn kèm), `ALTER TABLE seo_profiles_0081 RENAME TO seo_profiles;`.
     - Tạo lại nguyên văn 3 triggers `sitemap_seo_profiles_insert`, `sitemap_seo_profiles_update`, `sitemap_seo_profiles_delete` từ [`0072`](../../cms/migrations/0072_large_site_sitemap_index.sql#L176-L184). Net delta `sqlite_schema`: `0`.

3. **Bổ sung `'excerpt'` cho built-in `'post'` đúng thứ tự `Ord` (`+0` objects):**
   - Trong [`ContentSupport`](../../cms/crates/opendash-core/src/content/editor_projection/types.rs#L108-L115), thứ tự `Ord` chuẩn là `editor (0) < featured_image (1) < builder (2) < excerpt (3) < menu_order (4) < custom_template (5)`.
   - Migration `0081` cập nhật `content_types` (`WHERE key = 'post' AND owner_kind = 'core' AND json_type(definition_json, '$.settings') = 'object'`): dùng `CASE WHEN json_type(definition_json, '$.settings.supports') = 'array' THEN json_extract(definition_json, '$.settings.supports') ELSE '[]' END`, lọc `WHERE se.type = 'text'`, `UNION ALL SELECT 'excerpt'`, `SELECT DISTINCT s_val ... ORDER BY CASE ... LIMIT -1` (chặn query flattener của SQLite bỏ `ORDER BY`) trước khi gom `json_group_array(s_val)`.
   - Trong Rust (`opendash-core`):
     - [`ContentTypeSettings::builtin_publication()`](../../cms/crates/opendash-core/src/content/editor_projection/types.rs#L235-L241): đặt `supports: vec![ContentSupport::Editor, ContentSupport::FeaturedImage, ContentSupport::Excerpt]`.
     - [`ContentTypeSettings::builtin_page()`](../../cms/crates/opendash-core/src/content/editor_projection/types.rs#L243-L251): khai báo tường minh `supports: vec![ContentSupport::Editor, ContentSupport::FeaturedImage, ContentSupport::Builder]`.
     - [`EffectiveContentSchema::assemble`](../../cms/crates/opendash-core/src/content/roles/effective_schema.rs#L132-L153): nâng `exc_spec.max_chars = Some(2000)`.
   - Trong [`core_descriptor_label`](../../cms/crates/opendash-engine/src/l10n/metadata_references.rs#L31-L78): khi so sánh `current` với `builtin_definition(key)` (`"post"` / `"page"` / `"pattern"`), kiểm khớp với **cả** `default.label` (`"Posts"` / `"Pages"`) **lẫn** nhãn Core seed gốc trong DB (`"Bài viết"` cho `"post"`, `"Trang"` cho `"page"`), đồng thời giữ [`core-descriptors-baseline.json`](../../cms/crates/opendash-engine/src/l10n/references/core-descriptors-baseline.json) làm fallback lịch sử trước `0081` và bổ sung test ở [`completeness_tests.rs`](../../cms/crates/opendash-engine/src/l10n/completeness_tests.rs#L106-L119).
   - Đồng bộ version `80 -> 81` tại [`migration_and_restore.rs`](../../cms/crates/opendash-engine/src/storage/search/tests/migration_and_restore.rs#L21,#L87,#L131,#L136), [`provider_taxonomy_and_routes.rs`](../../cms/crates/opendash-server/tests/content/provider_taxonomy_and_routes.rs#L2023), bổ sung `81` vào danh sách restore tại [`budget_tests.rs`](../../cms/crates/opendash-engine/src/storage/restore/budget_tests.rs#L177), và cập nhật bảng lịch sử `0076`–`0081` trong [`cms/migrations/README.md`](../../cms/migrations/README.md) & [`cms/crates/opendash-migrations/README.md`](../../cms/crates/opendash-migrations/README.md).

---

### 3. Shared Validators & Domain DTOs thuần Rust (`opendash-core`)

1. **Shared Locale & Menu Helpers trong [`opendash-core/src/id.rs`](../../cms/crates/opendash-core/src/id.rs):**
   - `pub fn is_reserved_namespace_key(key: &str) -> bool`: chuyển trực tiếp từ [`seo.rs`](../../cms/crates/opendash-engine/src/seo.rs#L10-L12) (`is_reserved_system_root(key) || matches!(key, "posts" | "category" | "tag")`) để [`seo.rs`](../../cms/crates/opendash-engine/src/seo.rs#L10-L12) tái xuất dùng chung.
   - `pub fn valid_content_language_code(raw: &str) -> Result<(String, String), &'static str>`: kiểm `raw.trim() == raw` (hoặc trim tùy ngữ cảnh CLI/DTO, reject control/whitespace bên trong), `valid_bcp47_tag(trimmed)`, `code = trimmed.to_ascii_lowercase()`, từ chối `"multilingual" | "orphans"` và `is_reserved_namespace_key(&code)` — dùng chung cho [`locales::normalize_locale_code`](../../cms/crates/opendash-engine/src/storage/settings/locales/queries.rs#L97-L110), `SiteBlueprintV1::validate()`, `PortableRuntimeConfigV1::validate()`, và `opendash init --lang`.
   - `pub fn valid_menu_key(raw: &str) -> bool`: chuẩn `[a-z0-9_-]{1,64}` không bắt đầu/kết thúc bằng `-` (chia sẻ cho `SiteBlueprintV1::validate()` và [`validate_menu_key`](../../cms/crates/opendash-engine/src/storage/menu/resolve_and_write.rs#L44-L55)).
   - `pub fn valid_blueprint_menu_url(raw: &str) -> Result<String, &'static str>`: trim, từ chối rỗng, `> 2048` bytes, `char::is_control()` hoặc `char::is_whitespace()`; chấp nhận root-relative `/` (`!starts_with("//") && !contains('\\') && !contains("..")`) **hoặc** `http://`/`https://` hợp lệ có `host_str().is_some()` và không username/password. Dùng chung bởi `blueprint/validate.rs` và [`validate_external_url`](../../cms/crates/opendash-engine/src/storage/menu/resolve_and_write.rs#L57-L83).

2. **`BlueprintSiteSpec`, `BlueprintMenuItemSpec` & Tách [`blueprint/mod.rs`](../../cms/crates/opendash-core/src/blueprint/mod.rs) + `blueprint/validate.rs`:**
   - `BlueprintSiteSpec` thêm `content_language: Option<String>` và `cms_locale: Option<String>`.
   - `BlueprintMenuItemSpec` thêm `url: Option<String>`, `entry_slug: Option<String>`, `content_type: Option<String>`, `taxonomy: Option<String>`, `term_slug: Option<String>`, `locale: Option<String>`, `children: Vec<BlueprintMenuItemSpec>`.
   - `blueprint/validate.rs` (`<= 400` LOC) kiểm chặt:
     - `site.title`: kiểm `char::is_control()` **trước** `.trim()`, sau trim dài `1..=120` scalars.
     - `site.tagline`: không control char, `<= 240` scalars.
     - `site.timezone`: không rỗng, không whitespace đầu/cuối, không control char.
     - `site.content_language`: `valid_content_language_code`; `site.cms_locale`: `find_cms_locale`.
     - `terms[].locale` & `entries[].locale`: nếu có phải thỏa `valid_bcp47_tag` (không rỗng).
     - `menus[]`: kiểm `valid_menu_key(&menu.key)` + không trùng `menu.key` (`path: menus[{i}].key`), `menu.title` (`1..=160` trimmed scalars no control -> `menus[{i}].title`), optional `menu.slot` (`valid_menu_key` + không trùng slot trong cùng blueprint -> `menus[{i}].slot`).
     - `menus[{i}].items[]`: đệ quy 1-based depth (`1..=8` khớp `MAX_MENU_DEPTH`, tổng flattened nodes `<= 200`), item `label` (`1..=160` trimmed scalars no control), item `locale` (`valid_bcp47_tag`), và **đúng 1** chế độ đích (`url` via `valid_blueprint_menu_url` XOR `entry_slug` [+ optional `content_type`] XOR `[taxonomy + term_slug]`), báo `BlueprintFieldError` với path phân cấp rõ ràng (`menus[{i}].items[{j}]...`).

3. **`PortableRuntimeConfigV1` (`cms/crates/opendash-core/src/backup.rs`):**
   - Thêm `bootstrap_content_language: Option<String>` và `bootstrap_site_title: Option<String>` (`#[serde(default, skip_serializing_if = "Option::is_none")]`) + `pub fn has_bootstrap_overrides(&self) -> bool`.
   - `PortableRuntimeConfigV1::validate()` dùng chung `valid_content_language_code` cho `bootstrap_content_language`, và kiểm không có control char trước `.trim()` + `1..=120` scalars cho `bootstrap_site_title`.

4. **Đồng bộ [`cms/crates/opendash-core/src/schemas.rs`](../../cms/crates/opendash-core/src/schemas.rs):**
   - Cập nhật `"blueprint"` JSON Schema (`site.{content_language,cms_locale}`, `menus[].items[]` đầy đủ, đồng thời sửa type `"media_id"` tại `L297` từ `"integer"` sang `"string"` cho khớp `BlueprintMediaSpec.media_id: Option<String>`) và phần `## 3. Declarative Site Blueprint` trong `ai_docs_markdown()`, giữ thêm `< 80` dòng để tổng file `< 520` LOC (`<= 600`).

---

### 4. Thiết kế Tầng Storage, Engine & HTTP/CLI (`opendash-engine`, `opendash-server`)

1. **Menu URL Validation, Active Matching & View Resolution:**
   - [`validate_external_url`](../../cms/crates/opendash-engine/src/storage/menu/resolve_and_write.rs#L57-L83) gọi thẳng `opendash_core::id::valid_blueprint_menu_url` (cùng rule cho cả `/` root-relative lẫn `http(s)://`, cấm whitespace và control chars để đồng bộ tuyệt đối với [`valid_safe_url`](../../cms/crates/opendash-core/src/field_schema/spec/canonicalize.rs#L59-L82)).
   - Trong [`resolve_and_build_menu_view_for_locale`](../../cms/crates/opendash-engine/src/storage/menu/types/resolve_and_build_menu_view.rs#L124-L180): với `MenuTargetKind::External`, đặt `is_external = !url.starts_with('/');`. Giữ nguyên [`normalize_menu_path`](../../cms/crates/opendash-engine/src/storage/menu/items_and_slots.rs#L54-L63) để bảo toàn [`tests.rs#L284`](../../cms/crates/opendash-engine/src/storage/menu/tests/tests.rs#L282-L285), và đặt guard tại điểm gọi trong [`resolve_and_build_menu_view.rs#L178-L179`](../../cms/crates/opendash-engine/src/storage/menu/types/resolve_and_build_menu_view.rs#L176-L182): nếu item là `External` và URL gốc mang query string khác rỗng (như `/?s=implant`), không đánh `is_active = true` bằng đường dẫn đã cắt query (so sánh giữ nguyên phần query hoặc trả `false` khi đang ở `/`).

2. **Tái sử dụng Single-Locale Language Rename ([`public_site.rs`](../../cms/crates/opendash-engine/src/storage/settings/public_site.rs)):**
   - Trích logic đổi locale mặc định thành helper dùng chung trong `storage`:
     - `pub(in crate::storage) enum SingleLocaleSwitchOutcome { Unchanged(String), Switched(String), ReservedLanguage(&'static str), MultiLocaleConflict, OrphanedLocaleConflict }`
     - `pub(in crate::storage) async fn apply_single_locale_content_language_in_conn(conn: &mut SqliteConnection, raw_lang: &str) -> Result<SingleLocaleSwitchOutcome, ApiError>`
   - Hành vi chuẩn trong `apply_single_locale_content_language_in_conn`:
     1. Chuẩn hóa `(new_code, new_tag)` bằng `normalize_locale_code(raw_lang)` (trả `ReservedLanguage` nếu lỗi).
     2. Đọc `current_default: (String, String)` (`code, bcp47_tag`) từ `site_locales WHERE is_default = 1 AND deleted_at IS NULL`. Nếu `current_default.1 == new_tag`, cập nhật đảm bảo `site_public_settings.content_language` nếu cần và trả `Unchanged(current_default.0)`.
     3. Nếu `current_default.0 == new_code` (chỉ đổi casing/subtag BCP-47, ví dụ `en -> en-US`): kiểm single-locale, cập nhật `site_public_settings.content_language = new_tag, version = version + 1`, cập nhật `site_locales.bcp47_tag = new_tag` (không ghi đè label tùy chỉnh), trả `Switched(new_code)`.
     4. Nếu `current_default.0 != new_code`: kiểm `locale_count <= 1 && !multilingual_enabled` (`MultiLocaleConflict` nếu sai), kiểm không có orphan row (`OrphanedLocaleConflict`), cập nhật `site_public_settings (content_language, version + 1)`, bật `rename_in_progress = 1`, `UPDATE site_locales SET code = ?, bcp47_tag = ?, label = ? WHERE is_default = 1` (với `label`: `'vi' -> 'Tiếng Việt'`, `'en' -> 'English'`, còn lại giữ `new_tag`; kích hoạt `ON UPDATE CASCADE` trên toàn bộ `14` bảng FK gồm cả `seo_profiles` vừa rebuild ở `0081`), cập nhật `plugin_entry_projections SET locale = ? WHERE locale = ?` **và** `theme_option_media_refs SET locale = ? WHERE locale = ? AND locale != ''`, tắt `rename_in_progress = 0`, trả `Switched(new_code)`.

3. **Pre-Activation Preflight (`preflight.rs`) + Giao dịch & Bồi hoàn (`storage/blueprint/{mod,site_and_menus}.rs`):**
   - **Pre-activation Preflight** chạy đầy đủ **trước** `if dry_run` và **trước** `activate_folder_theme`:
     1. Tính `current_default_locale` từ DB và planned `(planned_default_locale, switching_default)`: nếu `blueprint.site.content_language` được đặt và khác `current_default_locale`, kiểm ngay điều kiện single-locale & orphan (lỗi `ReservedLanguage` → `Validation("site.content_language")`; `MultiLocaleConflict` / `OrphanedLocaleConflict` → `Conflict`).
     2. Validate `site.timezone` với `crate::storage::settings::is_current_timezone` (`Validation("site.timezone")`).
     3. Dựng tập `post_switch_locales` (các `site_locales WHERE deleted_at IS NULL`, thay `current_default_locale` bằng `planned_default_locale`) và kiểm mọi `terms[].locale`, `entries[].locale`, `menus[].items[].locale` đều thuộc `post_switch_locales` (`Validation`).
     4. Kiểm `reading.home_page_slug` (`AND trashed_at IS NULL`) và `menus[].items[].{entry_slug,term_slug}` đối với cả item mới trong blueprint lẫn DB hiện hữu đang `trashed_at IS NULL` (quy ước thống nhất: chấp nhận cả `draft` lẫn `published` miễn `trashed_at IS NULL`, khớp `preflight.rs#L79` và `blueprint/mod.rs#L491`, vì `resolve_and_build_menu_view` ẩn mục chưa publish an toàn qua diagnostic), đồng thời tính đến rename `current_default_locale -> planned_default_locale`.
     5. Trong `BlueprintApplyMode::CreateOnly`: kiểm xung đột `menus[].key` trên `site_menus` (`Conflict`) và kiểm `entries[]` trên cả target locale lẫn `current_default_locale` khi đang có single-locale switch.
   - **Theme Compensation & `BEGIN IMMEDIATE` Transaction (`storage/blueprint/{mod,site_and_menus}.rs`):**
     - Trước `activate_folder_theme`, lưu `prev_theme_selection` (`SELECT theme_id, revision_id, version FROM runtime_theme_selection WHERE id = 1` dùng `Option<String>` cho cột nullable). Nếu `tx` trả lỗi sau bước kích hoạt: (a) khi `prev_theme_selection.revision_id` là `Some(prev_rev)`, đọc `post_activation.version` thực tế từ `runtime_theme_selection WHERE id = 1` rồi gọi `activate_revision(..., &prev_rev, Some(post_activation.version), ...)` để tránh lỗi CAS `Stale` (`activate_revision.rs#L401-L403`); nếu re-activate cùng `theme_id` làm tăng `install_generation` khiến `prev_rev` trả `NotFound` thì không ép rollback sang revision đã mất; (b) khi `prev_theme_selection.revision_id` là `None` (DB test chưa seed starter theme), đặt lại `theme_active_selection` (`theme_id = NULL, revision_id = NULL, version = version + 1`) và xóa cache theme để giữ toàn vẹn `blueprint_apply.rs#L756-L787`.
     - Trong `BEGIN IMMEDIATE`:
       1. `apply_site_settings_in_tx`: chạy `apply_single_locale_content_language_in_conn` nếu có `site.content_language` (map `ReservedLanguage` → `Validation`, `MultiLocaleConflict`/`OrphanedLocaleConflict` → `Conflict`), tính `next_cms_locale` (ưu tiên `site.cms_locale` đã qua `find_cms_locale`, hoặc tự đồng bộ nếu `site.content_language` khớp pack cài sẵn `installed == true` trong `CMS_LANGUAGE_CATALOG`), cập nhật `site_general_settings` và **upsert `site_general_settings_locales`** cho `effective_default_locale` (merge giá trị hiện tại khi chỉ cung cấp 1 trong 2 trường `title`/`tagline`).
       2. `theme.design_tokens_override` & `theme.options` (đọc `SELECT theme_id FROM runtime_theme_selection WHERE id = 1` an toàn với `Option<Option<String>>`).
       3. `content_types`, `field_groups`, `taxonomies`, `terms` (`effective_default_locale`), `entries::upsert_entries_in_tx` (bỏ `sync_entry_search_index_in_conn` lẻ ở `entries.rs#L226`; kiểm `trashed_at IS NOT NULL` trên `(type, slug, locale)` để trả `BlueprintApplyError::Conflict` thay vì ghi đè bài trong Thùng rác).
       4. `apply_menus_in_tx`: DFS làm phẳng cây `children` thành danh sách `MenuItemInput` (`client_key`/`parent_client_key`, `position` theo cấp cha), giải quyết `entry_slug` (`AND trashed_at IS NULL`, không tìm thấy → `Validation` với path `menus[{i}].items[...]`) và `term_slug` (không tìm thấy → `Validation`), ghi `site_menus` (`ON CONFLICT(menu_key) DO UPDATE SET title = excluded.title, origin_provenance = COALESCE(site_menus.origin_provenance, excluded.origin_provenance), version = site_menus.version + 1` để bảo toàn menu nguồn `user` nếu đã tồn tại), gán slot theo `effective_default_locale` và gọi `bump_slot_version_for_locale_in_tx` cho cả `menu.slot` mới **lẫn** mọi slot đã gắn `menu_id` trong `site_menu_slot_assignments`. Giữ nguyên `BlueprintApplyCounts.menus = blueprint.menus.len()`.
       5. `apply_reading_settings_in_tx` (`AND trashed_at IS NULL` khi tìm `home_page_slug`).
       6. Gọi **`crate::storage::permalinks::sync_claims_in_tx(&mut *tx).await`**: ánh xạ `StatusCode::CONFLICT` → `BlueprintApplyError::Conflict`, lỗi client 4xx → `BlueprintApplyError::Validation` (`path: "permalinks"`), lỗi hệ thống 5xx → `BlueprintApplyError::Internal`.
       7. Gọi **`crate::storage::search::rebuild_search_index_in_conn(&mut *tx).await`**.
       8. `tx.commit().await?` + `crate::cache::SiteCacheEpoch::global().bump()`.

4. **Đồng bộ HTTP/MCP Runtime (`routes/api_v1/blueprint.rs`, `routes/operations/blueprint.rs`, `routes/mcp_http/tools_design.rs`):**
   - Sửa `routes/operations/blueprint.rs` nhận `State(state): State<AppState>` và truyền `uploads_root: Some(state.media_store.uploads_root())` qua `apply_blueprint_with_options` (thay cho `apply_blueprint` thiếu `uploads_root`).
   - Dùng helper `finalize_blueprint_http_apply(&state, &blueprint)` sau commit ở cả 3 điểm gọi HTTP/MCP: bump `SiteCacheEpoch`, gọi `refresh_active_theme_runtime(&state, true)` khi kích hoạt theme hoặc đổi schema/options/content_language, và đồng bộ `*state.ui_locale.write()` qua `get_cms_locale_in_conn` (khớp với `routes/settings.rs#L153-L157`).

5. **CLI `opendash init --lang / --title` & Fresh-Site Bootstrap (`cli_setup`, `cli`, `cli_main`, `storage_layout_migration`):**
   - [`cli_setup/mod.rs`](../../cms/crates/opendash-server/src/cli_setup/mod.rs#L261-L299) & [`cli_dev.rs`](../../cms/crates/opendash-server/src/cli_dev.rs#L53): hỗ trợ `--lang <bcp47>`, `--lang=<bcp47>`, `--title <text>`, `--title=<text>`, kiểm chứng ngay bằng `valid_content_language_code` + title validator trước khi ghi `config/site.json` (tuyệt đối không chạm `database/opendash.sqlite`; `--force` cho phép cập nhật lại `config/site.json` trên site đã khởi tạo mà vẫn giữ nguyên DB).
   - `storage_layout_migration.rs` *(retired into `storage_layout.rs`)*: thêm `initialize_new_layout_with_bootstrap(&db, bootstrap_lang: Option<&str>, bootstrap_title: Option<&str>)` chạy trọn gói trong **1 `BEGIN IMMEDIATE` transaction** (`format = 2` + `apply_single_locale_content_language_in_conn` + align `cms_locale` nếu `installed == true` + cập nhật `site_general_settings` & `site_general_settings_locales`). Hàm cũ `initialize_new_layout(&db)` giữ nguyên chữ ký và ủy quyền `(None, None)`.
   - [`cli_main.rs`](../../cms/crates/opendash-server/src/cli_main.rs#L196-L225): chỉ gọi `try_bootstrap_fresh_calendar_site` khi `!runtime_cfg.portable.has_bootstrap_overrides()`; nếu `fresh_site && !bootstrapped_site`, gọi `initialize_new_layout_with_bootstrap(&db, runtime_cfg.portable.bootstrap_content_language.as_deref(), runtime_cfg.portable.bootstrap_site_title.as_deref())`.
   - [`cli.rs::execute_blueprint_cli`](../../cms/crates/opendash-server/src/cli.rs#L244-L285): đọc `load_portable_config(&paths)` khi `config/site.json` tồn tại; nếu `fresh_site && dry_run`, không tạo `<site>/database/opendash.sqlite` mà preflight qua bản DB tạm cô lập trong `std::env::temp_dir()` (xóa ngay sau khi in report) để `--dry-run` 100% không ghi đĩa; nếu `!dry_run`, thêm helper công khai `pub async fn init_db_with_template_option(db_path: &Path, use_template: bool)` trong [`storage/mod.rs`](../../cms/crates/opendash-engine/src/storage/mod.rs#L111-L116) bọc `crate::config::debug_fast_test_mode()` để `cli.rs` gọi `init_db_with_template_option(paths.db_path(), !portable.has_bootstrap_overrides())` và gọi `initialize_new_layout_with_bootstrap` khi `fresh_site`.

6. **Ưu tiên Excerpt trên `EntryView` ([`entry_view.rs`](../../cms/crates/opendash-engine/src/content_render/entry_view.rs#L150-L163)):**
   - Khi `excerpt_plain` là `Some(explicit)`, gán trực tiếp `let excerpt = explicit.clone();` (không gọi `truncate_excerpt`). Chỉ gọi `truncate_excerpt` cho fallback (`summary_plain` → `body_plain` → `fallback_plain_parts`).

---

### 5. Nâng cấp `visual_qa_runner.py` & Đồng bộ Skills / `opendash-theme-kit`

1. **[`visual_qa_runner.py`](https://github.com/OpenDash-CMS/opendash-cms/blob/c8d1b21440616cc28432a03db0f7373ccaebb087/.agents/skills/opendash-theme-qa/scripts/visual_qa_runner.py):**
   - Trước `dom_probe` và `page.screenshot(..., full_page=True)`, gọi helper `_trigger_lazy_media_and_reset_scroll(page, viewport_height)`:
     - Tính bước cuộn `step_px = max(120, int(viewport_height * 0.75))` (tối đa `80` bước, dùng `window.scrollTo({ top: y, left: 0, behavior: 'instant' })` trên cả bước cuộn lẫn reset về `(0, 0)` để không xung đột `scroll-behavior: smooth`).
     - Chờ bounded (`<= 3000ms`) cho mọi `<img>` hoàn tất load/decode (`img.decode().catch(() => {})`) và `document.fonts.ready`.
     - Đưa scroll về `(0, 0)` + 2 `requestAnimationFrame` trước `dom_probe` và screenshot.
   - Bổ sung unit tests trong `_SelfTests`.
2. **Skills & `opendash-theme-kit`:**
   - Cập nhật [blueprint-and-seed.md](https://github.com/OpenDash-CMS/opendash-cms/blob/c8d1b21440616cc28432a03db0f7373ccaebb087/.agents/skills/opendash-theme-authoring/references/blueprint-and-seed.md) và [SKILL.md (`opendash-theme-qa`)](https://github.com/OpenDash-CMS/opendash-cms/blob/c8d1b21440616cc28432a03db0f7373ccaebb087/.agents/skills/opendash-theme-qa/SKILL.md).
   - Tăng version `1.2.0` → `1.3.0` trong [`plugin.json`](https://github.com/OpenDash-CMS/opendash-cms/blob/c8d1b21440616cc28432a03db0f7373ccaebb087/cms/packages/opendash-theme-kit/plugin.json) và [`README.md`](https://github.com/OpenDash-CMS/opendash-cms/blob/c8d1b21440616cc28432a03db0f7373ccaebb087/cms/packages/opendash-theme-kit/README.md).

---

## Alternatives Considered

1. **Cho `opendash init --lang --title` tạo ngay file `database/opendash.sqlite` trong lệnh `init`?**
   - *Bị loại bỏ:* Vi phạm hợp đồng [`cli_setup_test.rs`](../../cms/crates/opendash-server/tests/ops/cli_setup_test.rs#L142-L202) (`!database/opendash.sqlite.exists()` sau `init`, và `init --force` không chạm DB). Ghi cấu hình bootstrap vào `config/site.json` (`PortableRuntimeConfigV1`) giữ nguyên 100% tương thích ngược.
2. **Mở rộng DDL bảng `site_menu_items` để thêm `target_kind = 'archive'` (`post_type_archive`)?**
   - *Bị loại bỏ:* Yêu cầu sửa `CHECK (target_kind IN ('entry', 'term', 'external'))` và Studio Menu Manager UI. Đường dẫn root-relative `/<cpt-base>` với `is_external = false` + active-path matching giải quyết gọn và portable mà không đổi DDL `site_menu_items`.
3. **Buffer & delete/reinsert `seo_profiles` trong code Rust thay vì thêm `ON UPDATE CASCADE` ở migration `0081`?**
   - *Bị loại bỏ:* Vì Đợt 1 đã có migration `0081` (với ngân sách `+0` net schema objects), sửa chuẩn FK `ON UPDATE CASCADE ON DELETE RESTRICT` ngay trên `seo_profiles` + tái tạo 3 triggers `0072` là giải pháp sạch và đồng bộ hoàn toàn với 13 bảng FK còn lại của `0047`/`0061`.

---

## Non-Functional Requirements

- **Tính nguyên tử & cô lập transaction:** Đổi `content_language` (single-locale), `site_general_settings_locales`, `content_types`, `terms`, `entries`, `menus`, `reading`, `permalinks::sync_claims_in_tx` và `search::rebuild_search_index_in_conn` chạy trọn vẹn trong **1 `BEGIN IMMEDIATE` transaction**; nếu `tx` lỗi sau `activate_folder_theme`, lớp điều phối khôi phục lựa chọn theme trước đó và dọn `media[].created_ids`.
- **Bảo mật & an toàn URL:** Menu `url` kiểu root-relative bắt buộc bắt đầu bằng `/` đơn (chặn `//`, `\`, `..`, whitespace, control chars và `javascript:`/`data:`). Input `site.*` và `--lang`/`--title` chặn ký tự điều khiển trước khi trim.
- **Ngân sách Schema & File LOC:** Migration `0081` có **+0** net `sqlite_schema` objects (`<= 1,024` objects limit, kiểm chứng qua `compiled_schema_budget`). Mọi file Rust mới/sửa đều `<= 600` LOC (kiểm chứng qua `check-standards.py`), **0%** SQL ngoài `cms/crates/opendash-engine/src/storage/` (bổ sung test mới ở file riêng `blueprint_offline_seeding_v2.rs`, không làm phình `blueprint_apply.rs` vốn đang `901` LOC).

---

## Detailed Implementation Plan

### Target Files to Create/Modify

1. **Migrations & `opendash-migrations`:**
   - Create `cms/migrations/0081_blueprint_menus_and_post_excerpt.sql`.
   - Update [cms/migrations/README.md](../../cms/migrations/README.md) & [cms/crates/opendash-migrations/README.md](../../cms/crates/opendash-migrations/README.md) (`0076`–`0081`).
2. **`cms/crates/opendash-core`:**
   - Modify [id.rs](../../cms/crates/opendash-core/src/id.rs) (`is_reserved_namespace_key`, `valid_content_language_code`, `valid_menu_key`, `valid_blueprint_menu_url`).
   - Modify [blueprint/mod.rs](../../cms/crates/opendash-core/src/blueprint/mod.rs) + Create `cms/crates/opendash-core/src/blueprint/validate.rs`.
   - Modify [backup.rs](../../cms/crates/opendash-core/src/backup.rs), [editor_projection/types.rs](../../cms/crates/opendash-core/src/content/editor_projection/types.rs), [effective_schema.rs](../../cms/crates/opendash-core/src/content/roles/effective_schema.rs), [schemas.rs](../../cms/crates/opendash-core/src/schemas.rs).
3. **`cms/crates/opendash-engine`:**
   - Modify [seo.rs](../../cms/crates/opendash-engine/src/seo.rs), [l10n/metadata_references.rs](../../cms/crates/opendash-engine/src/l10n/metadata_references.rs), [l10n/completeness_tests.rs](../../cms/crates/opendash-engine/src/l10n/completeness_tests.rs).
   - Modify [storage/menu/resolve_and_write.rs](../../cms/crates/opendash-engine/src/storage/menu/resolve_and_write.rs), [types/resolve_and_build_menu_view.rs](../../cms/crates/opendash-engine/src/storage/menu/types/resolve_and_build_menu_view.rs), [types/max_menu_items.rs](../../cms/crates/opendash-engine/src/storage/menu/types/max_menu_items.rs), [storage/menu/tests/tests.rs](../../cms/crates/opendash-engine/src/storage/menu/tests/tests.rs).
   - Modify [storage/mod.rs](../../cms/crates/opendash-engine/src/storage/mod.rs), [storage/settings/general.rs](../../cms/crates/opendash-engine/src/storage/settings/general.rs), [storage/settings/public_site.rs](../../cms/crates/opendash-engine/src/storage/settings/public_site.rs), [storage/settings/locales/queries.rs](../../cms/crates/opendash-engine/src/storage/settings/locales/queries.rs), `storage/storage_layout_migration.rs` *(retired into `storage_layout.rs`)*.
   - Modify [storage/blueprint/mod.rs](../../cms/crates/opendash-engine/src/storage/blueprint/mod.rs), [preflight.rs](../../cms/crates/opendash-engine/src/storage/blueprint/preflight.rs), [entries.rs](../../cms/crates/opendash-engine/src/storage/blueprint/entries.rs) + Create `cms/crates/opendash-engine/src/storage/blueprint/site_and_menus.rs`.
   - Modify [content_render/entry_view.rs](../../cms/crates/opendash-engine/src/content_render/entry_view.rs), [storage/restore/budget_tests.rs](../../cms/crates/opendash-engine/src/storage/restore/budget_tests.rs), [storage/search/tests/migration_and_restore.rs](../../cms/crates/opendash-engine/src/storage/search/tests/migration_and_restore.rs).
4. **`cms/crates/opendash-server` & `cms/l10n`:**
   - Modify [cli_setup/mod.rs](../../cms/crates/opendash-server/src/cli_setup/mod.rs), [cli_dev.rs](../../cms/crates/opendash-server/src/cli_dev.rs), [cli.rs](../../cms/crates/opendash-server/src/cli.rs), [cli_main.rs](../../cms/crates/opendash-server/src/cli_main.rs).
   - Modify [routes/operations/mod.rs](../../cms/crates/opendash-server/src/routes/operations/mod.rs), [routes/api_v1/blueprint.rs](../../cms/crates/opendash-server/src/routes/api_v1/blueprint.rs), [routes/operations/blueprint.rs](../../cms/crates/opendash-server/src/routes/operations/blueprint.rs), [routes/mcp_http/tools_design.rs](../../cms/crates/opendash-server/src/routes/mcp_http/tools_design.rs).
   - Update [tests/content/provider_taxonomy_and_routes.rs](../../cms/crates/opendash-server/tests/content/provider_taxonomy_and_routes.rs), [tests/content/unified_field_content_cutover.rs](../../cms/crates/opendash-server/tests/content/unified_field_content_cutover.rs), [tests/ops.rs](../../cms/crates/opendash-server/tests/ops.rs), [tests/ops/cli_setup_test.rs](../../cms/crates/opendash-server/tests/ops/cli_setup_test.rs) + Create `cms/crates/opendash-server/tests/ops/blueprint_offline_seeding_v2.rs`.
   - Update [cms/l10n/error_codes.json](../../cms/l10n/error_codes.json), [cms/l10n/opendash.pot](../../cms/l10n/opendash.pot), [cms/l10n/vi.po](../../cms/l10n/vi.po), and [cms/scripts/check-i18n-inventory.json](../../cms/scripts/check-i18n-inventory.json) cho các thông báo lỗi mới và thông báo CLI `internal-only`.
5. **Skills & `opendash-theme-kit`:**
   - Modify [visual_qa_runner.py](https://github.com/OpenDash-CMS/opendash-cms/blob/c8d1b21440616cc28432a03db0f7373ccaebb087/.agents/skills/opendash-theme-qa/scripts/visual_qa_runner.py), [SKILL.md](https://github.com/OpenDash-CMS/opendash-cms/blob/c8d1b21440616cc28432a03db0f7373ccaebb087/.agents/skills/opendash-theme-qa/SKILL.md), [blueprint-and-seed.md](https://github.com/OpenDash-CMS/opendash-cms/blob/c8d1b21440616cc28432a03db0f7373ccaebb087/.agents/skills/opendash-theme-authoring/references/blueprint-and-seed.md), [plugin.json](https://github.com/OpenDash-CMS/opendash-cms/blob/c8d1b21440616cc28432a03db0f7373ccaebb087/cms/packages/opendash-theme-kit/plugin.json), [README.md](https://github.com/OpenDash-CMS/opendash-cms/blob/c8d1b21440616cc28432a03db0f7373ccaebb087/cms/packages/opendash-theme-kit/README.md).

---

### Slice S01 — Migration `0081`, Built-in `post` Excerpt, `core_descriptor_label` & Untruncated Explicit `EntryView.excerpt`
- **Dependencies:** Không.
- **File Ownership:**
  - `cms/migrations/0081_blueprint_menus_and_post_excerpt.sql`
  - [cms/migrations/README.md](../../cms/migrations/README.md)
  - [cms/crates/opendash-migrations/README.md](../../cms/crates/opendash-migrations/README.md)
  - [cms/crates/opendash-core/src/content/editor_projection/types.rs](../../cms/crates/opendash-core/src/content/editor_projection/types.rs)
  - [cms/crates/opendash-core/src/content/roles/effective_schema.rs](../../cms/crates/opendash-core/src/content/roles/effective_schema.rs)
  - [cms/crates/opendash-engine/src/l10n/metadata_references.rs](../../cms/crates/opendash-engine/src/l10n/metadata_references.rs)
  - [cms/crates/opendash-engine/src/l10n/completeness_tests.rs](../../cms/crates/opendash-engine/src/l10n/completeness_tests.rs)
  - [cms/crates/opendash-engine/src/content_render/entry_view.rs](../../cms/crates/opendash-engine/src/content_render/entry_view.rs)
  - [cms/crates/opendash-engine/src/storage/restore/budget_tests.rs](../../cms/crates/opendash-engine/src/storage/restore/budget_tests.rs)
  - [cms/crates/opendash-engine/src/storage/search/tests/migration_and_restore.rs](../../cms/crates/opendash-engine/src/storage/search/tests/migration_and_restore.rs)
  - [cms/crates/opendash-server/tests/content/provider_taxonomy_and_routes.rs](../../cms/crates/opendash-server/tests/content/provider_taxonomy_and_routes.rs)
- **Acceptance Criteria:**
  - Migration `0081` chạy sạch trên DB mới và DB nâng cấp từ `baseline_0001.sqlite` (bao gồm cập nhật assertion `["editor", "featured_image", "excerpt"]` trong `unified_field_content_cutover.rs` và chuẩn hóa `'excerpt'` của Core `post` trong `storage_layout_migration::verify_preserved_data` khi nâng cấp Format-1 → Format-2); `compiled_schema_budget` & `current_and_historical_schema_restore_but_tampered_objects_reject` (đã thêm `81`) đạt (`+0` net schema objects, tái tạo đủ 3 triggers `sitemap_seo_profiles_*` và `ON UPDATE CASCADE` trên `seo_profiles`).
  - `ContentTypeSettings::builtin_publication()` có `supports == [Editor, FeaturedImage, Excerpt]`; `builtin_page()` có `supports == [Editor, FeaturedImage, Builder]`; `EffectiveContentSchema` đặt `excerpt.max_chars = Some(2000)`.
  - `core_descriptor_label` tiếp tục trả về `Some((_, "Posts"))` cho built-in `'post'` mang `"label": "Bài viết"` sau `0081` (kèm unit test trong `completeness_tests.rs`).
  - Unit test chứng minh `entry_view` bảo toàn trọn vẹn `values_json["excerpt"]` dài `250..=1500` ký tự không bị cắt ở `200`, trong khi vẫn rút gọn fallback `summary` / `body` ở `200` ký tự + `"..."`.
- **Rollback:** `git revert` commit của Slice; vì migration `0081` chưa merge vào `main`, hoàn tác trên worktree giữ schema sạch ở `0080`.

### Slice S02 — Shared Pure Validators (`opendash-core::id`), `SiteBlueprintV1` v1.1 & Portable Menu Links
- **Dependencies:** `S01` (cần index `(origin_provenance, menu_key)` trong `0081`).
- **File Ownership:**
  - [cms/crates/opendash-core/src/id.rs](../../cms/crates/opendash-core/src/id.rs)
  - [cms/crates/opendash-core/src/blueprint/mod.rs](../../cms/crates/opendash-core/src/blueprint/mod.rs)
  - `cms/crates/opendash-core/src/blueprint/validate.rs`
  - [cms/crates/opendash-core/src/schemas.rs](../../cms/crates/opendash-core/src/schemas.rs)
  - [cms/crates/opendash-engine/src/seo.rs](../../cms/crates/opendash-engine/src/seo.rs)
  - [cms/crates/opendash-engine/src/storage/settings/locales/queries.rs](../../cms/crates/opendash-engine/src/storage/settings/locales/queries.rs)
  - [cms/crates/opendash-engine/src/storage/menu/resolve_and_write.rs](../../cms/crates/opendash-engine/src/storage/menu/resolve_and_write.rs)
  - [cms/crates/opendash-engine/src/storage/menu/types/resolve_and_build_menu_view.rs](../../cms/crates/opendash-engine/src/storage/menu/types/resolve_and_build_menu_view.rs)
  - [cms/crates/opendash-engine/src/storage/menu/types/max_menu_items.rs](../../cms/crates/opendash-engine/src/storage/menu/types/max_menu_items.rs)
- **Acceptance Criteria:**
  - `valid_content_language_code`, `valid_menu_key` và `valid_blueprint_menu_url` trong `opendash-core::id` chia sẻ nhất quán với `normalize_locale_code` và `validate_external_url` (cấm `"multilingual"`, `"orphans"`, `RESERVED_SYSTEM_ROOTS`, `"posts"`, `"category"`, `"tag"`, whitespace/control chars).
  - `SiteBlueprintV1::validate()` kiểm đầy đủ `site.*`, `terms[].locale`, `entries[].locale`, `menus[].{key,title,slot}` và cây `menus[].items[]` (`depth 1..=8`, `<= 200` nodes, path lỗi rõ ràng).
  - `resolve_and_build_menu_view_for_locale` gán `is_external = false` cho `/...`, bật `is_active`/`is_ancestor` đúng (không đánh nhầm `is_active` ở `/` cho link có query `/?s=...`, giữ nguyên `normalize_menu_path` trong `items_and_slots.rs` và `tests.rs#L284`) và bỏ `target="_blank"`.
  - `create_menu_in_tx` hỗ trợ nhiều menu `origin_provenance = "blueprint"` khác `menu_key` và bảo toàn test legacy `theme-a:sample:primary`.
  - `opendash schema blueprint` (`media_id` kiểu `"string"`) & `opendash docs --ai` đồng bộ; mọi file `<= 600` LOC.
- **Rollback:** `git revert` commit của Slice; mọi DTO mở rộng đều `#[serde(default)]` nên hoàn toàn tương thích ngược.

### Slice S03 — Blueprint Pre-Activation Preflight, Complete TX Sync (`permalinks`, `FTS5`, `site_general_settings_locales`, `content_language`, Multi-Menus) & HTTP Runtime Refresh
- **Dependencies:** `S02`.
- **File Ownership:**
  - [cms/crates/opendash-engine/src/storage/settings/public_site.rs](../../cms/crates/opendash-engine/src/storage/settings/public_site.rs)
  - [cms/crates/opendash-engine/src/storage/blueprint/mod.rs](../../cms/crates/opendash-engine/src/storage/blueprint/mod.rs)
  - `cms/crates/opendash-engine/src/storage/blueprint/site_and_menus.rs`
  - [cms/crates/opendash-engine/src/storage/blueprint/preflight.rs](../../cms/crates/opendash-engine/src/storage/blueprint/preflight.rs)
  - [cms/crates/opendash-engine/src/storage/blueprint/entries.rs](../../cms/crates/opendash-engine/src/storage/blueprint/entries.rs)
  - [cms/crates/opendash-server/src/routes/api_v1/blueprint.rs](../../cms/crates/opendash-server/src/routes/api_v1/blueprint.rs)
  - [cms/crates/opendash-server/src/routes/operations/blueprint.rs](../../cms/crates/opendash-server/src/routes/operations/blueprint.rs)
  - [cms/crates/opendash-server/src/routes/mcp_http/tools_design.rs](../../cms/crates/opendash-server/src/routes/mcp_http/tools_design.rs)
- **Acceptance Criteria:**
  - `preflight.rs` kiểm chứng `effective_default_locale`, `is_current_timezone`, explicit `locale`s, `reading.home_page_slug` (`AND trashed_at IS NULL`), `menus[].items[].{entry_slug,term_slug}`, và `CreateOnly` conflicts (gồm `menus[].key`) trước `dry_run` và trước `activate_folder_theme`.
  - Khi `tx` lỗi sau `activate_folder_theme`, `prev_theme_selection` được khôi phục an toàn (dùng `post_activation.version` cho `activate_revision`, xử lý `revision_id == None` bằng reset `NULL`, và xử lý `NotFound` khi re-activate cùng `theme_id`).
  - Cuối `BEGIN IMMEDIATE`, `apply_with_ingested` gọi `permalinks::sync_claims_in_tx` và `search::rebuild_search_index_in_conn`, sau commit gọi `SiteCacheEpoch::global().bump()`.
  - `apply_single_locale_content_language_in_conn` đổi locale an toàn trên `site_public_settings`, `site_locales` (cascade cả `seo_profiles`), `plugin_entry_projections` và `theme_option_media_refs`, đồng thời upsert `site_general_settings_locales`.
  - HTTP `/api/admin/blueprint/apply`, `/api/v1/blueprint/apply` và MCP `blueprint_apply` đều truyền `uploads_root`, làm mới active theme/content/catalog caches và cập nhật `*state.ui_locale.write()`.
- **Rollback:** `git revert` commit của Slice; mọi tác vụ DB chạy trong `BEGIN IMMEDIATE` nguyên tử.

### Slice S04 — CLI `opendash init --lang / --title`, Fresh-Site Bootstrap & Integration Tests
- **Dependencies:** `S03`.
- **File Ownership:**
  - [cms/crates/opendash-core/src/backup.rs](../../cms/crates/opendash-core/src/backup.rs)
  - [cms/crates/opendash-engine/src/storage/mod.rs](../../cms/crates/opendash-engine/src/storage/mod.rs)
  - `cms/crates/opendash-engine/src/storage/storage_layout_migration.rs` *(retired into `storage_layout.rs`)*
  - [cms/crates/opendash-server/src/cli_setup/mod.rs](../../cms/crates/opendash-server/src/cli_setup/mod.rs)
  - [cms/crates/opendash-server/src/cli_dev.rs](../../cms/crates/opendash-server/src/cli_dev.rs)
  - [cms/crates/opendash-server/src/cli.rs](../../cms/crates/opendash-server/src/cli.rs)
  - [cms/crates/opendash-server/src/cli_main.rs](../../cms/crates/opendash-server/src/cli_main.rs)
  - [cms/crates/opendash-server/tests/ops/cli_setup_test.rs](../../cms/crates/opendash-server/tests/ops/cli_setup_test.rs)
  - `cms/crates/opendash-server/tests/ops/blueprint_offline_seeding_v2.rs`
- **Acceptance Criteria:**
  - `opendash init <dir> --lang en --title "My Studio"` (hỗ trợ cả `--lang=en` / `--title=...`) validate bằng `valid_content_language_code`, ghi `config/site.json` không tạo DB (`cli_setup_test.rs` PASS), và hỗ trợ `--force` cập nhật `config/site.json` giữ nguyên DB.
  - `initialize_new_layout_with_bootstrap` (cùng `init_db_with_template_option` công khai từ `storage/mod.rs`) chạy gọn trong 1 `BEGIN IMMEDIATE` tx; `cli.rs --dry-run` trên site chưa có DB chạy qua temp DB cô lập (không tạo file DB thật trong `<site>`), còn `serve` / `blueprint apply` bỏ qua fast calendar pre-seed khi có bootstrap overrides.
  - Integration tests mới trong `blueprint_offline_seeding_v2.rs` (`<= 600` LOC) xác minh trọn vẹn CUJ-1..CUJ-4 (bao gồm single-locale rename khi đã có `seo_profiles`, multi-menu `/...` + `entry_slug`/`term_slug` + `children`, untruncated `post` excerpt, và HTTP/MCP `ui_locale` update).
- **Rollback:** `git revert` commit của Slice; giữ nguyên `config/site.json` mặc định khi không truyền cờ bootstrap.

### Slice S05 — Lazy-Image Scroll trong `visual_qa_runner.py`, Docs & `opendash-theme-kit` v1.3.0
- **Dependencies:** `S04`.
- **File Ownership:**
  - [`.agents/skills/opendash-theme-qa/scripts/visual_qa_runner.py`](https://github.com/OpenDash-CMS/opendash-cms/blob/c8d1b21440616cc28432a03db0f7373ccaebb087/.agents/skills/opendash-theme-qa/scripts/visual_qa_runner.py)
  - [`.agents/skills/opendash-theme-qa/SKILL.md`](https://github.com/OpenDash-CMS/opendash-cms/blob/c8d1b21440616cc28432a03db0f7373ccaebb087/.agents/skills/opendash-theme-qa/SKILL.md)
  - [`.agents/skills/opendash-theme-authoring/references/blueprint-and-seed.md`](https://github.com/OpenDash-CMS/opendash-cms/blob/c8d1b21440616cc28432a03db0f7373ccaebb087/.agents/skills/opendash-theme-authoring/references/blueprint-and-seed.md)
  - [`cms/packages/opendash-theme-kit/plugin.json`](https://github.com/OpenDash-CMS/opendash-cms/blob/c8d1b21440616cc28432a03db0f7373ccaebb087/cms/packages/opendash-theme-kit/plugin.json)
  - [`cms/packages/opendash-theme-kit/README.md`](https://github.com/OpenDash-CMS/opendash-cms/blob/c8d1b21440616cc28432a03db0f7373ccaebb087/cms/packages/opendash-theme-kit/README.md)
- **Acceptance Criteria:**
  - `visual_qa_runner.py --self-test` PASS; `_trigger_lazy_media_and_reset_scroll` dùng `behavior: 'instant'` cuộn qua toàn trang kích hoạt ảnh `loading="lazy"`, đợi decode rồi reset về `(0, 0)` trước `dom_probe` & `screenshot(full_page=True)`, đồng thời `_shutdown_playwright_cleanly` giới hạn thời gian đóng browser/driver trên Windows để tránh treo pipe sau khi hoàn tất.
  - `sync_contract_check.py`, `check-agent-artifacts.py`, và `pack-plugin.py --self-test` + `pack-plugin.py --verify` PASS 100% ở phiên bản `1.3.0`.
- **Rollback:** `git revert` commit của Slice.

---

### Verification Plan

#### 1. Tầng 0 giữa các Slice trung gian (`S01..S04`)
Chỉ kiểm tra biên dịch nhanh, không chạy full tests giữa chừng:
```powershell
python cms/scripts/run-tests.py --check
```

#### 2. Tầng 1 một đợt sau khi code xong `S05` & đồng bộ `origin/main` 1 lần
*(Lưu ý: dùng `--runner auto` để tự động dùng `cargo-nextest` nếu có hoặc fallback `cargo test`; `check-tier1-fast.py` yêu cầu `cms/admin/node_modules` đã liên kết từ worktree.)*
```powershell
python cms/scripts/check-tier1-fast.py
cargo test --manifest-path cms/Cargo.toml --locked -p opendash-engine --lib storage::restore::budget_tests::compiled_schema_budget -- --nocapture
python cms/scripts/run-tests.py --changed --runner auto
python .agents/skills/opendash-theme-qa/scripts/visual_qa_runner.py --self-test
python .agents/skills/opendash-theme-authoring/scripts/sync_contract_check.py
python cms/packages/opendash-theme-kit/pack-plugin.py --self-test
python cms/packages/opendash-theme-kit/pack-plugin.py --verify
```

#### 3. Kiểm thử Thực tế Showcase Themes từ `../opendash-themes` (Zero `post_seed_sync.py`)
Chạy trực tiếp với binary vừa build (`cms/target/debug/opendash.exe`) trên các thư mục tạm cô lập (`$env:TEMP\od-showcase-qa-*`) và cổng động (tuyệt đối không chạm demo site ở `main`, **không chạy `post_seed_sync.py`** và **không gọi Admin API bù** sau seed):

1. **Kịch bản A — `kien-architects` (CPT `project`, Taxonomy `/project-type/...`, Single `post` + `excerpt`, Search `/?s=...`, ảnh `loading="lazy"` ở `/projects`):**
   - Copy nguyên vẹn `../opendash-themes/themes/kien-architects` vào `<temp_site_a>/themes/kien-architects`.
   - Tạo bản staging `blueprint.staged.json` từ `../opendash-themes/blueprints/kien-architects/blueprint.json`, giữ nguyên toàn bộ entries/terms/menus/media và bổ sung thêm menu thứ 2 (`"key": "footer_nav"`, `"slot": "footer_navigation"`, có relative `/practice` và `entry_slug: "journal"`) cùng một bài `post` `"breathing-lime-and-weathered-timber"` có `"excerpt"` dài `> 220` ký tự (ví dụ 250 ký tự).
   - Chạy duy nhất 2 lệnh CLI + bật server:
     ```powershell
     opendash.exe init "<temp_site_a>" --port <port_a> --lang en --title "Kien Architects"
     opendash.exe --site "<temp_site_a>" blueprint apply "<staged_blueprint_a.json>" --assets-dir "../opendash-themes/blueprints/kien-architects"
     opendash.exe serve --site "<temp_site_a>"
     ```
   - Khẳng định ngay ở lần chạy đầu tiên (0 gọi bù Admin API):
     - `GET /`, `GET /practice`, `GET /projects`, `GET /projects/lotus-pond-pavilion`, `GET /project-type/residential`, `GET /breathing-lime-and-weathered-timber`, `GET /?s=basalt` đều trả **HTTP `200`**; `/?s=basalt` chứa kết quả matching trong HTML.
     - `core/site-brand` hiển thị `"Kien Architects"` (không có fallback `"OpenDash"`).
     - `GET /breathing-lime-and-weathered-timber` hiển thị trọn vẹn chuỗi `excerpt` `> 220` ký tự trong `{{ entry.excerpt }}` của `single.html` mà không bị cắt ở `200` ký tự kèm `"..."` (đồng thời kiểm chứng `entry.fields.excerpt` qua API entry hoặc Rust unit/integration test `blueprint_offline_seeding_v2`).
     - HTML toàn site mang `lang="en"`, **0** chuỗi tiếng Việt mặc định (`-- Chọn --`, `Ngày`, `Giờ`, `Phút`, `Giây`, `bài viết`, `phút đọc`).
     - Chạy `visual_qa_runner.py --base-url http://127.0.0.1:<port_a> --routes /,/practice,/projects,/breathing-lime-and-weathered-timber,/?s=basalt --out-dir "<temp_shots_a>"` qua đủ 4 viewports (`1440x900`, `1024x768`, `390x844`, `320x568`) → `ok: true` (kích hoạt và verify cả ảnh `loading="lazy"` trong `project-grid.html` trên `/projects`).

2. **Kịch bản B — `aura-dental` (Kiểm chứng `>= 2` menu slots render thật `primary` + `footer` với URL `/...`, và `core/contact-form` `<select>` không rò tiếng Việt):**
   - Copy `../opendash-themes/themes/aura-dental` vào `<temp_site_b>/themes/aura-dental` (`aura-dental` khai báo sẵn `"menus": ["primary", "footer"]` và render đủ 2 slot trong `header.html` + `footer.html`).
   - Tạo bản staging từ `../opendash-themes/blueprints/aura-dental/blueprint.json` thêm menu thứ 2 (`"key": "footer_nav"`, `"slot": "footer"`, chứa `/locations#appointment-form`, `/faq`, `/?s=dental`).
   - Chạy `opendash.exe init "<temp_site_b>" --port <port_b> --lang en --title "Aura Dental"` + `opendash.exe --site "<temp_site_b>" blueprint apply ...` + `opendash.exe serve --site "<temp_site_b>"`.
   - Xác nhận cả header (`slot_key: "primary"`) và footer (`slot_key: "footer"`) đều render đầy đủ menu dùng link `/...` **không** có `target="_blank"`, trang `/treatments` đánh dấu active cho `/treatments`, trang `/locations` chứa `<form>` sạch tiếng Anh (**0** `"-- Chọn --"`), và `visual_qa_runner.py` trên `/,/treatments,/locations,/faq` PASS `4/4` viewports.

3. **Dọn dẹp:** Dừng cả 2 process `opendash.exe` và xóa sạch `<temp_site_a>`, `<temp_site_b>`, `<temp_shots_a>`, `<temp_shots_b>` sau khi xác nhận kết quả.

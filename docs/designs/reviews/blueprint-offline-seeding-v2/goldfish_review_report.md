# Goldfish Review Report — `blueprint-offline-seeding-v2`

- **Design Spec:** [Zero-Workaround Offline Seeding, `SiteBlueprintV1` v1.1 & Theme QA Lazy-Image Hardening](../../blueprint-offline-seeding-v2.md)
- **Sitemap Entry:** [docs/designs/SITEMAP.md](../../SITEMAP.md)
- **Baseline SHA:** `fc51a498`
- **Target Branch / Worktree:** `feat/blueprint-offline-seeding-v2` (`../worktrees/nova-blueprint-offline-seeding-v2`)
- **Review Status:** Round 1 & Round 2 Completed (`0 Blocker / 0 Major` remaining after post-Round-2 cleanup edits)

---

## Round 1 Summary

| Reviewer Persona | Model | Blocker | Major | Minor | Status After Round 1 Spec Update |
| :--- | :--- | :---: | :---: | :---: | :--- |
| `egm-structural` | `inherit` | 0 | 0 | 1 | Passed cleanly (`0 Blocker / 0 Major`, 1 cosmetic Nit noted) |
| `egm-design` | `inherit` | 2 | 3 | 4 | All 2 Blockers, 3 Majors, and 4 Minors addressed in spec; queued for Round 2 |
| `egm-implementation-readiness` | `inherit` | 1 | 4 | 5 | Blocker, all 4 Majors, and all 5 Minors addressed in spec; queued for Round 2 |
| `egm-codebase-details` | `inherit` | 2 | 4 | 3 | Both Blockers, all 4 Majors, and all 3 Minors addressed in spec; queued for Round 2 |

> Ghi chú hợp nhất: Một số phát hiện giữa `egm-design`, `egm-implementation-readiness` và `egm-codebase-details` cùng chỉ ra các điểm gốc giống nhau (`seo_profiles` thiếu `ON UPDATE CASCADE`, preflight `effective_default_locale` + `dry_run` + `trashed_at IS NULL`, `AppState.ui_locale` / `refresh_active_theme_runtime`, reserved-locale parity ở `opendash-core`). Tất cả đã được hợp nhất và giải quyết trực tiếp trong [spec](../../blueprint-offline-seeding-v2.md).

---

## Round 1 Findings & Resolutions

### 1. Structural & EGM Compliance (`egm-structural` — `0 Blocker / 0 Major / 1 Minor`)
- **PASS cấu trúc EGM:** Toàn bộ các mục `Overview` (kèm lộ trình 3 Đợt), `The Problem`, `Goals & Non-Goals`, `Critical User Journeys` (`CUJ-1..5`), `Technical Plan`, `Alternatives Considered`, `Non-Functional Requirements`, `Detailed Implementation Plan` (`Slice S01..S05` với đủ 4 trường `Dependencies` / `File Ownership` / `Acceptance Criteria` / `Rollback`), `Verification Plan` đều hợp lệ; `0` placeholder `TODO`/`TBD`/`OQ-`; `check-plans.py` và `check-standards.py` đạt.
- **Minor #1 (Nit):** [blueprint-offline-seeding-v2.md#L151](../../blueprint-offline-seeding-v2.md#L151) trỏ link `0081` tạm về [cms/migrations/README.md](../../../../cms/migrations/README.md) vì file SQL chưa tồn tại ở bước Draft. **Xử lý:** Chuyển tên file `0081_blueprint_menus_and_post_excerpt.sql` thành text/code thuần, giữ link rõ ràng tới `cms/migrations/README.md` để không gây hiểu nhầm và không tạo broken link.

### 2. Design Critic (`egm-design` — `2 Blocker / 3 Major / 4 Minor`)
- **Blocker #1 (`seo_profiles.locale` thiếu `ON UPDATE CASCADE` khi đổi single-locale):**
  - *Vấn đề:* [0071_seo_editor_mcp_foundation.sql](../../../../cms/migrations/0071_seo_editor_mcp_foundation.sql#L4-L13) khai báo `REFERENCES site_locales(code)` thiếu `ON UPDATE CASCADE`, làm `UPDATE site_locales` trong `apply_single_locale_content_language_in_conn` lỗi `FOREIGN KEY constraint failed` khi có dòng `seo_profiles`.
  - *Xử lý:* Theo đúng khuyến nghị hợp nhất từ `egm-codebase-details` và `egm-design` (Alternatives Considered #3), chọn giải pháp chuẩn DDL ngay trong migration `0081`: rebuild `seo_profiles` với `ON UPDATE CASCADE ON DELETE RESTRICT` và tái tạo nguyên văn 3 triggers `sitemap_seo_profiles_{insert,update,delete}` từ [0072_large_site_sitemap_index.sql](../../../../cms/migrations/0072_large_site_sitemap_index.sql#L176-L183) (`-4 + 4 = +0` net objects), kèm test single-locale rename khi có `seo_profiles` ([Technical Plan §2.2](../../blueprint-offline-seeding-v2.md#L163-L167), [Alternatives #3](../../blueprint-offline-seeding-v2.md#L280-L281)).
- **Blocker #2 (`preflight.rs` / `dry_run` chạy trên `default_locale` cũ, bỏ sót kiểm tra trước `activate_folder_theme`):**
  - *Vấn đề:* [storage/blueprint/preflight.rs](../../../../cms/crates/opendash-engine/src/storage/blueprint/preflight.rs#L59-L92,#L181-L197) đọc `default_locale` trước khi đổi `content_language`, bỏ sót `site.timezone`, explicit `locale` FK, `menus[].items[].{entry_slug,term_slug}`, và chưa khóa hoàn trả nếu `tx` lỗi sau `activate_folder_theme`.
  - *Xử lý:* Bổ sung bước **Pre-activation Preflight** hoàn chỉnh trước `if dry_run` và trước `activate_folder_theme` với `(current_default_locale, effective_default_locale)`, `post_switch_locales`, kiểm `site.timezone`, `AND trashed_at IS NULL`, `CreateOnly` conflicts và cơ chế khôi phục `prev_theme_selection` khi `tx` lỗi ([Technical Plan §1 & §4.3](../../blueprint-offline-seeding-v2.md#L126-L144,#L226-L243)).
- **Major #1 (HTTP/MCP bỏ sót `AppState.ui_locale` & `/api/admin/blueprint/apply` bỏ sót runtime refresh):**
  - *Xử lý:* Chuyển [routes/operations/blueprint.rs](../../../../cms/crates/opendash-server/src/routes/operations/blueprint.rs) sang `State(state): State<AppState>` (truyền `uploads_root`) và dùng chung helper `finalize_blueprint_http_apply(&state, &blueprint)` trên cả [api_v1/blueprint.rs](../../../../cms/crates/opendash-server/src/routes/api_v1/blueprint.rs), `operations/blueprint.rs`, và [mcp_http/tools_design.rs](../../../../cms/crates/opendash-server/src/routes/mcp_http/tools_design.rs) để bump `SiteCacheEpoch`, chạy `refresh_active_theme_runtime(&state, true)`, và cập nhật `*state.ui_locale.write()` ([Technical Plan §4.4](../../blueprint-offline-seeding-v2.md#L245-L247)).
- **Major #2 (`opendash-core` thiếu parity các mã cấm `"posts"`, `"category"`, `"tag"`, kiểm control char trước `.trim()`, và 1 `BEGIN IMMEDIATE` bootstrap tx):**
  - *Xử lý:* Trích `is_reserved_namespace_key`, `valid_content_language_code`, `valid_menu_key`, `valid_blueprint_menu_url` vào [opendash-core/src/id.rs](../../../../cms/crates/opendash-core/src/id.rs) để `SiteBlueprintV1`, `PortableRuntimeConfigV1`, CLI `--lang`, và `normalize_locale_code` dùng một nguồn sự thật; kiểm control char trước `.trim()`; gói `initialize_new_layout_with_bootstrap` trong 1 `BEGIN IMMEDIATE` tx cập nhật cả `site_public_settings.content_language` ([Technical Plan §3.1, §4.2, §4.5](../../blueprint-offline-seeding-v2.md#L183-L203,#L216-L224,#L249-L253)).
- **Major #3 (Menu URL whitespace mismatch với `valid_safe_url`, `trashed_at IS NULL`, `terms/entries.locale`, `menu.slot`, depth 1-based `1..=8`):**
  - *Xử lý:* Dùng `valid_blueprint_menu_url` chặn `char::is_control() || char::is_whitespace()` ở cả `opendash-core` lẫn [validate_external_url](../../../../cms/crates/opendash-engine/src/storage/menu/resolve_and_write.rs#L57-L83); thêm `AND trashed_at IS NULL` ở preflight/entries/reading; kiểm đầy đủ `terms[].locale`, `entries[].locale`, `menus[].{key,title,slot}` (cấm trùng `slot`), và depth `1..=8` ([Technical Plan §3.2 & §4.1](../../blueprint-offline-seeding-v2.md#L190-L200,#L212-L214)).
- **Minors #1–#4:**
  - *#1 (`0081` SQL flattener + `budget_tests.rs`):* Thêm `WHERE se.type = 'text'` + `LIMIT -1` trong subquery `ORDER BY CASE ...`, bổ sung `81` vào [budget_tests.rs](../../../../cms/crates/opendash-engine/src/storage/restore/budget_tests.rs#L177) ([§2.3](../../blueprint-offline-seeding-v2.md#L169-L177)).
  - *#2 (`schemas.rs` `media_id`):* Sửa type `"media_id"` từ `"integer"` sang `"string"` tại [schemas.rs](../../../../cms/crates/opendash-core/src/schemas.rs#L297) ([§3.4](../../blueprint-offline-seeding-v2.md#L205-L206)).
  - *#3 (`visual_qa_runner.py` smooth-scroll):* Ép `behavior: 'instant'` cho mọi bước cuộn và lệnh reset `(0, 0)` trong [visual_qa_runner.py](../../../../.agents/skills/opendash-theme-qa/scripts/visual_qa_runner.py), tách test mới sang `blueprint_offline_seeding_v2.rs` ([§5.1, NFR](../../blueprint-offline-seeding-v2.md#L262-L267,#L289)).
  - *#4 (`/?s=implant` active matching):* Giữ query string khi matching `is_active` cho `MenuTargetKind::External` có query khác rỗng trong [items_and_slots.rs](../../../../cms/crates/opendash-engine/src/storage/menu/items_and_slots.rs#L54-L63) để `/?s=implant` không đánh active ở `/` ([§4.1](../../blueprint-offline-seeding-v2.md#L214)).

### 3. Implementation Readiness (`egm-implementation-readiness` — `1 Blocker / 4 Major / 5 Minor`)
- **Blocker #1 (Verification Plan showcase `kien-architects` sai route, sai slot footer, và kiểm nhầm `entry.fields.excerpt` trong HTML):**
  - *Xử lý:* Sửa Kịch bản A cho `kien-architects` dùng đúng route `/project-type/residential` và `/breathing-lime-and-weathered-timber` (với menu thứ 2 trỏ slot `footer_navigation`), kiểm `{{ entry.excerpt }}` trên HTML và `entry.fields.excerpt` qua API/integration test; đồng thời bổ sung **Kịch bản B** trên theme `aura-dental` (khai báo và render thật cả 2 slot `primary` + `footer` + `<form>` có `<select>`) ([Verification Plan §3](../../blueprint-offline-seeding-v2.md#L432-L457)).
- **Major #1 (`dry_run` / `preflight.rs` với post-switch `effective_default_locale`, `timezone`, explicit `locale` FK, `CreateOnly`):**
  - *Xử lý:* Đặc tả tường minh cả 5 kiểm chứng preflight trước `dry_run` và trước `activate_folder_theme` ([§4.3](../../blueprint-offline-seeding-v2.md#L226-L232)).
- **Major #2 (`seo_profiles` cascade & quyền cập nhật `site_public_settings.content_language` trong `apply_single_locale_content_language_in_conn`):**
  - *Xử lý:* Đưa rebuild `seo_profiles` vào `0081` và giao trách nhiệm cập nhật `site_public_settings.content_language` (kèm xử lý subtag BCP-47 như `en -> en-US` không ghi đè label tùy chỉnh) vào `apply_single_locale_content_language_in_conn` ([§2.2, §4.2](../../blueprint-offline-seeding-v2.md#L163-L167,#L216-L224)).
- **Major #3 (Error mappings đầy đủ cho `SingleLocaleSwitchOutcome`, `sync_claims_in_tx`, `runtime_theme_selection` `NULL`, quy tắc `draft` vs `published` ở `menus`, `ON CONFLICT(menu_key)`):**
  - *Xử lý:* Quy định đủ các ánh xạ `BlueprintApplyError` (`Validation` vs `Conflict` vs `Internal`), dùng `Option<Option<String>>` đọc `runtime_theme_selection.theme_id`, chốt rõ `menus` chấp nhận cả `draft` không nằm trong Thùng rác (`AND trashed_at IS NULL`), `ON CONFLICT(menu_key)` giữ `COALESCE(site_menus.origin_provenance, excluded.origin_provenance)` và bump version mọi slot đang gắn `menu_id` ([§4.3](../../blueprint-offline-seeding-v2.md#L235-L242)).
- **Major #4 (`PortableRuntimeConfigV1` & CLI `--lang`/`--title`, `--lang=`/`--title=`, `--force`, `--dry-run` cô lập):**
  - *Xử lý:* Đồng bộ `valid_content_language_code`, bổ sung hỗ trợ `--lang=` / `--title=` & cập nhật help strings ở `cli_setup` + `cli_dev`, cho phép `--force` cập nhật `config/site.json` không đụng DB, và chạy `execute_blueprint_cli --dry-run` trên site `fresh_site` bằng temp DB tự xóa để 0 ghi đĩa ([§3.3, §4.5, Slice S04](../../blueprint-offline-seeding-v2.md#L201-L203,#L249-L253,#L380-L395)).
- **Minors #1–#5:**
  - *#1:* Khẳng định `BlueprintApplyCounts.menus == blueprint.menus.len()` ([§4.3](../../blueprint-offline-seeding-v2.md#L239)).
  - *#2:* Làm rõ depth `1..=8` 1-based, `host_str().is_some()`, đồng bộ `schemas.rs` & `blueprint-and-seed.md` ([§3.2, §3.4, §5.2](../../blueprint-offline-seeding-v2.md#L199,#L205-L206,#L268-L270)).
  - *#3:* Guard `json_type(..., '$.settings.supports') = 'array'` và thêm `81` vào `budget_tests.rs#L177` ([§2.3](../../blueprint-offline-seeding-v2.md#L171,#L177)).
  - *#4:* Khẳng định cập nhật `*state.ui_locale.write()` trên server đang chạy ([§4.4](../../blueprint-offline-seeding-v2.md#L247)).
  - *#5:* Đổi lệnh mẫu từ `--runner nextest` sang `--runner auto` và ghi chú prerequisite `cms/admin/node_modules` ([Verification Plan §2](../../blueprint-offline-seeding-v2.md#L420-L430)).

### 4. Codebase Details (`egm-codebase-details` — `2 Blocker / 4 Major / 3 Minor`)
- **Blocker #1 (`seo_profiles` thiếu `ON UPDATE CASCADE` & `theme_option_media_refs.locale` bị bỏ sót khi đổi locale):**
  - *Xử lý:* Rebuild `seo_profiles` trong `0081` (`+0` net objects) **và** bổ sung `UPDATE theme_option_media_refs SET locale = ? WHERE locale = ? AND locale != ''` vào `apply_single_locale_content_language_in_conn` ([§2.2, §4.2](../../blueprint-offline-seeding-v2.md#L163-L167,#L224)).
- **Blocker #2 (`core_descriptor_label` sẽ rò `"Bài viết"` sang Admin tiếng Anh nếu giữ nguyên cơ chế khớp struct tuyệt đối hậu `0081`):**
  - *Xử lý:* Mở rộng [core_descriptor_label](../../../../cms/crates/opendash-engine/src/l10n/metadata_references.rs#L31-L78) cho `builtin_definition(key)` khớp được cả `default.label` (`"Posts"`/`"Pages"`) lẫn nhãn DB Core seed gốc (`"Bài viết"`/`"Trang"`), giữ nguyên [core-descriptors-baseline.json](../../../../cms/crates/opendash-engine/src/l10n/references/core-descriptors-baseline.json) cho fallback lịch sử, và thêm regression test trong `completeness_tests.rs` ([§2.3, Slice S01](../../blueprint-offline-seeding-v2.md#L176,#L336)).
- **Major #1 (`AppState.ui_locale` & `refresh_active_theme_runtime` trên HTTP/MCP):** Đã hợp nhất xử lý ở [§4.4](../../blueprint-offline-seeding-v2.md#L245-L247).
- **Major #2 (`preflight.rs` post-rename locale, `trashed_at IS NULL`, `site.timezone`):** Đã hợp nhất xử lý ở [§4.3](../../blueprint-offline-seeding-v2.md#L226-L232).
- **Major #3 (`"posts" | "category" | "tag"` trong `opendash-core::id` + `ON CONFLICT(menu_key)` provenance/slot version):** Đã hợp nhất xử lý ở [§3.1, §4.3](../../blueprint-offline-seeding-v2.md#L184-L185,#L239).
- **Major #4 (`cli.rs::execute_blueprint_cli` không gọi `try_bootstrap_fresh_calendar_site` mà gọi `init_db` / tạo DB cả khi `--dry-run`):**
  - *Xử lý:* Sửa đúng thực tế code — [cli_main.rs](../../../../cms/crates/opendash-server/src/cli_main.rs#L196-L225) bỏ qua `try_bootstrap_fresh_calendar_site` khi `has_bootstrap_overrides()`; còn [cli.rs](../../../../cms/crates/opendash-server/src/cli.rs#L244-L285) đọc `load_portable_config`, dùng `init_db_with_options(..., !portable.has_bootstrap_overrides(), None)` khi apply thật, và chạy temp DB tự xóa khi `fresh_site && dry_run` ([§4.5](../../blueprint-offline-seeding-v2.md#L252-L253)).
- **Minors #1–#3:**
  - *#1 (`create_menu_in_tx` & kebab-case `-` trong `menu.key`):* Chuẩn hóa `valid_menu_key` hỗ trợ `-` trong `opendash-core::id`, sửa `create_menu_in_tx` trong [max_menu_items.rs](../../../../cms/crates/opendash-engine/src/storage/menu/types/max_menu_items.rs#L80-L92) chỉ tách trùng `(origin_provenance, menu_key)` cho `blueprint` mà vẫn giữ test legacy `'theme-a:sample:primary'` ([§2.1, §3.1](../../blueprint-offline-seeding-v2.md#L161,#L186)).
  - *#2 (`schemas.rs` `media_id` & giới hạn 600 LOC):* Đã sửa `media_id` thành `"string"` và giới hạn phần thêm `< 80` LOC trên `schemas.rs` (`437 -> < 520` LOC) ([§3.4](../../blueprint-offline-seeding-v2.md#L205-L206)).
  - *#3 (`cms/migrations/README.md` `0076..0080`, `budget_tests.rs#L177`, trích dẫn dòng chính xác):* Ghi rõ cập nhật `0076`–`0081` vào `S01` và chỉnh chính xác các trích dẫn dòng [§2.3, §4.2](../../blueprint-offline-seeding-v2.md#L177).

---

## Round 2 Verification

Kiểm tra chéo Vòng 2 thực hiện trên bản cập nhật của [blueprint-offline-seeding-v2.md](../../blueprint-offline-seeding-v2.md) đối với 3 persona có Blocker/Major từ Vòng 1 (`egm-design`, `egm-implementation-readiness`, `egm-codebase-details`):

| Reviewer Persona | Round 2 Verdict (Before Final Cleanup) | Status After Post-Round-2 Cleanup |
| :--- | :--- | :--- |
| `egm-design` | `0 Blocker / 0 Major / 2 Minor (Nits)` | Xác nhận đóng toàn bộ Round 1 Blockers/Majors; 2 Nits (`revision_id == None` rollback và `#L176-L184`) đã chỉnh trực tiếp vào spec |
| `egm-implementation-readiness` | `0 Blocker / 1 Major / 2 Minor` | Đã đóng Blocker & 4 Majors Vòng 1; 1 Major (`L234` CAS `post_activation.version` & `None` rollback) + 2 Minors (`storage/mod.rs` S04 visibility, cụm câu `L231`) đã sửa trực tiếp |
| `egm-codebase-details` | `0 Blocker / 1 Major / 3 Minor` | Đã đóng 2 Blockers & 4 Majors Vòng 1; 1 Major (`init_db_with_options` `pub(crate)` -> `pub fn init_db_with_template_option` + S04 `storage/mod.rs`) + 3 Minors (`resolve_and_build_menu_view.rs` giữ nguyên `normalize_menu_path`, rollback CAS/same-theme, `13` bảng FK & `0072#L176-L184`) đã sửa trực tiếp |

### Post-Round-2 Final Resolutions Applied in Spec
1. **`init_db_with_template_option` cross-crate visibility (`opendash-engine/src/storage/mod.rs` -> `opendash-server::cli`):** Thêm `pub async fn init_db_with_template_option(db_path: &Path, use_template: bool)` bọc `init_db_with_options` (`pub(crate)`) và đưa [storage/mod.rs](../../../../cms/crates/opendash-engine/src/storage/mod.rs) vào Target Files + Slice S04 `File Ownership`.
2. **An toàn Theme Rollback Compensation (`Technical Plan §4.3`, `Slice S03`):** Đọc `post_activation.version` thực tế từ `runtime_theme_selection WHERE id = 1` trước khi gọi `activate_revision` (tránh `Stale` CAS), reset `theme_active_selection` về `NULL` khi `prev_theme_selection.revision_id == None`, và xử lý an toàn `NotFound` nếu re-activate cùng `theme_id` làm tăng `install_generation`.
3. **Giữ nguyên `normalize_menu_path` (`items_and_slots.rs`) & làm rõ quy ước `trashed_at IS NULL`:** Đặt guard bỏ qua `is_active` ở `/` cho item `External` mang query (`/?s=implant`) ngay tại điểm gọi trong [resolve_and_build_menu_view.rs](../../../../cms/crates/opendash-engine/src/storage/menu/types/resolve_and_build_menu_view.rs#L176-L182) để giữ nguyên [tests.rs#L284](../../../../cms/crates/opendash-engine/src/storage/menu/tests/tests.rs#L282-L285); bỏ cụm câu nháp `status != 'draft'?` và chuẩn hóa số đếm `13` bảng FK (`0047`/`0061`) + dải dòng `0072#L176-L184`.

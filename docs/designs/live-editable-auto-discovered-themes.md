# Live-Editable Folder Themes, Root Template Auto-Discovery, Complete Trusted Theme Engine & Admin Code Editor (Spec A)

- **Status:** Approved
- **Author:** Orion / Elephant
- **Created:** 2026-12-04
- **Approved By:** Owner
- **Approval Evidence:** Owner chat approval 2026-12-04 ("duyệt")
- **Baseline:** `6126d3f9a`
- **Related ADR:** [ADR-0020](../decisions/ADR-0020-open-by-default-trusted-extensions.md)
- **Migrations:** `0` (zero SQL schema changes; zero new `sqlite_schema` objects)
- **New Dependencies:** `0` (zero new Rust crates or npm packages)
- **Feature Branch:** `feat/live-editable-themes`
- **Goldfish Review:** Round 1 & Round 2 Resolved (`egm-design`, `egm-codebase-details`, `egm-implementation-readiness`, `egm-structural` against `6126d3f9a`) — tất cả Blocker/Major đã được đóng (`0` Blocker/Major còn lại ở `egm-design`, `egm-implementation-readiness`, `egm-structural`, và 2 điểm cuối của `egm-codebase-details` đã chốt đồng bộ ngay sau vòng 2). · [Review report](reviews/live-editable-auto-discovered-themes/goldfish_review_report.md)

---

## Overview

Sau khi triển khai hoàn chỉnh một theme thực tế gồm 8 trang từ Stitch / Tailwind CSS v4 (`hmrc-vintage`) trên OpenDash CMS, thực tế vận hành chỉ ra ba rào cản cốt lõi khiến việc phát triển và tinh chỉnh theme chậm và dễ gãy hơn đáng kể so với WordPress / Ghost / Astro dù [ADR-0020](../decisions/ADR-0020-open-by-default-trusted-extensions.md) đã chốt mô hình **Open-by-Default Trusted Extensions**:

1. **Khóa kiểm tra SHA-256 trên đĩa ở runtime & phụ thuộc DB snapshot cứng:** Mọi chỉnh sửa trực tiếp trong thư mục `themes/<slug>/` (trên VPS, OpenDash Panel File Manager hay `--dev-theme` qua readable asset URL) khiến hash hoặc `manifest_json`/`version` lệch SQLite, làm CSS/JS trả `404`/`410`, custom block không cập nhật và trang công khai rơi về theme fallback.
2. **Bắt buộc đăng ký thủ công trong `theme.json` và từ chối file phụ:** Chủ theme phải liệt kê từng file `templates`, `parts`, `page_layouts`, `patterns`, `assets` trong `theme.json`; thiếu khai báo hoặc có file phụ trợ phát triển (`.DS_Store`, `package.json`, `build_tailwind.mjs`, dotfiles) sẽ bị từ chối toàn bộ gói theme; ngoài ra loader MiniJinja cho `partials/`/`layouts/`/`macros/` chưa được nối đầy đủ vào pipeline render & check.
3. **Các luật C-SEC Zero-Trust cũ vẫn chặn mẫu HTML/CSS/MiniJinja hợp lệ & thiếu vị trí lỗi `file:line:col`:** `behavior:` chặn nhầm `scroll-behavior: smooth;`, `allow_search_form` cùng bộ lọc block/preview vẫn dùng `restricted_environment()` và cấm `<input type="email|date">`, `| length` trên repeater, `<style>`/`style="..."` nội suy, và CLI `opendash check theme` / `--check-theme` trả lỗi thiếu `file:line:col`.

Đặc tả **Spec A** tháo gỡ triệt để cả ba nút thắt trên theo bốn trụ cột, đồng thời bổ sung **Admin Theme Code Editor** tích hợp ngay trong trang quản trị để chỉnh sửa, tạo, xóa, kiểm tra cú pháp và tải lại file theme an toàn:

1. **Live-Editable Folder Themes:** Bỏ kiểm tra SHA-256 ở runtime cho theme thư mục, sửa lỗi `--dev-theme` trên `/themes/{slug}/assets/*`, phục vụ asset với `ETag` động theo nội dung thực trên đĩa, cache live theo thư mục (`live_cache` với metadata inode/ctime/mtime/size), live-overlay custom blocks & `functions.js`, đồng bộ các caller đọc manifest trực tiếp với bản live-resolved trên đĩa, và điều chỉnh Backup/Restore/Migration (`storage_migration/planning.rs`, `snapshot_exec.rs`, `storage/restore.rs`) để theme sửa trực tiếp sao lưu/khôi phục sạch sẽ mà vẫn giữ nguyên kiểm tra SHA-256 nghiêm ngặt cho Plugin Wasm/JS.
2. **Convention-over-Configuration Root Auto-Discovery:** `theme.json` chỉ cần metadata tối thiểu (`manifest_version`, `theme_id`, `name`, `version`); tách `validate_structural()` và `validate_resolved()` để tự động phát hiện root `.html` (`index.html`, `single-<type>.html`, `single-<type>--<slug>.html`, `page-<slug>.html`, `archive-<type>.html`, `taxonomy-<tax>.html`...), `template-part/*.html`, `page-layouts/*.html`, `patterns/*.json` (qua wrapper `ThemePatternFile`), `partials/**`/`layouts/**`/`macros/**` (nạp thật vào `ActiveTheme` + loader MiniJinja), `blocks/<slug>/`, `assets/**`, `icons/*.svg`, `languages/*`, đồng thời bỏ qua êm ái file phụ trợ phát triển (sau kiểm tra symlink).
3. **Hoàn thiện ADR-0020 Trusted Theme Engine & `file:line:col` Diagnostics:** Đồng bộ theme templates (`trusted_environment_with_config` + `install_trusted_loader` trên cả `preview.rs`) và declarative blocks (`trusted_block_environment_core` giữ `AutoEscape::Html`, không mở `| safe` và giữ phòng vệ XSS trước prop do `Editor` nhập), tách helper `template_sec/css_trust.rs` sửa token boundary `behavior:` cho `scroll-behavior:` (giữ `css.rs <= 600` LOC và `theme_html_walker.rs <= 495` LOC), và trả `diagnostics[]` có `file:line:col` + snippet từ `opendash check theme` / `--check-theme`.
4. **In-Admin Theme Code Editor & Reload API:** Bộ API CRUD file theme an toàn (Admin + CSRF + `AdmittedMutation` + Safe Mode `423 Locked` + `If-Match`/`If-None-Match` CAS + pre-save validation ngoài writer lock `422` kèm `PrelocalizedErrorResponse` + audit `activity_logs` `category: "studio"`) và giao diện Code Editor tại `#/appearance/themes/editor` với `0` dependency npm/Rust mới.

*(Các cải tiến Page Builder & Content Seed như `od_image` `picture_class`, `core/section` `bleed`, `core/row` responsive `span`, `FormSchema`, `core/list` dynamic query, `blueprint` media/builder seed được tách độc lập sang **Spec B**.)*

---

## The Problem

Qua đối chiếu trực tiếp ghi chú vận hành thực tế (`THEME_DEV_NOTES.md`) với mã nguồn tại `6126d3f9a`, các điểm nghẽn đang nằm ở đúng các vị trí sau:

| Vấn đề thực tế | Vị trí mã nguồn hiện tại | Nguyên nhân kỹ thuật |
| :--- | :--- | :--- |
| Sửa file trong `themes/<slug>/` làm hỏng CSS/JS (`404`/`410`), hỏng preview part và rơi về fallback | `storage/theme/write.rs#L88-L94,#L285-L304`, `storage/theme/types.rs#L446-L473`, `storage/theme/read/activate_revision.rs#L35-L43,#L485-L490`, `routes/themes/package_assets.rs#L51-L60,#L127-L196`, `routes/themes/package_lifecycle.rs#L59-L71`, `routes/themes/packages_and_overrides/override_if_match.rs#L415-L455`, `storage/package_installations/lifecycle.rs#L509-L528`, `plugin/manager/lifecycle.rs#L150-L245`, `storage/overrides/preview_theme.rs#L48` | Các đường đọc runtime của theme hiện hành (`current:` và `folder:`) ép so khớp `file_digests_json`, `content_digest`, `display_version` (`version_matches`) và byte-exact `theme.json` với bản chụp SQLite; lệch 1 byte dẫn đến `404`/`410` hoặc `Ok(None)` kích hoạt fallback; riêng `override_if_match.rs#L422-L428` còn đọc `folder-*` trực tiếp thiếu `package_fs::gate()`/`open_owned_regular_file` và cap dung lượng. |
| Các reader kiểm tra layout/manifest đọc thẳng DB `manifest_json` thay vì bản đĩa live | `storage/fields/read/load_term_ref_hydration_map_in_conn.rs#L349-L374`, `storage/entries/mutations_and_status/validate_filter_in_tx.rs#L245-L280`, `storage/overrides/template_edit_policy.rs#L17-L25`, `storage/menu/items_and_slots.rs#L141-L172`, `storage/options_pages/public_media.rs#L50-L71`, `storage/patterns.rs#L332-L424`, `storage/overrides/candidates/list_studio_targets.rs`, `routes/themes/options_and_import.rs#L116-L153` | Đọc `r.manifest_json` từ SQLite nên không thấy các `page_layouts`, `templates`, `patterns` tự quét hoặc vừa sửa trên đĩa nếu chưa bấm kích hoạt lại. |
| `--dev-theme` vẫn trả `404` trên `/themes/{slug}/assets/{*path}` | `routes/themes/package_assets.rs#L26-L90`, `dev_mode/service.rs#L469-L478` | `readable_asset` không kiểm tra `DevOverlayConfig::global()`; `read_dev_theme_asset_from_root` đòi khai báo trong `manifest.assets` và lọc CSS chặt. |
| Phải khai báo thủ công mọi file trong `theme.json`; thừa file phụ bị từ chối; loader `partials/` chưa nối thật | `opendash-core/src/theme/{enqueue.rs#L92-L146,manifest.rs#L171-L188}`, `opendash-core/src/builder/document.rs#L110-L116`, `theme/{types.rs#L44-L58,#L114-L188,#L246-L274,#L322-L326,package.rs#L139-L248,source_validation.rs#L46-L204}`, `storage/settings/theme_options/schema.rs#L190-L200`, `template_sec/policy/environment.rs#L402-L437`, `package.rs#L202`, `cli_dev.rs#L494-L538` | `ThemeManifest::validate()` chạy trước khi quét file nên chặn `screenshot`/`part_formats`/`part_editor` cho file tự quét; `validate_theme_files` đòi `declared_assets == actual_assets` và dùng giới hạn cũ 256/32 MiB; `BuilderDocument` chặn metadata trong `patterns/*.json`; `environment.rs#L414-L437` bỏ qua `partials/**`/`layouts/**`/`macros/**` và bỏ qua compile check khi gặp `{% extends %}`/`{% include %}`. |
| `blocks/<slug>/render.html` không tự cập nhật khi sửa đĩa | `storage/page/read.rs#L67-L167` | `load_declared_blocks_in_conn` chỉ đọc custom block từ SQLite `builder_block_definitions`. |
| Backup/Restore/Migration xung đột với thư mục theme có sửa tay hoặc file dev | `backup_worker/service/snapshot_exec.rs#L457-L483`, `storage/restore.rs#L407-L447`, `storage_migration/planning.rs#L94-L106` | `collect_dir_files_recursive` quét cả `.DS_Store`/dotfiles; `restore.rs` và `planning.rs` ép kiểm `file_digests_json` / `manifest_json` với DB cho theme dù user đã sửa hợp lệ sau cài đặt. |
| C-SEC cũ vẫn chặn CSS/HTML/Form/Block/Preview & `--check-theme` thiếu `file:line` | `template_sec/{css.rs#L71-L79,#L249-L257,#L551-L556}`, `template_sec/composition/{url_and_css.rs#L20,fragment_validation.rs#L261-L267}`, `template_sec/policy/{theme_html_walker.rs#L145,theme_stmt_walker.rs#L176-L201,theme_form_checks.rs#L169-L195,block_stmt_walker.rs#L492-L564,block_url_scopes.rs#L369-L409,preview.rs#L193-L249}`, `theme/package.rs#L310-L345`, `cli_dev.rs#L82-L97` | `lower.contains("behavior:")` trùng ở `css.rs` (đang chạm trần 600 LOC) và `url_and_css.rs`; `allow_search_form = true` làm `css.rs#L249` chặn `<input type="email|date">`; `preview.rs` dùng `restricted_environment_with_config`; `check_theme_path` ném về `String` mất `TemplateDiagnostic`. |
| Chưa có Code Editor sửa file theme trong Admin | `cms/admin/src/features/themes/ThemesPanel.tsx` (583/600 LOC), `cms/admin/src/shell/router.ts#L227-L268`, `cms/crates/opendash-server/src/routes/themes/mod.rs`, `cms/crates/opendash-server/src/app.rs` (877/883 LOC) | Admin chỉ có upload `.zip`, kích hoạt, xóa và cài đặt `functions.js`; `ApiClientError` (`client.ts#L195-L197`) chỉ parse `diagnostic` số ít thay vì `diagnostics[]`; `i18n.rs#L243-L280` viết lại JSON 422 nếu thiếu `PrelocalizedErrorResponse`. |

---

## Goals

1. **Chỉnh sửa file theme trực tiếp có hiệu lực tức thì:** Cho phép chỉnh sửa CSS/JS/ảnh/HTML/parts/layouts/patterns/blocks/l10n/icons trong `themes/<slug>/` (trên đĩa, OpenDash Panel, `--dev-theme`, hoặc qua Admin Code Editor) mà không bị 404/410 do lệch SHA-256 hay version và không rơi về theme fallback (ngoại trừ trường hợp cấu trúc/cú pháp bị hỏng thật sự ở bản hiện hành).
2. **Tự động nhận diện (Auto-Discovery) thẳng ở root theme:** `theme.json` rút gọn tối đa chỉ còn metadata bắt buộc; tự động phát hiện root `.html`, `template-part/*.html`, `page-layouts/*.html`, `patterns/*.json`, `partials/**`/`layouts/**`/`macros/**`, `assets/**`, `blocks/<slug>/`, `icons/*.svg`, `languages/*`; tương thích ngược 100% với khai báo tường minh trong `theme.json` và bỏ qua file phụ trợ phát triển (`node_modules`, `.git`, `.DS_Store`, `package.json`, `*.mjs` ngoài `assets/`...) sau bước kiểm tra symlink.
3. **Hoàn thiện ranh giới tin cậy ADR-0020 & chẩn đoán `file:line:col`:** Đồng bộ Theme Templates & Override Preview lên `trusted_environment_with_config` + `install_trusted_loader`; nâng cấp Declarative Blocks lên môi trường mở (`| length`, `| first`, `| default`, `for` repeater/options, `macro`, `<input type="email|date">`, `<form>`, CSS `scroll-behavior:`) **nhưng vẫn bảo toàn chặt chẽ phòng vệ XSS trước dữ liệu prop do `Editor` nhập** (không mở `| safe` cho block, giữ check URL/event động); trả `diagnostics[]` có `file:line:col` + snippet từ `opendash check theme` / `--check-theme`.
4. **Admin Theme Code Editor an toàn & mượt mà:** Bổ sung trang `#/appearance/themes/editor` (và `#/appearance/themes/editor/:themeId`) cho Admin xem cây file theme (kể cả folder theme chưa kích hoạt hoặc đang lỗi JSON `theme.json`), tạo file mới theo preset quy ước, sửa code với gutter đánh số dòng, highlight dòng lỗi từ server `422`, bảo vệ xung đột `If-Match`/`If-None-Match`, xóa file với xác nhận, nút `Reload from Disk` (và CLI `opendash theme reload`), ghi nhận audit vào `activity_logs` (`category: "studio"`), với `0` dependency npm/Rust mới và giữ mọi file trong trần LOC.
5. **Giữ nguyên các lớp bảo mật & bền vững lõi:** Bảo toàn 100% kiểm tra SHA-256 cho **Plugin** (cả `manifest_schema == 4` và `< 4`), `AutoEscape::Html` mặc định trong MiniJinja, `sanitize_richtext` cho nội dung Editor, kiểm tra input khách truy cập (Contact/Search/Public API), Auth/RBAC/CSRF/`AdmittedMutation`/Safe Mode, chống path-traversal/symlink/reparse-point, và Backup/Restore toàn vẹn.

## Non-Goals

- **Phạm vi Spec B (tách riêng, không làm trong Spec A):** `od_image()` `picture_class`, `core/section` `bleed`/`padding: none` & inline bg, `core/row` responsive stack breakpoint & `span` fallback, `FormSchema` UX (`placeholder`, `default_value`, `col_span`), mở rộng `core/list` + `core/loop-item` query động cho Page Builder, và mở rộng `SiteBlueprintV1` để import media/`theme_options`/`builder_doc`.
- **Không nhúng Node.js / Tailwind CSS compiler vào binary Rust:** Theme dùng Tailwind v4 tiếp tục biên dịch CSS ngoài ra `assets/*.css`.
- **Không thay đổi bảng SQLite (`0` migration):** Tái sử dụng hoàn toàn schema hiện tại (`installed_packages`, `theme_active_selection`, `builder_block_definitions`, `activity_logs` với CHECK constraint hiện hành, cùng các view tương thích `runtime_theme_revisions`/`runtime_theme_selection`).
- **Không cho phép Code Editor sửa file ngoài thư mục `themes/` hoặc upload file nhị phân:** Không chỉnh sửa `plugins/`, `uploads/`, `database/`, `config/`, `.staging`/`revisions`/`archives`, hay bản ZIP bất biến trong `themes/revisions/`. Ảnh/font nhị phân trong Code Editor hiển thị ở chế độ xem metadata/preview (`editable: false`); việc upload file nhị phân mới tiếp tục qua Media Library hoặc cập nhật gói `.zip`.
- **Không hạ chuẩn bảo mật Plugin hoặc nội dung người dùng:** Plugin Wasm/JS vẫn kiểm tra SHA-256 như cũ; nội dung RichText/Comment/Form vẫn đi qua `sanitize_richtext` và untrusted validators.

---

## Open Questions

Không có câu hỏi mở — Chủ dự án đã chốt ngày **2026-12-04**:
1. Bổ sung **Code Editor** ngay trong Admin CMS bên cạnh việc sửa file trực tiếp trên đĩa.
2. Tách **Spec A** (nền tảng theme live-edit, auto-discovery, trust boundary, diagnostics, Code Editor) độc lập trước **Spec B** (Page Builder & Blueprint UX).
3. Quy ước đặt file template nhận diện **thẳng tại root của theme** (`index.html`, `single-tour.html`, `page-about.html`...), không dùng thư mục con `templates/`.

---

## Critical User Journeys (CUJs)

### CUJ 1: Sửa trực tiếp file Theme trên đĩa (OpenDash Panel / VPS / `--dev-theme`) ăn ngay lập tức
- **Given:** Site đang kích hoạt theme `hmrc-vintage` nằm tại `themes/hmrc-vintage/` (chế độ folder hoặc `--dev-theme`), trong đó có `assets/tailwind-stitch.css`, `assets/hmrc.mjs`, `single-tour.html`, `template-part/header.html`, `partials/tour-card.html` và `blocks/hero-banner/render.html`.
- **When:** Developer hoặc chủ site sửa trực tiếp `assets/tailwind-stitch.css`, `single-tour.html`, `partials/tour-card.html`, `theme.json` (kể cả tăng `version` hoặc thêm `page-layouts/`), hoặc sửa `blocks/hero-banner/render.html` đang dùng trên Page `Home`, sau đó tải lại trình duyệt qua `/themes/hmrc-vintage/assets/tailwind-stitch.css`, `/theme/package/...`, hoặc `/theme/{revision_digest}/...`.
- **Then:**
  - Server phục vụ nội dung mới nhất của CSS/JS với `HTTP 200`, `ETag` mới khớp SHA-256 của file vừa đọc (hoặc `304 Not Modified` nếu khớp `If-None-Match`), không bao giờ trả `404` hay `410 GONE` vì lệch DB hash.
  - Trang công khai tự phát hiện thay đổi metadata trên đĩa (`live_cache`), re-compile template/loader/block từ đĩa và hiển thị giao diện mới ngay ở lần request kế tiếp mà không rơi về `opendash-starter` fallback và không cần nén `.zip` hay khởi động lại server.
  - Khi một asset thực sự thiếu hoặc invalid ở chế độ `--dev`, server gắn header mã lỗi chuẩn `X-OpenDash-Asset-Error: <reason_code>` (không lộ đường dẫn máy chủ; không phát ở production).

### CUJ 2: Tạo Theme tối giản không cần liệt kê boilerplate trong `theme.json`
- **Given:** Developer tạo thư mục `themes/minimal-club/` chỉ gồm `theme.json` 4 trường (`manifest_version: 1`, `theme_id: "minimal-club"`, `name: "Minimal Club"`, `version: "1.0.0"`), các file root `index.html`, `single-tour.html`, `archive-tour.html`, `page-about.html`, `404.html`, `template-part/header.html`, `page-layouts/full-width.html`, `patterns/hero.json` (kèm metadata `title`, `category`), `partials/card.html`, `assets/style.css`, `assets/screenshot.png` (gắn `"screenshot": "assets/screenshot.png"` trong `theme.json`), kèm các file dev như `.DS_Store`, `.gitignore`, `package.json`, `build_tailwind.mjs`, `node_modules/`.
- **When:** Developer chạy `opendash check theme themes/minimal-club`, xem preview và kích hoạt theme qua Admin → Themes.
- **Then:**
  - `check theme` báo `"ok": true` và liệt kê đầy đủ `templates` (`index`, `single:type:tour`, `archive:type:tour`, `single:type:page:slug:about`, `not_found`), `parts` (`header`), `page_layouts` (`full_width` với nhãn `"Full Width"`), `patterns` (`hero`), `assets` (`assets/style.css`, `assets/screenshot.png`).
  - Các file dev (`.DS_Store`, `package.json`, `build_tailwind.mjs`, `node_modules/`) bị bỏ qua êm ái khi quét và pack theme, không gây lỗi gói và luôn trả `404` nếu truy cập qua HTTP.
  - Khai báo tường minh trong `theme.json` (như `single_custom` với `label` + `allowed_types`, `part_formats`, `part_editor`) gộp sạch sẽ với phần tự quét mà không bị chặn validate chéo sớm.

### CUJ 3: Viết HTML5/CSS/MiniJinja/Block chuẩn hiện đại & nhận chẩn đoán `file:line:col` khi sai
- **Given:** Theme dùng `scroll-behavior: smooth;` và `@import "./tokens.css";` trong `assets/style.css`, `{% extends "layouts/base.html" %}` / `{% include "partials/card.html" %}`, `<input type="email">` và `<input type="date">`, `style="background-image: url('{{ entry.cover_url }}')"` và `{% if options.cards | length > 0 %}` bên trong `blocks/tour-cards/render.html`.
- **When:** Developer kiểm tra theme bằng `opendash check theme` (hoặc cố tình gõ sai cú pháp MiniJinja ở dòng 42 của `single-tour.html`).
- **Then:**
  - Toàn bộ CSS (`scroll-behavior:`), `<input type="email|date">`, `extends`/`include`/`macro`, `| length` trên repeater và custom block `render.html` hợp lệ đều vượt qua kiểm tra và render đúng HTML thoát ký tự an toàn (`AutoEscape::Html`), trong khi dữ liệu prop do `Editor` nhập vẫn bị chặn `| safe` và không thể chèn `javascript:` hay `onclick="{{ ... }}"`.
  - Khi `single-tour.html` sai cú pháp ở dòng 42, `opendash check theme` / `--check-theme` trả JSON chứa `"ok": false`, `"error"` tương thích ngược và mảng `"diagnostics": [{ "file": "single-tour.html", "line": 42, "column": ..., "code": "...", "message": "...", "snippet": "..." }]`.

### CUJ 4: Sửa, tạo mới, xóa và tải lại file Theme bằng Code Editor trong Admin
- **Given:** Admin đăng nhập vào `#/appearance/themes`, bấm **Edit Code** trên một theme (kể cả folder theme chưa kích hoạt hoặc đang có lỗi JSON trong `theme.json`) để mở `#/appearance/themes/editor/:themeId`.
- **When:** Admin chọn `single-tour.html`, sửa markup, bấm `Cmd+S` (`PUT /api/admin/themes/{theme_id}/files/single-tour.html` kèm `If-Match: "<sha256>"` và CSRF); thử gõ sai cú pháp `{% if %}` rồi Save; tạo file mới từ preset (gồm cả tạo cặp `blocks/<slug>/block.json` + `render.html` hoặc `page-promo.html`); bấm **Reload from Disk** (`POST /api/admin/themes/{theme_id}/reload`).
- **Then:**
  - Lần lưu hợp lệ ghi nguyên tử ra đĩa (validate trước khi giữ writer lock, kiểm symlink từng segment, atomic temp + fsync + rename), cập nhật ETag mới, tự làm mới cache render và ghi bản ghi vào `activity_logs` (`category: "studio"`).
  - Lần lưu sai cú pháp trả `HTTP 422` kèm `diagnostics[]` (gắn `PrelocalizedErrorResponse` để `client.ts` nhận nguyên vẹn), **không ghi đè file trên đĩa**, và Editor highlight dòng lỗi kèm thanh thông báo bấm để nhảy tới dòng lỗi.
  - Nếu file trên đĩa đã bị sửa bên ngoài trước khi bấm Save, server trả `HTTP 412 Precondition Failed` và UI hiển thị banner xung đột (giữ bản nháp đang gõ trong Editor, cho phép Reload file từ đĩa hoặc Ghi đè).
  - Trong Safe Mode (`recovery_safe_mode`), Code Editor hiển thị banner chỉ-đọc và mọi API `PUT`/`DELETE`/`POST reload` trả `HTTP 423 Locked`.

### CUJ 5: Backup & Restore (và Migration Format 1 → 2) bảo toàn Theme đã chỉnh sửa trực tiếp trên đĩa
- **Given:** Website đang vận hành có folder theme `hmrc-vintage` đã được chỉnh sửa trực tiếp trên đĩa (nên nội dung, `version`, `manifest_json` khác thời điểm cài ban đầu) và có thêm `.DS_Store`, `package.json`, `node_modules/` (kể cả symlink bên trong `node_modules/`), cùng với 1 plugin đang hoạt động.
- **When:** Admin tạo Backup Snapshot và Restore sang một site root mới (hoặc nâng cấp site Format 1 lên Format 2 qua `storage_migration`).
- **Then:**
  - Backup kiểm tra an toàn symlink trên entry gốc rồi bỏ qua không đệ quy vào `node_modules/`/`.git`/file phụ trợ, đóng gói đầy đủ toàn bộ file theme hợp lệ vào archive kèm SHA-256 trong `BackupManifestV1`.
  - Restore & `storage_migration/planning.rs` xác minh toàn vẹn archive, kiểm tra cấu trúc và an toàn symlink/manifest của theme thành công (không vướng `Restored package integrity mismatch` hay `Theme manifest/source mismatch` do `file_digests_json` cũ), đồng thời `activate_recovery` tự đồng bộ metadata `installed_packages` & `builder_block_definitions` từ đĩa; mọi Plugin vẫn giữ nguyên kiểm tra SHA-256 nghiêm ngặt.

---

## Technical Plan (Architecture)

### Trụ cột 1: Quy ước Root Auto-Discovery, Loader Files & Lọc file phụ trợ

#### 1.1. Tách `ThemeManifest::validate_structural()` vs `validate_resolved()` & `EffectiveThemeManifest`
Để giải quyết triệt để việc `ThemeManifest::validate()` hiện chạy *trước* khi quét file trên đĩa và chặn `screenshot` / `part_formats` / `part_editor` khi file tương ứng dùng auto-discovery:
- Trong `cms/crates/opendash-core/src/theme/enqueue.rs`:
  1. `ThemeManifest::validate_structural(&self) -> Result<(), &'static str>`: kiểm tra toàn bộ cấu trúc, ID, SemVer, locale, `text_domain`, `design_tokens`, `tags`, `recent_posts_limit`, cú pháp các khai báo có sẵn (`templates`, `parts`, `page_layouts`, `patterns`, `styles`, `scripts`, `options`, `functions`), và định dạng path của `screenshot` (trì hoãn kiểm `screenshot in assets`, `part_formats keys in parts`, `part_editor keys in parts`, `part_editor.preview_target in templates/page_layouts` sang `validate_resolved`).
  2. `ThemeManifest::validate_resolved(&self) -> Result<(), &'static str>`: kiểm tra toàn bộ cross-reference trên bản đã gộp auto-discovery (xác minh `screenshot` thuộc `effective.assets`, mọi key `part_formats`/`part_editor` thuộc `effective.parts`, mọi `preview_target` thuộc `effective.templates`/`effective.page_layouts`).
  3. Giữ `ThemeManifest::validate(&self)` = `validate_structural()? ; validate_resolved()` để 100% caller/test cũ không thay đổi ngữ nghĩa.
- Hàm `resolve_effective_manifest(manifest: &ThemeManifest, file_paths: &BTreeSet<String>, pattern_meta: &BTreeMap<String, ThemePatternMeta>) -> Result<ThemeManifest, &'static str>` đặt trong `opendash-core` (thuần Rust, 0 I/O) thực hiện gộp khai báo tường minh trong `theme.json` với kết quả auto-discovery từ danh sách path trên đĩa/ZIP. Bản gốc chưa gộp vẫn được giữ khi serialize `theme.json` nếu cần, còn mọi đường render, preview, validation, `theme_url_policy`, `active_layouts`, `list_studio_targets` đều sử dụng bản đã resolve (`EffectiveThemeManifest` / `ActiveTheme.manifest`).

#### 1.2. Bảng ánh xạ quy ước đặt tên thẳng ở Root Theme

Trong `opendash-core/src/theme/manifest.rs`, nâng trần độ dài stem của `valid_file_name` (`#L173`) từ `96` lên `160` để hỗ trợ đầy đủ `single-<type>--<slug>.html` (`64 + 2 + 64 = 130` ký tự).

| Mẫu file trên đĩa | Target Key (`TemplateCandidate::canonical_key()`) | Ràng buộc / Ghi chú |
| :--- | :--- | :--- |
| `index.html` | `index` | `TemplateCandidateKind::Index` |
| `single.html` | `single` | `TemplateCandidateKind::Single` |
| `single-<type>.html` | `single:type:<type>` | `<type>` phải thỏa `valid_snake_key` (`[a-z][a-z0-9_]*`, không chứa `-` và `--`) |
| `single-<type>--<slug>.html` | `single:type:<type>:slug:<slug>` | Dấu `--` tách `<type>` (`valid_snake_key`) và `<slug>` (`valid_kebab_segment_with_limit(64)`) |
| `archive.html` | `archive` | `TemplateCandidateKind::Archive` |
| `archive-<type>.html` | `archive:type:<type>` | `<type>` thỏa `valid_snake_key` |
| `page.html` | `page` | `TemplateCandidateKind::Page` |
| `page-<slug>.html` | `single:type:page:slug:<slug>` | `<slug>` thỏa `valid_kebab_segment_with_limit(64)` |
| `singular.html` | `singular` | `TemplateCandidateKind::Singular` |
| `search.html` | `search` | `TemplateCandidateKind::Search` |
| `404.html` | `not_found` | `TemplateCandidateKind::NotFound` |
| `taxonomy.html` | `taxonomy` | `TemplateCandidateKind::Taxonomy` |
| `taxonomy-<tax>.html` | `taxonomy:key:<tax>` | `<tax>` thỏa `valid_snake_key` |
| `taxonomy-<tax>--<slug>.html` | `taxonomy:key:<tax>:slug:<slug>` | `<tax>` thỏa `valid_snake_key`, `<slug>` thỏa `valid_kebab_segment_with_limit(64)` |
| `template-part/<key>.html` | `part:<key>` | `<key>` thỏa `valid_kebab_segment_with_limit(64)` |
| `page-layouts/<stem>.html` | `page_layout:<key>` | Chấp nhận cả `snake_case` (`full_width.html`) và `kebab-case` (`full-width.html`, chuẩn hóa `-` → `_` thành `full_width` thỏa `valid_snake_key`); báo lỗi trùng nếu cả 2 file cùng chuẩn hóa về 1 `key`; sinh nhãn tự động bằng tách `_` viết hoa chữ đầu (`"Full Width"`). |
| `patterns/<key>.json` | Theme Pattern `<key>` | `<key>` thỏa `valid_snake_key`; parse qua helper **`ThemePatternFile`** mới (tách tối đa 4 khóa metadata tùy chọn `title`, `category`, `description`, `preview_asset` trước khi giải mã phần `{ schema_version, blocks }` qua `BuilderDocument` — giữ nguyên `#[serde(deny_unknown_fields)]` trên `BuilderDocument` ở mọi nơi khác). Nếu không có trong JSON hoặc `theme.json`, mặc định `title = titlecase(key)`, `category = "general"`. Cập nhật cả `theme/types.rs` và `storage/patterns.rs::get_theme_pattern` (`#L416`). |
| `blocks/<slug>/{block.json,render.html}` | `<theme_id>/<slug>` | Giữ cơ chế auto-scan hiện có |
| `assets/**` | Static assets | Mọi file thỏa `valid_theme_asset_path` |
| `partials/**`, `layouts/**`, `macros/**` | MiniJinja Loader Templates | Nạp đầy đủ vào `ActiveTheme.loader_templates`, `DevThemeSnapshot` và `ThemeCompositionCache` (mục 3.2). |
| `icons/*.svg`, `languages/*.{pot,po,mo}` | Custom SVG Icons / Gettext L10n | Giữ cơ chế auto-scan hiện có |

**Quy tắc gộp, trùng lặp & tương thích ngược:**
1. Khai báo tường minh trong `theme.json` luôn thắng và giữ toàn bộ thuộc tính (`label`, `allowed_types`, `part_formats`, `part_editor`, `chrome`, `title`, `category`, `preview_asset`, `single_custom`).
2. `page-<slug>.html` và `single-page--<slug>.html` đều sinh `canonical_key = single:type:page:slug:<slug>`: nếu cả hai cùng tồn tại trên đĩa mà không có một bản tường minh duy nhất thắng trong `theme.json`, trả lỗi validation rõ ràng `duplicate_template_target`.
3. `header.html` và `footer.html` ở root vẫn bị bỏ qua/từ chối khỏi root route (parts nằm trong `template-part/`).
4. Các file `.html` ở root không khớp bất kỳ quy ước nào và không nằm trong `theme.json`: bỏ qua ở runtime và ghi vào `ThemeCheckSummary.warnings` (bảo toàn bài test cố tình có `"unlisted.html"` hoặc cập nhật test tương ứng rõ ràng — xem mục Verification Plan).

#### 1.3. Hợp nhất `effective_assets` xuyên suốt Policy, Preview & Runtime
- Trong `theme/types.rs#L114-L124`: bỏ lỗi `declared_assets != actual_assets`. Thay bằng:
  - Luôn kiểm tra mọi đường dẫn khai báo trong `manifest.assets` đều hợp lệ và tồn tại trong gói.
  - Tính `effective_assets = union(manifest.assets, valid disk assets/**)`.
  - Gán `resolved_manifest.assets = effective_assets` cho `ActiveTheme.manifest`, `ThemePackage` đã resolve, `theme_url_policy` (`storage/settings/theme_options/schema.rs#L190-L200`), `pattern.preview_asset` (`theme/types.rs#L258`), `package_lifecycle::current_theme_list` (`#L410`: tính `screenshot_url` cho folder chưa đăng ký khi có `manifest.screenshot`), `ActiveTheme::asset_url_map()` (`activate_revision.rs#L248`), và `dev_mode/service.rs#L469`.
- Nâng giới hạn nhất quán trong `theme/types.rs#L44-L58` từ `V2_MAX_FILES` (`256`) / `V2_MAX_DECODED_BYTES` (`32 MiB`) lên `V2_MAX_THEME_FILES` (`1024`) / `V2_MAX_THEME_DECODED_BYTES` (`64 MiB`) để đồng bộ với `package.rs#L17-L19`.

#### 1.4. Lọc an toàn File Phụ trợ Phát triển (`is_ignored_theme_entry`)
Xây dựng helper dùng chung `is_ignored_theme_entry(rel_path: &str, is_dir: bool) -> bool` trong `opendash-server::theme`:
1. **Kiểm tra symlink/reparse point TRƯỚC khi xét ignore:**
   - Trong `walk_theme_dir`, `collect_dir_files_recursive`, và `dev_mode`: luôn chạy `ensure_no_reparse_or_symlink(&entry_path)` ở chính entry đó trước khi check `is_ignored_theme_entry`.
   - Nếu entry là thư mục bị bỏ qua (`is_dir == true` và tên là `node_modules`, `src`, `dist`, `target`, hoặc bắt đầu bằng `.` như `.git`, `.vscode`): **dừng không đệ quy vào trong** (ngăn lỗi đệ quy vào symlink nội bộ của npm/pnpm trong `node_modules/` và không tính vào hạn mức file `1024`).
   - Nếu entry là file thường ở cấp được phép bỏ qua: mọi dotfile (`.DS_Store`, `.env`, `.gitignore`...), file cấu hình build ở root (`package.json`, `package-lock.json`, `pnpm-lock.yaml`, `yarn.lock`, `bun.lockb`, `tsconfig.json`, `tailwind.config.*`, `postcss.config.*`, `vite.config.*`, `*.mjs`, `*.ts`, `*.sh`, `*.py`, `*.map` ngoài `assets/`), và `README.md`/`CHANGELOG.md`/`LICENSE` ở root (`depth == 0`) — bỏ qua không đưa vào file map theme.
   - **Lưu ý bảo mật:** File `README.md` hoặc file không hợp lệ nằm *bên trong* `assets/` (như `assets/README.md`) **không** bị bỏ qua — vẫn bị từ chối bởi `valid_theme_asset_path` (bảo toàn bất biến chỉ file hợp chuẩn mới vào `assets/`, khớp `suite_02.rs#L48-L54`).
2. **Trong `package.rs::read_v2_zip_entries` & `cli_dev.rs::collect_pack_files`:**
   - Khi đóng gói (`opendash pack theme`) hoặc đọc `.zip` theme (`parse_theme_zip`), áp dụng lọc bỏ qua an toàn tương tự cho entry khớp `is_ignored_theme_entry` (thêm callback/tùy chọn cho `read_v2_zip_entries` để không làm ảnh hưởng plugin reader).

---

### Trụ cột 2: Live-Editable Folder Themes, Đồng bộ Manifest Readers & Backup/Restore Alignment

#### 2.1. Loại bỏ Runtime SHA-256 & Byte-Exact Gates cho Theme (Giữ nguyên cho Plugin)

```text
Request HTTP (/themes/{slug}/assets/* hoặc /theme/{digest}/* hoặc Trang công khai)
   │
   ├── 1. Kiểm DevOverlayConfig::global():
   │      khớp khi dev.dev_theme_id() == Some(slug) HOẶC folder name của dev_theme_root() == slug
   │      -> đọc thẳng từ dev_theme_root -> Cache-Control: no-store
   │
   ├── 2. Theme folder trên đĩa (themes/<slug>/):
   │      - KHÔNG kiểm file_digests_json / content_digest / version_matches với SQLite
   │      - Asset: package_fs::gate().read() -> read_unhashed_theme_asset() (open_owned_regular_file + cap + MIME)
   │        -> ETag mạnh từ SHA-256 bytes thực đọc; hỗ trợ 304; không trả 410 GONE vì lệch digest
   │      - Templates / Parts / Layouts / Loader / Blocks / L10n / Icons / EffectiveManifest:
   │        kiểm live_cache theo (slug, dir_fingerprint[ino, ctime_nanos, mtime_nanos, len])
   │        -> nếu đổi: re-parse + auto-discover + validate từ đĩa, clear caches & bump SiteCacheEpoch
   │
   └── 3. Legacy ZIP revision (themes/revisions/<64hex>/ — chỉ site Format 1 chưa migrate):
          giữ nguyên kiểm .complete và version_matches
```

Chi tiết sửa đổi trên toàn bộ các điểm đọc Theme:
1. **`package_fs/asset_read.rs` & `routes/themes/package_assets.rs` & `routes/themes/packages_and_overrides/override_if_match.rs`:**
   - Thêm `read_unhashed_theme_asset(root: &Path, slug: &str, relative_path: &str, max_bytes: usize) -> Result<Vec<u8>, AssetReadError>` dùng `open_owned_regular_file` (`O_NOFOLLOW` / `FILE_FLAG_OPEN_REPARSE_POINT`) và kiểm kích thước `max_bytes`, phân biệt rõ lỗi `NotFound`, `SymlinkBlocked`, `TooLarge`, `IoError`.
   - Trong `readable_asset` (`package_assets.rs#L26-L90`): kiểm tra `DevOverlayConfig::global()` trước (khớp cả `dev_theme_id()` lẫn basename của `dev_theme_root()`); với theme đã cài có `folder_slug` hợp lệ (`availability != "removed"`), đọc qua `read_unhashed_theme_asset` dưới `package_fs::gate().read().await`, tính `ETag: "<sha256>"` trên bytes vừa đọc, trả `304 Not Modified` khi khớp `If-None-Match`.
   - Trong `serve()` và `legacy_asset()` (`package_assets.rs#L127-L217`): cho mọi theme Format 2 (hoặc folder theme có `folder_slug`), dùng `read_unhashed_theme_asset`, **bỏ trả `410 GONE` khi `content_digest` hoặc `file_digests` thay đổi**, giữ whitelist `assets/` + MIME + `apply_svg_csp` + `apply_font_cors`, và xóa header `X_CONTENT_TYPE_OPTIONS` lặp ở dòng `#L209`.
   - Trong `override_if_match.rs#L415-L455` (`theme_asset` nhánh `folder-*`): bọc dưới `package_fs::gate().read().await` và thay `std::fs::read` trần bằng `read_unhashed_theme_asset(&themes_root.0, slug, &safe_rel, cap)` để bảo vệ symlink/cap đồng nhất.
   - Khi `DevOverlayConfig::global().is_some()` và đọc asset thất bại: ghi log cảnh báo server và gắn header enum ngắn gọn `X-OpenDash-Asset-Error: not_found | symlink_blocked | too_large | disallowed_type` (không bao giờ lộ đường dẫn đĩa máy chủ; không phát ở production).
2. **`storage/theme/write.rs` (`verify_revision_durability` `#L76-L96` & `CapturedTheme::part` `#L285-L304`):**
   - `verify_revision_durability` với folder provenance (`current:` hoặc `folder:`): chỉ xác minh `themes/<slug>/` là thư mục hợp lệ không symlink và chứa `theme.json`, bỏ vòng kiểm `file_digests`.
   - `CapturedTheme::part`: bỏ `revision.file_digests.get(file) != Some(&sha256_hex(&bytes))`, đọc bằng `open_owned_regular_file` từ `self.manifest.parts` (đã gồm parts auto-discovered).
3. **Module mới `storage/theme/live_cache.rs`, `storage/theme/types.rs` (`capture_active_theme_in_conn`) & `activate_revision.rs`:**
   - Thêm `LiveThemeCache` (giới hạn LRU/tối đa `8` theme, khóa theo `slug`, lưu `dir_fingerprint` gồm `(rel_path, len, mtime_nanos, ctime_nanos, dev+ino trên Unix)`, `EffectiveThemeManifest`, `templates`, `parts`, `page_layouts`, `loader_templates`, `l10n_catalogs`, `custom_icons`, `effective_assets`, `functions_js_fingerprint`, `compiled_digest`).
   - Khi `capture_active_theme_in_conn` và `load_active_theme_in_conn` nạp folder theme (`current:` hoặc `folder:`):
     - **Bỏ `version_matches`** giữa disk `theme.json` và DB `revision.version` (giữ `version_matches` chỉ cho immutable ZIP `revisions/<64hex>/`).
     - **Bỏ so sánh byte-exact `theme.json == revision.manifest_json`**.
     - Gọi `live_cache::get_or_reload_folder_theme(themes_root, slug, &revision.theme_id)` (thử lại 1 lần sau 20ms nếu gặp EOF/JSON parse tạm thời do editor ngoài đang ghi không nguyên tử):
       - Kiểm tra nghiêm ngặt `disk_manifest.theme_id == revision.theme_id` (nếu đổi `theme_id` trái phép trên đĩa -> fail-closed: Dev trả `ApiError::internal`, Prod rơi về `fallback_theme()`).
       - Nếu `theme.json` có lỗi cú pháp JSON tạm thời khi dev sửa ngoài IDE: ở Dev Mode (`DevOverlayConfig::global().is_some()`) trả lỗi rõ cho Dev Error Overlay (`500`); ở Production ghi cảnh báo và tái sử dụng **last-known-good `live_cache` snapshot** trong RAM (hoặc fallback `revision.manifest_json` nếu cache rỗng và file template tồn tại), tránh sập toàn trang về `fallback_theme()`.
     - Dùng `compiled_digest` tính từ nội dung/fingerprint đã quét làm `ActiveTheme.revision_digest` để tự động làm mới `ThemeCompositionCache` khi bất kỳ file `.html`/loader nào đổi.
4. **Đồng bộ mọi caller đọc `manifest_json` / `blocks` / `functions.js` trực tiếp:**
   - `storage/overrides/preview_theme.rs#L48-L100`: dùng chung `live_cache` / `resolve_effective_manifest` khi preview theme folder.
   - `storage/package_installations/lifecycle.rs#L509-L528` (`verify_current_files`) & `routes/themes/package_lifecycle.rs#L59-L71` (`view`): bỏ kiểm `file_digests_json` khi `p.kind == "theme"`; giữ nguyên 100% kiểm `file_digests_json` khi `p.kind == "plugin"`.
   - `plugin/manager/lifecycle.rs#L150-L245` (`ensure_active_theme_cache`): ở cả Format 1 lẫn Format 2 (`calendar == true`), đọc `theme.json` + `functions.js` trực tiếp từ `themes/<slug>/` (với folder theme), bỏ so sánh `file_digests["functions.js"]`, và cache trong `active_theme_cache` theo `(theme_id, manifest_fingerprint, functions_js_fingerprint)` để thay đổi `functions.js` hay `manifest.functions` có hiệu lực tức thì mà không rớt cache mỗi request.
   - `storage/page/read.rs#L67-L167` (`load_declared_blocks_in_conn`): sau khi lấy danh sách row từ SQLite và đóng/tránh giữ SQL transaction qua I/O đĩa, nếu active theme là folder theme (khi không dùng `--dev-theme`), nạp `themes/<slug>/blocks/<block_slug>/{block.json,render.html}` từ `live_cache` (dưới `package_fs::gate().read()` nếu miss cache) để overlay với `revision_digest = compute_block_definition_digest(&schema_json, &template)`, giúp sửa `render.html` trên đĩa làm mới `BlockTemplateCache` ngay tức thì.
   - Các caller đọc `r.manifest_json` trực tiếp trong SQLite (`load_term_ref_hydration_map_in_conn.rs#L349-L374`, `validate_filter_in_tx.rs#L245-L280`, `template_edit_policy.rs#L17-L25`, `storage/menu/items_and_slots.rs#L141-L172`, `storage/options_pages/public_media.rs#L50-L71`, `storage/overrides/candidates/list_studio_targets.rs`):
     - Thêm helper `storage::theme::resolve_live_manifest_in_conn(conn, themes_root: Option<&Path>)` (ưu tiên truyền `themes_root` tường minh từ caller, chỉ fallback `SitePaths::from_env()` khi thiếu và khóa cache theo canonical `themes_root` để tránh race giữa các `cargo test` song song, kiểm tra `live_cache` + đĩa + auto-discovery trước khi fallback DB `manifest_json`), đảm bảo chọn `page-layouts/*` hoặc `single_custom` mới thêm trên đĩa hoạt động đồng nhất khi lưu bài, mở Studio hay cấu hình menu/options!
   - `routes/themes/options_and_import.rs#L116-L153` (`theme_activate`) & `storage/theme/read/activate_revision.rs`: với folder theme, luôn đọc/quét mới từ đĩa (`read_folder_theme_package`), cập nhật `installed_packages` (`manifest_json`, `display_version`, `blocks_json`) khớp đĩa trước khi kích hoạt, không lỗi vì version trên đĩa vừa tăng.
   - `dev_mode/watcher.rs`: cho phép watcher theo dõi cả active `current:` folder theme ngoài `folder:` khi bật `--dev`.

#### 2.2. Backup, Restore & Storage Migration cho Live-Editable Folder Themes
- **`backup_worker/service/snapshot_exec.rs` (`collect_dir_files_recursive`, `#L457-L483`):**
  - Nhận tham số `ignore_dev_files: bool` (bật cho `BackupFileKind::ThemePackageFile`).
  - Trong vòng duyệt `read_dir`: luôn gọi `ensure_no_reparse_or_symlink(&path)?` cho từng entry *trước*, sau đó nếu `ignore_dev_files && is_ignored_theme_entry(&rel_in_theme, is_dir)` thì `continue` (không đệ quy vào `node_modules/`, `.git/`, bỏ qua `.DS_Store`, `package.json`, `*.mjs` ngoài `assets/`).
- **`storage/restore.rs` (`#L407-L447`):**
  - Với `kind == "plugin"` (cả `manifest_schema == 4` và `< 4`): **giữ nguyên 100%** kiểm tra `file_digests_json` và `PluginPackage::from_dir`.
  - Với `kind == "theme"`: bỏ qua kiểm tra `file_digests_json` trên đĩa (vì `BackupManifestV1` đã kiểm SHA-256 từng file khi giải nén từ archive và user có thể đã sửa hợp lệ sau khi cài theme). Kiểm tra thư mục tồn tại, không có symlink/reparse point, đọc qua `load_theme_files_from_dir` + `validate_theme_files` (dùng trần `V2_MAX_THEME_FILES = 1024` / `V2_MAX_THEME_DECODED_BYTES = 64 MiB`), và xác minh `pkg.manifest.theme_id == pkg_row.package_id`.
  - Trong `activate_recovery` (khi kích hoạt site vừa restore): tự đồng bộ lại metadata `installed_packages` (`manifest_json`, `display_version`, `blocks_json`, `content_digest`) và `builder_block_definitions`/`declarations` cho active/installed folder themes từ đĩa, loại bỏ hoàn toàn trạng thái lệch DB/đĩa sau restore.
- **`storage_migration/planning.rs` (`#L94-L106`):**
  - Khi nâng cấp site Format 1 lên Format 2 (`folder.is_some()`): bỏ kiểm tra `pkg.manifest_json != chosen.manifest_json` và `expected != actual` digest (giữ `pkg.manifest.theme_id == id` và `validate_theme_files`), để folder theme có sửa tay không làm chặn migration.

---

### Trụ cột 3: Hoàn thiện ADR-0020 Trusted Theme Engine & `file:line:col` Diagnostics

#### 3.1. Ma trận Ranh giới Tin cậy Chính xác (Tách rõ Theme vs Block Editor Props vs Untrusted)

Do các quy tắc trong `template_sec/css.rs` (đang ở **600/600 LOC**) và `theme_html_walker.rs` (**495 LOC cap** trong `loc-baseline.json`) đã sát trần, toàn bộ helper mới cho CSS trust & token boundary đặt trong module con mới `cms/crates/opendash-server/src/template_sec/css_trust.rs` và `trusted_block_env.rs` (không tăng thêm dòng của `css.rs` hay `theme_html_walker.rs`).

| Bối cảnh / Đầu vào | Môi trường & Kiểm tra | Điều chỉnh cụ thể |
| :--- | :--- | :--- |
| **1. Theme Templates, Parts, Layouts & `preview.rs` (`themes/<slug>/*.html`)** | `trusted_environment_with_config` + `install_trusted_loader` | - **Nối đầy đủ Loader (`partials/**`, `layouts/**`, `macros/**`):** Truyền `loader_templates` vào `ActiveTheme`, `DevThemeSnapshot`, `ThemeCompositionCache::get_or_compile` (`template_sec/policy/composition_cache.rs`), và `validate_and_compile_csec_composition_with_context` (`environment.rs#L414-L437`). Bổ sung `render_preview_csec_fragment_with_loader_and_config` trong `preview.rs` (giữ `render_preview_csec_fragment_with_theme_urls_and_config` làm wrapper tương thích ngược), truyền `active.loader_templates` từ `storage/overrides/{part_sources.rs#L190, preview_document.rs#L200, candidates/render_preview_part.rs#L77}` và chuyển `preview.rs#L194` sang `trusted_environment_with_config(fmt_cfg)` + `install_trusted_loader`. Không return sớm bỏ kiểm tra khi `uses_loader_mode == true`: compile thử qua `trusted_environment_core` + `install_trusted_loader` để bắt ngay lỗi cú pháp hoặc thiếu target `{% include %}`/`{% extends %}`.<br>- **Sửa `css.rs#L249,#L525-L533,#L555`, `theme_form_checks.rs#L197`, `theme_stmt_walker.rs#L177`, `composition_cache.rs#L359` & `preview.rs#L249`:** Trong `css.rs` (`#L249` và `#L525-L533`) chỉ chạy `validate_search_form_attr_value` và `validate_post_render_form_attrs` khi `allow_search_form && !allow_trusted_theme_markup`; chuyển `composition_cache.rs#L359` và `preview.rs#L249` truyền `allow_search_form = false` (nhất quán với `block_render.rs#L345`); chuyển `css.rs#L555` (đổi 1-1, 0 LOC tăng) sang `css_trust::validate_inline_style_attr_post_render(&val, allow_trusted_theme_markup)` để cho phép `style="..."` nội suy (kể cả `url('')` khi `cover_url` null/rỗng) ở trusted theme; chuyển `theme_html_walker.rs#L145` (gọi 1 dòng tới `css_trust.rs`) truyền `allow_trusted_theme_markup`; giữ `forbids_dynamic_interpolation` trên thuộc tính sự kiện `on*` (`onclick="{{ ... }}"` vẫn bị từ chối theo `trusted_theme_markup_tests.rs#L64`, còn static `onclick="..."` hợp lệ). |
| **2. Declarative Theme & Plugin Blocks (`blocks/<slug>/render.html`)** | `trusted_block_environment_core` (`AutoEscape::Html`, **Cấm `| safe`**) | - **Chống Stored XSS từ `Editor` props:** Props trong `hydrated_props` có thể do vai trò `Editor` nhập liệu. Dùng `trusted_block_environment_core()` (`UndefinedBehavior::Lenient`, hỗ trợ `macro`/`call`, `tojson`, `tojson_attr`, `split`, `slice`, `urlencode`, `striptags`, `length`, `first`, `last`, `default`, `range`, `namespace`, `cycler`) **nhưng KHÔNG đăng ký filter `safe`** ở cả validator (`block_stmt_walker.rs#L560`) lẫn compiler runtime (`block_render.rs#L158`). RichText vẫn đi qua `RichTextNonceTable`.<br>- **Mở khóa DX trong `block_stmt_walker.rs` + `block_url_scopes.rs`:** Cho phép `| length`, `| first`, `| last`, `| default`, `| sort`, `| reverse`, `| batch`, `| join`, `| map`, `| selectattr`, `| rejectattr` trên `Repeater`/`Gallery`/`EntryRef`/`TermRef`/`Media`/`Url`; cho phép `{% for ... in options.* %}` và đọc `theme_options`/`site_options`/`[...]`; cho phép `<form>` và `<input type="email|date">` (`css.rs#L249` bỏ qua `search_form` check khi `allow_trusted_theme_markup == true`); cho phép `style="...{{ expr }}..."` khi `expr` chỉ trỏ tới typed `Url`/`MediaUrl`/`Scalar` an toàn (post-render qua `css_trust::validate_inline_style_attr_post_render(&val, false)` cho phép `url('')` rỗng khi `cover_url` null/rỗng nhưng vẫn chặn `https://` exfil / `expression(` từ Editor); hỗ trợ `Stmt::Macro`/`CallBlock`.<br>- **Giữ các invariant an toàn trên block:** Giữ `is_valid_block_url_expr` cho dynamic `href`/`src`/`action` (ngăn `Editor` chèn `javascript:` vào `href` qua field `text`), giữ `forbids_dynamic_interpolation` cho `on*` (`onclick="{{ label }}"`), giữ cấm nonce nội bộ, cấm Studio system attrs (`data-node-id`, `data-od-*`), giữ `children_html` invariants và cân bằng thẻ HTML. Trong `block_render.rs#L345`, truyền `allow_search_form = false` cho `validate_html_and_css_context`. |
| **3. Theme CSS (`assets/*.css`) & Scoped Block CSS** | `css_trust::has_css_ie_behavior_property` | Thay thế `lower.contains("behavior:")` trùng ở cả `css.rs#L76` và `url_and_css.rs#L20` bằng hàm kiểm tra ranh giới token CSS (chỉ chặn thuộc tính IE `behavior:` khi ký tự liền trước không thuộc `[a-z0-9_-]`), giúp `scroll-behavior: smooth;` và `overscroll-behavior:` pass ở mọi chế độ (kể cả strict). Trong trusted theme CSS cho phép `@import` cục bộ tương đối an toàn và `url(...)` nội bộ/https/data image & font. |
| **4. Untrusted / Strict Search-Form C-SEC (`validate_template_csec`, `sanitize_richtext`, `allow_trusted_theme_markup = false`)** | **Strict (Giữ nguyên 100%)** | Không nới lỏng `validate_template_csec`, `sanitize_richtext`, hay bất kỳ endpoint khách truy cập nào. Cập nhật `search_form_csec_tests.rs` tách rõ: (a) ngữ cảnh strict/search-only (`allow_trusted_theme_markup = false`) vẫn từ chối 100% `<form method="post">`, `<form>` thiếu `action`, `<input type="password|file">`; (b) ngữ cảnh trusted theme/block (`allow_trusted_theme_markup = true`) cho phép `<form method="post">`, `<form>` không có `action`, `<input type="email|date">`. |

#### 3.2. Nâng cấp `TemplateDiagnostic` (`file:line:col`) cho CLI & Validation Pipeline
- Trong `opendash-server/src/theme/`: bổ sung `ThemeValidationError { pub summary: String, pub diagnostics: Vec<TemplateDiagnostic> }` (tái sử dụng `opendash_core::theme::TemplateDiagnostic`).
- Bổ sung wrapper `*_with_diagnostics` trong `template_sec/` (giữ nguyên wrapper `&'static str` cho các caller/unit test cũ) để trích xuất chính xác `file`, `line`, `column`, `code`, `message`, `hint`, `snippet` từ:
  1. `serde_json::Error` trên `theme.json`, `blocks/<slug>/block.json`, `patterns/<key>.json` (`TemplateDiagnostic::from_serde_json_error`).
  2. `minijinja::Error::line()` trên template/part/layout/loader/block.
  3. `LayoutRegionParseError` (`line`, `column`) của `od:layout`.
  4. HTML/CSS scanner (`line`, `column` từ byte offset lỗi).
  5. `functions.js` JS syntax parser error (gắn `file: "functions.js"` và dòng/cột nếu có).
- `cli_dev.rs`: `opendash check theme` / `--check-theme` giữ `"ok": true/false` và `"error"` tương thích ngược (cho `main.rs#L195` và `mcp/tools.rs#L134` gọi `check_theme_path` qua wrapper giữ `Result<ThemeCheckSummary, String>` hoặc `check_theme_path_detailed`), đồng thời xuất `"diagnostics": [...]` và `"warnings": [...]` trong JSON output của CLI.

---

### Trụ cột 4: In-Admin Theme Code Editor, Reload API & CLI

#### 4.1. Hợp đồng REST API & CLI mới

Tất cả endpoint mới đăng ký trực tiếp trong `cms/crates/opendash-server/src/app.rs` (giữ `app.rs <= 883` LOC bằng cách tách các helper không phải route ra khỏi `app.rs` để giữ rõ AST route + `AdmittedMutation` + CSRF cho `check-standards.py`), xử lý ở module mới `cms/crates/opendash-server/src/routes/themes/file_editor.rs`, SQL nằm 100% trong `cms/crates/opendash-server/src/storage/theme/editor_sync.rs` và được ghi đầy đủ vào [M8_WRITER_INVENTORY.md](../contracts/M8_WRITER_INVENTORY.md).

**Quy tắc giải quyết `{theme_id}` -> `(folder_slug, theme_dir, editable)`:**
- Kiểm tra `validate_package_id(theme_id)`.
- Tìm trong `installed_packages` (`kind = 'theme'`, `availability != 'removed'`) lấy `folder_slug`; nếu chưa đăng ký trong DB (folder vừa chép vào `themes/`), quét `themes/` tìm thư mục có `manifest.theme_id == theme_id` **hoặc** tên thư mục `slug == theme_id` (hỗ trợ cả trường hợp `theme.json` hiện đang lỗi cú pháp JSON để Admin có thể mở Editor sửa lại!).
- Nếu theme là bản Format 1 nằm trong `themes/revisions/<64hex>/`: trả `editable: false, readonly_reason: "immutable_revision"` trên `GET .../files`, và từ chối ghi với `409 Conflict`.
- Trong Safe Mode (`recovery.is_safe_mode()`): `GET` trả `editable: false, readonly_reason: "safe_mode"`, mọi `PUT` / `DELETE` / `POST reload` trả **`423 Locked`**.
- **Mã hóa URL `*path` & ETag:** Client luôn encode từng segment (`path.split('/').map(encodeURIComponent).join('/')`), server từ chối `%2F`/`%5C`/`..` và kiểm tra qua `safe_resolve_under_root`. ETag luôn theo định dạng `"<sha256_hex>"` chuẩn RFC (giống `package_assets.rs#L61`).

**Danh sách 5 endpoints + CLI:**

1. **`GET /api/admin/themes/{theme_id}/files`** (`require_admin`)
   - Trả `{ theme_id, folder_slug, is_active, editable, readonly_reason, files: [{ path, kind, size, editable, binary, mtime, etag, preview_url }] }`.
   - Với file nhị phân trong `assets/`: đặt `editable: false, binary: true`, kèm `preview_url: "/themes/{slug}/assets/..."`. Bỏ qua các entry khớp `is_ignored_theme_entry` (vẫn từ chối nếu phát hiện symlink).

2. **`GET /api/admin/themes/{theme_id}/files/{*path}`** (`require_admin`)
   - Chỉ đọc file text hợp lệ (`html`, `css`, `js`, `mjs`, `json`, `svg`, `txt`, `pot`, `po`, `webmanifest`, `map`, `md` root) dưới trần kích thước (`<= V2_MAX_THEME_ASSET_TEXT_BYTES`).
   - File nhị phân trả **`415 Unsupported Media Type`**.
   - Trả `{ path, content, size, etag, kind, editable }` + header `ETag: "<sha256>"` và `Cache-Control: no-store`.

3. **`PUT /api/admin/themes/{theme_id}/files/{*path}`** (`require_admin_with_csrf`, `AdmittedMutation`, `.layer(DefaultBodyLimit::max(V2_MAX_THEME_ASSET_TEXT_BYTES + 64 * 1024))`)
   - **Payload JSON:** `{ "content": string }` (phân biệt `413` nếu vượt body limit).
   - **Preconditions:** Yêu cầu `If-Match: "<sha256>"` cho file đã tồn tại, hoặc `If-None-Match: *` khi tạo file mới (thiếu -> `428`, sai lệch / file đã tồn tại -> `412`).
   - **Editable path allowlist:** `theme.json`, `functions.js`, root `*.html` (trừ `header.html`/`footer.html`), `{template-part,page-layouts,partials,layouts,macros}/**/*.html`, `patterns/*.json`, `blocks/<slug>/{block.json,render.html}`, `icons/*.svg`, `languages/*.{pot,po}`, `assets/**/*.{css,js,mjs,json,svg,txt,webmanifest,map}` (giữ đúng quy ước viết thường/hoa từng thư mục theo `theme_entry_cap_and_allowlist`).
   - **Pre-save Validation (CHẠY TRƯỚC KHI LẤY `package_fs::gate().write()` để không gây `503` vì `try_read` cho khách công khai):**
     - `theme.json`: parse JSON + `validate_structural()` + cấm đổi `theme_id` (`422`) + `parse_theme_declarations` + `parse_theme_options_schema`.
     - `functions.js`: UTF-8 + `validate_js_module_syntax` (cho phép tạo/sửa `functions.js` trước khi thêm `"functions"` vào `theme.json`; trả kèm `warning` nếu chưa khai báo `"functions"`).
     - `blocks/<slug>/{block.json,render.html}`: nếu chỉ mới có 1 nửa trên đĩa (đang tạo mới từng file), validate độc lập nửa đó (`BlockSchema::validate` cho `block.json`, hoặc `validate_block_template_csec_with_children` với schema hiện có/rỗng cho `render.html`), trả `synced_block: false` cho đến khi đủ cặp; khi đủ cặp chạy validation đầy đủ.
     - `patterns/*.json`: validate qua `ThemePatternFile` + `BuilderDocument::validate_for_save`.
     - `*.html` (root, `template-part/`, `page-layouts/`, `partials/`, `layouts/`, `macros/`): chạy `validate_theme_source_maps` trên bản file map giả lập trong RAM để bắt cả lỗi cú pháp lẫn lỗi `od_part`/cycle/loader trước khi chạm đĩa.
     - `assets/**/*`: nếu `.css` validate CSS an toàn; nếu `.js`/`.mjs`/`.json`/`.svg` validate UTF-8 (và syntax JSON/SVG nếu là `.json`).
     - `icons/*.svg`: `sanitize_custom_svg_icon`; `languages/*.{pot,po}`: `PotDocument::parse` / `compile_po_to_mo`.
     - Mọi lỗi validation trả `422 Unprocessable Entity` với body `{ error, diagnostics: [...] }` gắn **`PrelocalizedErrorResponse`** để không bị `i18n.rs` ghi đè.
   - **Commit Phase (`AdmittedMutation` -> `package_fs::gate().write()` -> atomic write -> SQLite `BEGIN IMMEDIATE`):**
     - Kiểm tra lại nhanh `If-Match`/`If-None-Match` trên đĩa dưới `gate().write()`, ghi atomic (file tạm cùng thư mục + `fsync` + `rename`), evict `live_cache` theo `slug` + bump cache.
     - Nếu file tác động đến metadata/schema (`theme.json`, `functions.js`, `blocks/*`, `page-layouts/*`, `patterns/*`, `languages/*`, `icons/*`) trên theme đã cài: đồng bộ `installed_packages` in-place (không tăng `install_generation` để không làm gãy CAS `pkg-*` ở `ThemesPanel`). Nếu `theme_id == active_selection.theme_id`, chạy `sync_theme_declarations_in_tx`, `sync_owner_blocks_in_tx` (chỉ với các block đã đủ cặp), `admin_extensions::sync_owner_in_conn`, `PluginManager::invalidate_active_theme_cache`, `CatalogRegistry` & `SiteCacheEpoch::bump()`.
     - Ghi `activity_logs` (`category: "studio"`, `action: "theme_file_save" | "theme_file_create"`).

4. **`DELETE /api/admin/themes/{theme_id}/files/{*path}`** (`require_admin_with_csrf`, `AdmittedMutation`)
   - Cấm xóa `theme.json` (`409 Conflict`).
   - Cấm xóa `functions.js` khi `theme.json` vẫn khai báo `"functions"` (`422` kèm gợi ý sửa `theme.json` trước).
   - Cấm xóa file đang được tham chiếu tường minh trong `theme.json` (`templates`, `parts`, `page_layouts`, `patterns`, `styles`, `scripts`, `screenshot`) — trả `422` nêu rõ tham chiếu cần gỡ trước.
   - Với `template-part/*.html` hoặc `partials/`/`layouts/`/`macros/`: kiểm tra giả lập xóa trên `validate_theme_source_maps` để tránh làm vỡ template đang `od_part`/`include`/`extends`.
   - Yêu cầu `If-Match: "<sha256>"`, xóa an toàn dưới `package_fs::gate().write()`, dọn thư mục `blocks/<slug>/` rỗng, evict `live_cache` + withdraw block/resync nếu là active theme, ghi `activity_logs` (`category: "studio"`, `action: "theme_file_delete"`).

5. **`POST /api/admin/themes/{theme_id}/reload`** + CLI **`opendash theme reload <theme_id>`**
   - HTTP: `require_admin_with_csrf` + `AdmittedMutation` + Safe Mode `423 Locked`. Đọc & validate lại toàn bộ thư mục trên đĩa (ngoài `gate().write()`, giữ `gate().write()` khi cập nhật DB), chỉ sync `declarations`/`blocks`/`admin_extensions`/`PluginManager`/`CatalogRegistry` nếu `theme_id == active_selection.theme_id`, evict `live_cache`, `BlockTemplateCache`, `ThemeCompositionCache`, `SiteCacheEpoch::bump()`, ghi `activity_logs` (`category: "studio"`, `action: "theme_reload"`).
   - CLI (`cli.rs` subcommand `"theme"` + `cli_dev.rs`): hỗ trợ `--url <url> --token <pat>` (khuyến nghị khi server đang chạy để làm mới cả RAM cache) và chế độ DB trực tiếp (bắt buộc giữ **`SiteCoordinator::acquire(paths)`** như `cli_storage.rs#L111` trước khi ghi SQLite, kèm cảnh báo nếu không dùng HTTP rằng process server khác cần tự reload cache).

#### 4.2. Giao diện Admin Code Editor (Zero New Dependencies, Modular <= 400 LOC/file)

Giữ `cms/admin/src/features/themes/ThemesPanel.tsx` dưới trần 600 LOC (hiện `583` LOC): đặt nút **Edit Code** & **Reload from Disk** trong `ThemeRevisionActions.tsx` (`95` LOC) hoặc component mới, tuyệt đối không nhồi code vào `ThemesPanel.tsx`.

- **`cms/admin/src/api/client.ts`:** Bổ sung `readonly diagnostics?: TemplateDiagnostic[]` (parse cả `errObj?.diagnostics` bên cạnh `diagnostic` đơn lẻ).
- **`cms/admin/src/api/themes.ts` & `cms/admin/src/api/themeEditor.ts` *(mới)*:** Helpers `listThemeFiles`, `readThemeFile`, `saveThemeFile` (encode segment `*path`, xử lý `If-Match`/`If-None-Match`), `deleteThemeFile`, `reloadThemeFromDisk`.
- **`cms/admin/src/shell/router.ts`, `AdminShellMenu.tsx`, `AdminShell.tsx`, `useAdminDirtyNavigation.ts`, `App.tsx`:**
  - Thêm route `#/appearance/themes/editor` (mặc định mở active folder theme → fallback folder theme đầu tiên → trạng thái trống) và `#/appearance/themes/editor/:themeId`.
  - Thêm mục con `Theme code editor` dưới `Themes` trong `AdminShellMenu.tsx` (`adminOnly: true`).
  - Thêm `'themeEditor'` vào `AdminDirtyKey` trong `useAdminDirtyNavigation.ts` và chặn chuyển file/theme nội bộ khi bản nháp đang dirty.
- **`cms/admin/src/features/theme-editor/`:**
  - `ThemeFileTree.tsx` (~220 LOC): cây file theo nhóm, bộ lọc tìm kiếm, badge `Read-only` cho file nhị phân (bấm vào xem preview ảnh/URL thay vì mở text editor), modal **New File** với preset chuẩn (`page-<slug>.html` / `single-<type>.html` mặc định có `<main><!-- od:layout {"key":"main"} --><!-- /od:layout --></main>`, `template-part/<key>.html`, và preset **New Block** tạo đồng thời cặp `blocks/<slug>/block.json` + `render.html`).
  - `CodeEditorPane.tsx` (~260 LOC): monospace `<textarea spellCheck={false}>` đồng bộ cuộn với gutter số dòng, tô sáng dòng lỗi, `Tab`/`Shift+Tab` indent 2 spaces, `Cmd/Ctrl+S`, thanh trạng thái `Ln/Col` + size + `ETag`, bảng `diagnostics[]` bấm để nhảy tới dòng lỗi, và banner xung đột `412` (nút Reload từ đĩa / Ghi đè).
  - `ThemeCodeEditorPage.tsx` (~260 LOC): chọn theme, thanh tác vụ **Save**, **Reload from Disk**, **Delete** (`ConfirmDialog`), guard Safe Mode banner, và thông báo lỗi/thành công.
- **Localization:** Bổ sung đầy đủ chuỗi `en` vào `cms/l10n/opendash.pot` và bản dịch `vi` vào `cms/l10n/vi.po`.

---

## Alternatives Considered

| Phương án thay thế | Lý do bác bỏ / Đánh đổi |
| :--- | :--- |
| **1. Giữ nguyên SHA-256 runtime guard, chỉ thêm nút "Resync Theme from Disk"** | Vẫn khiến mọi thao tác sửa trực tiếp CSS/HTML trên OpenDash Panel hoặc SFTP/SSH làm gãy trang công khai (`404`/`410`/fallback) cho đến khi admin nhớ bấm nút Resync. |
| **2. Mở toàn bộ `trusted_environment_core()` (kể cả `| safe` và bỏ URL check) cho Declarative Blocks** | Do giá trị prop trong `hydrated_props` có thể do vai trò `Editor` (không có quyền Admin) nhập, mở `| safe` hoặc bỏ URL/event check sẽ tạo lỗ hổng **Editor-to-Admin Stored XSS**. Tách `trusted_block_environment_core` (bỏ `| safe`, giữ URL/event checks, mở các filter/loop đọc an toàn) an toàn hơn hẳn mà không cản trở tác giả block. |
| **3. Nhúng CodeMirror 6 hoặc Monaco Editor vào `cms/admin`** | Tăng bundle Admin thêm hàng trăm KB đến vài MB, thêm nhiều npm dependencies và rủi ro xung đột build/Vite. Bộ `<textarea>` + gutter đồng bộ + diagnostics jump thuần React (~260 LOC) nhẹ, 0 dependency và dễ bảo trì. |
| **4. Đặt template auto-discovery trong thư mục con `templates/`** | Trái với thói quen WordPress-style và các theme OpenDash hiện có (`opendash-starter`, `hmrc-vintage`, `sample-theme`); Owner đã chốt đặt thẳng tại root theme. |

---

## Non-Functional Requirements

### 1. Ma trận Ranh giới Bảo mật & Toàn vẹn Dữ liệu

| Thành phần | Quyền & Kiểm soát áp dụng |
| :--- | :--- |
| **Theme Assets (`/themes/{slug}/assets/*`, `/theme/*`)** | Chặn path traversal (`..`, `\`, `\0`), chặn symlink/reparse trên từng segment (`open_owned_regular_file`), buộc đọc dưới `package_fs::gate().read()`, giới hạn `max_bytes`, phục vụ đúng MIME whitelist, SVG giữ CSP sandbox, `X-Content-Type-Options: nosniff`, `ETag` mạnh. Tuyệt đối không phục vụ ngoài `assets/`. |
| **Theme Templates vs Declarative Blocks** | Theme Templates dùng `trusted_environment_with_config` + `install_trusted_loader` (`AutoEscape::Html`, fuel/recursion/512 KiB limits). Declarative Blocks dùng `trusted_block_environment_core` (không có `| safe`), giữ URL slot + `on*` + nonce/Studio attr invariants chống XSS từ `Editor` props. |
| **Theme Code Editor API & CLI** | `require_admin` (GET) và `require_admin_with_csrf` + `AdmittedMutation` (PUT/DELETE/Reload). Safe Mode trả `423 Locked`. Validate ngoài `package_fs::gate().write()`. Bắt buộc `If-Match`/`If-None-Match`. Atomic rename. Ghi `activity_logs` (`category: "studio"`). CLI offline bắt buộc `SiteCoordinator::acquire(paths)`. |
| **Plugin Wasm/JS & Untrusted Content** | Giữ nguyên 100% SHA-256 verification cho Plugin (`verify_current_files`, `read_verified_package_asset`, `restore.rs`), `sanitize_richtext`, `validate_template_csec` / `validate_safe_css` strict API, Contact/Search validation và SQLite isolation. |

### 2. Hiệu năng & Bộ nhớ đệm (Caching)
- `dir_fingerprint` chỉ gọi `fs::symlink_metadata` trên các file hợp lệ trong `themes/<slug>/` (trừ thư mục dev bị bỏ qua như `node_modules/`), không băm lại file nhị phân lớn mỗi request HTML; dùng kết hợp `(len, mtime_nanos, ctime_nanos, dev+ino)` cùng explicit eviction từ Code Editor/Reload.
- Chạy pre-save validation trên bản sao file map trong bộ nhớ trước khi giữ `package_fs::gate().write().await` để không làm nghẽn reader `try_read()` ở `load_active_theme_in_conn`.

### 3. Bảo toàn Dữ liệu, Tương thích Ngược & Tuân thủ Chuẩn Code
- `0` migration SQL; giữ nguyên toàn bộ `content_entries`, `theme_option_values`, `template_overrides`, `site_menus`, `media_assets`.
- Giữ giới hạn LOC nghiêm ngặt theo `cms/scripts/check-standards.py` và `cms/scripts/loc-baseline.json`: không tăng dòng `theme_html_walker.rs` (`495` cap) hoặc `template_sec/css.rs` (`600` cap), giữ `app.rs <= 883` LOC, giữ `ThemesPanel.tsx <= 600` LOC, mọi file mới `<= 400` LOC; 100% SQL nằm trong `storage/`.

---

## Detailed Implementation Plan

### Target Files to Create/Modify

| File | Vai trò / Thay đổi dự kiến | Slice |
| :--- | :--- | :--- |
| `cms/crates/opendash-core/src/theme/{mod,declarations,enqueue,manifest}.rs`, `cms/crates/opendash-core/src/builder/document.rs` | Thêm parser tên file root, `ThemePatternFile` (lọc metadata wrapper cho `patterns/*.json`), tách `validate_structural` / `validate_resolved`, `resolve_effective_manifest`, nâng stem cap `valid_file_name` lên `160`, bỏ ép `screenshot` in `assets` khi `assets` rỗng | S01 |
| `cms/crates/opendash-server/src/theme/auto_discover.rs` *(mới)*, `cms/crates/opendash-server/src/theme/{mod,package,types,source_validation,resolver}.rs`, `cms/crates/opendash-server/src/package.rs`, `cms/crates/opendash-server/src/dev_mode/types.rs`, `cms/crates/opendash-server/src/theme/tests/**` | Auto-discover root/parts/layouts/patterns/loader/assets, `is_ignored_theme_entry` (symlink check trước ignore), hợp nhất `effective_assets` (`V2_MAX_THEME_FILES = 1024`), `ThemeValidationError` + `TemplateDiagnostic` (`file:line:col`), cập nhật `read_v2_zip_entries`, `DevThemeSnapshot` & unit tests theme auto-discovery | S01 |
| `cms/crates/opendash-server/src/storage/settings/theme_options/schema.rs`, `cms/crates/opendash-server/src/cli_dev.rs`, `cms/crates/opendash-server/src/main.rs`, `cms/crates/opendash-server/src/mcp/tools.rs` | `theme_url_policy` nhận `effective_assets`; `opendash check theme` / `--check-theme` xuất `diagnostics[]` + `warnings[]` (giữ wrapper cho `main.rs`/`mcp/tools.rs`); `collect_pack_files` dùng `is_ignored_theme_entry` | S01 (và S04 thêm `theme reload` CLI trong `cli.rs`/`cli_dev.rs`) |
| `cms/crates/opendash-server/src/template_sec/{mod.rs,css_trust.rs (mới),css.rs,composition/{url_and_css,fragment_validation}.rs,policy/{mod.rs,trusted_block_env.rs (mới),composition_cache,environment,preview,theme_html_walker,theme_stmt_walker,theme_form_checks,block_stmt_walker,block_url_scopes,block_render}.rs}`, `cms/crates/opendash-server/src/template_sec/tests/**` | Token-boundary `behavior:` (`scroll-behavior:` pass mọi nơi); `trusted_block_environment_core` (không có `| safe`, giữ XSS guard cho Editor props, mở `| length`/repeater/options/macro/`style`/email/date); `url('')` rỗng an toàn qua `css_trust`; nối `loader_templates` qua `policy/composition_cache.rs` + `preview.rs`; sửa `theme_html_walker.rs#L145` (0 LOC tăng) & `css.rs` (0 LOC tăng); cập nhật `search_form_csec_tests.rs` | S02 |
| `cms/crates/opendash-server/src/package_fs/{mod,asset_read}.rs`, `cms/crates/opendash-server/src/routes/themes/{package_assets,package_lifecycle,options_and_import,packages_and_overrides/override_if_match}.rs`, `cms/crates/opendash-server/src/dev_mode/{service,watcher}.rs` | Thêm `read_unhashed_theme_asset`; sửa `--dev-theme` trong `readable_asset`; bỏ kiểm SHA-256 & `410 GONE` cho theme assets; bọc `folder-*` trong `override_if_match.rs` dưới `gate()` + `open_owned_regular_file`; tính `screenshot_url` folder theme; dev header `X-OpenDash-Asset-Error`; watcher hỗ trợ `current:` | S03 |
| `cms/crates/opendash-server/src/storage/theme/{mod,live_cache.rs (mới),write,types,read/activate_revision,read/folder}.rs`, `cms/crates/opendash-server/src/storage/overrides/{preview_theme,preview_document,part_sources,template_edit_policy,candidates/{list_studio_targets,render_preview_part}}.rs`, `cms/crates/opendash-server/src/storage/{package_installations/lifecycle,page/read,patterns,menu/items_and_slots,options_pages/public_media}.rs`, `cms/crates/opendash-server/src/storage/fields/read/load_term_ref_hydration_map_in_conn.rs`, `cms/crates/opendash-server/src/storage/entries/mutations_and_status/validate_filter_in_tx.rs`, `cms/crates/opendash-server/src/plugin/manager/lifecycle.rs` | `live_cache` theo `(slug, dir_fingerprint)`; bỏ SHA-256/`version_matches`/byte-exact `theme.json` & `CapturedTheme::part` digest; live-overlay `blocks/*` và `functions.js`; `resolve_live_manifest_in_conn` cho tất cả caller đọc manifest; nối `loader_templates` qua `part_sources`/`preview_document`/`render_preview_part`; `get_theme_pattern` dùng `ThemePatternFile`; `asset_url_map()` dùng `effective_assets` | S03 |
| `cms/crates/opendash-server/src/backup_worker/service/snapshot_exec.rs`, `cms/crates/opendash-server/src/storage/restore.rs`, `cms/crates/opendash-server/src/storage_migration/planning.rs` | Backup bỏ qua file dev sau symlink check; Restore & Format-1 migration xác minh cấu trúc + symlink + manifest theme (`1024`/`64 MiB`), đồng bộ DB khi `activate_recovery`, giữ 100% SHA-256 cho Plugin | S03 |
| `cms/crates/opendash-server/src/routes/themes/{mod,file_editor.rs (mới)}.rs`, `cms/crates/opendash-server/src/storage/theme/{mod.rs,editor_sync.rs (mới)}`, `cms/crates/opendash-server/src/{app,cli,cli_dev}.rs`, `docs/contracts/M8_WRITER_INVENTORY.md` | 5 endpoints Code Editor & Reload (`DefaultBodyLimit`, `PrelocalizedErrorResponse`, `If-Match`/`If-None-Match`, `423` Safe Mode, `activity_logs` `category: "studio"`), `opendash theme reload` (giữ `SiteCoordinator::acquire`), giữ `app.rs <= 883` LOC | S04 |
| `cms/admin/src/api/{client.ts,themes.ts,themeEditor.ts (mới)}`, `cms/admin/src/features/theme-editor/{ThemeCodeEditorPage,ThemeFileTree,CodeEditorPane}.tsx` *(mới)*, `cms/admin/src/features/themes/ThemeRevisionActions.tsx`, `cms/admin/src/shell/{router.ts,AdminShell.tsx,AdminShellMenu.tsx,useAdminDirtyNavigation.ts}`, `cms/admin/src/App.tsx`, `cms/l10n/{opendash.pot,vi.po}`, `cms/admin/scripts/test-admin-navigation.mjs`, `cms/crates/opendash-server/{tests/theme/*.rs,src/plugin/manager/current_storage_tests.rs}`, `cms/scripts/live_editable_themes_e2e.py` *(mới)* | Giao diện Theme Code Editor hoàn chỉnh, `diagnostics[]` client parsing, dirty guard, i18n `en`+`vi`, cập nhật các test contract integration cũ sang hành vi live/auto-discovery mới + bổ sung test hồi quy bảo mật & E2E | S05 |

---

### Slice S01 — Root Auto-Discovery, Bỏ qua file phụ, MiniJinja Loader Prep & `file:line:col` Diagnostics

- **Dependencies:** None
- **File Ownership:** `cms/crates/opendash-core/src/theme/{mod,declarations,enqueue,manifest}.rs`, `cms/crates/opendash-core/src/builder/document.rs`, `cms/crates/opendash-server/src/theme/{mod,auto_discover,package,types,source_validation,resolver}.rs`, `cms/crates/opendash-server/src/theme/tests/**`, `cms/crates/opendash-server/src/package.rs`, `cms/crates/opendash-server/src/dev_mode/types.rs`, `cms/crates/opendash-server/src/storage/settings/theme_options/schema.rs`, `cms/crates/opendash-server/src/{cli_dev,main,mcp/tools}.rs`
- **Acceptance Criteria:**
  - `validate_structural()` + `resolve_effective_manifest()` + `validate_resolved()` cho phép `theme.json` 4 trường tối thiểu tự động nhận diện root `.html` (kể cả `page-<slug>.html`, `single-<type>--<slug>.html`), `template-part/*.html`, `page-layouts/<stem>.html` (kể cả kebab-case chuyển sang `snake_case` + tự sinh label), `patterns/<key>.json` (qua `ThemePatternFile`), `partials/**`/`layouts/**`/`macros/**`, `assets/**` (`V2_MAX_THEME_FILES = 1024`, `64 MiB`) và `screenshot`/`part_formats`/`part_editor` trỏ tới file tự quét.
  - `is_ignored_theme_entry` kiểm symlink trước khi bỏ qua dotfiles/`node_modules`/file phụ trợ ở `walk_theme_dir`, `read_v2_zip_entries`, `collect_pack_files` và `dev_mode/types.rs` (vẫn chặn `assets/README.md` và symlink).
  - `opendash check theme` / `--check-theme` trả JSON kèm `diagnostics[]` (`file:line:col` + snippet) và `warnings[]`, trong khi `main.rs` và `mcp/tools.rs` giữ tương thích qua wrapper.
  - Cập nhật `theme/tests/tests/suite_01.rs` và `suite_02.rs` để phản ánh auto-discovery & bỏ qua dev file an toàn trong khi vẫn assert từ chối symlink và `assets/README.md`.
- **Rollback:** Revert commit của Slice S01; giữ nguyên DB schema và format manifest V1 cũ.

### Slice S02 — Hoàn thiện ADR-0020 Trusted Theme Engine & MiniJinja Loader Execution

- **Dependencies:** Slice S01
- **File Ownership:** `cms/crates/opendash-server/src/template_sec/{mod.rs,css_trust.rs,css.rs,composition/{url_and_css,fragment_validation}.rs,policy/{mod.rs,trusted_block_env.rs,composition_cache,environment,preview,theme_html_walker,theme_stmt_walker,theme_form_checks,block_stmt_walker,block_url_scopes,block_render}.rs}`, `cms/crates/opendash-server/src/template_sec/tests/**`
- **Acceptance Criteria:**
  - `css_trust::has_css_ie_behavior_property` sửa lỗi token boundary cho `behavior:` trong cả `css.rs` và `url_and_css.rs`; `css.rs` giữ nguyên `<= 600` LOC và `theme_html_walker.rs` giữ `<= 495` LOC; `css.rs#L555` (đổi 1-1, 0 LOC tăng) kiểm tra `style="..."` qua `css_trust::validate_inline_style_attr_post_render` hỗ trợ `url('')` rỗng khi `cover_url` null.
  - Theme templates (`environment.rs`, `policy/composition_cache.rs`, `preview.rs`) nạp đầy đủ `loader_templates` (`partials/**`/`layouts/**`/`macros/**`) qua `trusted_environment_with_config` + `install_trusted_loader` và thực sự compile/validate khi `uses_loader_mode == true`.
  - `allow_trusted_theme_markup == true` không còn bị `validate_search_form_attr_value`, `validate_post_render_form_attrs`, `<style>`/`style="..."` chặn `<input type="email|date">`, `<form method="post">`, `scroll-behavior: smooth;`.
  - Declarative blocks chuyển sang `trusted_block_environment_core()` (`AutoEscape::Html`, **không có `| safe`**), mở `| length`/repeater/options/`macro`/email/date/`style="..."` (giới hạn biểu thức `style` vào typed `Url`/`MediaUrl`/scalar) nhưng **giữ nguyên** URL slot check (`href`/`src`/`action`), cấm `on*="{{ ... }}"` động, cấm nonce nội bộ và Studio system attrs.
  - Ngữ cảnh strict (`validate_template_csec`, `sanitize_richtext`, `validate_safe_css`, `allow_trusted_theme_markup = false` trong `search_form_csec_tests.rs`, `trusted_theme_markup_tests`) pass 100%; cập nhật các assert pre-ADR-0020 cho `compile_theme`/`(true, true, true)` trong `search_form_csec_tests.rs` và bổ sung unit test chống Editor-prop XSS (`| safe` bị từ chối trong block, `href` với text field bị từ chối, `url('')` rỗng không gây 500).
- **Rollback:** Revert commit của Slice S02 để khôi phục validator cũ nếu phát hiện hồi quy bảo mật.

### Slice S03 — Live-Editable Folder Themes, Đồng bộ Manifest Readers & Backup/Restore Alignment

- **Dependencies:** Slice S01, Slice S02
- **File Ownership:** `cms/crates/opendash-server/src/package_fs/{mod,asset_read}.rs`, `cms/crates/opendash-server/src/routes/themes/{package_assets,package_lifecycle,options_and_import,packages_and_overrides/override_if_match}.rs`, `cms/crates/opendash-server/src/dev_mode/{service,watcher}.rs`, `cms/crates/opendash-server/src/storage/theme/{mod,live_cache,write,types,read/activate_revision,read/folder}.rs`, `cms/crates/opendash-server/src/storage/overrides/{preview_theme,preview_document,part_sources,template_edit_policy,candidates/{list_studio_targets,render_preview_part}}.rs`, `cms/crates/opendash-server/src/storage/{package_installations/lifecycle,page/read,patterns,menu/items_and_slots,options_pages/public_media}.rs`, `cms/crates/opendash-server/src/storage/fields/read/load_term_ref_hydration_map_in_conn.rs`, `cms/crates/opendash-server/src/storage/entries/mutations_and_status/validate_filter_in_tx.rs`, `cms/crates/opendash-server/src/plugin/manager/lifecycle.rs`, `cms/crates/opendash-server/src/backup_worker/service/snapshot_exec.rs`, `cms/crates/opendash-server/src/storage/restore.rs`, `cms/crates/opendash-server/src/storage_migration/planning.rs`
- **Acceptance Criteria:**
  - `readable_asset` sửa lỗi 404 trong `--dev-theme` (khớp `theme_id` hoặc dirname); mọi route asset theme dùng `read_unhashed_theme_asset` dưới `package_fs::gate().read()` (kể cả `folder-*` trong `override_if_match.rs`), phát `ETag` động + `304`, không trả `410 GONE` khi đĩa đổi, và phát `X-OpenDash-Asset-Error` chỉ khi bật `--dev`.
  - `live_cache` nạp live `EffectiveThemeManifest`, `templates`, `parts`, `page_layouts`, `loader_templates`, `blocks/*`, `functions.js`, `l10n`, `icons`, `asset_url_map()` không bị kẹt `file_digests`, `version_matches`, `CapturedTheme::part`, hay byte-exact `theme.json`; các caller đọc manifest trực tiếp (`validate_filter_in_tx`, `template_edit_policy`, `items_and_slots`, `public_media`, `load_active_theme_manifest_in_conn`, `list_studio_targets`, `get_theme_pattern`) đều đọc bản live-resolved.
  - `PluginManager::ensure_active_theme_cache` dùng cache theo fingerprint và đọc `theme.json`/`functions.js` trực tiếp trên đĩa ở Format 2.
  - Backup kiểm symlink rồi bỏ qua `node_modules/`/`.git`/file phụ; Restore + Format-1 migration chấp nhận live-edited theme và đồng bộ lại metadata khi `activate_recovery`; kiểm tra SHA-256 của Plugin giữ nguyên 100%.
- **Rollback:** Revert commit của Slice S03; không có thay đổi DB schema.

### Slice S04 — In-Admin Theme Code Editor Backend API, CLI Reload & M8 Inventory

- **Dependencies:** Slice S01, Slice S02, Slice S03
- **File Ownership:** `cms/crates/opendash-server/src/routes/themes/{mod,file_editor}.rs`, `cms/crates/opendash-server/src/storage/theme/{mod,editor_sync}.rs`, `cms/crates/opendash-server/src/{app,cli,cli_dev}.rs`, `docs/contracts/M8_WRITER_INVENTORY.md`
- **Acceptance Criteria:**
  - 5 endpoints (`GET .../files`, `GET .../files/{*path}`, `PUT .../files/{*path}` kèm `DefaultBodyLimit`, `DELETE .../files/{*path}`, `POST .../reload`) và CLI `opendash theme reload <theme_id>` (giữ `SiteCoordinator::acquire` cho offline DB hoặc `--url`/`--token`) hoạt động đúng hợp đồng.
  - Mọi endpoint ghi qua `require_admin_with_csrf`, `AdmittedMutation`, Safe Mode `423 Locked`, `If-Match`/`If-None-Match` CAS, validate trước khi giữ `package_fs::gate().write()`, trả `422` gắn `PrelocalizedErrorResponse` + `diagnostics[]`, hỗ trợ tạo từng phần `blocks/<slug>/` và `functions.js`, sync DB đúng `active_selection.theme_id`, và ghi `activity_logs` với `category: "studio"`.
  - `app.rs <= 883` LOC; `cli_dev.rs <= 600` LOC; `check-standards.py` pass; `M8_WRITER_INVENTORY.md` ghi đủ lock order & writer mới.
- **Rollback:** Gỡ routes khỏi `app.rs` và revert commit của Slice S04.

### Slice S05 — In-Admin Theme Code Editor UI, i18n, Contract Test Alignment & E2E Verification

- **Dependencies:** Slice S04
- **File Ownership:** `cms/admin/src/api/{client,themes,themeEditor}.ts`, `cms/admin/src/features/theme-editor/{ThemeCodeEditorPage,ThemeFileTree,CodeEditorPane}.tsx`, `cms/admin/src/features/themes/ThemeRevisionActions.tsx`, `cms/admin/src/shell/{router.ts,AdminShell.tsx,AdminShellMenu.tsx,useAdminDirtyNavigation.ts}`, `cms/admin/src/App.tsx`, `cms/l10n/{opendash.pot,vi.po}`, `cms/admin/scripts/test-admin-navigation.mjs`, `cms/crates/opendash-server/tests/theme/*.rs`, `cms/crates/opendash-server/src/plugin/manager/current_storage_tests.rs`, `cms/scripts/live_editable_themes_e2e.py`
- **Acceptance Criteria:**
  - `#/appearance/themes/editor` và `#/appearance/themes/editor/:themeId` (kèm nút **Edit Code** / **Reload** ở `ThemeRevisionActions.tsx`) hoạt động đầy đủ: cây file, xem ảnh/binary metadata, tạo file preset (kèm **New Block** cặp `block.json` + `render.html` và preset có `od:layout`), xóa file qua `ConfirmDialog`, gutter số dòng, `Tab`/`Cmd+S`, hiển thị `diagnostics[]` nhảy tới dòng lỗi, xử lý `412`, dirty guard `useAdminDirtyNavigation`, và banner Safe Mode.
  - Toàn bộ file UI mới `< 400` LOC; `ThemesPanel.tsx` giữ `< 600` LOC; đầy đủ chuỗi dịch `en` & `vi`.
  - Cập nhật rõ ràng các test phản ánh hành vi cũ (`tests/theme/package_install.rs#L475-L488`, `plugin/manager/current_storage_tests.rs#L47-L58`, `test-admin-navigation.mjs#L357-L360`) và bổ sung bộ test hồi quy đầy đủ (strict C-SEC, chống Editor-prop XSS, bảo toàn Plugin SHA-256, Backup/Restore, Code Editor CAS/`422`/`423`/`activity_logs`, và Playwright Chrome E2E `cms/scripts/live_editable_themes_e2e.py`).
- **Rollback:** Revert commit của Slice S05; toàn bộ tính năng live-edit đĩa + CLI vẫn hoạt động độc lập.

---

### Verification Plan

- **Tầng 0 (sau mỗi Slice trung gian S01..S04 — chỉ kiểm tra biên dịch nhanh, không build/test nặng):**
  - `python3 cms/scripts/run-tests.py --check`
- **Tầng 1 (gom một đợt duy nhất sau khi hoàn thành S05 trên worktree `feat/live-editable-themes`):**
  1. Kiểm tra quy chuẩn, spec và tài liệu:
     - `python3 cms/scripts/check-standards.py && python3 cms/scripts/check-standards.py --self-test`
     - `python3 cms/scripts/check-plans.py && python3 cms/scripts/check-plans.py --self-test`
     - `python3 .agents/scripts/check-agent-artifacts.py`
     - `cargo fmt --manifest-path cms/Cargo.toml --all --check`
     - `git diff --check`
  2. Kiểm tra Admin build, typecheck, i18n & navigation:
     - `npm --prefix cms/admin run typecheck`
     - `npm --prefix cms/admin run build`
     - `node cms/scripts/check-i18n.mjs --strict`
     - `npm --prefix cms/admin run test:nav`
  3. Kiểm tra Rust unit & integration tests theo phạm vi bị ảnh hưởng:
     - `python3 cms/scripts/run-tests.py --changed`
     - `cargo test --manifest-path cms/Cargo.toml -p opendash-core theme`
     - `cargo test --manifest-path cms/Cargo.toml -p opendash-server --test theme`
     - `cargo test --manifest-path cms/Cargo.toml -p opendash-server template_sec`
     - `cargo test --manifest-path cms/Cargo.toml -p opendash-server plugin::manager`
     - `cargo test --manifest-path cms/Cargo.toml -p opendash-server backup`
     - *Các kiểm tra bảo mật bắt buộc:* `validate_template_csec`/`sanitize_richtext`/`validate_safe_css` giữ strict (trừ sửa `scroll-behavior:`), block template từ chối `| safe` và `href="{{ text_field }}"` của Editor, Plugin SHA-256 `verify_current_files` & `restore.rs` vẫn từ chối file plugin bị sửa đổi, asset routes từ chối truy cập `theme.json`/`.html`/`.env`/symlink (`404`).
  4. Kiểm tra CLI & Chrome Playwright E2E trên site root tạm với cổng riêng (`cms/scripts/live_editable_themes_e2e.py`):
     - `opendash check theme` cho theme tối giản auto-discovered (root `.html`, `partials/`, `page-layouts/`, `patterns/`, `assets/`, có `node_modules/`/`.DS_Store`) và theme sai cú pháp (`diagnostics[]` có `file:line:col`).
     - Live-edit CSS/HTML/custom block/`theme.json` (tăng version)/`functions.js` trên đĩa + `--dev-theme` → xác nhận frontend nhận cập nhật ngay với `ETag` mới / `304`, không 404/410/fallback.
     - Sửa/tạo/xóa file qua Admin Code Editor (`#/appearance/themes/editor`), kích hoạt lỗi `422` + nhảy dòng lỗi (đảm bảo file trên đĩa không bị ghi đè), kiểm tra `412` xung đột ETag, Safe Mode `423`, nút `Reload from Disk`, audit `activity_logs` (`category: "studio"`), và Backup/Restore theme đã sửa tay.
  5. Chạy đối chiếu chống trôi tài liệu (`/egm-drift-report`) trước khi báo cáo Owner ở Bước 6.

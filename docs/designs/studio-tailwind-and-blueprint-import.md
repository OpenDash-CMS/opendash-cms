# Studio Static Tailwind Preview & Admin Demo Blueprint Import (`studio-tailwind-and-blueprint-import`)

**Status:** Approved  
**Author:** Nova / Elephant  
**Created:** 2026-12-07  
**Last Updated:** 2026-12-07  
**Baseline SHA:** `e496d218`  
**Approved By:** Owner (thientran2359)  
**Approval Evidence:** Owner chat approval ("duyệt", 2026-12-07T08:14:03+07:00)  
**SQL Migrations:** `0` *(không thay đổi `sqlite_schema`; tái sử dụng nguyên hợp đồng `SiteBlueprintV1` và đường dẫn nạp media đã có từ Đợt 1)*  
**New Dependencies:** `0` *(không thêm crate Rust hay npm package mới; tái sử dụng compiler `tailwindcss@4.1.17` trong `opendash-tailwind-runtime.js` và crate `zip` sẵn có trong `opendash-engine::package`)*  
**Target Branch / Worktree:** `feat/studio-tailwind-and-blueprint-import` (`../worktrees/nova-studio-tailwind-and-blueprint-import`)  
**Goldfish Review:** Round 1 completed (`egm-design`, `egm-implementation-readiness`, `egm-structural` — 6 Blockers / 11 Majors found & resolved in spec; `0` Blocker / `0` Major remaining; see [report](reviews/studio-tailwind-and-blueprint-import/goldfish_review_report.md))  
**Related Contracts:** [Product Requirements](../product/PRODUCT_REQUIREMENTS.md), [Core Foundation](../contracts/CORE_FOUNDATION.md), [M8 Writer & Recovery Inventory](../contracts/M8_WRITER_INVENTORY.md), [Admin UI Style A](../contracts/ADMIN_UI_STYLE_A.md), [Zero-Workaround Offline Seeding (Đợt 1)](blueprint-offline-seeding-v2.md)

---

## Overview

Sau khi Đợt 1 ([`blueprint-offline-seeding-v2.md`](blueprint-offline-seeding-v2.md), PR `#716`) hoàn tất cơ chế seed offline không cần script bù, phản hồi thực tế từ quá trình phát triển **10 showcase themes** tại `../opendash-themes/docs/2026-12-06-cms-feedback-and-theme-dev-retrospective.md` còn hai điểm nghẽn lớn về trải nghiệm biên tập & triển khai bằng giao diện quản trị (**Đợt 2** trong lộ trình 3 Đợt):

1. **Khung xem trước Studio `about:srcdoc` với `"tailwind": "runtime"`:** Trình biên tập Studio render xem trước trong `<iframe srcDoc={preparedHtml}>` có hai chế độ sandbox: `sandbox=""` (khi không tương tác: `Design Tokens`, `Menus`, xem tĩnh) và `sandbox="allow-scripts"` (khi kéo-thả/chọn block ở `Templates` / `Pages`). Khi dùng `sandbox=""`, trình duyệt chặn mọi `<script>` gồm `/assets/opendash-tailwind-runtime.js` khiến theme dùng `"tailwind": "runtime"` mất toàn bộ CSS tiện ích Tailwind và sinh lỗi console; ngay cả ở `sandbox="allow-scripts"`, runtime phải biên dịch lại bất đồng bộ bên trong iframe origin đục (`null`), gây FOUC và không đồng nhất với luồng `od-studio-swap`. Giải pháp của Đợt 2 là **chuyển bước biên dịch Tailwind CSS v4 sang cửa sổ cha (Admin parent)** ngay trong `preparePreviewMarkup(...)`, xuất ra `<style data-od-tailwind-compiled="1" data-od-preview-style="1">` tĩnh và không đưa `<script>` của Tailwind runtime (cũng như không đưa bất kỳ `<script>` nào ở chế độ `sandbox=""`) vào `srcdoc`.
2. **Import Demo Blueprint trực tiếp trong Admin (`Appearance > Themes`):** Cơ chế `Package Limits` cố ý tách sạch gói theme thuần (`themes/<slug>/`) khỏi gói dữ liệu mẫu & ảnh seed (`blueprints/<slug>/`). Tuy nhiên Admin UI hiện chưa có luồng nạp `SiteBlueprintV1` (cả file đơn `blueprint.json` lẫn gói `.zip` kèm ảnh seed), buộc người dùng cuối phải chạy CLI hoặc gọi API thủ công. Giải pháp là bổ sung endpoint tải gói blueprint `.zip` có kiểm soát kích thước/bảo mật tại `POST /api/admin/blueprint/apply-zip` (đồng thời vá dứt điểm kẽ hở cleanup media khi fail giữa chừng & hoàn tác Storage Format 2 trong `storage/blueprint/`) kết hợp giao diện chuẩn [`ADMIN_UI_STYLE_A.md`](../contracts/ADMIN_UI_STYLE_A.md) trong `Appearance > Themes` với quy trình xem trước (`dry_run`) rồi xác nhận nạp (`apply`).

Phần mở rộng `core/*` blocks (`core/archive-loop`, `core/entry-field`, `core/countdown`, `core/contact-form`) và đánh giá route công khai `/studio` được giữ tách riêng sang **Đợt 3** để mỗi PR giữ đúng một ranh giới kiến trúc sạch.

---

## The Problem

1. **Mất CSS và lỗi console trong Studio Preview cho theme `"tailwind": "runtime"`:**
   - Ở `cms/crates/opendash-engine/src/content_render/document_integrations.rs#L63-L69` và `document_compose.rs#L54-L74`, mọi HTML render cho theme `"tailwind": "runtime"` hoặc có `<style type="text/tailwindcss">` đều gắn `<script src="/assets/opendash-tailwind-runtime.js?v=..."></script>`.
   - Trong `cms/admin/src/builder/BuilderPreviewFrame.tsx#L437`, iframe xem trước đặt `sandbox={interactive ? 'allow-scripts' : ''}`. Khi `interactive === false` (`sandbox=""`), `BuilderPreviewFrame.tsx#L114-L189` và `previewScriptBridge.ts#L14` vẫn giữ `<script src="/assets/opendash-tailwind-runtime.js">` trong DOM xuất ra `srcDoc`, dẫn tới:
     - Trình duyệt chặn thực thi script và phát sinh cảnh báo/lỗi console: *Blocked script execution in 'about:srcdoc' because the document's frame is sandboxed and the 'allow-scripts' permission is not set.*
     - Toàn bộ class Tailwind tiện ích trong theme `"tailwind": "runtime"` không được biên dịch, buộc tác giả theme phải viết CSS fallback thừa hoặc nhìn sai layout trong Studio.
   - Ở chế độ `interactive === true` (`sandbox="allow-scripts"`), `od-studio-swap` (`previewFrameBridge.ts#L196-L200`) chỉ thay thế `[data-od-preview-style]` và không kích hoạt tải lại `<script>` mới trong `<head>`, còn `<style type="text/tailwindcss">` chưa được biên dịch trước làm preview chớp nháy khi sửa props/tokens.
   - Ngoài ra, `cms/crates/opendash-server/src/routes/builder.rs#L112,#L122` hiện gắn `immutable` ngay cả khi `/assets/opendash-tailwind-runtime.js` được gọi không có `?v=`, và `cms/admin/vite.config.ts#L26` chưa proxy hai asset public runtime (`/assets/opendash-tailwind-runtime.js` và `/assets/opendash-blocks.js` kèm query `?v=...`).

2. **Thiếu luồng nạp Demo Blueprint (JSON & ZIP kèm ảnh seed) trong Admin UI & Lỗ hổng dọn dẹp trung gian:**
   - Hiện tại `cms/admin/src/features/themes/ThemesPanel.tsx#L390-L466` chỉ có `sample-import-box` dành cho manifest cũ gắn trong thư mục theme, không hỗ trợ nạp `SiteBlueprintV1` từ các theme tách blueprint độc lập (`blueprint.json` + ảnh seed).
   - Endpoint `POST /api/admin/blueprint/apply` (`cms/crates/opendash-server/src/routes/operations/blueprint.rs`) mới nhận JSON thuần và khóa `media[].file` (`cms/crates/opendash-engine/src/storage/blueprint/media.rs#L113-L124`), nên chưa có đường nhận `.zip` an toàn hay giao diện Style A xem trước tác động (`dry_run`) trước khi ghi đè (`upsert`).
   - Rà soát sâu mã nguồn còn phát hiện ba khoảng trống kỹ thuật cần vá cùng Đợt 2:
     - `cms/crates/opendash-engine/src/storage/blueprint/mod.rs#L73-L85` & `media.rs#L153-L304`: nếu `preflight_and_ingest_media` tạo xong ảnh `0..k` rồi lỗi ở ảnh `k+1`, nó trả `Err` sớm trước khi chạy `cleanup_unreferenced_media`, để lại bản ghi & file rác; đồng thời `MAX_BLUEPRINT_DECODED_BYTES` chưa cộng dồn cho `media[].file`.
     - `cms/crates/opendash-engine/src/storage/blueprint/mod.rs#L169-L253`: với Storage Layout Format 2, kích hoạt lại cùng `package_id` sẽ tăng `install_generation`, khiến `compensate_theme_selection_after_failed_tx` giữ `prev_rev` cũ bị trả `NotFound` nếu tx sau đó thất bại.
     - `cms/scripts/check-standards.py#L807-L816` chưa quét `routes/operations/blueprint.rs` trong CSRF mutation inventory; và `ThemesPanel.tsx` đang dài `585 LOC` (sát ngưỡng khóa `600 LOC`), cần tách `ThemeFunctionsSection.tsx` + cập nhật `cms/scripts/check-i18n-inventory.json`.

---

## Goals

1. **Zero Console Warnings & Pixel-Accurate Tailwind Preview trong Studio:**
   - Khi mở bất kỳ theme `"tailwind": "runtime"` hoặc tài liệu có `<style type="text/tailwindcss">` trong Studio (`sandbox=""` lẫn `sandbox="allow-scripts"`), CSS Tailwind v4 được biên dịch tĩnh phía cửa sổ cha và tiêm thẳng dạng `<style data-od-tailwind-compiled="1" data-od-preview-style="1">` trước `#od-theme-tokens`, `<link rel="stylesheet">` và mọi `<style>` khác.
   - Không có `<script>` nào tồn tại trong `srcdoc` khi `sandbox=""` (CSP `script-src 'none'`), không còn cảnh báo sandboxed script ở Console, không chớp trắng toàn khung khi CSS tác giả đang gõ dở có lỗi cú pháp, và hoạt động mượt qua mọi lần cập nhật trực tiếp (`od-studio-swap`).
2. **Không tăng dung lượng nhị phân trùng lặp:**
   - Tái sử dụng chính `opendash-tailwind-runtime.js` (nạp lazy ở cửa sổ Admin từ cùng origin với thuộc tính `data-od-compiler-only="1"` để không chạy `MutationObserver` lên Admin DOM), không nhúng thêm bản sao `tailwindcss` thứ hai vào Admin SPA bundle.
3. **Import Demo Blueprint trọn gói & an toàn trong `Admin > Appearance > Themes`:**
   - Hỗ trợ upload cả `blueprint.json` rời lẫn file nén `.zip` (`blueprint.json` + ảnh `.png`/`.jpg`/`.jpeg`/`.webp`) thông qua `POST /api/admin/blueprint/apply` và endpoint mới `POST /api/admin/blueprint/apply-zip` (kèm `?dry_run=true|false&mode=upsert|create_only`), kiểm tra Auth/CSRF/`Content-Type`/`Content-Length` và bung file giới hạn trước khi lấy `SiteCoordinator::admit_mutation()`.
   - Vá triệt để rò rỉ media trung gian & bồi hoàn `theme.activate` Format 2 khi `apply_blueprint` gặp lỗi giữa chừng.
   - Bắt buộc qua bước xem trước `dry_run` tự động trước khi bấm nạp thật, hiển thị đủ bộ đếm đối tượng, chế độ ghi, cảnh báo, lỗi xác thực từng trường (`422` `BlueprintFieldError[]`), và tự động làm mới i18n/CPT/locales/theme state trong Admin (`refreshBootstrap()` + `onBlueprintApplied()`).
4. **Tuân thủ 100% ranh giới kiến trúc, CSRF Audit & Style A:**
   - `0` SQL migration, `0` dependency ngoài mới, `0` SQL bên ngoài `cms/crates/opendash-engine/src/storage/`, mọi file `.ts`/`.tsx`/`.rs` đều `<= 600 LOC`, `check-standards.py` kiểm chứng CSRF cho cả `blueprint_apply` lẫn `blueprint_zip_apply`, và `check-i18n.mjs --strict` = `0` lỗi.

---

## Non-Goals

- Không triển khai các hạng mục **Đợt 3** (`core/archive-loop` taxonomy pills, `core/entry-field` formatters, `core/countdown`/`core/contact-form` label props, mở khóa route `/studio`).
- Không thay đổi định dạng lưu trữ `Theme Format V1` hoặc gộp `blueprint.json` / `seed-media/` vào file `.zip` phân phối theme thuần.
- Không nới lỏng sandbox `<iframe sandbox="">` sang `allow-same-origin` hay bật `script-src` cho arbitrary theme/inline scripts trong Studio preview.
- Không bổ sung endpoint mới cho `/api/v1/*` hay MCP trong PR này (vì `/api/v1/blueprint/apply` + MCP `blueprint_apply` đã hỗ trợ JSON + `data_base64` / `media_id` từ PR `#706`).
- Không hỗ trợ định dạng không an toàn hoặc ngoài danh sách ảnh cho phép trong blueprint `.zip` (cấm `.svg`, `.html`, `.js`, `.wasm`, symlink, dotfile ẩn, nested archive).

---

## Critical User Journeys (CUJs)

### CUJ-1: Tác giả theme `"tailwind": "runtime"` mở Studio xem trước & chỉnh Design Tokens (`sandbox=""`)
- **Given:** Site đang kích hoạt theme dùng `"tailwind": "runtime"` (ví dụ `aura-dental` hoặc `kien-architects`), chưa biên dịch sẵn CSS fallback riêng.
- **When:** Quản trị viên mở `#/studio` ở tab **Design Tokens** hoặc **Menus** (`BuilderPreviewFrame` chạy `interactive={false}`, tức `sandbox=""`) rồi đổi màu chính `--od-color-primary`.
- **Then:** Parent `preparePreviewMarkup` tải `${origin}/assets/opendash-tailwind-runtime.js?v=...` (same-origin) một lần với `data-od-compiler-only="1"`, quét class HTML + `<style type="text/tailwindcss">` của preview, biên dịch thành `<style data-od-tailwind-compiled="1" data-od-preview-style="1">` trước `#od-theme-tokens`/`<link>`/`<style>`. Khung preview hiển thị đúng lưới, khoảng cách, màu sắc Tailwind + màu token vừa đổi ngay ở paint đầu tiên; `srcDoc` chứa `0` thẻ `<script>` và Console có `0` lỗi/cảnh báo.

### CUJ-2: Biên tập viên kéo-thả & chỉnh block trong Studio (`sandbox="allow-scripts"` + `od-studio-swap`)
- **Given:** Quản trị viên đang sửa Template hoặc Page trong `#/studio` (`interactive={true}`, `sandbox="allow-scripts"`).
- **When:** Quản trị viên thêm hoặc đổi `class_name` Tailwind mới trên một block (ví dụ `md:grid-cols-3 gap-8`) khiến máy chủ trả về HTML preview mới.
- **Then:** `preparePreviewMarkup` tái sử dụng compiler đã cache (tách biệt hoàn toàn khỏi `runRebuild()`), nhúng `<style data-od-tailwind-compiled="1" data-od-preview-style="1">` vào HTML gửi qua `od-studio-swap`. `previewFrameBridge.ts` thay toàn bộ `[data-od-preview-style]` nguyên tử và không nhúng `/assets/opendash-tailwind-runtime.js` vào trong iframe; nếu `<style type="text/tailwindcss">` đang gõ dở có lỗi cú pháp, Studio chỉ log cảnh báo và giữ khung xem trước không bị xóa trắng.

### CUJ-3: Người dùng cài theme xong và nạp Demo Blueprint (`.zip` gồm `blueprint.json` + ảnh seed) ngay trên Admin UI
- **Given:** Quản trị viên đã cài & kích hoạt theme (ví dụ `aura-dental`) tại `#/appearance/themes` và đang có file `aura-dental-blueprint.zip` (chứa `blueprint.json` cùng `seed-media/img-01.webp`..`img-14.webp`, có hoặc không có thư mục bao gốc `<slug>/` hoặc file rác `__MACOSX/`).
- **When:** Quản trị viên chọn file `.zip` tại mục **Import demo blueprint** trên `#/appearance/themes`, xem kết quả `dry_run` tự động (chọn/đổi mode `upsert` / `create_only` sẽ tự động chạy lại `dry_run`), tick xác nhận nếu đang ở mode `upsert`, rồi bấm **Import demo blueprint**.
- **Then:** Máy chủ xác thực Admin + CSRF, kiểm tra `Content-Type` & `Content-Length <= 32 MiB` trước khi đọc body, giải nén giới hạn trong `spawn_blocking` vào `SitePaths::staging_dir()/blueprint-zip-<id>`, preflight xung đột/schema rồi mới lấy `SiteCoordinator::admit_mutation()` thực thi `apply_blueprint_with_options(assets_root = Some(staging_dir), ...)` và dọn sạch thư mục tạm. Admin cập nhật tức thì sidebar CPT/Taxonomies/Locales (`onBlueprintApplied()`), làm mới ngôn ngữ UI (`refreshBootstrap()`), và hiện link mở `#/studio` + `/`.

### CUJ-4: Xử lý an toàn khi upload file lỗi định dạng, sai cấu trúc hoặc không đủ quyền
- **Given:** Người dùng chọn một `.zip` chứa file `.html`/`.svg`/dotfile, vượt ngưỡng dung lượng (`> 32 MiB` ZIP / `> 48 MiB` bung / `> 8 MiB` per ảnh / `> 256` file), chứa path traversal `../` hoặc symlink, hoặc thiếu CSRF/không phải `Admin`.
- **When:** Yêu cầu được gửi tới `/api/admin/blueprint/apply-zip` hoặc `/api/admin/blueprint/apply`.
- **Then:** Máy chủ từ chối nguyên tử (`401`/`403`/`413`/`415`/`400`/`422`/`409`) mà không làm cạn kiệt `MutationLease` hay để lại file rác trong `staging_dir` hoặc ảnh mồ côi trong `uploads/`/`media_assets`; UI hiển thị thông báo bản địa hóa kèm chi tiết từng `{ path, message }` nếu là `422`.

---

## Technical Plan (Architecture)

### Luồng 1: Biên dịch Tailwind Tĩnh phía Parent cho `BuilderPreviewFrame`

```text
Server Preview HTML (/api/admin/studio/preview hoặc /api/admin/builder/.../preview)
  ▼
preparePreviewMarkup(html, signal, options)  [cms/admin/src/builder/BuilderPreviewFrame.tsx]
  ├── 1. collectAndStripPreviewScripts(parsed, resolvedOrigin)  [previewScriptBridge.ts]
  │      - Gỡ bỏ mọi <script> trong parsed Document
  │      - Nếu gặp /assets/opendash-tailwind-runtime.js(?v=...):
  │        gán usesTailwindRuntime = true & lưu tailwindRuntimeUrl (nếu cùng origin),
  │        KHÔNG đưa vào externalUrls / scriptSrcTokens (dù interactive = true hay false)
  │      - Nếu !options.interactive: KHÔNG giữ opendash-blocks.js; scriptTokens = [] -> script-src 'none'
  │      - Nếu options.interactive: cho phép /assets/opendash-blocks.js + BRIDGE_SCRIPT
  ├── 2. Tạo <head> / <body> (nếu thiếu)
  ├── 3. compilePreviewTailwindIfNeeded(parsed, collectedScripts, origin, signal)
  │      - Chạy khi collectedScripts.usesTailwindRuntime || có <style type="text/tailwindcss">
  │      - Thu thập và GỠ các <style type="text/tailwindcss"> (strip @import ["']tailwindcss["'][^;]*;)
  │      - Quét thuộc tính class="...": parsed.documentElement + MỌI phần tử con -> candidates[]
  │      - Tải lazy 1 lần qua shared non-abortable Promise (chỉ same-origin
  │        pathname === '/assets/opendash-tailwind-runtime.js', gắn data-od-compiler-only="1");
  │        nếu onerror: script.remove() + xóa cached Promise; race per-call AbortSignal có cleanup listener
  │      - Gọi window.__odTailwindRuntime.compileForMarkup(authorCssChunks, candidates)
  │        (LRU cache tối đa 4 sourceKey độc lập hoàn toàn với runRebuild())
  │      - Bắt lỗi biên dịch CSS tác giả (console.warn, KHÔNG ném lỗi xóa trắng preparedHtml)
  │      - Chèn <style data-od-tailwind-compiled="1" data-od-preview-style="1"> vào <head> TRƯỚC:
  │        style#od-theme-tokens, link[rel="stylesheet"], style:not([data-od-tailwind-compiled])
  ├── 4. Đánh dấu [data-od-preview-style="1"] trên style/link trong <head>, applyPreviewMediaRewrites(...)
  └── 5. Chèn CSP meta + gắn BRIDGE_SCRIPT & externalUrls CHỈ KHI options.interactive === true
```

#### Chi tiết hợp đồng kỹ thuật Luồng 1:
1. **Tách biệt trạng thái & LRU cache trong `cms/admin/src/public-tailwind-runtime/index.ts`:**
   - Tách helper dùng chung `stripTailwindImport(raw: string): string` khớp `@import\s+["']tailwindcss["'][^;]*;` (hỗ trợ cả `@import "tailwindcss" source(none);`).
   - Hàm `runRebuild()` cho trang public tiếp tục dùng `cachedCompiler` + `lastRenderedCss` như hiện tại.
   - Hàm mới `compileForMarkup(authorCssChunks: string[], candidates: string[]): Promise<string>` dùng map LRU riêng (tối đa `4` mục theo `sourceKey = hashText(sourceCss)`), coalescing đồng thời `Promise<CompiledResult>` cho cùng `sourceKey`, và trả về `compiled.build(candidates)` **không chạm** `cachedCompiler`, `document.head` hay `MutationObserver` của host Admin.
   - Đoạn khởi tạo ở cuối `index.ts` kiểm tra `const compilerOnly = typeof document !== 'undefined' && document.currentScript?.getAttribute('data-od-compiler-only') === '1';`: luôn gán `window.__odTailwindRuntime = { rebuild, compileForMarkup }`, và chỉ gọi `rebuild()` / `startObserver()` khi `!compilerOnly`.
   - Rebuild [`cms/crates/opendash-server/src/builtin_themes/opendash-tailwind-runtime.js`](../../cms/crates/opendash-server/src/builtin_themes/opendash-tailwind-runtime.js) qua `npm --prefix cms/admin run build:public-tailwind-runtime` (`< 350 KiB` gzip).
2. **Cache-Control an toàn trên [`cms/crates/opendash-server/src/routes/builder.rs`](../../cms/crates/opendash-server/src/routes/builder.rs#L96-L127):**
   - Bổ sung `RawQuery(raw_query): RawQuery` trong `serve_asset`: chỉ trả `Cache-Control: public, max-age=31536000, immutable` khi query có `v=<hash>`; khi thiếu `v=`, trả `Cache-Control: public, max-age=3600, must-revalidate` kèm `ETag` để fallback URL không bao giờ kẹt cache vĩnh viễn sau nâng cấp CMS.
   - [`cms/admin/vite.config.ts`](../../cms/admin/vite.config.ts#L26) bổ sung `assets/opendash-tailwind-runtime\.js(?:\?[^#]*)?|assets/opendash-blocks\.js(?:\?[^#]*)?` vào nhóm regex proxy `^/(...|...)$` để `:5173` proxy chuẩn cả khi có `?v=...`.
3. **Thứ tự DOM & tương thích test trong `previewScriptBridge.ts` + `BuilderPreviewFrame.tsx`:**
   - `collectAndStripPreviewScripts(parsed, resolvedOrigin, options?: { allowBlocksRuntime?: boolean })` giữ tương thích gọi 2 tham số (`test-studio-ux.mjs#L685`). Mặc định vẫn thu thập `opendash-blocks.js` vào `externalUrls` (khi `options?.allowBlocksRuntime !== false`) nhưng **luôn** tách `/assets/opendash-tailwind-runtime.js*` sang `usesTailwindRuntime = true` + `tailwindRuntimeUrl`.
   - Ở `BuilderPreviewFrame.tsx`: khi `!options.interactive`, gọi `collectAndStripPreviewScripts(parsed, resolvedOrigin, { allowBlocksRuntime: false })`, đặt `scriptTokens = []` (tạo `'none'` -> `script-src 'none'`), và chỉ gọi `appendCollectedPreviewScripts` khi `options.interactive === true`.

---

### Luồng 2: Endpoint Nạp Blueprint `.zip`, Vá Rollback Media/Theme & Giao diện Admin Style A

```text
[Admin Appearance > Themes]  (ThemeBlueprintImportSection.tsx)
   │  Chọn .json (<= 16 MiB) hoặc .zip (<= 32 MiB), tự reset e.target.value = ''
   ▼
Tự động gọi Preview (dry_run=true, mode=upsert|create_only)
   ├── .json ──▶ POST /api/admin/blueprint/apply?dry_run=true&mode=...  (Content-Type: application/json)
   └── .zip  ──▶ POST /api/admin/blueprint/apply-zip?dry_run=true&mode=...  (Content-Type: application/zip)
                    │
                    ▼ [routes/operations/blueprint_zip.rs]
                    │  1. KHÔNG đặt AdmittedMutation/HostBytes làm extractor chạy trước auth!
                    │     Trong handler: require_admin_with_csrf(&headers, &state.db).await
                    │     -> check is_valid_zip_content_type(..., false) (415)
                    │     -> check Content-Length <= 32 MiB (413)
                    │     -> read body giới hạn 32 MiB
                    │  2. Semaphore(2) + spawn_blocking extract_blueprint_zip_to_staging:
                    │     - open_bounded_zip (<=32 MiB, reject duplicate central dir)
                    │     - cap raw archive.len() <= 2048
                    │     - reject symlinks (0o120000) & non-empty dirs TRƯỚC filter OS metadata
                    │     - bỏ qua __MACOSX/*, ._*, .DS_Store, Thumbs.db, desktop.ini
                    │     - bỏ qua safe empty dirs; validate_theme_relative_path + cấm dotfile
                    │     - unwrap tối đa 1 common root dir; check case-insensitive duplicates
                    │     - allowlist: đúng 1 blueprint.json (<=4 MiB) ở root logic +
                    │       png/jpg/jpeg/webp (<= 8 MiB / ảnh, <= 256 files, <= 48 MiB bung, <= 100x)
                    │     - dọn thư mục cũ (>1h) trong SitePaths::staging_dir() & giải nén qua
                    │       ensure_private_directory_tree + ensure_no_reparse_or_symlink
                    │  3. Parse SiteBlueprintV1 + nếu !dry_run mới gọi state.coordinator.admit_mutation()
                    │  4. Gọi apply_blueprint_with_options(assets_root = Some(staging_dir), ...)
                    │  5. Xóa staging dir tường minh trên blocking thread (cộng Drop guard phòng panic)
                    │  6. Nếu !dry_run thành công: finalize_blueprint_http_apply(&state, &blueprint)
```

#### Chi tiết hợp đồng kỹ thuật Luồng 2:
1. **Kiểm tra an toàn & Bồi hoàn trên `cms/crates/opendash-engine/src/storage/blueprint/` (`mod.rs`, `media.rs`, `preflight.rs`):**
   - Trong `media::preflight_and_ingest_media`:
     - Tính tổng dung lượng bung/đọc `cumulative_decoded_bytes` cho **cả** `item.file` (`<= 48 MiB` cho blueprint ZIP / `--assets-dir`, mỗi ảnh `<= crate::media::MAX_MEDIA_BYTES = 8 MiB`) lẫn `item.data_base64` (`<= 16 MiB`), tách pha đọc + validate toàn bộ danh sách ảnh và chạy read-only conflict preflight (`prepare_blueprint_preflight_in_conn`) **trước** khi lưu các ảnh mới vào `media_assets` + `uploads/`.
     - Nếu xảy ra lỗi giữa vòng lặp lưu ảnh (`media.rs#L276-L304`), tự động gọi `cleanup_unreferenced_media` cho các `out.created_ids` đã tạo trước khi trả `Err`.
   - Trong `mod.rs`:
     - Chạy read-only `preflight` (gồm kiểm tra theme manifest + `prepare_blueprint_preflight_in_conn` cho `CreateOnly` conflicts) **trước** khi gọi `activate_folder_theme`.
     - Trong `compensate_theme_selection_after_failed_tx`: nếu `activate_revision(db, themes_root, &prev_rev, post_ver)` trả `Ok(RevisionActivationOutcome::NotFound)` và `prev_tid` là `Some(tid)` (do Format 2 nâng `install_generation` lên số mới khi re-activate cùng `package_id`), tra `runtime_theme_revisions` / kích hoạt lại bản hiện tại theo `tid` và ghi cảnh báo rõ ràng nếu khôi phục thất bại.
     - Làm rõ ranh giới nguyên tử trong tài liệu: `apply_blueprint` sử dụng **bồi hoàn có kiểm soát** quanh `activate_folder_theme` + media ingest, còn toàn bộ ghi dữ liệu cấu trúc/content/menu/permalinks/FTS5 trong `apply_blueprint_tx` chạy trọn vẹn trong **1 SQLite `BEGIN IMMEDIATE` transaction**.
2. **Định tuyến, CSRF & Bản địa hóa (`blueprint.rs`, `blueprint_zip.rs`, `check-standards.py`, `M8_WRITER_INVENTORY.md`):**
   - Trích `pub(super) fn blueprint_apply_error_response(err: BlueprintApplyError) -> Response` dùng chung giữa `blueprint.rs` và `blueprint_zip.rs`.
   - Bảng mã HTTP cho `/api/admin/blueprint/apply-zip`:
     - `401`/`403` từ `require_admin_with_csrf`;
     - `415` khi `Content-Type` không đạt `is_valid_zip_content_type(content_type, false)` (hỗ trợ `application/zip`, `application/x-zip-compressed`, `application/octet-stream`, `; charset=...` từ trình duyệt Windows/CLI);
     - `413` khi vượt `32 MiB` ZIP / `48 MiB` bung / `8 MiB` per ảnh / `4 MiB` `blueprint.json` / `256` files / `100x` ratio;
     - `400` khi ZIP hỏng, trùng central-directory, traversal, symlink, dotfile, >1 thư mục bao gốc, thiếu/trùng `blueprint.json`, đuôi file ngoài allowlist, hoặc JSON sai cú pháp;
     - `422` / `409` / `500` qua `blueprint_apply_error_response`.
   - Đăng ký toàn bộ chuỗi thông báo mới vào [`cms/l10n/error_codes.json`](../../cms/l10n/error_codes.json), [`cms/l10n/opendash.pot`](../../cms/l10n/opendash.pot), [`cms/l10n/vi.po`](../../cms/l10n/vi.po) (không dùng chuỗi nội suy trôi về `UNKNOWN_ERROR_CODE`).
   - Thêm `'routes/operations/blueprint.rs'` vào `router_files` trong [`cms/scripts/check-standards.py`](../../cms/scripts/check-standards.py#L807-L811) và dùng đường dẫn đầy đủ `crate::routes::operations::blueprint::blueprint_apply_handler` + `crate::routes::operations::blueprint_zip::blueprint_zip_apply_handler` trong `blueprint::router()` để `check-standards.py` audit trực tiếp cả 2 route là `direct_guarded`. Cập nhật [`docs/contracts/M8_WRITER_INVENTORY.md`](../../docs/contracts/M8_WRITER_INVENTORY.md) cho quy trình `admit_mutation()` hậu extract của `/api/admin/blueprint/apply-zip`.
3. **Giao diện Style A & Trạng thái Admin (`api/blueprint.ts`, `ThemeFunctionsSection.tsx`, `ThemeBlueprintImportSection.tsx`, `ThemesPanel.tsx`, `App.tsx`, `check-i18n-inventory.json`):**
   - `ThemesPanel.tsx` tách `ThemeFunctionsSection.tsx` (`{ csrfToken, devTheme, reloadEpoch, onApiError }`), giữ `ThemesPanel.tsx` `<= 520 LOC` và giữ nguyên `data-testid="sample-import-box"` cùng `data-testid="theme-v1-revisions"`.
   - `ThemeBlueprintImportSection.tsx` (`{ csrfToken, activeThemeId, onBlueprintApplied, onApiError }`) đặt tại `mode === 'list'` của `ThemesPanel.tsx` (kèm link gợi ý `#/appearance/themes` sau khi install+activate ở `mode === 'install'`):
     - Dùng `<AdminSubPanel>`, `<UploadFileButton accept=".json,.zip,application/json,application/zip,application/x-zip-compressed">`, `<AdminButton>`, `<AdminBadge>`, `<AdminAlert>`, `ADMIN_CONTROL_CLASS` cho `<select>`, `ADMIN_CHECKBOX_CLASS` cho checkbox xác nhận (`upsert`).
     - Reset `e.target.value = ''` sau khi chọn file để có thể chọn lại cùng tên file đã sửa; đổi `mode` (`upsert` / `create_only`) khi đã có file sẽ tự chạy lại `dry_run=true` và bỏ tick xác nhận cũ.
     - API client `cms/admin/src/api/blueprint.ts` (re-export trong `api/index.ts`): gửi `contentType: 'application/zip'` nếu `.name.toLowerCase().endsWith('.zip')` (kể cả khi trình duyệt Windows trả `file.type === ""`) hoặc `contentType: 'application/json'` cho `.json`, truyền `oversizeErrorMessage`, và parse chuẩn `err.details?.field_errors` (mảng `{ path, message }` tối đa 100 dòng).
     - Không đưa biểu thức `metadata-sink` / template string vi phạm `i18n-inventory.mjs` vào JSX trong `ThemeBlueprintImportSection.tsx`; đồng bộ mã SHA-256 của `{log.message}` trong `cms/scripts/check-i18n-inventory.json` cho `ThemeFunctionsSection.tsx`.
     - Trong [`cms/admin/src/App.tsx`](../../cms/admin/src/App.tsx#L673-L681), truyền `onBlueprintApplied={() => { setThemeRevision(v => v + 1); void Promise.all([loadCptTypes(), loadLocales(), loadPluginPages()]); }}` vào `ThemesPanel` và gọi `await refreshBootstrap()` trong `ThemeBlueprintImportSection` khi apply thành công.

---

## Alternatives Considered

1. **Đưa `tailwindcss` npm compiler trực tiếp vào Admin SPA bundle chính:** Làm phình binary `opendash` với hai bản sao compiler ~85 KiB gzip và tăng chi phí parse JS trên mọi màn hình Admin không dùng Studio.
2. **Nới `<iframe sandbox="allow-scripts allow-same-origin">` cho Studio preview:** Phá vỡ ranh giới origin đục của Canvas Preview, cho phép HTML/CSS preview đọc cookie phiên hoặc truy cập `window.parent`.
3. **Biên dịch Tailwind trên backend Rust qua tiến trình Node phụ:** Phá vỡ bất biến binary đơn lẻ không phụ thuộc Node lúc vận hành và làm chậm từng phím gõ trong Studio.
4. **Dùng `multipart/form-data` mới cho `/api/admin/blueprint/apply-zip`:** Trái với chuẩn raw `application/zip` của `POST /api/admin/themes` (`api/themes.ts#L90-L98`) và `POST /api/admin/operations/restore-uploads` (`routes/operations/mod.rs`), tăng phức tạp không cần thiết.

---

## Non-Functional Requirements

- **Security:** Giữ nguyên `sandbox=""` (CSP `script-src 'none'`) và `sandbox="allow-scripts"` (không `allow-same-origin`); parent compiler chỉ tải same-origin `/assets/opendash-tailwind-runtime.js`; `/api/admin/blueprint/apply-zip` xác thực Admin + CSRF + `Content-Type` + `Content-Length` trước khi đọc body, siết giới hạn ZIP/symlink/dotfile/traversal/allowlist/concurrency `Semaphore(2)`, chỉ lấy `MutationLease` khi `!dry_run`, và dọn staging directory qua explicit blocking cleanup + `Drop` panic guard + quét file cũ `> 1h`.
- **Performance:** LRU 4 entries tách biệt hoàn toàn với `runRebuild()` giúp mọi lượt sửa đổi tiếp theo chỉ gọi `compiled.build(candidates)` mất vài mili-giây; tải script compiler 1 lần duy nhất mỗi phiên Studio.
- **Data Safety & Compensating Rollback:** Admin UI bắt buộc chạy `dry_run=true` tự động trước khi áp dụng thật (`dry_run=false`). Trong `storage/blueprint/`, các kiểm tra xung đột (`CreateOnly`/refs/media bounds) chạy trước khi chạm theme selection; nếu lỗi phát sinh trong pha nạp ảnh hoặc `apply_blueprint_tx`, hệ thống tự dọn `created_ids` qua `cleanup_unreferenced_media` và khôi phục `theme_active_selection` (gồm trường hợp Format 2 re-activation), còn toàn bộ ghi cấu trúc/nội dung/permalinks/FTS5 trong `apply_blueprint_tx` chạy nguyên tử trong 1 `BEGIN IMMEDIATE` SQLite transaction.

---

## Detailed Implementation Plan

### Target Files to Create/Modify

| File | Hành động | Vai trò & API / Ký hiệu chính |
| --- | --- | --- |
| `cms/admin/src/public-tailwind-runtime/index.ts` | Sửa | Tách `stripTailwindImport`, LRU cache (tối đa 4 `sourceKey`, coalescing promise) tách khỏi `runRebuild()`, thêm `compileForMarkup(authorCssChunks, candidates)` trên `window.__odTailwindRuntime`, hỗ trợ `data-od-compiler-only="1"` |
| `cms/crates/opendash-server/src/builtin_themes/opendash-tailwind-runtime.js` | Cập nhật artifact | Biên dịch lại qua `npm --prefix cms/admin run build:public-tailwind-runtime` (`< 350 KiB` gzip) |
| `cms/crates/opendash-server/src/routes/builder.rs` | Sửa | Dùng `RawQuery` trong `serve_asset` cho `opendash-tailwind-runtime.js`: chỉ gắn `immutable` khi có `?v=`, ngược lại dùng `public, max-age=3600, must-revalidate` + `ETag` |
| `cms/admin/src/builder/previewScriptBridge.ts` | Sửa | Bổ sung `usesTailwindRuntime`, `tailwindRuntimeUrl` và `options?: { allowBlocksRuntime?: boolean }` tương thích gọi 2 tham số; luôn gỡ `/assets/opendash-tailwind-runtime.js*` khỏi danh sách chạy trong iframe |
| `cms/admin/src/builder/previewTailwindCompiler.ts` | Tạo mới (`<= 180 LOC`) | `hasTailwindRuntimeStyleTags`, `extractPreviewClassCandidates`, `compilePreviewTailwindIfNeeded`: same-origin validation, singleton load Promise (xóa + `script.remove()` onerror), per-call `AbortSignal` cleanup, catch lỗi CSS không xóa trắng preview, chèn `<style data-od-tailwind-compiled="1">` trước `style#od-theme-tokens, link[rel="stylesheet"], style:not([data-od-tailwind-compiled])` |
| `cms/admin/src/builder/BuilderPreviewFrame.tsx` | Sửa | Tạo `head`/`body` xong gọi `compilePreviewTailwindIfNeeded` trước tagging `data-od-preview-style="1"`; khi `!interactive` bỏ `opendash-blocks.js` & `appendCollectedPreviewScripts`, ép `script-src 'none'` |
| `cms/admin/vite.config.ts` | Sửa | Proxy `assets/opendash-tailwind-runtime\.js(?:\?[^#]*)?\|assets/opendash-blocks\.js(?:\?[^#]*)?` trên Vite dev/preview server |
| `cms/crates/opendash-engine/src/storage/blueprint/{mod.rs,media.rs,preflight.rs}` | Sửa | Preflight xung đột + decode/bounds check trước khi lưu media, cleanup `out.created_ids` khi lỗi giữa vòng lặp `media.rs`, `MAX_BLUEPRINT_FILE_BYTES = 48 MiB` cho `item.file`, và sửa rollback Format 2 `NotFound` trong `compensate_theme_selection_after_failed_tx` |
| `cms/crates/opendash-server/src/routes/operations/blueprint_zip.rs` | Tạo mới (`<= 300 LOC`) | `extract_blueprint_zip_to_staging`, `TempStagingDirGuard` + sweep thư mục cũ, handler streaming auth/CSRF/`Content-Type`/`Content-Length` trước khi đọc body & dùng `Semaphore(2)` + `admit_mutation()` chỉ cho `!dry_run` |
| `cms/crates/opendash-server/src/routes/operations/blueprint.rs` & `mod.rs` | Sửa | Tách `pub(super) fn blueprint_apply_error_response`, dùng đường dẫn đầy đủ trong `blueprint::router()`, mount `/api/admin/blueprint/apply-zip`, khai báo `pub(crate) mod blueprint_zip;` |
| `cms/scripts/check-standards.py` & `docs/contracts/M8_WRITER_INVENTORY.md` | Sửa | Thêm `'routes/operations/blueprint.rs'` vào `router_files` CSRF audit & cập nhật contract `admit_mutation()` của `/api/admin/blueprint/apply-zip` |
| `cms/l10n/{error_codes.json,opendash.pot,vi.po}` | Sửa | Đăng ký đủ mã lỗi ZIP/blueprint + toàn bộ chuỗi UI Đợt 2 song ngữ En/Vi |
| `cms/admin/src/api/{blueprint.ts,index.ts}` | Tạo mới / Sửa | `applyBlueprintJson`, `applyBlueprintZip`, `extractBlueprintErrorDetails` (`413` oversize message + bounded `BlueprintFieldError[]`) |
| `cms/admin/src/features/themes/{ThemeFunctionsSection.tsx,ThemeBlueprintImportSection.tsx,ThemesPanel.tsx}` | Tạo mới / Sửa | Tách `ThemeFunctionsSection.tsx` (`<= 180 LOC`), tạo `ThemeBlueprintImportSection.tsx` chuẩn Style A (`<= 300 LOC`), giữ `ThemesPanel.tsx` `<= 520 LOC` |
| `cms/admin/src/App.tsx` & `cms/scripts/check-i18n-inventory.json` | Sửa | Truyền `onBlueprintApplied` làm mới `loadCptTypes`/`loadLocales`/`loadPluginPages` + cập nhật SHA-256 entry `{log.message}` sang `ThemeFunctionsSection.tsx` |
| `cms/admin/scripts/test-studio-ux.mjs` | Sửa | Unit tests `usesTailwindRuntime`, 2-arg backcompat, `sandbox=""` (`script-src 'none'`, `0` `<script>`), `compilePreviewTailwindIfNeeded` chèn đúng vị trí & không blank khi compile throw |
| `cms/crates/opendash-server/tests/ops.rs` & `ops/blueprint_zip_import.rs` | Sửa / Tạo mới | Integration tests `.zip` phẳng + `<folder>/` + `__MACOSX/`, `seed-media/`, auth/CSRF/`415`/`413`/traversal/symlink/dotfile/`.svg`, rollback media/theme không rò rỉ, và dọn sạch `staging_dir` |
| `cms/scripts/studio_tailwind_and_blueprint_import_e2e.py` | Tạo mới (`<= 280 LOC`) | Chrome E2E trên `aura-dental` (hoặc fixture fallback via `--theme-dir`/`--blueprint-dir`): install theme + import `.zip` qua Admin UI, kiểm `dry_run` + `create_only` + `422` + `cms_locale` switch, mở Studio cả `sandbox=""` và `sandbox="allow-scripts"` (`1440×900`, `390×844`) với `0` console error/warning |

---

### Slice S01: Biên dịch Tailwind Tĩnh phía Parent cho Studio `about:srcdoc` Preview

- **Dependencies:** None (tra cứu `modern-web-guidance` cho client JS DOM/CSP/sanitization trước khi code).
- **File Ownership:**
  - `cms/admin/src/public-tailwind-runtime/index.ts`
  - `cms/crates/opendash-server/src/builtin_themes/opendash-tailwind-runtime.js`
  - `cms/crates/opendash-server/src/routes/builder.rs`
  - `cms/admin/src/builder/previewScriptBridge.ts`
  - `cms/admin/src/builder/previewTailwindCompiler.ts`
  - `cms/admin/src/builder/BuilderPreviewFrame.tsx`
  - `cms/admin/vite.config.ts`
- **Acceptance Criteria:**
  - [ ] `compileForMarkup(authorCssChunks, candidates)` dùng LRU cache (tối đa 4 entries) tách biệt với `runRebuild()`, dải `@import` hỗ trợ `source(...)`, và `data-od-compiler-only="1"` không mutate Admin DOM.
  - [ ] `BuilderPreviewFrame` biên dịch Tailwind CSS phía parent cho cả `interactive=false` (`sandbox=""`, CSP `script-src 'none'`, `0` `<script>`) lẫn `interactive=true` (`sandbox="allow-scripts"`, giữ đồng bộ qua `od-studio-swap`), chèn `<style data-od-tailwind-compiled="1" data-od-preview-style="1">` trước `style#od-theme-tokens, link[rel="stylesheet"], style:not([data-od-tailwind-compiled])` và không xóa trắng canvas khi compile throw.
  - [ ] `routes/builder.rs` chỉ gắn `immutable` khi `/assets/opendash-tailwind-runtime.js` có `?v=`; `vite.config.ts` proxy chuẩn cả hai runtime assets kèm query string.
  - [ ] Bundle `opendash-tailwind-runtime.js` đạt chuẩn `< 350 KiB` gzip.
- **Rollback:** Khôi phục lại 6 file S01 đã sửa và xóa `previewTailwindCompiler.ts`.

---

### Slice S02: Endpoint Bảo mật Upload `.zip`, Vá Media/Theme Rollback & CSRF Audit

- **Dependencies:** None (song song độc lập với S01).
- **File Ownership:**
  - `cms/crates/opendash-engine/src/storage/blueprint/mod.rs`
  - `cms/crates/opendash-engine/src/storage/blueprint/media.rs`
  - `cms/crates/opendash-engine/src/storage/blueprint/preflight.rs`
  - `cms/crates/opendash-server/src/routes/operations/blueprint_zip.rs`
  - `cms/crates/opendash-server/src/routes/operations/blueprint.rs`
  - `cms/crates/opendash-server/src/routes/operations/mod.rs`
  - `cms/scripts/check-standards.py`
  - `docs/contracts/M8_WRITER_INVENTORY.md`
  - `cms/l10n/error_codes.json`
  - `cms/l10n/opendash.pot`
  - `cms/l10n/vi.po`
- **Acceptance Criteria:**
  - [ ] `storage/blueprint` preflight xung đột trước khi sửa theme/media, giới hạn `48 MiB` tổng cho `item.file`, dọn `created_ids` nếu lỗi giữa vòng lặp media ingest, và khôi phục an toàn `theme_active_selection` Format 2.
  - [ ] `POST /api/admin/blueprint/apply-zip` kiểm tra `require_admin_with_csrf`, `is_valid_zip_content_type(..., false)` (`415`), `Content-Length <= 32 MiB` (`413`) trước khi đọc stream/nhả `Semaphore(2)`/`spawn_blocking`, xử lý đúng `0o120000` symlink, `__MACOSX/` & `._*`, dotfile, 1 thư mục gốc chung, allowlist + `MAX_MEDIA_BYTES = 8 MiB`/ảnh + `48 MiB` bung, dọn `SitePaths::staging_dir()` an toàn và chỉ gọi `admit_mutation()` khi `!dry_run`.
  - [ ] `check-standards.py` PASS kiểm tra CSRF cho cả `blueprint_apply_handler` và `blueprint_zip_apply_handler`; `check-i18n.mjs --strict` = `0` lỗi với toàn bộ mã lỗi ZIP đăng ký trong `error_codes.json`.
- **Rollback:** Khôi phục `storage/blueprint/`, `routes/operations/`, `check-standards.py`, `M8_WRITER_INVENTORY.md`, `l10n/`, và xóa `blueprint_zip.rs`.

---

### Slice S03: Giao diện Style A "Import Demo Blueprint" trên Admin Appearance

- **Dependencies:** `S02` (endpoint `/api/admin/blueprint/apply-zip`).
- **File Ownership:**
  - `cms/admin/src/api/blueprint.ts`
  - `cms/admin/src/api/index.ts`
  - `cms/admin/src/features/themes/ThemeFunctionsSection.tsx`
  - `cms/admin/src/features/themes/ThemeBlueprintImportSection.tsx`
  - `cms/admin/src/features/themes/ThemesPanel.tsx`
  - `cms/admin/src/App.tsx`
  - `cms/scripts/check-i18n-inventory.json`
  - `cms/l10n/opendash.pot`
  - `cms/l10n/vi.po`
- **Acceptance Criteria:**
  - [ ] `ThemesPanel.tsx` giảm xuống `<= 520 LOC`; mọi file mới/sửa `<= 600 LOC` và vượt qua `check_admin_style_a.py` + `check-i18n.mjs --strict` (bao gồm cập nhật `check-i18n-inventory.json`).
  - [ ] Chọn file `.json` hoặc `.zip` (và đổi `mode` sau khi chọn file) tự động chạy `dry_run=true`, hiển thị rõ breakdown, `warnings`, bảng lỗi `422` `BlueprintFieldError[]`, nút tick xác nhận cho `upsert`, và reset `e.target.value = ''`.
  - [ ] Áp dụng thành công kích hoạt `refreshBootstrap()` + `onBlueprintApplied()` (tự cập nhật CPT/Taxonomies/Locales trên sidebar Admin) và hiển thị link `#/studio` + `/` sạch trên `1440×900` và `390×844` (`0` tràn ngang).
- **Rollback:** Khôi phục `ThemesPanel.tsx`, `App.tsx`, `api/index.ts`, `check-i18n-inventory.json`, `l10n/` và xóa `api/blueprint.ts`, `ThemeFunctionsSection.tsx`, `ThemeBlueprintImportSection.tsx`.

---

### Slice S04: Kiểm thử Unit, Integration & E2E Theme Thật trên Trình duyệt

- **Dependencies:** `S01`, `S02`, `S03`.
- **File Ownership:**
  - `cms/admin/scripts/test-studio-ux.mjs`
  - `cms/crates/opendash-server/tests/ops.rs`
  - `cms/crates/opendash-server/tests/ops/blueprint_zip_import.rs`
  - `cms/scripts/studio_tailwind_and_blueprint_import_e2e.py`
- **Acceptance Criteria:**
  - [ ] `test-studio-ux.mjs` kiểm chứng đầy đủ S01 (`sandbox=""` zero `<script>`, thứ tự `<style data-od-tailwind-compiled="1">`, non-blanking on compile error, 2-arg backcompat).
  - [ ] `ops::blueprint_zip_import` kiểm chứng `.zip` phẳng/thư mục con/`__MACOSX/`, `seed-media/`, CSRF/Admin/`415`/`413`/traversal/symlink/dotfile/`.svg`, rollback không rò rỉ media hay theme selection, và `staging_dir` sạch rác.
  - [ ] Chrome E2E `studio_tailwind_and_blueprint_import_e2e.py` (chạy trên `aura-dental` hoặc built-in fallback) kiểm chứng UI import `.zip`, `422`, `create_only`, đổi `cms_locale`, và Studio `sandbox=""` + `sandbox="allow-scripts"` ở `1440×900` + `390×844` với `0` console error/warning và `0` tràn ngang.
- **Rollback:** Xóa file test mới và revert `test-studio-ux.mjs` / `tests/ops.rs`.

---

### Verification Plan

Sau khi triển khai đủ `S01..S04` (chỉ chạy Tầng 0 `run-tests.py --check` + `npm --prefix cms/admin run typecheck` giữa các Slice trung gian):

1. **Tầng 1 Tĩnh, Build & Chuẩn kiến trúc:**
   - `python cms/scripts/check-tier1-fast.py`
   - `npm --prefix cms/admin run build:public-tailwind-runtime`
   - `npm --prefix cms/admin run typecheck`
   - `npm --prefix cms/admin run build`
2. **Unit & Integration Tests đầy đủ phạm vi (cả Admin Preview/Blocks & Rust Builder/Theme/Ops):**
   - `npm --prefix cms/admin run test:studio-ux`
   - `npm --prefix cms/admin run test:media-preview`
   - `npm --prefix cms/admin run test:public-blocks`
   - `npm --prefix cms/admin run test:studio-components`
   - `npm --prefix cms/admin run test:nav`
   - `python cms/scripts/run-tests.py --group builder,theme,ops`
3. **Browser E2E (Real Chromium Playwright với Showcase Theme thật):**
   - `python cms/scripts/studio_tailwind_and_blueprint_import_e2e.py --theme-dir ../opendash-themes/themes/aura-dental --blueprint-dir ../opendash-themes/blueprints/aura-dental` (và chế độ fallback không cần `../opendash-themes/`).

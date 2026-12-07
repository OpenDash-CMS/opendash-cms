# Goldfish Review Report — `studio-tailwind-and-blueprint-import` (Đợt 2)

- **Design Spec:** `docs/designs/studio-tailwind-and-blueprint-import.md` (`Status: Draft`)
- **Review Date:** 2026-12-07
- **Baseline SHA:** `e496d218`
- **Reviewers:** `egm-design` (Design & Security Critic), `egm-implementation-readiness` (Implementation Readiness Auditor), `egm-structural` (Structural & Formatting Validator)

---

## Round 1 Summary & Disposition

| Severity | Found | Status | Key Resolutions Applied to Spec |
| --- | --- | --- | --- |
| **Blocker** | `6` | Resolved | 1) Chạy `prepare_blueprint_preflight_in_conn` & kiểm dung lượng `48 MiB` trước khi lưu ảnh mới, đồng thời gọi `cleanup_unreferenced_media` ngay khi lỗi giữa vòng lặp `media.rs`. 2) Sửa `compensate_theme_selection_after_failed_tx` cho Format 2 (re-activation đổi `install_generation` làm `prev_rev` trả `NotFound`) & làm rõ ranh giới compensating rollback trong `NFR`. 3) Thêm `'routes/operations/blueprint.rs'` vào `router_files` của `check-standards.py` với handler path đầy đủ để CSRF audit quét cả `/apply` & `/apply-zip`. 4) Sửa regex proxy trong `vite.config.ts` từ trailing `$` sang `(?:\?[^#]*)?` để khớp `?v=<hash>`. 5) Thêm `cms/scripts/check-i18n-inventory.json` cập nhật hash SHA-256 cho `ThemeFunctionsSection.tsx`. 6) Chuẩn hóa thứ tự giải nén `.zip`: từ chối symlink & directory size>0 rồi mới lọc `__MACOSX/` & `._*` trước kiểm tra đường dẫn và common root. |
| **Major** | `11` | Resolved | 1) Streaming body + `require_admin_with_csrf` + `is_valid_zip_content_type(..., false)` + `Content-Length <= 32 MiB` trước khi giải nén (`Semaphore(2)`), chỉ gọi `admit_mutation()` khi `!dry_run`. 2) Giới hạn `archive.len() <= 2048`, `MAX_MEDIA_BYTES = 8 MiB`/ảnh, cấm dotfile, dùng `ensure_private_directory_tree` + explicit async/blocking cleanup + `Drop` + dọn thư mục cũ `> 1h`. 3) Khai báo đủ `core_json_error`, `blueprint_apply_error_response`, HTTP status `415`/`413`/`400`/`422`/`409`/`500` và đăng ký `error_codes.json`. 4) Neo `<style data-od-tailwind-compiled="1">` trước `style#od-theme-tokens, link[rel="stylesheet"], style:not([data-od-tailwind-compiled])`; `routes/builder.rs` chỉ gắn `immutable` khi có `?v=`. 5) Tách LRU 4 entries trong `compileForMarkup` khỏi `runRebuild()`, giữ `script-src 'none'` + 0 `<script>` ở `sandbox=""`, fallback không xóa trắng preview khi compile CSS throw, shared load Promise + per-call `AbortSignal` cleanup. 6) Định rõ props `ThemeFunctionsSection` / `ThemeBlueprintImportSection`, mode-switch auto re-dry-run, `App.tsx` `onBlueprintApplied`, và mở rộng `Verification Plan` sang `builder,theme,ops` + `test:media-preview`/`test:public-blocks`/`test:studio-components` + fallback fixture trong E2E. |
| **Minor** | `7` | Resolved | Đồng nhất thoát `\` trong Markdown (`vite.config.ts`), bổ sung danh sách file vào `SITEMAP.md`, reset `e.target.value = ''` trên `UploadFileButton`, bounded parse `field_errors` & re-export `api/index.ts`. |

**Post-Resolution Status:** **0 Blocker / 0 Major remaining** — Spec sẵn sàng cho Bước 3–4 (Owner duyệt hướng).

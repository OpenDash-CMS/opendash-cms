# Goldfish Review Report — Spec B (`theme-builder-ergonomics-and-seed.md`)

- **Spec Under Review:** [theme-builder-ergonomics-and-seed.md](../../theme-builder-ergonomics-and-seed.md)
- **Baseline Reviewed:** `ae74987b7` (trước khi chỉnh sửa theo phản biện) trên nhánh `feat/theme-builder-ergonomics-and-seed`
- **Baseline Sau Khi Sửa:** Đã chốt vào bản cập nhật `Draft` ngày `2026-12-04`
- **Reviewers (Round 1):**
  - `egm-design` (Design & Security Critic — hoàn tất đầy đủ)
  - `egm-structural` (Structural Validator — hoàn tất đầy đủ)
  - `egm-codebase-details` & `egm-implementation-readiness` (gặp giới hạn quota `429 RESOURCE_EXHAUSTED` ở bước tổng hợp cuối sau khi đã tra cứu và ghi nhận toàn bộ dữ liệu đối chiếu mã nguồn trong transcript; các phát hiện kỹ thuật trùng khớp được Elephant kiểm chứng trực tiếp trên mã nguồn worktree trước khi đưa vào bản sửa)

---

## Tóm tắt Kết quả Round 1 → Đã Xử lý

| Nhóm | Blocker | Major | Minor | Trạng thái sau cập nhật Spec B |
| :--- | :---: | :---: | :---: | :--- |
| Kiến trúc & Bảo mật (`egm-design` + đối chiếu mã nguồn) | 4 | 5 | 3 | **0 Blocker / 0 Major còn lại** |
| Cấu trúc & Tài liệu (`egm-structural`) | 0 | 2 | 3 | **0 Blocker / 0 Major còn lại** |

---

## Danh sách Phát hiện & Cách Giải quyết Chi tiết

### Blockers (`B1`–`B4`)

1. **`B1` — Lỗ hổng & sai ngữ nghĩa chuỗi rỗng trong `| default(...)`:**
   - *Phát hiện:* `default_media_ok` (`block_url_scopes.rs#L404-L410`) và `is_block_style_media_expr` (`trusted_block_env.rs#L16-L25`) không kiểm tra `f.args` nên cho phép Editor truyền biến prop vào `{{ entry.cover_url | default(editor_prop) }}` trong `style="..."`; đồng thời `field_hydrate` trả `""` cho URL rỗng nhưng quy định "đúng 1 positional arg" làm `| default('#contact', true)` bị chặn còn `| default('#contact')` để lọt `href=""`. Ngoài ra thiếu alias `| d` và `validate_theme_option_url` chặt hơn `valid_safe_url`.
   - *Giải quyết trong Spec B:* Hợp nhất 1 helper `extract_safe_default_filter(expr, allow_empty)` nhận `| default` và `| d`, ép `args[0]` là literal `str` qua `validate_theme_option_url` (hoặc `""` chỉ khi `allow_empty == true` với `MediaUrl` trong `style`), và optional `args[1]` kiểu `bool`, áp dụng đồng bộ tại `block_url_scopes.rs`, `trusted_block_env.rs`, `theme_url_scopes.rs` và giữ nguyên `BlockSensitiveKind` qua filter wrapper.

2. **`B2` — Xung đột kiểu `entry.terms`, nguy cơ CSS injection trên `entry.fields.*`, rò un-nonced `Richtext`/`body` và re-tag provenance:**
   - *Phát hiện:* `EntryView::terms` là `BTreeMap<String, Vec<PublicTermView>>` (map theo taxonomy) trong khi `EntryView::all_terms` là `Vec<PublicTermView>`; `builderrendercontext.rs#L284` truyền `richtext_nonces = None` nên `Richtext`/`body` nằm dạng HTML trong `entry.fields`; gán `Scalar` cho `entry.fields.<unknown>` cho phép đứng trong `style="..."` vì `forbid_trusted_markup == false`; `hydrate_entry_views_projected_in_conn` đã bật `tag_media_provenance: true` nên không cần heuristic re-tag.
   - *Giải quyết trong Spec B:* Chiếu cả `all_terms` (flat repeater) lẫn `terms.<tax>` (`TrustedLink`); loại `is_entry_content` + key thuộc `richtext_html` khỏi `entry.fields` trong `loop_entry_value`; nạp DB `EffectiveContentSchema` từ `ResolvedList::Page` vào `loop_declarative.rs`; đánh dấu fallback `entry.fields.<unknown>` là `OpaqueScalar` (cấm đứng trong `style`, URL, `od_image`, `| tojson`); bỏ heuristic re-tag trong `theme_block_context.rs`.

3. **`B3` — `BlockTemplateCache` stale digest, thiếu `ThemeUrlPolicy` trong `BuilderRenderContext`, và validate block trước `url_policy`:**
   - *Phát hiện:* `entry_fields_fingerprint()` chỉ băm độ dài `options_tree.len()`; `BuilderRenderContext` chưa giữ `ThemeUrlPolicy` active; `theme/types.rs#L154-L161`, `theme/package.rs#L394`, `file_editor_validation.rs`, `dev_mode/types.rs`, `package_installations/lifecycle.rs`, `activate_revision.rs` chưa truyền hoặc build `url_policy` sau khi validate block; `options_tree` bị trộn với block props còn `theme_options.<unknown>` fail-open.
   - *Giải quyết trong Spec B:* Thêm `ThemeUrlPolicy::canonical_digest()` (SHA-256 cả 8 trường), đưa `theme_url_policy` vào `BuilderRenderContext` (chỉ truyền cho `ResourceOwner::Theme`, không rò cho plugin), build `url_policy` trước mọi bước `collect_package_blocks*` ở cả 5 điểm gọi, tách `schema.fields` khỏi `options_tree`, và sửa `theme_options.<unknown>` sang fail-closed `ObjectOrNonScalar`.

4. **`B4` — `SiteBlueprintV1` + `opendash seed` có nguy cơ deadlock SQLite, LFI/traversal, HTTP status `422`, và `builder_blocks` không render live:**
   - *Phát hiện:* `allocate_or_save_with_variants` tự mở `BEGIN IMMEDIATE` gây deadlock nếu gọi trong `tx`; `blueprint/mod.rs#L51` thiếu `valid_folder_slug` & lộ đường dẫn đĩa; `url_hint` dư thừa nguy cơ SSRF; HTTP `/api/admin/blueprint/apply` trả `422` chứ không phải `400`; `blueprint/mod.rs#L351` ghi `builder_blocks` vào bảng legacy `entry_builder_documents` thay vì `values_json["body"]` nên trang Builder render trắng nếu chưa restart; thiếu `replace_term_ids`, `content_type_taxonomy_eligibility`, `SiteCoordinator`, và MCP `SiteCacheEpoch::bump()`.
   - *Giải quyết trong Spec B:* Bỏ `url_hint`; kiểm `valid_folder_slug` + che path; chặn `media[].file` khi `assets_root.is_none()` trước `dry_run` (tài liệu hóa HTTP `422` + chặn remote CLI `--assets-dir`); ingest media trước `BEGIN IMMEDIATE` transaction chính với kiểm tra symlink từng segment + `MAX_MEDIA_BYTES`; thêm `upsert_contact_form_in_conn`; ghi `builder_blocks` vào `values_json["body"]` + `replace_entry_builder_refs` + `sync_entry_search_index_in_conn` + `replace_term_ids` + `content_type_taxonomy_eligibility`; giữ `SiteCoordinator::acquire` ở CLI offline và `SiteCacheEpoch::bump()` ở MCP.

### Majors (`M1`–`M5` + Structural Majors)

1. **`M1` (`| count` không tồn tại & `| first` chưa resolve):** Bỏ `| count` để dùng thống nhất `| length` (`args.is_empty()`, cấm `Richtext`), thêm `resolve_expr_field_node` giữ typed node qua `| first` / `| last`.
2. **`M2` (`core/section` & `opendash-starter` CSS):** Thêm `@layer base { .od-section { background-color: var(--od-sec-bg, transparent); } }` vào `tailwind-public.css` (+ rebuild `opendash-tailwind.css`) để starter theme giữ nền header/footer trong khi Tailwind class vẫn thắng; đồng bộ phát inline style 1-to-1 với `scoped_css.rs` và ẩn `content_width` khi `bleed == true`.
3. **`M3` (`core/row` auto `grid_12` làm vỡ `opendash-starter` & thiếu `stack_below` ở cột):** Chỉ auto-`grid_12` khi **cả** `layout_mode` và `columns` vắng mặt trong `row_node.props`; truyền `active_children` vào `render_row` và thêm `stack_below` vào `NativeParentInfo` (nối cả `reverse_mobile` & `render_column`); thêm `min-w-0` vào cuối `cls` (bảo toàn assertion `m6_s05_tests/suite_03.rs#L181`).
4. **`M4` (`contact-form/block.json` default & `<select required>` & rollback):** Thêm `builtin_blocks/contact-form/block.json` vào S02 để gỡ `"default": "Send Message"`; chốt rõ rule `<option value="" disabled>` khi `required`; từ chối `Some("")`/whitespace trong `validate_form_schema`; bổ sung cảnh báo rollback `#[serde(deny_unknown_fields)]` tại S02.
5. **`M5` (`core/loop-item` `unstyled` & `--od-list-gap`):** Loại bỏ `rounded-lg`/`gap-3`/`data-od-spacing` mặc định khi `surface_style == "unstyled"` và tách `--od-list-gap` cho `core/list`.
6. **Structural Major 1 & 2 (`egm-structural`):** Escape toàn bộ `|` trong bảng Markdown (`theme-builder-ergonomics-and-seed.md` và `SITEMAP.md`), bổ sung `## Alternatives Considered` + `## Non-Functional Requirements` đúng vị trí trước `## Detailed Implementation Plan` theo [docs/designs/README.md](../../README.md).

### Minors (`m1`–`m3` + Structural Minors)

- **`m1`:** Tách Tailwind modifier prefix trước khi kiểm tra `h-full`/`inset-0`, bọc `<picture class="...">` cả non-WebP khi truyền `picture_class`, đọc kwarg `picture_class` trước nhánh null, kiểm tra động `param_exprs` trong `OdImageCall`, liệt kê đúng `content_render/template_types.rs`.
- **`m2`:** Ép `page = 1` trong `builderrendercontext.rs` khi `core/list` đặt `show_pagination: false`.
- **`m3`:** Thêm `FieldTemplateNode::MediaUrl` cho `entry.cover_url` và `featured_story.cover_url`.
- **Structural Minors:** Bổ sung `### Target Files to Create/Modify`, bỏ glob/điều kiện ở `File Ownership` (`S01`–`S05`), bỏ câu hỏi tu từ ở Mục 2.1.

---

**Kết luận sau Round 1:** Toàn bộ `4` Blocker, `7` Major và `6` Minor đã được xử lý và đồng bộ vào [theme-builder-ergonomics-and-seed.md](../../theme-builder-ergonomics-and-seed.md) + [SITEMAP.md](../../SITEMAP.md), sẵn sàng trình Owner giải thích bằng ngôn ngữ tự nhiên (Bước 3) và chốt duyệt triển khai (Bước 4).

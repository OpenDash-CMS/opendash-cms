# Goldfish Review Report — `block-field-sets-wave3`

* **Spec Under Review:** [`docs/designs/block-field-sets-wave3.md`](../../block-field-sets-wave3.md)
* **Feature Branch:** `feat/block-field-sets-wave3`
* **Date:** 2026-12-10
* **Swarm Composition (`4` Agents):**
  1. `egm-structural` (`Model: "flash"`) — Wave 3 Structural Reviewer
  2. `egm-design` (`Model: "inherit"`) — Wave 3 Design Critic
  3. `egm-codebase-details` (`Model: "inherit"`) — Wave 3 Codebase Details Auditor
  4. `egm-implementation-readiness` (`Model: "inherit"`) — Wave 3 Implementation Readiness Lead

---

## Tổng kết Kết quả (`2` Vòng Review — `0` Blocker / `0` Major còn lại)

| Reviewer | Model | Vòng 1 | Vòng 2 | Tình trạng cuối |
| --- | --- | --- | --- | --- |
| `egm-structural` | `flash` | 2 Blocker, 2 Major, 2 Minor | PASS (`0` Blocker / `0` Major, 1 Nit `#5/#20/#22`) | **Resolved** |
| `egm-design` | `inherit` | 5 Blocker, 4 Major, 2 Minor | APPROVED FOR DRAFT GATE (`0` Blocker / `0` Major, 1 Nit `#L163`) | **Resolved** |
| `egm-implementation-readiness` | `inherit` | 4 Blocker, 5 Major, 3 Minor | READY FOR EXECUTION (`0` Blocker / `0` Major, 2 Nits `#L155/#L282`) | **Resolved** |
| `egm-codebase-details` | `inherit` | 7 Blocker, 9 Major, 3 Minor | 1 Blocker (`#5/#20/#22` field list), 1 Major (`S02` test crate/IO), 1 Minor (`L194`) | **Resolved trực tiếp trên Spec** |

---

## Chi tiết Vòng 1 & Cách giải quyết

### Blockers hợp nhất từ 4 Reviewer (Vòng 1)
1. **Sai đường dẫn repo thực tế (`builtin_blocks`, `builtin_themes`, `schemas.rs`, `themes/`):** Sửa toàn bộ sang `cms/crates/opendash-server/src/builtin_blocks/**`, `cms/crates/opendash-server/src/builtin_themes/opendash-starter/**`, đưa `themes/opendash-starter/` (runtime gitignored `1.2.1`) vào Non-Goals, và thay `block_schema/schemas.rs` sang vị trí test hợp lệ.
2. **Sai tổng hợp số liệu 69 Core Blocks:** Đính chính theo đúng Wave 1 (`11 = 11 + 0`), Wave 2 (`29 = 19 + 10`), Wave 3 (`29 = 18 + 11`) → Tổng **`69` (`48` dùng `use_field_set` + `21` giữ `0` sets)** trong cả Spec và `SITEMAP.md`.
3. **Đảo ngược quy tắc `od-text-display` & chữ ký `heading_typography_classes`:** Khôi phục đúng `"display" => "od-text-display"`, `"xl".."6xl" => "text-{size}"`, `"base" | "md" => "text-base"`, guard `class_name != "od-text-display"`, bổ sung `"justify" => "text-justify"` (gồm `blocks_chrome::align_text_classes`), `max_lines` (`line-clamp-1..4`), giữ `"tracking-tight"` cho `entry-title`/`archive-title`, và chốt chữ ký `heading_typography_classes(props, default_size, always_emit_align) -> (Vec<String>, bool)`.
4. **Ranh giới `block_spacing_wrappers` vs `spacing_classes_or_attr` & `needs_blocks_js`:** Tách rạch ròi single-root native blocks (`spacing_classes_or_attr(fields, &node.props, "margin")` gắn trực tiếp lên root; inline `core/button` gắn thẳng `<a>`, `.od-btn-wrap` khi wrapped; giữ nguyên `blocks_embed_toc.rs::render_countdown` kèm preview stub `L233`) vs loop containers (`block_spacing_wrappers(state, &node.block_id, &node.props)` với `&node.block_id`, truyền đủ `fields` qua cả `blocks_runtime.rs:58` & `loop_engine.rs:159`), và sửa `budget.needs_blocks_js = true`.
5. **Trường/option không tồn tại & cắt trần `max_chars`:** Bỏ trường ma `tone` khỏi `core/heading` (`16/16/18`), bỏ `"fill"` khỏi `core/media_frame` (giữ `cover|contain`, đủ 8 options `box_radius`), sửa `entry-title` (`6/6/6 → 9/9/9`) và `entry-featured-image` (`5/5/5 → 6/6/6`), nới `empty_message`/`prev_label`/`next_label` lên `512` (`DEFAULT_TEXT_MAX_CHARS`), `filter_all_label` (`60`), `filter_all_url` (`200`).
6. **Thiết kế Validator Skill (`check_plugin_quality.py` & `check_theme_quality.py`):** Căn chỉnh `check_plugin_quality.py` chỉ dùng `owner == "core"`, đủ 11 key `BlockFieldSetDirective`, rule `flatten: false`, cấm `od_fs_*`, kích hoạt `is_loop_schema_compatible`; cập nhật `check_theme_quality.py` hỗ trợ `pick`/`omit` cho cả `core/*` và `theme_sets` kèm cycle guard, plus `--self-test`.

### Majors & Minors hợp nhất từ Vòng 1
- `legacy_props.{rs,ts}` xử lý `"base" -> "md"` cho cả scalar & responsive `{desktop, tablet, mobile}` trên 3 heading blocks; luôn xóa `"style"` trên `core/archive-pagination`; test draft `core/button` (`icon: ""`, `icon_pos: "left"`).
- Studio Canvas placeholders cho `archive-pagination` (`"none"`), `entry-related` (`hide_if_empty` + `l10n.empty_content`), và giữ `nav_html` khi `archive-loop` bật `show_taxonomy_filter` trên term rỗng.
- Bổ sung `'sm' => 'rounded-sm'`, `'full' => 'rounded-full'` ở `banner/render.html:4`, loại bỏ sửa thừa `logo-strip`/`spec-list` `render.html`.
- Sửa `S05` (bỏ key ma `drop_header` của storefront, dùng CLI `--l10n-extract`, cập nhật `PRODUCT_REQUIREMENTS.md`, sửa `studio-blocks-catalog.md`, tách `cms/scripts/block_field_sets_wave3_e2e.py`) và căn chỉnh Verification Plan Tầng 0/1 theo `AGENTS.md`.

---

## Chi tiết Vòng 2 & Khắc phục Cuối

- **`egm-structural`, `egm-design`, `egm-implementation-readiness`:** Đạt **PASS / 0 Blocker / 0 Major** ngay ở Vòng 2.
- **`egm-codebase-details`:** Xác nhận toàn bộ lỗi Vòng 1 đã sửa đúng và chỉ ra **1 Blocker + 1 Major + 1 Minor** cuối cùng (cộng Nits từ 3 reviewer kia), **đều đã được vá dứt điểm trực tiếp vào [`docs/designs/block-field-sets-wave3.md`](../../block-field-sets-wave3.md)**:
  1. **[B1 Vòng 2]** Cập nhật đúng danh sách field của 3 block giữ `0` sets trong Bảng §2: `#5 core/badge` (`link` thay `align`), `#20 core/entry-terms` (`taxonomy_key, style, prefix_label, max_items, link_to_term, align, hide_if_empty, primary_only`), `#22 core/entry-nav` (`show_thumbnail` thay `show_labels`).
  2. **[M1 Vòng 2]** Đổi đích test kiểm toàn bộ 69 `EMBEDDED_CORE_BLOCK_SOURCES` ở `S02` từ `opendash-core/src/block_schema/tests.rs` sang **`cms/crates/opendash-engine/src/storage/page/tests/s02_block_registry_tests.rs`** (mở rộng `embedded_core_blocks_count_and_declarative_templates_are_valid` kiểm thêm `48` `use_field_set` + `21` giữ `0` sets và `is_loop_schema_compatible`) vì `opendash-core` không phụ thuộc `opendash-embedded-assets` và `check-standards.py` cấm I/O trong `opendash-core/src/`.
  3. **[Nits Vòng 2]** Sửa `#L148`/`#L282` (`<div class="od-rich-text ...">` cho `render_text`), `#L155` (`node.props.get("pagination_mode").and_then(Value::as_str)...`), `#L163` (`RenderBudget::needs_blocks_js`), `#L194` (ghi gọn kế thừa `check_plugin_quality.py:1295-1333`).

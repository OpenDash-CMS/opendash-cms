# OpenDash Dynamic Data Binding Master Plan
**Status:** Verified (Tier-2 `--release` [2026-12-16](../verification/2026-12-16-v0-5-0-release-verified.md))
**Approved By:** Owner
**Approval Evidence:** 2026-12-15 — Owner approved amendments A–H and implementation of F09 and F11a.
**Goldfish Review:** One round at 262dccf2. design_critic and implementation_readiness contributed 11 findings, resolved in the eight binding decisions below.
**Date:** 2026-12-15
**Author:** Codex
**Baseline:** a372e4e9 · [Core-first authoring](theme-core-first.md) · [Unified Field Schema](../contracts/UNIFIED_FIELD_SCHEMA.md)

## Problem and product outcome
A store editor should change the questions on a category once and have its product pages follow. Today a taxonomy archive can read `term.fields`, while a single entry sees only identity and URL on linked terms. Authors split content into template parts, branch on slugs and have to synchronize the theme and Studio overrides. The first delivery lets a template author place one Core Accordion, select a public category Repeater and map the title, body and optional link. Editors reorder questions on the category. Existing manual accordions keep working.

## Roadmap and boundaries
| Item | Outcome | Exit criterion |
| --- | --- | --- |
| F09 · first | Public fields on the first linked term per taxonomy for a single entry | HTML, Builder and real-entry preview agree on term, locale and public values. |
| F11a · first | Repeater binding for Core Accordion and a private reference migration | A single product template serves category-specific rows with zero Theme Options and no slug conditions. |
| F11b · later | Reusable source picker for individual block properties and current entry or archive fields | Compatible typed sources only, with Studio previews and discoverable mappings. |
| F12 · later | Repeater Loop for custom compositions | Child row scope, bounded rendering and accessible empty states proven in nested templates. |

F10 price presets stay out of scope. This delivery adds no expression language, general loop, new block, database migration, release, demo-package import changes or public customer content. Later items require separate designs. Core owns rendering and controls. Site content belongs to the taxonomy and the author owns the mapping.

## Detailed Implementation Plan
### S01 — F09 public projection
1. Add an optional field map to `PublicTermView`, omitted when empty. Populate only `entry.terms[kind][0].fields` for a single root entry. Use the first eligible linked term in current public order (ascending term ID within kind), even if its fields are empty. Never fall through to a sibling, ancestor, other locale or primary category. Keep later terms, `all_terms`, `primary_category`, term refs, archives, related entries, query rows and `od_terms` on their current shapes.
2. In Engine storage add a shared projection pass after single entry hydration in the public entry response and real single preview context. Keep metadata writes and list hydration unchanged. Use the existing connection and public eligible memberships, recheck the entry relationship, locale, enabled locale policy, public active declared taxonomy, eligibility overrides and non-trashed entry. Preview may show its selected draft entry under existing authorization. Its term fields use the same public projection regardless of actor role. No SQL in routes or rendering.
3. Batch fetch selected values and schema inputs by kind via bounded JSON ID sets. Factor the existing attached group decoder and effective schema assembly including wildcard targets. Reuse the public term-detail field selector (active, runtime provider, location at Editor, effective status, public exposure and view role at most Editor). Apply visibility recursively to allowed children and respect defaults. Never pass stored JSON through or open admin-only fields. Omit malformed or inactive fields. Preserve archive semantics.
4. V1 supports text, textarea, boolean, finite number, validated link and flat Repeater rows containing those types. Project only declared keys, keep typed schema information internal for mapping checks. Exclude rich text, media, nested groups, references and unsupported types. Enforce schema sizes, at most 50 rows, 64 KiB serialized projection per kind and 256 KiB total per entry. Omit a whole over-budget kind, in lexical kind order, without truncating rows. Report safe reason codes in preview. SQL faults follow existing error handling.
5. Use at most three extra batched SELECTs independent of term, block and row counts, zero for an entry with no terms or a collection. Avoid per-term schema loads. Keep projections request-local. Check existing response cache and validator paths so a term edit, role restriction, deactivation, unlink or locale change invalidates the previous HTML on the next request, including conditional GET. Never share preview output with guests.

### S02 — F11a binding and rendering
1. Extend the built-in `core/accordion` manifest with `source` (select, default `manual`, alternative `term_repeater`) and conditional text props `taxonomy_key`, `field_key`, `title_key`, `body_key`, `link_key`. Require the first four keys in dynamic mode, link optional. Use existing taxonomy and field identifier rules. Accept only literal keys. Reject missing, invalid or incompatible syntax at document validation across Blueprint dry run, Studio, API and MCP. Schema availability is checked at render time for portable documents.
2. Example props for a product template are `{"source":"term_repeater","taxonomy_key":"product_cat","field_key":"faq","title_key":"question","body_key":"answer","link_key":"cta","style":"minimal","allow_multiple":true,"open_first":true}`. Map title to text, body to text or textarea and optional CTA to link. Keep the schema and values outside the AST. New dynamic documents use an empty children array. Preserve stored manual children on source switches and skip their entire render path in dynamic mode, including side effects. Switching back restores them. Never save generated rows.
3. Resolve only in the root single template or its parts via Builder template data, using the same projection as HTML. Intercept before child traversal, use the built-in Accordion and Accordion Item presentation and existing wrapper, attributes, style, escaping and budget limits. Render runtime children in row order without persisting or indexing them as editable nodes. Use escaped paragraphs with line breaks and the Core button link policy with label, target and rel. Preserve native details/summary, keyboard behavior and group isolation. Open the first valid row only when requested.
4. Missing context, wrong source type, empty list or no valid rows produces no wrapper on public pages and a localized diagnostic on the selected preview block. Drop a row with blank or malformed title or body. Drop only the CTA for an invalid, missing or unsafe link. No raw HTML, arbitrary property traversal, sample defaults or authorization-dependent values. Placeholder and loop contexts cannot borrow the outer entry.

### S03 — Studio, discovery and compatibility
1. Provide localized source selection in the inspector. Use existing eligible taxonomies and effective term editor config via Admin API clients. Limit choices to public eligible Repeaters and type-compatible subfields. Retain saved keys on access failure or schema drift, flag missing mappings, allow correcting or returning to manual. Cancel stale requests, preserve undo/redo, dirty and conflict recovery. Only the parent is selectable for generated rows. Explain that content is edited on the category and display the selected term in real preview.
2. Update Core schema discovery, authoring examples and contract docs for HTML, AST, API and MCP. Verify the same manifest and validation through existing surfaces. No additional write endpoint or public schema enumeration. Keep existing manual defaults, child constraints and saved documents byte-compatible on read.

### S04 — Private migration after CMS merge
1. Use the shared debug binary built from merged main only. Take a recoverable site checkpoint, capture the template file, effective override and versions, term schema and values, references, and guest output. Compare against the pre-change baseline. Stop on concurrent edits or ambiguous category selection.
2. Create or reuse one compatible public Term field group on product categories with `faq` (Repeater), `question` (text), `answer` (textarea), optional `cta` (link). Refuse conflicting ownership or keys. Seed through authorized Admin operations by locale, taxonomy and slug with schema tokens and version checks. Preserve unrelated values. Keep a private idempotent seed and verify readback before switching templates. Existing Blueprint terms do not guarantee custom value transport.
3. Replace the routing part reference in the theme source and effective Studio override with one bound Accordion, keep the surrounding layout and update private portable Studio documents. Retire only unreferenced FAQ parts after parity checks. Roll back by restoring the prior files and override first, then only owned field data with fresh preconditions. Retain unrelated user edits and preserve the checkpoint if recovery conflicts.

## Alternatives and trade-offs
Independent ordered rows per category preserve arbitrary order and per-category links. Editors must repeat future common edits across categories. A shared FAQ library would require another entity, reference resolution and portability rules. Positional merging with static items makes reordering ambiguous. A private seed can reuse common strings at import. One request projection avoids queries per Accordion. It costs bounded work on single entries without a binding too. Expanding every term in every list would multiply both payload and lookup cost. First-term order can change after reimport where products have multiple categories, so check assignments and rendered parity before cutover.

## Approved amendments A–H

These decisions supersede earlier wording, in particular S01.2. Read the data in the existing transaction and attach it only after single hydration.

<a id="edit-a"></a>

### A. Đọc quyền và giá trị cùng lúc · L23–26,48

Trong `load_entry_render_snapshot_with_options_and_visitor` lấy projection ngay sau khi đọc danh sách term và trước khi commit. Trả nó qua `PublicEntryRenderSnapshot`. Preview dùng cùng hàm với transaction đang có của `build_entry_preview_context_in_tx`. Dùng ba truy vấn theo lô cho quan hệ và giá trị, định nghĩa taxonomy, nhóm trường cùng các target trực tiếp và wildcard. Chỉ gắn khi loại, ID term đầu, entry và locale khớp. Nếu lệch thì bỏ cả loại đó. Không truy vấn lại quyền hoặc dữ liệu ở bước render.
Kiểm thử bằng hai kết nối. Cho giao dịch ghi đổi quyền và giá trị cùng lúc khi lượt đọc thứ nhất đã bắt đầu. Lượt đọc đó chỉ có thể thấy dữ liệu cũ cùng quyền cũ. Lượt đọc sau commit phải mất nội dung bị thu hồi. Không dùng lại HTML hoặc phản hồi 304 cũ sau đổi ACL, locale, membership hoặc giá trị. Nếu route không phát ETag, kiểm tra GET với validator giả trả nội dung mới. Không bổ sung cache HTML.

<a id="edit-b"></a>

### B. Giới hạn file được sửa và gắn test với từng bước · L20–41,46–49

Chèn bảng phạm vi dưới đây vào kế hoạch. Ghi lại những file bổ sung và lý do trong phần kiểm chứng. Giữ danh sách file, phiên bản ghi đè và checksum của site ở hồ sơ riêng. Không đưa dữ liệu cửa hàng vào CMS.

Mọi đường dẫn tính từ thư mục gốc CMS. C là `cms/crates/opendash-core/src`, E là `cms/crates/opendash-engine/src`, V là `cms/crates/opendash-server/src`, A là `cms/admin/src`. Dấu + chỉ file mới. Các dòng tham chiếu trong A–H trỏ về bản 262dccf2.

| Bước | File | Trách nhiệm |
| --- | --- | --- |
| S01 | `E/storage/public_content/mod.rs`, +`E/storage/public_content/linked_term_fields.rs`, `E/storage/public_content/entry_lookup.rs`, `E/storage/public_content/hydration_and_related.rs` | Khai báo module, lấy dữ liệu theo lô trong transaction và chuyển qua snapshot. |
| S01 | `E/storage/content/taxonomy_and_editor.rs`, `E/storage/taxonomy/definitions.rs`, `E/storage/public_content/taxonomy_queries/term_detail.rs` | Dùng chung decoder, selector quyền đọc và quy tắc lọc. |
| S01 | `E/content_render/page_render.rs`, `E/content_render/entry_view.rs`, `E/storage/overrides/preview_context.rs`, `V/routes/public_content/assets_and_sitemap/render_entry_response_with_cache.rs` | Phần dữ liệu công khai và metadata nội bộ, gắn vào entry sau hydration ở cả hai luồng. |
| S01 | `E/storage/public_content/archive_filters.rs`, `E/storage/public_content/taxonomy_queries/list_published.rs`, `E/storage/template_queries/taxonomy_menu_queries.rs`, `E/content_render/tests/tests/suite_01.rs`, `E/page/tests/m6_s05_tests/v3_blocks_test.rs`, `E/page/tests/m6_s05_tests/wave3_field_sets_test.rs` | Cập nhật các chỗ khởi tạo term, khẳng định đối tượng danh sách cũ không có fields. |
| S01 | `E/page/cache_types/types.rs`, `E/page/theme_block_context.rs`, `cms/crates/opendash-server/tests/content.rs`, +`cms/crates/opendash-server/tests/content/linked_term_fields.rs` | Chặn việc sao chép projection theo block. Kiểm thử snapshot, ACL, locale, ngân sách và HTTP. |
| S02 | `V/builtin_blocks/accordion/block.json`, `C/builder/validation/checks.rs`, `C/builder/document.rs` | Khai báo thuộc tính, kiểm tra mapping và dựng cây hiệu lực để hiển thị. |
| S02 | `E/storage/overrides/resolve_2axis/render_public_builder.rs`, `E/storage/overrides/resolve_2axis/resolve_template_2axis_on_connection.rs`, `E/storage/theme/source_media_graph.rs` | Lọc trước phần chuẩn bị ở public, preview và khi xác định media công khai. |
| S02 | `E/page/mod.rs`, +`E/page/blocks_accordion.rs`, `E/page/node_renderer.rs`, `E/page/blocks_runtime.rs`, `E/page/declarative_renderer.rs`, `cms/crates/opendash-template-sec/src/template_sec/nonces.rs` | Dựng hàng tạm, định danh từng lần chèn part, ngân sách và chẩn đoán. Giữ trình bày của Accordion và Accordion Item. |
| S02 | `cms/crates/opendash-server/tests/builder.rs`, +`cms/crates/opendash-server/tests/builder/accordion_binding.rs` | Kiểm thử AST, Blueprint, API/MCP, nhánh ẩn và render. |
| S03 | `E/storage/taxonomy/meta.rs`, `A/api/taxonomy.ts`, `A/builder/BuilderInspector.tsx`, +`A/builder/AccordionBindingFields.tsx`, `A/builder/BuilderEditorCore.tsx`, `A/builder/DiagnosticsBanner.tsx` | Metadata cho Admin, bộ chọn nguồn, hiển thị lỗi đúng block. |
| S03 | `A/builder/document/clipboard_and_insert.ts`, `A/builder/document/validation.ts`, `cms/l10n/vi.po`, `cms/admin/scripts/test-studio-template-document.mjs`, +`cms/scripts/dynamic_data_binding_e2e.py` | Chèn mới, chuyển nguồn, bản dịch và kiểm thử vòng đời block bằng fixture tổng hợp. |
| S03 | `docs/contracts/UNIFIED_FIELD_SCHEMA.md`, `docs/designs/dynamic-data-binding-master-plan.md`, `docs/designs/SITEMAP.md`, +`docs/verification/dynamic-data-binding.md` | Hợp đồng, ví dụ HTML và AST, kết quả thực chạy. |
| S04 | Danh sách nội bộ gồm manifest, template sản phẩm, part điều hướng, các part FAQ, tài liệu Studio portable và bản ghi override | Chỉ sau khi CMS merge. Cố định bản sao, checksum và phiên bản trước ghi. Không đưa đường dẫn riêng của khách hàng vào PR. |

<a id="edit-c"></a>

### C. Chỉ hiển thị nguồn phù hợp trong Studio · L35–36,48

Bổ sung `binding_sources` vào phản hồi Admin `effective-editor-config` theo taxonomy, qua `getNewTermEffectiveConfig(kind)`. Server dùng chung selector F09 với quyền Editor công khai, giao với trường mà người gọi được phép xem. Chỉ trả key, kiểu và danh sách key con hợp lệ trong metadata mới. Lấy loại nội dung từ đích single hoặc ngữ cảnh đã giải quyết của part. Giới hạn taxonomy bằng API eligibility của loại đó. Nếu không xác định được loại, thiếu quyền hoặc server cũ thiếu metadata, giữ mapping cũ và báo nguồn chưa xác định. Không phỏng đoán từ giá trị. Khi đổi taxonomy, hủy yêu cầu cũ. Kiểm thử Admin nhìn thấy nhóm riêng ở màn hình danh mục nhưng không thể chọn nhóm đó làm nguồn. Kiểm thử thêm Editor, part thiếu ngữ cảnh, lỗi mạng và phản hồi về sai thứ tự.

<a id="edit-d"></a>

### D. Bỏ qua toàn bộ nhánh thủ công khi dùng Repeater · L30–32,48

Kiểm tra cấu trúc toàn bộ tài liệu đã lưu, kể cả con thủ công. Chuẩn bị một cây chỉ dùng để hiển thị trước khi thu thập part, slot, danh sách, biểu mẫu, pattern, CSS và tài nguyên. Khi `core/accordion.source=term_repeater`, giữ parent và loại toàn bộ children thủ công khỏi cây này ở public và preview. Dùng cùng quy tắc khi quyết định media nào được phát công khai. Giữ liên kết lưu trữ để tránh mất media khi chuyển nguồn. Không sửa AST gốc. Thử với con chứa form, part, truy vấn và ảnh chỉ xuất hiện trong nhánh bị ẩn. Chúng không được gây truy vấn, CSS, cờ hiển thị, chẩn đoán runtime hay quyền public qua nhánh này. Đổi về manual phải khôi phục đầy đủ.

<a id="edit-e"></a>

### E. Khống chế chi phí ở đầu vào và trong từng block · L24–26,31,44,48

Áp dụng trần 16 taxonomy có term trên một entry, 64 nhóm cho mỗi loại, 256 KiB giá trị lưu cho từng term và 2 MiB tổng dữ liệu giá trị cùng schema mỗi request trước khi giải mã. Đo lại các ngưỡng này trong kiểm thử. Dùng độ dài byte trong SQL trước khi trả JSON, tính cả wildcard và đọc theo thứ tự ổn định. Nếu loại nào vượt ngân sách thì loại trọn loại ấy, giữ liên kết term gốc và báo `binding_budget` trong preview. Giữ nguyên trần đầu ra 64 KiB mỗi loại và 256 KiB mỗi entry.
Chỉ tạo dữ liệu công khai mở rộng một lần cho trang single. Accordion mượn hoặc dùng chung dữ liệu theo request. Tránh tuần tự hóa entry mở rộng trong `loop_entry_value` ở từng block. Không lặp `definition_in_conn` hoặc `load_attached_groups_in_tx` theo loại. So sánh 1 và 50 block với dữ liệu sát trần. Đếm SQL, đo số lần decode/serialize, thời gian và bộ nhớ. Yêu cầu tối đa 3 SELECT bổ sung, 0 trên collection hoặc khi không có term. Kiểm thử vượt từng trần và xác nhận không đổi cấu trúc list.

<a id="edit-f"></a>

### F. Quy tắc khi dữ liệu thiếu hoặc sai · L24–25,32,48

Chỉ dùng mặc định đã kiểm tra khi object lưu hợp lệ và thiếu key. Giữ mảng rỗng do người dùng chủ động xóa. JSON gốc hỏng, schema không giải mã hoặc không xác nhận được quyền thì bỏ projection của taxonomy liên quan. Field sai kiểu hoặc Repeater dài quá min(max_items đã khai báo, 50) thì bỏ field, không cắt bớt. Bỏ dòng sai cấu trúc, thiếu tiêu đề hoặc nội dung sau trim. Link hỏng thì giữ câu trả lời, bỏ riêng nút. Không dùng câu mẫu hay chuyển danh mục. Phân biệt lỗi SQL theo cơ chế hiện tại. Test riêng thiếu key, null, chuỗi trống, dữ liệu hỏng, vượt giới hạn và danh sách xen kẽ các hàng hợp lệ. Giữ nguyên hành vi archive.

<a id="edit-g"></a>

### G. Truyền kiểu và chẩn đoán đúng nơi · L22–25,30–35,48

Giữ `fields` chỉ chứa các giá trị công khai. Gắn metadata nội bộ bỏ qua khi serialize, gồm loại taxonomy, ID term đầu, kiểu từng key và từng trường con, cùng mã từ chối. Chỉ gắn vào phần tử đầu của `entry.terms[kind]` sau khi dựng các bản sao `all_terms` và `primary_category`. Truyền theo `TemplateRenderData.entry` cho single và part thuộc single. Không cho loop, placeholder hay entry body mượn context ngoài.
Kiểm tra kiểu theo metadata, không theo hình dạng JSON. Qua `BuilderDiagnostic` trả mã `binding_context`, `binding_schema`, `binding_budget`, `binding_data` hoặc `binding_empty`, node_id và phạm vi part tương ứng về Studio. Dịch mã ở Admin. Không ghi giá trị bị từ chối vào HTML, log hay API. Test hai kiểu cùng có giá trị chuỗi, group private, nguồn bị gỡ và part dùng lại.

<a id="edit-h"></a>

### H. Tách chế độ nhập tay và hiển thị từng Accordion độc lập · L29–32,35,48

Nếu thao tác chèn đã chỉ định `term_repeater`, bỏ qua `default_children` và khởi tạo children rỗng. Chèn thông thường vẫn là manual. Khi đổi nguồn trên block đã có, giữ nguyên mọi con, kể cả câu mẫu, qua lưu, mở lại và undo/redo. Không đoán câu mẫu theo nội dung. Không cho chỉnh hàng sinh ra trong cây Builder. Lọc hàng lỗi trước khi tính lại index từ 0 và dùng `open_first` trên hàng hợp lệ đầu tiên.
Khi `allow_multiple=false`, cấp tên nhóm riêng theo lần xuất hiện cuối cùng trên trang, kể cả khi cùng HTML của part được dùng lại. Đừng chỉ lấy node ID hoặc tạo tên một lần lúc cache part. Khi `allow_multiple=true` bỏ name. Test hai lần dùng cùng part, trùng node ID ở hai tài liệu, hàng đầu bị lỗi và đổi nguồn sau khi lưu.

### Verification Plan
- Between S01–S03 run only Tier 0 and Admin typecheck when touched. Before the single CMS PR sync main once, run Tier 1 fast checks, changed Rust tests, Admin build, affected Admin tests, isolated synthetic browser E2E, diff check and drift review. Record actual results. Revert the CMS feature only after restoring compatible templates.
- Assert HTML and Studio parity for real products, a non-product CPT, two categories, missing first value, absent terms, locale isolation, disabled groups, private children, malformed data, limits, query counts, cache revocation and no list expansion. Test 0/1/50 rows, links and injection, multiple accordions, keyboard behavior, manual round-trip, preview, undo, validation and REST/MCP discovery.
- Private acceptance requires unchanged ordered titles, answers, links, opening state and mobile/desktop layout on every baseline product. Check category edits affect only its products and restore the fixture. Re-run Studio runtime audit, full route QA and read-only Commerce QA. Verify zero Theme Options, no dangling references and an idempotent seed. Keep real data and evidence outside public repositories.

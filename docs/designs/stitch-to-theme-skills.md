# Stitch-to-Theme Modular Agent Skills & Portable Plugin Kit (`stitch-to-theme-skills`)

**Status:** Approved
**Date:** 2026-12-05
**Author:** Nova / Elephant
**Approved By:** Owner (chat approval 2026-12-05)
**Approval Evidence:** Owner reviewed and approved the 3-skill modular Stitch-to-Theme architecture, two-layer Contract-Agnostic / Contract-Bound split for zero conflict with Orion's active Open Theme & Plugin changes, and dual workspace/plugin packaging in chat on 2026-12-05 ("oke. mình đồng ý").
**Goldfish Review:** Round 1 (`egm-codebase-details` + `egm-implementation-readiness` · 2026-12-05 · `origin/main@e905b658` · `0` Blocker / `0` Major remaining — [report](reviews/stitch-to-theme-skills/goldfish_review_report.md))
**SQL Migrations:** 0 (`0` net `sqlite_schema` objects)
**New Dependencies:** 0

---

## Overview

Đặc tả này xây dựng bộ **3 Agent Skills mô-đun** đặt tại `.agents/skills/` kèm bộ đóng gói **Antigravity Plugin di động** tại `cms/packages/opendash-theme-kit/` để mọi AI Agent (nội bộ dự án lẫn người dùng cuối qua Antigravity, Claude Code, Cursor hoặc Codex) khi nhận một thiết kế từ **Google Stitch** có thể chuyển đổi chính xác thiết kế đó thành **OpenDash Theme** đúng cấu trúc thư mục, hợp đồng manifest, hệ thống Studio Block/Pattern, chuẩn l10n, bảo toàn dữ liệu và kiểm chứng thị giác đa màn hình.

Đặc biệt, vì nhánh song song trên `Orion` (macOS) đang triển khai thay đổi lớn về **Open Theme & Plugin**, kiến trúc bộ skill áp dụng mô hình **Tách 2 Tầng Chống Lệch (Two-Layer Zero-Drift Architecture)** với **`0` thay đổi mã Rust (`cms/crates/`), `0` thay đổi Admin (`cms/admin/`), `0` SQL migration và `0` xung đột merge**:
1. **Tầng 1 — Quy trình & Tư duy Chuyển đổi (`Contract-Agnostic`, ~70%):** Thu thập dữ liệu Stitch MCP, bóc tách HTML/CSS/token bằng script tự động, khử rác prototype (CDN ngoài, `href="#"`, số liệu bịa, form/filter giả), phân rã Information Architecture (Routes, Layouts, Chrome Parts, Core Blocks vs Custom Blocks, Patterns, CPT/Taxonomy, Demo Seed), hợp đồng Responsive 4 mức (`1440px` / `1024px` / `390px` / `320px`) và kiểm thử thị giác / Studio Mode 1 & Mode 2.
2. **Tầng 2 — Hợp đồng Runtime & Code Format (`Contract-Bound`, ~30%):** Cô lập hoàn toàn vào `.agents/skills/opendash-theme-authoring/references/` kết hợp bước **Runtime Contract Probe** (ưu tiên đọc `opendash docs --ai`, `opendash schema <kind>` hoặc MCP resources `opendash://docs/ai`, `opendash://schemas/*` trên phiên bản `opendash` đích) và công cụ kiểm tra lệch tự động `sync_contract_check.py` đối chiếu trực tiếp với mã nguồn Rust trong `cms/`. Khi đợt Open Theme & Plugin của Orion hoàn tất merge, chỉ cần đồng bộ thư mục `references/` ở một nơi duy nhất.

---

## The Problem

Qua kiểm chứng thực tế trên codebase tại `origin/main` (`e905b658`) và hai đợt chuyển đổi Stitch thật đã thực hiện trong dự án ([`2026-11-30-opendash-starter-stitch-analysis.md`](../research/2026-11-30-opendash-starter-stitch-analysis.md) và [`2026-12-04-opendashcms-stitch-analysis.md`](../research/2026-12-04-opendashcms-stitch-analysis.md)), ba vấn đề kỹ thuật sau đang cản trở việc giao cho AI Agent tự động chuyển thiết kế Stitch thành OpenDash Theme:

1. **Khoảng cách lớn giữa bản xuất HTML của Stitch và một Theme CMS sản xuất thật:**
   - Bản xuất Stitch chỉ có kích thước Desktop (`1280px` hoặc `2560px`), ảnh chụp màn hình đôi khi thiếu chữ hoặc vỡ logo trong khi HTML gốc có đủ văn bản ([`2026-11-30-opendash-starter-stitch-analysis.md`](../research/2026-11-30-opendash-starter-stitch-analysis.md)).
   - Mọi HTML xuất từ Stitch đều nhúng Tailwind CDN runtime (`cdn.tailwindcss.com`), Google Fonts, Material Symbols, ảnh từ URL ngoài, liên kết giả `href="#"`, bộ lọc thẻ tĩnh bằng JS trên vài thẻ cố định, form liên hệ không gửi dữ liệu thật, số liệu bịa đặt (`2.4k views`, `1,840+ subscribers`, điểm Lighthouse giả), và cấu hình `tailwind.config` inline làm đổi nghĩa các lớp chuẩn (như `rounded-full`).
   - Nếu đọc trực tiếp nhiều ảnh chụp Stitch độ phân giải cao (`2560×10900`) vào phiên hội thoại chính vượt ngưỡng ngữ cảnh, agent còn bị mất prompt cache và tăng độ trễ suy luận gấp nhiều lần.
2. **Ràng buộc cấu trúc nghiêm ngặt của OpenDash Theme V1 dễ khiến Agent sinh mã lỗi nếu thiếu tài liệu dẫn hướng:**
   - Vùng bố cục chỉnh sửa được `<!-- od:layout {"key":"main"} -->...<!-- /od:layout -->` trong [`layout_regions.rs`](../../cms/crates/opendash-engine/src/theme/layout_regions.rs) bắt buộc là con trực tiếp của duy nhất một phần tử `<main>`, cấm bọc thêm `<div>` trung gian và cấm đặt trong khối điều kiện MiniJinja `{% if %}`.
   - Các tệp `template-part/*.html` trong [`source_validation.rs`](../../cms/crates/opendash-engine/src/theme/source_validation.rs) cấm chứa `<!doctype>` hoặc `<html>`, đồng thời phải phân biệt rõ `part_formats: "blocks"` (cho phép sửa Header/Footer trên Studio Mode 1) với `"html"` (mảnh MiniJinja).
   - Khai báo `blocks/<slug>/block.json` theo [`block_schema/mod.rs`](../../cms/crates/opendash-core/src/block_schema/mod.rs) bắt buộc `"schema_version": 1`, `"id": "<theme_id>/<slug>"`, `"render": "render.html"`, cấm 4 khóa dự trữ (`children_html`, `children_meta`, `parent_ctx`, `site_options`), và giới hạn loại trường khi đặt trong `core/loop-item`.
   - Khai báo `patterns/*.json` theo [`auto_discover.rs`](../../cms/crates/opendash-core/src/theme/auto_discover.rs) áp dụng `#[serde(deny_unknown_fields)]` (chỉ được đặt tên gạch ngang `home-landing.json` khi khai báo tường minh trong `theme.json`, còn auto-discovery bắt buộc `snake_case`), và theo `BuilderContextTarget::allows_contexts` không chấp nhận **23** `core/*` blocks không hỗ trợ ngữ cảnh `theme_pattern` (`core/list`, `core/contact-form`, `core/archive-*`, `core/entry-*`, `core/breadcrumbs`, `core/language-switcher`, `core/menu`, `core/pattern-ref`, `core/search-results`, `core/site-brand`, `core/template-part`).
   - Khi theme có thư mục `blocks/` không rỗng, `theme_id` bị giới hạn tối đa `32` ký tự `kebab-case`; tệp `functions.js` chạy ở Boa script mode (cấm từ khóa `export` của ES module và bắt buộc song hành hai chiều `manifest.functions` ↔ `functions.js`), còn công cụ MCP `write_theme_file` trong [`tools_theme.rs`](../../cms/crates/opendash-server/src/routes/mcp_http/tools_theme.rs) hiện chỉ ghi tệp văn bản UTF-8.
3. **Nguồn tài liệu AI nội tại còn mỏng, đang có độ lệch schema và cần thích ứng với thay đổi song song trên Orion:**
   - Hàm `ai_docs_markdown()` trong [`schemas.rs`](../../cms/crates/opendash-core/src/schemas.rs) mới chỉ tóm tắt ~25 dòng; đồng thời `schema_json_for_kind("block")` trong cùng tệp đang yêu cầu `"block_id"` và `"template"` thay vì `"schema_version"`, `"id"` và `"render"` của `BlockSchema` thực tế.
   - Do Orion đang thực hiện thay đổi lớn về Open Theme & Plugin trong `cms/`, việc sửa trực tiếp Rust trong `cms/crates/` ngay lúc này sẽ gây xung đột nhánh. Do đó cần thiết kế bộ Skill tách lớp rõ ràng kèm công cụ kiểm tra lệch tự động để dùng được ngay hôm nay và cập nhật tức thì sau khi Orion merge.

---

## Goals

1. **Bộ 3 Skill mô-đun theo chuẩn Progressive Disclosure của Antigravity** đặt tại `.agents/skills/`:
   - `opendash-stitch-to-theme`: Điều phối quy trình 6 pha từ Stitch Project/Screens sang OpenDash Theme hoàn chỉnh (hỗ trợ cả Local CLI Mode lẫn Remote MCP Mode).
   - `opendash-theme-authoring`: Sổ tay kỹ thuật chuẩn hóa cấu trúc thư mục, `theme.json`, 48 `core/*` blocks, custom `blocks/*`, `patterns/*`, MiniJinja templates/helpers, `design_tokens`, self-hosted assets, `functions.js`, l10n và `blueprint.json` (dùng được độc lập ngay cả khi làm theme không qua Stitch).
   - `opendash-theme-qa`: Quy trình và công cụ kiểm chứng tự động bằng Playwright trên server cô lập ở 4 mức khung nhìn (`1440×900`, `1024×768`, `390×844` và `320px` reflow) kèm kiểm tra Studio Mode 1 & Mode 2.
2. **Các công cụ Python chuẩn thư viện gốc (`stdlib`) có `--self-test` đi kèm từng Skill:**
   - `audit_stitch_html.py`: Phân tích HTML xuất từ Stitch thành báo cáo JSON định lượng (bảng màu, font, `tailwind.config` tùy biến, link CDN cần loại bỏ, `href="#"`, ảnh ngoài, form/script giả, thống kê landmark), giúp tiết kiệm hàng chục nghìn token ngữ cảnh.
   - `check_theme_quality.py`: Chạy kiểm tra cấu trúc tĩnh toàn diện trên thư mục theme (cấm rò rỉ CDN ngoài trái phép, kiểm tra namespace `<theme_id>/<slug>` và khóa dự trữ trong `block.json`, kiểm tra `<!-- od:layout {"key":"main"} -->` con trực tiếp của `<main>`, kiểm tra `template-part/` không chứa `<!doctype>`, kiểm tra `patterns/*.json`, kiểm tra `functions.js` không có `export` và khớp `"functions"` trong `theme.json`, cộng tùy chọn gọi `opendash check theme` khi có binary).
   - `sync_contract_check.py`: Đối chiếu trực tiếp các tệp `references/` của skill với mã nguồn Rust hiện hành (`ThemeManifest`, `BlockSchema`, `builtin_blocks/*/block.json`, `schemas.rs`) để phát hiện sớm mọi thay đổi hợp đồng (đặc biệt phục vụ đồng bộ ngay sau khi đợt Open Theme & Plugin của Orion merge).
   - `visual_qa_runner.py`: Khung chạy kiểm thử giao diện Playwright kiểm tra HTTP `200`, `0` lỗi console/pageerror/CSP, `0` request rò rỉ ra ngoài origin, `0` tràn ngang (`scrollWidth <= clientWidth`), ảnh/font nạp đủ và chụp ảnh đối chiếu tại `1440×900`, `1024×768`, `390×844`, `320px`.
3. **Đóng gói phát hành không nhân bản mã nguồn (`cms/packages/opendash-theme-kit/`):**
   - Cung cấp manifest `plugin.json`, `rules/AGENTS.md`, tài liệu hướng dẫn và script `pack-plugin.py` (kèm `--verify` và `--self-test`) gom 3 skill từ `.agents/skills/` thành một gói **Antigravity Plugin** độc lập để cài đặt toàn cục hoặc chia sẻ cho người dùng bên ngoài mà không phải lưu 2 bản copy trùng lặp trong Git.
4. **Tuân thủ Governance của Repo:**
   - Đăng ký đầy đủ 3 skill mới vào danh sách trắng `ACTIVE_SKILLS` của [`.agents/scripts/check-agent-artifacts.py`](../../.agents/scripts/check-agent-artifacts.py) và bảng danh mục [`.agents/skills/README.md`](../../.agents/skills/README.md), giữ frontmatter chuẩn 1 dòng tương thích trình kiểm tra hiện có.

---

## Non-Goals

1. **Không sửa mã nguồn Rust (`cms/crates/`), Admin UI (`cms/admin/`) hoặc thêm SQL migration trong đặc tả này:** Toàn bộ việc vá lệch `schemas.rs` / mở rộng `ai_docs_markdown()` trong `opendash-core` được hoãn sang Pha B sau khi nhánh Open Theme & Plugin của Orion merge vào `main` để giữ xung đột bằng `0`.
2. **Không tự động chỉnh sửa thiết kế gốc trên máy chủ Google Stitch:** Các skill chỉ đọc (`get_project`, `list_screens`, `get_screen`, `list_design_systems`, `download_file`) từ Stitch MCP trừ khi người dùng yêu cầu tạo màn hình mới.
3. **Không nhúng cứng dữ liệu bài viết/ảnh mẫu vào mã nguồn Theme:** Mọi dữ liệu mẫu tái tạo giao diện Stitch phải tách sang `blueprint.json` / fixture `opendash seed` theo đúng bất biến bảo toàn dữ liệu của [`PRODUCT_REQUIREMENTS.md`](../product/PRODUCT_REQUIREMENTS.md).
4. **Không viết skill tạo Plugin chuyên sâu trong đợt này:** Chờ kiến trúc Open Plugin của Orion ổn định trên `main` rồi mới bổ sung `opendash-plugin-authoring` làm mô-đun thứ 4 trong cùng bộ `opendash-theme-kit`.

---

## Critical User Journeys (CUJs)

### CUJ 1 — Chuyển đổi trọn gói một dự án Stitch sang OpenDash Theme (Local CLI Mode)
- **Given:** Người dùng cung cấp Project ID hoặc danh sách Screen ID trên Stitch kèm tên slug theme mong muốn trong workspace có binary `opendash` hoặc mã nguồn repo.
- **When:** Agent kích hoạt `opendash-stitch-to-theme`.
- **Then:** Agent trích xuất HTML + ảnh từ Stitch MCP, chạy `audit_stitch_html.py` để kiểm kê token/CDN/lỗi prototype, lập bảng ánh xạ IA ưu tiên tái sử dụng 48 `core/*` blocks, nạp `opendash-theme-authoring` để sinh theme thư mục chuẩn + `blueprint.json` dữ liệu mẫu, vượt qua `check_theme_quality.py` và `opendash check theme` với `0` lỗi, sau đó nạp `opendash-theme-qa` chạy `visual_qa_runner.py` xác nhận responsive sạch ở `1440px` / `1024px` / `390px` / `320px`.

### CUJ 2 — Dựng hoặc tùy biến Theme từ Stitch trên Website OpenDash chạy từ xa (Remote MCP Mode)
- **Given:** Người dùng kết nối AI Agent với website OpenDash qua `/mcp` (OAuth 2.1 hoặc Bearer Token có quyền `theme_code:write`) và đưa thiết kế Stitch.
- **When:** Agent chạy `opendash-stitch-to-theme` ở chế độ Remote MCP.
- **Then:** Agent đọc `opendash://docs/ai` và `opendash://schemas/theme`, gọi `create_theme` (hoặc `fork_theme`), ghi toàn bộ tệp văn bản UTF-8 nguyên tử qua `write_theme_files`, xử lý minh bạch tài nguyên nhị phân (font/ảnh qua Media API hoặc hướng dẫn gói thư mục), chạy `validate_theme` đạt `valid: true` (`0` chẩn đoán lỗi) và gửi link `preview_theme_route` để chủ sở hữu duyệt trước khi kích hoạt.

### CUJ 3 — Đồng bộ nhanh Hợp đồng Theme sau khi Orion merge Open Theme & Plugin
- **Given:** Nhánh Open Theme & Plugin của Orion vừa merge vào `main` làm thay đổi trường trong `ThemeManifest`, `BlockSchema` hoặc danh sách `builtin_blocks`.
- **When:** Agent hoặc CI bảo trì chạy `python3 .agents/skills/opendash-theme-authoring/scripts/sync_contract_check.py`.
- **Then:** Công cụ chỉ ra chính xác danh sách trường/block vừa thêm hoặc đổi giữa mã nguồn Rust trong `cms/` và các tệp `references/` của skill (đồng thời báo cáo độ lệch nếu có trong `schemas.rs`), giúp cập nhật tài liệu skill trong vài phút mà không bỏ sót trường nào.

### CUJ 4 — Đóng gói Bộ Skill thành Antigravity Plugin Độc lập
- **Given:** Chủ dự án muốn cài bộ skill này vào cấu hình toàn cục (`~/.gemini/config/plugins/opendash-theme-kit`) hoặc xuất bản cho người dùng OpenDash bên ngoài repo.
- **When:** Chạy `python3 cms/packages/opendash-theme-kit/pack-plugin.py --out <dest>`.
- **Then:** Script đóng gói `plugin.json`, `rules/AGENTS.md` và trọn bộ 3 skill (`SKILL.md`, `references/`, `scripts/`) thành gói plugin hợp lệ đã qua kiểm tra tự động (`--verify`).

---

## Technical Plan (Architecture)

### 1. Sơ đồ Kiến trúc Phân tầng & Luồng Dữ liệu

```mermaid
flowchart TD
    S["Google Stitch MCP\n(get_project / list_screens / get_screen / download_file)"] --> A["Skill 1: opendash-stitch-to-theme\n(6-Phase Orchestrator + audit_stitch_html.py)"]
    A -->|"IA Mapping + Reuse-First Decision"| B["Skill 2: opendash-theme-authoring\n(Contract Probe + Modular References)"]
    P["Runtime Contract Probe\n(opendash docs --ai / schema / MCP opendash://)"] -.->|"Live Override"| B
    R["cms/ Rust Source\n(ThemeManifest, BlockSchema, builtin_blocks)"] -.->|"sync_contract_check.py"| B
    B -->|"Local Filesystem / CLI"| L["themes/<slug>/ + blueprint.json\n+ check_theme_quality.py + opendash check"]
    B -->|"Remote /mcp (theme_code:write)"| M["write_theme_files + validate_theme\n+ preview_theme_route"]
    L --> Q["Skill 3: opendash-theme-qa\n(visual_qa_runner.py: 1440 / 1024 / 390 / 320 + Studio)"]
    M --> Q
```

### 2. Cấu trúc Tổ chức Tệp và Trách nhiệm Từng Mô-đun

1. **`.agents/skills/opendash-stitch-to-theme/` (Orchestrator Skill):**
   - `SKILL.md`: Quy trình thực thi 6 pha (Capture & Audit → IA & Block Reuse Mapping → Dual-Mode Authoring → Blueprint Demo Seed → Static & CLI Validation → Visual & Studio QA), quy tắc tiết kiệm token ảnh (`> 2` ảnh màn hình chuyển qua subagent `Model: "flash"` trả về văn bản), và cổng kiểm tra chất lượng ở mỗi pha.
   - `references/stitch-extraction-rules.md`: Quy tắc xử lý đặc thù Stitch (ưu tiên văn bản trong HTML khi screenshot khuyết chữ, đọc `<script>` chứa `tailwind.config` tùy biến, danh sách kiểm tra khử CDN ngoài / `href="#"` / số liệu bịa / bộ lọc tĩnh / form giả, hợp đồng chuyển đổi Desktop sang 4 mức khung nhìn).
   - `references/ia-mapping-matrix.md`: Bảng quyết định ánh xạ thành phần giao diện Stitch sang `template-part/` (`blocks` vs `html`), `page-layouts/`, root templates (`index`, `single-*`, `archive-*`, `taxonomy-*`, `search`, `404`), 48 `core/*` blocks, custom `blocks/<slug>/`, `patterns/*.json`, `design_tokens`, Theme `options`, `declarations` (CPT/Taxonomy/Field Groups) và `blueprint.json`.
   - `scripts/audit_stitch_html.py`: Công cụ CLI Python stdlib (`--html <file-or-dir>`, `--json`, `--self-test`) dùng `html.parser` và biểu thức chính quy bóc tách: tiêu đề, `<meta>`, liên kết CDN ngoài (`tailwindcss`, `fonts.googleapis.com`, `fonts.gstatic.com`, `material-symbols`), khối cấu hình `tailwind.config`, danh sách mã màu hex/rgb/hsl, font-family, liên kết placeholder (`#`, `javascript:`), ảnh ngoài, `<form>` không có `action` hợp lệ, cùng danh sách thẻ landmark (`header`, `nav`, `main`, `section`, `footer`) và các tiêu đề `h1`–`h3`.

2. **`.agents/skills/opendash-theme-authoring/` (Core Contract & Code Structure Skill):**
   - `SKILL.md`: Cây quyết định kiến trúc theme, bước **Runtime Contract Probe** đầu phiên, danh sách lệnh chuẩn Local CLI vs Remote MCP và trình tự kiểm tra bắt buộc.
   - `references/theme-contract.md`: Chuẩn cây thư mục Theme Format V1, toàn bộ trường hợp lệ của `ThemeManifest` ([`declarations.rs`](../../cms/crates/opendash-core/src/theme/declarations.rs)), quy tắc auto-discovery ([`auto_discover.rs`](../../cms/crates/opendash-core/src/theme/auto_discover.rs)), `part_formats` & `part_editor`, `page_layouts`, `declarations` (CPT, Taxonomies, Field Groups) và quy tắc đặt tên tệp tài nguyên `valid_theme_asset_path`.
   - `references/studio-blocks-catalog.md`: Bảng phân nhóm đầy đủ **48 `core/*` blocks** (Layout, Content, Media, Interactive, Marketing, Template-Context & Loop) kèm hướng dẫn khi nào tái sử dụng Core Block, khi nào ghép Pattern, và khi nào viết `blocks/<slug>/{block.json,render.html}` (đầy đủ schema `BlockSchema` thật, 4 khóa dự trữ bị cấm và điều kiện `is_loop_schema_compatible`).
   - `references/templates-and-helpers.md`: Khung chuẩn tài liệu HTML5 đầy đủ, quy tắc cứng của `<!-- od:layout {"key":"main"} -->` ([`layout_regions.rs`](../../cms/crates/opendash-engine/src/theme/layout_regions.rs)), các hàm MiniJinja (`od_head()`, `od_footer()`, `od_part()`, `od_content()`, `od_image()`, `od_icon()`, `od_asset()`, `__()`, `_x()`, `_n()`), bộ lọc (`date_format`, `tojson`, `default`), và biến ngữ cảnh theo từng loại tuyến (`site`, `locale`, `options`, `entry`, `entries`, `term`, `pagination`, `breadcrumbs`, `related_entries`, `taxonomies`).
   - `references/assets-js-and-functions.md`: Biên dịch `design_tokens` (`--od-<group>-<key>`), `core_tailwind`, nhúng font `.woff2` tự chủ (kèm giấy phép `FONT-LICENSES.txt`, `0` request Google Fonts), `styles`/`scripts` enqueue, `functions.js` trong Boa runtime (cú pháp script mode `od.on` / `od.addFilter`, cấm `export`, quyền mặc định vs quyền nhạy cảm), và quy trình đa ngôn ngữ `.pot` / `.po` / `.mo`.
   - `references/blueprint-and-seed.md`: Cấu trúc `SiteBlueprintV1` (`site`, `theme`, `content_types`, `field_groups`, `taxonomies`, `terms`, `media`, `contact_forms`, `entries`, `menus`, `reading`) và cách dùng `opendash seed` / `opendash blueprint apply` tách rời dữ liệu mẫu khỏi gói theme.
   - `scripts/check_theme_quality.py`: Công cụ kiểm tra tĩnh Python stdlib (`<theme_dir>`, `--opendash-bin <bin>`, `--json`, `--self-test`) kiểm tra toàn bộ các bẫy thường gặp trước và cùng với `opendash check theme` (được kiểm thử trực tiếp trên hai theme chuẩn [`opendash-starter-theme`](../../cms/examples/themes/opendash-starter-theme/README.md) và [`opendashcms-theme`](../../cms/examples/themes/opendashcms-theme/README.md)).
   - `scripts/sync_contract_check.py`: Công cụ đối chiếu Python stdlib (`--repo-root <dir>`, `--report-core-drift`, `--json`, `--self-test`) đọc trực tiếp danh sách 48 thư mục `cms/crates/opendash-server/src/builtin_blocks/*/block.json`, các trường `pub` của `ThemeManifest` và `BlockSchema` trong `opendash-core`, đối chiếu với các mã định danh đặt trong dấu backtick (`` `core/<slug>` ``, `` `<field_name>` ``) tại các bảng chuẩn định danh bằng HTML comment `<!-- contract:theme-manifest-fields -->`, `<!-- contract:block-schema-fields -->` và `<!-- contract:core-blocks -->` trong `references/theme-contract.md` & `references/studio-blocks-catalog.md` để bảo đảm tài liệu skill khớp `100%` một cách tất định với codebase; cờ `--report-core-drift` xuất báo cáo chi tiết các trường đang thiếu/lệch trong `cms/crates/opendash-core/src/schemas.rs` để sẵn sàng cho Pha B hậu Orion.

3. **`.agents/skills/opendash-theme-qa/` (Visual, Responsive & Studio Verification Skill):**
   - `SKILL.md`: Quy trình dựng môi trường kiểm thử cô lập (site root tạm + cổng tự do, tuyệt đối không chạm `database/` hay cổng của Demo site ở `main`), chạy kiểm tra tự động đa khung nhìn, đối chiếu với thiết kế Stitch gốc và kiểm tra vòng đời chỉnh sửa trên OpenDash Studio Mode 1 & Mode 2.
   - `references/visual-qa-checklist.md`: Bảng tiêu chí nghiệm thu chi tiết cho Desktop (`1440×900`), Tablet (`1024×768`), Mobile (`390×844`) và Reflow (`320px`), kiểm tra tương phản, điều hướng bàn phím (`Escape`, focus visible), tap target `>= 44×44px`, bảng/code cuộn nội bộ không tràn `documentElement`, không ẩn thanh cuộn, và không rò rỉ dữ liệu nháp.
   - `scripts/visual_qa_runner.py`: Tiện ích CLI Python (`--base-url <url>`, `--routes /,/blog,...`, `--out-dir <dir>`, `--viewports ...`, `--self-test`) tích hợp Playwright kiểm tra tự động mọi tuyến ở cả 4 kích thước màn hình, ghi ảnh chụp màn hình và xuất biên bản JSON (`status`, `overflow_px`, `broken_images`, `external_requests`, `console_errors`, `page_errors`, `csp_violations`). Chế độ `--self-test` kiểm tra toàn bộ logic phân tích báo cáo và tham số mà không cần mở trình duyệt.

4. **Gói Plugin Di động & Quản trị Governance (`cms/packages/opendash-theme-kit/` & `.agents/`):**
   - `cms/packages/opendash-theme-kit/plugin.json`: Manifest chuẩn **Antigravity Plugin** (không phải plugin runtime của OpenDash) gồm các khóa: `"name": "opendash-theme-kit"`, `"author": { "name": "OpenDash Team", "url": "https://opendashcms.com" }`, `"homepage": "https://opendashcms.com"`, `"repository": { "type": "git", "url": "https://github.com/thientran2359/opendash-cms.git" }`.
   - `cms/packages/opendash-theme-kit/pack-plugin.py`: Hỗ trợ `--out <path>` (nếu `<path>` kết thúc bằng `.zip` thì đóng gói kho lưu trữ ZIP có thư mục gốc `opendash-theme-kit/`; ngược lại xuất cây thư mục giải nén `<path>/{plugin.json,README.md,rules/AGENTS.md,skills/{opendash-stitch-to-theme,opendash-theme-authoring,opendash-theme-qa}/...}`), `--verify` (kiểm tra tính toàn vẹn nguồn + đóng gói nháp vào thư mục tạm) và `--self-test`.
   - **Quy tắc liên kết tự chứa (Self-Contained Links):** Mọi liên kết Markdown tương đối bên trong `.agents/skills/<skill>/**` chỉ trỏ nội bộ trong cùng skill (`./references/...`, `./scripts/...`, `../SKILL.md`); các đường dẫn tham chiếu repo (`cms/...`, `docs/...`) viết dạng mã thuần để vừa vượt qua `check-plans.py` trong repo, vừa không tạo liên kết gãy sau khi xuất thành gói plugin độc lập.
   - Cập nhật `ACTIVE_SKILLS` trong [`.agents/scripts/check-agent-artifacts.py`](../../.agents/scripts/check-agent-artifacts.py) và bảng kỹ năng trong [`.agents/skills/README.md`](../../.agents/skills/README.md).

---

## Alternatives Considered

1. **Gộp tất cả vào 1 tệp `SKILL.md` duy nhất (`stitch-to-opendash-theme`):**
   - *Lý do bác bỏ:* Vi phạm nguyên tắc Progressive Disclosure; mỗi lần kích hoạt sẽ nạp toàn bộ hàng nghìn dòng tài liệu Stitch, Block Schema, MiniJinja, Blueprint và Playwright cùng lúc gây lãng phí ngữ cảnh, đồng thời không tái sử dụng riêng phần `opendash-theme-authoring` được khi người dùng muốn viết/sửa theme từ mô tả văn bản không qua Stitch.
2. **Sửa ngay `cms/crates/opendash-core/src/schemas.rs` trong cùng PR này:**
   - *Lý do bác bỏ:* Orion trên macOS đang triển khai thay đổi lớn liên quan trực tiếp đến Open Theme & Plugin trong `cms/`. Sửa `opendash-core` lúc này dễ gây xung đột merge không cần thiết. Việc tách kiểm tra sang `sync_contract_check.py --report-core-drift` giữ xung đột bằng `0` và chuẩn bị sẵn danh sách chính xác để đồng bộ ngay sau khi Orion merge.
3. **Sao chép nguyên bản 3 thư mục skill vào cả `.agents/skills/` và `cms/packages/opendash-theme-kit/skills/`:**
   - *Lý do bác bỏ:* Tạo ra hai bản sao văn bản/script giống hệt nhau trong Git dễ dẫn đến lệch nội dung khi bảo trì (còn symlink gây lỗi trên Windows khi `core.symlinks=false`). Dùng một nguồn chuẩn duy nhất tại `.agents/skills/` kèm script đóng gói `pack-plugin.py` vừa sạch Git vừa hoạt động đồng nhất trên Windows/macOS/Linux.

---

## Non-Functional Requirements

- **Bảo mật & Cách ly Môi trường:** Không lưu token, URL ký sẵn (signed URLs) của Stitch hay thông tin xác thực trong bất kỳ tệp skill/reference nào; `visual_qa_runner.py` và hướng dẫn QA bắt buộc dùng thư mục site tạm + cổng động, tuyệt đối không ghi vào `database/` hoặc `themes/` của thư mục `main`.
- **Hiệu năng & Tiết kiệm Token:** Mỗi `SKILL.md` chính giữ ngắn gọn (`<= 180` dòng), chỉ nạp các tệp `references/*.md` khi bước thực thi cần đến; các tác vụ lặp như bóc tách HTML Stitch và kiểm tra lỗi cú pháp theme được chuyển sang script Python chạy trong `< 1s` thay vì đọc thủ công bằng LLM.
- **Tương thích Đa Nền tảng:** Tất cả script Python chỉ dùng thư viện chuẩn Python 3.11+ (riêng `visual_qa_runner.py` chỉ nạp `playwright` khi chạy kiểm thử trình duyệt thật và chạy `--self-test` thuần stdlib), xử lý đường dẫn chuẩn UTF-8 và dấu gạch chéo POSIX trên cả Windows, macOS và Linux.
- **Khả năng Hoàn tác (Rollback):** Toàn bộ thay đổi chỉ nằm trong `.agents/`, `cms/packages/opendash-theme-kit/` và `docs/designs/`; có thể hoàn tác sạch bằng 1 lệnh `git revert` mà không ảnh hưởng đến binary `opendash`, cơ sở dữ liệu hay gói Admin.

---

## Detailed Implementation Plan

### Target Files to Create/Modify

- `docs/designs/stitch-to-theme-skills.md` *(tạo mới)*: Đặc tả thiết kế EGM cho bộ 3 skill chuyển đổi Stitch sang OpenDash Theme và gói plugin di động.
- `docs/designs/reviews/stitch-to-theme-skills/goldfish_review_report.md` *(tạo mới)*: Biên bản rà soát Goldfish cho đặc tả.
- `docs/designs/SITEMAP.md` *(cập nhật)*: Đăng ký đặc tả mới vào bảng mục lục thiết kế EGM.
- `.agents/skills/opendash-stitch-to-theme/SKILL.md` *(tạo mới)*: Tài liệu điều phối chính của quy trình 6 pha Stitch → OpenDash Theme.
- `.agents/skills/opendash-stitch-to-theme/references/stitch-extraction-rules.md` *(tạo mới)*: Quy tắc bóc tách Stitch MCP, xử lý sai lệch HTML vs ảnh chụp, khử prototype và chính sách trung thực dữ liệu.
- `.agents/skills/opendash-stitch-to-theme/references/ia-mapping-matrix.md` *(tạo mới)*: Ma trận ánh xạ giao diện Stitch sang kiến trúc Template, Layout, Part, Core/Custom Block, Pattern, CPT và Seed của OpenDash.
- `.agents/skills/opendash-stitch-to-theme/scripts/audit_stitch_html.py` *(tạo mới)*: Công cụ phân tích tĩnh HTML xuất từ Stitch kèm `--self-test`.
- `.agents/skills/opendash-theme-authoring/SKILL.md` *(tạo mới)*: Tài liệu dẫn hướng viết/chỉnh sửa OpenDash Theme (Local CLI & Remote MCP) kèm Runtime Contract Probe.
- `.agents/skills/opendash-theme-authoring/references/theme-contract.md` *(tạo mới)*: Hợp đồng cấu trúc thư mục, `theme.json`, auto-discovery, `page_layouts`, `parts`, `declarations` và đường dẫn tài nguyên.
- `.agents/skills/opendash-theme-authoring/references/studio-blocks-catalog.md` *(tạo mới)*: Danh mục đầy đủ 48 `core/*` blocks và hợp đồng `BlockSchema` cho custom theme blocks.
- `.agents/skills/opendash-theme-authoring/references/templates-and-helpers.md` *(tạo mới)*: Chuẩn HTML5, quy tắc `<!-- od:layout {"key":"main"} -->`, hàm/bộ lọc MiniJinja và biến ngữ cảnh theo tuyến.
- `.agents/skills/opendash-theme-authoring/references/assets-js-and-functions.md` *(tạo mới)*: Chuẩn `design_tokens` (`--od-*`), self-hosted fonts/CSS/JS, `functions.js` (Boa runtime) và l10n `.pot`/`.po`/`.mo`.
- `.agents/skills/opendash-theme-authoring/references/blueprint-and-seed.md` *(tạo mới)*: Chuẩn tách dữ liệu mẫu vào `blueprint.json` và lệnh `opendash seed` / `blueprint apply`.
- `.agents/skills/opendash-theme-authoring/scripts/check_theme_quality.py` *(tạo mới)*: Trình kiểm tra chất lượng tĩnh cho gói theme kèm `--self-test`.
- `.agents/skills/opendash-theme-authoring/scripts/sync_contract_check.py` *(tạo mới)*: Trình kiểm tra đồng bộ hợp đồng giữa `references/` và mã nguồn Rust trong `cms/` kèm `--report-core-drift` và `--self-test`.
- `.agents/skills/opendash-theme-qa/SKILL.md` *(tạo mới)*: Quy trình kiểm chứng thị giác, responsive 4 khung nhìn và tương thích Studio Mode 1 & Mode 2.
- `.agents/skills/opendash-theme-qa/references/visual-qa-checklist.md` *(tạo mới)*: Danh mục kiểm tra chi tiết về bố cục, accessibility, bảo mật mạng và Studio round-trip.
- `.agents/skills/opendash-theme-qa/scripts/visual_qa_runner.py` *(tạo mới)*: Công cụ chạy kiểm thử Playwright tự động đa khung nhìn kèm `--self-test`.
- `cms/packages/opendash-theme-kit/plugin.json` *(tạo mới)*: Manifest đóng gói Antigravity Plugin.
- `cms/packages/opendash-theme-kit/rules/AGENTS.md` *(tạo mới)*: Quy tắc định tuyến ngắn kích hoạt bộ skill khi làm việc với Stitch hoặc thư mục theme.
- `cms/packages/opendash-theme-kit/pack-plugin.py` *(tạo mới)*: Công cụ xuất gói Antigravity Plugin độc lập từ `.agents/skills/` kèm `--verify` và `--self-test`.
- `cms/packages/opendash-theme-kit/README.md` *(tạo mới)*: Hướng dẫn cài đặt và sử dụng gói plugin `opendash-theme-kit`.
- `.agents/scripts/check-agent-artifacts.py` *(cập nhật)*: Bổ sung 3 skill mới vào `ACTIVE_SKILLS`.
- `.agents/skills/README.md` *(cập nhật)*: Cập nhật bảng danh mục Active Project Skills.

### Slice S01 — Stitch-to-Theme Orchestrator Skill & HTML Audit Script
- **Dependencies:** None (`origin/main` baseline).
- **File Ownership:** `.agents/skills/opendash-stitch-to-theme/SKILL.md`, `.agents/skills/opendash-stitch-to-theme/references/stitch-extraction-rules.md`, `.agents/skills/opendash-stitch-to-theme/references/ia-mapping-matrix.md`, `.agents/skills/opendash-stitch-to-theme/scripts/audit_stitch_html.py`.
- **Acceptance Criteria:**
  - `SKILL.md` có YAML frontmatter hợp lệ (`name: opendash-stitch-to-theme`, `description` 1 dòng rõ ngữ cảnh kích hoạt), mô tả rõ quy trình 6 pha, quản lý ngân sách ảnh cho subagent và hai chế độ Local CLI / Remote MCP.
  - Hai tệp `references/*.md` bao phủ đầy đủ các bài học thực tế từ hai đợt chuyển đổi Stitch trước đó và bảng ánh xạ IA đầy đủ.
  - `python3 .agents/skills/opendash-stitch-to-theme/scripts/audit_stitch_html.py --self-test` chạy PASS (`exit 0`), phát hiện chính xác CDN links, `tailwind.config` inline, màu sắc, font, `href="#"`, ảnh ngoài, form thiếu action và cấu trúc heading/landmark.
- **Rollback:** Xóa thư mục `.agents/skills/opendash-stitch-to-theme/`.

### Slice S02 — OpenDash Theme Authoring Core Skill, Quality Gate & Contract Sync
- **Dependencies:** Slice S01.
- **File Ownership:** `.agents/skills/opendash-theme-authoring/SKILL.md`, `.agents/skills/opendash-theme-authoring/references/theme-contract.md`, `.agents/skills/opendash-theme-authoring/references/studio-blocks-catalog.md`, `.agents/skills/opendash-theme-authoring/references/templates-and-helpers.md`, `.agents/skills/opendash-theme-authoring/references/assets-js-and-functions.md`, `.agents/skills/opendash-theme-authoring/references/blueprint-and-seed.md`, `.agents/skills/opendash-theme-authoring/scripts/check_theme_quality.py`, `.agents/skills/opendash-theme-authoring/scripts/sync_contract_check.py`.
- **Acceptance Criteria:**
  - `SKILL.md` có YAML frontmatter chuẩn 1 dòng (`name: opendash-theme-authoring`, `description:` `>= 21` ký tự trên 1 dòng) và chỉ dùng liên kết Markdown nội bộ trong skill.
  - Bộ 5 tệp `references/*.md` chứa đầy đủ bảng đánh dấu `<!-- contract:... -->` khớp `100%` với `ThemeManifest`, `BlockSchema`, `layout_regions.rs`, `auto_discover.rs` và toàn bộ **48 `core/*` blocks** hiện có trong `cms/crates/opendash-server/src/builtin_blocks/`.
  - `python3 .agents/skills/opendash-theme-authoring/scripts/check_theme_quality.py --self-test` PASS (`exit 0`), đồng thời chạy kiểm tra thực tế trên cả `cms/examples/themes/opendash-starter-theme` và `cms/examples/themes/opendashcms-theme` đều đạt `ok: true` với `0` lỗi.
  - `python3 .agents/skills/opendash-theme-authoring/scripts/sync_contract_check.py` và `--self-test` đều PASS (`exit 0`), xác nhận `0` sai lệch giữa `references/` và mã nguồn Rust hiện tại, đồng thời `--report-core-drift` xuất đúng các điểm lệch đã biết trong `schemas.rs`.
- **Rollback:** Xóa thư mục `.agents/skills/opendash-theme-authoring/`.

### Slice S03 — Theme Visual & Studio QA Skill and Playwright Runner
- **Dependencies:** Slice S02.
- **File Ownership:** `.agents/skills/opendash-theme-qa/SKILL.md`, `.agents/skills/opendash-theme-qa/references/visual-qa-checklist.md`, `.agents/skills/opendash-theme-qa/scripts/visual_qa_runner.py`.
- **Acceptance Criteria:**
  - `SKILL.md` có YAML frontmatter chuẩn 1 dòng (`name: opendash-theme-qa`, `description:` `>= 21` ký tự trên 1 dòng), không dùng thư mục tên cấm (`secrets`, `credentials`, `tokens`, `runtime`, `cache`, `logs`), và cùng `visual-qa-checklist.md` quy định rõ cách chạy server cô lập (site root tạm + cổng tự do), kiểm thử 4 mức khung nhìn (`1440×900`, `1024×768`, `390×844`, `320px`), đối chiếu ảnh Stitch và kiểm chứng Studio Mode 1 & Mode 2.
  - `python3 .agents/skills/opendash-theme-qa/scripts/visual_qa_runner.py --self-test` chạy PASS (`exit 0`) chỉ với Python stdlib, xác minh đầy đủ bộ đánh giá báo cáo QA và tham số dòng lệnh.
- **Rollback:** Xóa thư mục `.agents/skills/opendash-theme-qa/`.

### Slice S04 — Portable Antigravity Plugin Kit & Active Skill Governance
- **Dependencies:** Slice S01, Slice S02, Slice S03.
- **File Ownership:** `cms/packages/opendash-theme-kit/plugin.json`, `cms/packages/opendash-theme-kit/rules/AGENTS.md`, `cms/packages/opendash-theme-kit/pack-plugin.py`, `cms/packages/opendash-theme-kit/README.md`, `.agents/scripts/check-agent-artifacts.py`, `.agents/skills/README.md`.
- **Acceptance Criteria:**
  - `python3 cms/packages/opendash-theme-kit/pack-plugin.py --self-test` và `--verify` chạy PASS (`exit 0`), chứng minh xuất được gói Antigravity Plugin hoàn chỉnh (gồm `plugin.json`, `rules/AGENTS.md` và cả 3 thư mục skill kèm scripts/references) sang thư mục tạm và tệp `.zip`.
  - `python3 .agents/scripts/check-agent-artifacts.py` và `python3 cms/scripts/check-plans.py` chạy PASS (`exit 0`) với đầy đủ liên kết Markdown tương đối hợp lệ.
- **Rollback:** Hoàn tác thay đổi trên `.agents/scripts/check-agent-artifacts.py`, `.agents/skills/README.md` và xóa `cms/packages/opendash-theme-kit/`.

### Verification Plan

Vì đặc tả không sửa mã Rust hay Admin TypeScript (`0` thay đổi trong `cms/crates/` và `cms/admin/`), quy trình kiểm chứng thực thi đầy đủ các cổng chuẩn hóa kiến trúc, tài liệu, quản trị skill và kiểm thử tự động toàn bộ công cụ mới:

```bash
# Cổng chuẩn hóa kiến trúc, kế hoạch EGM và quản trị .agents (Tầng 1):
python3 cms/scripts/check-standards.py
python3 cms/scripts/check-standards.py --self-test
python3 cms/scripts/check-plans.py
python3 cms/scripts/check-plans.py --self-test
python3 .agents/scripts/check-agent-artifacts.py

# Kiểm thử tự động (--self-test) cho toàn bộ 4 công cụ Python mới:
python3 .agents/skills/opendash-stitch-to-theme/scripts/audit_stitch_html.py --self-test
python3 .agents/skills/opendash-theme-authoring/scripts/check_theme_quality.py --self-test
python3 .agents/skills/opendash-theme-authoring/scripts/sync_contract_check.py --self-test
python3 .agents/skills/opendash-theme-qa/scripts/visual_qa_runner.py --self-test
python3 cms/packages/opendash-theme-kit/pack-plugin.py --self-test
python3 cms/packages/opendash-theme-kit/pack-plugin.py --verify

# Kiểm chứng thực tế trên các theme chuẩn và mã nguồn Rust hiện hành trong repo:
python3 .agents/skills/opendash-theme-authoring/scripts/check_theme_quality.py cms/examples/themes/opendash-starter-theme
python3 .agents/skills/opendash-theme-authoring/scripts/check_theme_quality.py cms/examples/themes/opendashcms-theme
python3 .agents/skills/opendash-theme-authoring/scripts/sync_contract_check.py --report-core-drift

# Kiểm tra định dạng Rust workspace & vệ sinh diff:
cargo fmt --manifest-path cms/Cargo.toml --all --check
python3 cms/scripts/run-tests.py --changed
git diff --check
```

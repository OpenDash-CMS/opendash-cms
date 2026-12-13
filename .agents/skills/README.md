# Active Project Skills (Quy trình 7 Bước Feature-Worktree EGM)

Theo **Owner Directive 2026-11-27** ([`AGENTS.md`](../../AGENTS.md), [ADR-0010](../../docs/decisions/ADR-0010-agent-project-and-merge-authority.md)), OpenDash vận hành theo luồng **1 Feature = 1 Worktree (`feat/<slug>` / `chore/<slug>`) = 1 PR** với kiểm chứng Tầng 1 gom cuối tính năng. Các skill Harbor/Forge/CoS cũ (`atlas-task-dispatch`, `github-task-pickup`) đã được dọn khỏi workspace và lưu trong Git history.

| Skill | Vai trò chính | Mục đích |
| --- | --- | --- |
| [`opendash-elephant`](opendash-elephant/SKILL.md) | Elephant / Agent trực tiếp | Nạp ngữ cảnh kiến trúc, `GoldfishContext`, kiểm chứng 3 tầng và quy trình 7 bước EGM |
| [`opendash-theme`](opendash-theme/SKILL.md) | Theme | Điều phối quy trình từ yêu cầu đến bàn giao qua MCP hoặc REST. |
| [`opendash-theme-design`](opendash-theme-design/SKILL.md) | Theme | Lập sitemap, hệ thiết kế và bản đồ chỉnh sửa theo từng section. |
| [`opendash-stitch-to-theme`](opendash-stitch-to-theme/SKILL.md) | Agent phát triển Theme / MCP | Nhập Stitch qua adapter, giữ nguyên đường dẫn script và tài liệu |
| [`opendash-theme-authoring`](opendash-theme-authoring/SKILL.md) | Agent phát triển Theme / MCP | Chuẩn hóa `theme.json` (`tailwind: "runtime"`), `--od-*` / `--od-token-*`, block và field set theo site, auto `.po`→`.mo`, `od_query`/`od_customer()`, `functions.js` & `blueprint.json` |
| [`opendash-plugin-authoring`](opendash-plugin-authoring/SKILL.md) | Agent phát triển Plugin / MCP | Chuẩn hóa Open Plugin (`manifest_schema` `1..=4`, `assets/*` `content_base64`, `od.db`, `od.jobs`, `admin_pages`, `metabox`) & `check_plugin_quality.py` |
| [`opendash-theme-release`](opendash-theme-release/SKILL.md) | Theme | Bàn giao ZIP, triển khai site và khôi phục |
| [`opendash-theme-qa`](opendash-theme-qa/SKILL.md) | Agent phát triển Theme / QA | Kiểm chứng trình duyệt 4 khung nhìn (`1440`/`1024`/`390`/`320`), QA từ xa theme chưa kích hoạt (`--preview-theme`), đối chiếu Stitch & Studio Mode 1/2 |
| [`github-pr-review-merge`](github-pr-review-merge/SKILL.md) | Coordinator / Agent trực tiếp | Review Feature PR, kiểm chứng Tầng 1, merge sau khi Owner chốt (Bước 7) và dọn worktree |

## Theme Development Kit

- K01 ghi nhận Stitch từng điều phối cả triển khai, authoring cũng hướng dẫn triển khai và nhiều nơi chép lại số block. K02 giao luồng chung và bàn giao cho opendash-theme. K03 giao phân tích giao diện cho opendash-theme-design. Stitch chỉ giữ khâu nhập, [ma trận](opendash-stitch-to-theme/references/ia-mapping-matrix.md) và [audit HTML](opendash-stitch-to-theme/scripts/audit_stitch_html.py).
- K04–K05 giao thao tác CMS, schema và catalog cho authoring. QA sở hữu bằng chứng kiểm thử. Plugin authoring chỉ áp dụng khi cần mở rộng plugin. K06–K08 giao ma trận kiểm thử cho QA, bàn giao cho release và lịch sử phiên cho opendash-theme.
- Khi thêm skill, cập nhật [allowlist](../scripts/check-agent-artifacts.py) và [kit](../../cms/packages/opendash-theme-kit/README.md) gồm plugin.json, rules, pack-plugin.py, ví dụ và kiểm tra gói. Giữ nguồn chung ở đây. Studio riêng quản lý hàng chờ, site nội bộ và Panel. Chỉ xuất bản theme đã phát hành.

## Các Skill EGM Đi kèm Plugin (`egm`)

1. **`/egm-brainstorm`**: Khám phá bài toán cùng chủ dự án và gọi Goldfish phản biện sớm (`concepts_brief.md`).
2. **`/egm-draft`**: Soạn đặc tả thiết kế kỹ thuật (kèm Slice nội bộ & đặt trước số migration nếu chạy song song), lưu vào [`docs/designs/<feature>.md`](../../docs/designs/README.md) và đăng ký vào [`docs/designs/SITEMAP.md`](../../docs/designs/SITEMAP.md).
3. **`/egm-review`** / **`/egm-review-loop`** + **`/egm-resolve`**: Khởi chạy swarm Goldfish đối chiếu đặc tả với code thật trong `cms/` theo cỡ tính năng.
4. **`/egm-bootstrap`**: Tạo/cập nhật cây `README.md` cấp thư mục trong `cms/`.
5. **`/egm-drift-report`**: Đối chiếu `docs/` với `cms/` ngay trên `feat/<slug>` (cuối Bước 5) và định kỳ trước release.

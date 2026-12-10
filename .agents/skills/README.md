# Active Project Skills (Quy trình 7 Bước Feature-Worktree EGM)

Theo **Owner Directive 2026-11-27** ([`AGENTS.md`](../../AGENTS.md), [ADR-0010](../../docs/decisions/ADR-0010-agent-project-and-merge-authority.md)), OpenDash vận hành theo luồng **1 Feature = 1 Worktree (`feat/<slug>` / `chore/<slug>`) = 1 PR** với kiểm chứng Tầng 1 gom cuối tính năng. Các skill Harbor/Forge/CoS cũ (`atlas-task-dispatch`, `github-task-pickup`) đã được dọn khỏi workspace và lưu trong Git history.

| Skill | Vai trò chính | Mục đích |
| --- | --- | --- |
| [`opendash-elephant`](opendash-elephant/SKILL.md) | Elephant / Agent trực tiếp | Nạp ngữ cảnh kiến trúc, `GoldfishContext`, kiểm chứng 3 tầng và quy trình 7 bước EGM |
| [`opendash-stitch-to-theme`](opendash-stitch-to-theme/SKILL.md) | Agent phát triển Theme / MCP | Điều phối quy trình 6 pha chuyển đổi thiết kế Google Stitch sang OpenDash Theme & website sống (`/mcp` + `/api/v1/*`, `--preview-theme` QA) |
| [`opendash-theme-authoring`](opendash-theme-authoring/SKILL.md) | Agent phát triển Theme / MCP | Chuẩn hóa `theme.json` (`tailwind: "runtime"`), `--od-*` / `--od-token-*`, `69` `core/*` blocks và `20` `core/*` Block Field Sets, auto `.po`→`.mo`, `od_query`/`od_customer()`, `functions.js` & `blueprint.json` |
| [`opendash-plugin-authoring`](opendash-plugin-authoring/SKILL.md) | Agent phát triển Plugin / MCP | Chuẩn hóa Open Plugin (`manifest_schema` `1..=4`, `assets/*` `content_base64`, `od.db`, `od.jobs`, `admin_pages`, `metabox`) & `check_plugin_quality.py` |
| [`opendash-theme-qa`](opendash-theme-qa/SKILL.md) | Agent phát triển Theme / QA | Kiểm chứng trình duyệt 4 khung nhìn (`1440`/`1024`/`390`/`320`), QA từ xa theme chưa kích hoạt (`--preview-theme`), đối chiếu Stitch & Studio Mode 1/2 |
| [`github-pr-review-merge`](github-pr-review-merge/SKILL.md) | Coordinator / Agent trực tiếp | Review Feature PR, kiểm chứng Tầng 1, merge sau khi Owner chốt (Bước 7) và dọn worktree |

## Các Skill EGM Đi kèm Plugin (`egm`)

1. **`/egm-brainstorm`**: Khám phá bài toán cùng chủ dự án và gọi Goldfish phản biện sớm (`concepts_brief.md`).
2. **`/egm-draft`**: Soạn đặc tả thiết kế kỹ thuật (kèm Slice nội bộ & đặt trước số migration nếu chạy song song), lưu vào [`docs/designs/<feature>.md`](../../docs/designs/README.md) và đăng ký vào [`docs/designs/SITEMAP.md`](../../docs/designs/SITEMAP.md).
3. **`/egm-review`** / **`/egm-review-loop`** + **`/egm-resolve`**: Khởi chạy swarm Goldfish đối chiếu đặc tả với code thật trong `cms/` theo cỡ tính năng.
4. **`/egm-bootstrap`**: Tạo/cập nhật cây `README.md` cấp thư mục trong `cms/`.
5. **`/egm-drift-report`**: Đối chiếu `docs/` với `cms/` ngay trên `feat/<slug>` (cuối Bước 5) và định kỳ trước release.

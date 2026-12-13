# OpenDash CMS — Khu vực hỗ trợ Agent (`.agents/`)

Thư mục `.agents/` lưu trữ các skill và chuẩn vận hành cho quy trình **7 bước EGM Tinh gọn (Feature Worktree `feat/<slug>`)** theo chỉ đạo ngày `2026-11-27` ([`AGENTS.md`](../AGENTS.md), [ADR-0010](../docs/decisions/ADR-0010-agent-project-and-merge-authority.md)). Tài liệu sản phẩm, kiến trúc và thiết kế nằm tại [`docs/`](../docs/README.md) và [`docs/designs/SITEMAP.md`](../docs/designs/SITEMAP.md).

- [`skills/README.md`](skills/README.md): **Các skill hợp lệ** được phép active trong [`.agents/scripts/check-agent-artifacts.py`](scripts/check-agent-artifacts.py):
  - [`opendash-elephant`](skills/opendash-elephant/SKILL.md): nạp ngữ cảnh kiến trúc, `GoldfishContext`, kiểm chứng 3 tầng và quy trình 7 bước EGM.
  - [`opendash-theme`](skills/opendash-theme/SKILL.md) — Điều phối quy trình từ yêu cầu đến bàn giao qua MCP hoặc REST.
  - [`opendash-theme-design`](skills/opendash-theme-design/SKILL.md) — Lập sitemap, hệ thiết kế và bản đồ chỉnh sửa theo từng section.
  - [`opendash-stitch-to-theme`](skills/opendash-stitch-to-theme/SKILL.md): tiếp nhận thiết kế Stitch và chuyển sang quy trình theme chung.
  - [`opendash-theme-authoring`](skills/opendash-theme-authoring/SKILL.md): chuẩn hóa `Theme Format V1`, Studio blocks, Token-First CSS, `functions.js`, `blueprint.json` và `/mcp`.
  - [`opendash-plugin-authoring`](skills/opendash-plugin-authoring/SKILL.md): chuẩn hóa Open Plugin V1–V4 (`od.db`, `od.jobs`, `admin_pages`, `metabox`, Wasmi/Boa).
  - [`opendash-theme-release`](skills/opendash-theme-release/SKILL.md) — kiểm tra điều kiện bàn giao và khôi phục.
  - [`opendash-theme-qa`](skills/opendash-theme-qa/SKILL.md): kiểm chứng trình duyệt đa khung nhìn (`1440`/`1024`/`390`/`320`), QA theme chưa kích hoạt và Studio Mode 1/2.
  - [`github-pr-review-merge`](skills/github-pr-review-merge/SKILL.md): review & merge Feature PR sau khi hoàn tất kiểm chứng Tầng 1 và Owner chốt bước cuối.
- [`agents.yaml`](agents.yaml), [`AGENT_OPERATING_STANDARD.md`](AGENT_OPERATING_STANDARD.md), [`GITHUB_WORKFLOW.md`](GITHUB_WORKFLOW.md), [`GIT_WORKTREE_IDENTITY.md`](GIT_WORKTREE_IDENTITY.md): định danh agent (`Atlas`, `Aster`, `Nova`, `Orion`), chuẩn Feature Worktree và cấu hình Git identity theo worktree.
- [`archive/README.md`](archive/README.md), [`research/README.md`](research/README.md), [`scripts/README.md`](scripts/README.md): ghi chú dọn dẹp tài liệu lịch sử và script kiểm tra an toàn `.agents/`.

Không lưu thông tin xác thực, khóa bí mật, log runtime hoặc bản sao SQLite vào Git. Kiểm tra bằng `python3 .agents/scripts/check-agent-artifacts.py`.

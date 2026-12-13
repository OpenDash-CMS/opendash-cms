# Active Project Skills (Quy trình 7 Bước Feature-Worktree EGM)

Theo **Owner Directive 2026-11-27** ([`AGENTS.md`](../../AGENTS.md), [ADR-0010](../../docs/decisions/ADR-0010-agent-project-and-merge-authority.md)), OpenDash vận hành theo luồng **1 Feature = 1 Worktree (`feat/<slug>` / `chore/<slug>`) = 1 PR** với kiểm chứng Tầng 1 gom cuối tính năng. Các skill Harbor/Forge/CoS cũ (`atlas-task-dispatch`, `github-task-pickup`) đã được dọn khỏi workspace và lưu trong Git history.

| Skill | Vai trò chính | Mục đích |
| --- | --- | --- |
| [`opendash-elephant`](opendash-elephant/SKILL.md) | Elephant / Agent trực tiếp | Nạp ngữ cảnh kiến trúc, `GoldfishContext`, kiểm chứng 3 tầng và quy trình 7 bước EGM |
| [`github-pr-review-merge`](github-pr-review-merge/SKILL.md) | Coordinator / Agent trực tiếp | Review Feature PR, kiểm chứng Tầng 1, merge sau khi Owner chốt (Bước 7) và dọn worktree |

## Theme Development Kit

Bảy skill theme và plugin được quản lý trong [OpenDash Skills](https://github.com/OpenDash-CMS/opendash-skills). Dùng checkout riêng hoặc bộ kit đã xác minh. Không cài bản sao vào thư mục skill phát triển CMS.

## Các Skill EGM Đi kèm Plugin (`egm`)

1. **`/egm-brainstorm`**: Khám phá bài toán cùng chủ dự án và gọi Goldfish phản biện sớm (`concepts_brief.md`).
2. **`/egm-draft`**: Soạn đặc tả thiết kế kỹ thuật (kèm Slice nội bộ & đặt trước số migration nếu chạy song song), lưu vào [`docs/designs/<feature>.md`](../../docs/designs/README.md) và đăng ký vào [`docs/designs/SITEMAP.md`](../../docs/designs/SITEMAP.md).
3. **`/egm-review`** / **`/egm-review-loop`** + **`/egm-resolve`**: Khởi chạy swarm Goldfish đối chiếu đặc tả với code thật trong `cms/` theo cỡ tính năng.
4. **`/egm-bootstrap`**: Tạo/cập nhật cây `README.md` cấp thư mục trong `cms/`.
5. **`/egm-drift-report`**: Đối chiếu `docs/` với `cms/` ngay trên `feat/<slug>` (cuối Bước 5) và định kỳ trước release.

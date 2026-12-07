# GitHub Workflow OpenDash — Feature Worktree

> Tài liệu chuẩn hóa quy trình Git & Pull Request hiện hành từ `Owner Directive 2026-11-27` (`AGENTS.md`, [ADR-0010](../docs/decisions/ADR-0010-agent-project-and-merge-authority.md)). Quy trình cũ về `agent/<name>`, GitHub Project #3 và tách Issue từng Slice cho Harbor/Forge đã ngừng áp dụng.

## 1. Quy ước Nhánh & Worktree

- **Repository duy nhất:** `OpenDash-CMS/opendash-cms`.
- **Thư mục `main` dùng chung:** luôn giữ sạch ở nhánh `main` (dành cho demo site / tham chiếu). Tuyệt đối không sửa code trực tiếp hoặc chuyển nhánh trong checkout gốc.
- **Nhánh tính năng:** `feat/<slug>`, `fix/<slug>`, `chore/<slug>`, `docs/<slug>`, `refactor/<slug>` trong worktree anh em `../worktrees/<agent>-<slug>` (hoặc `../../worktrees/<agent>-<slug>` trong `repos/`) tạo qua [`cms/scripts/worktree.py`](../cms/scripts/worktree.py).
- **Giới hạn đồng thời:** Tối đa 2–3 active worktree/máy; xóa ngay sau khi PR đã merge vào `main`.

## 2. Danh tính & Commit

Bốn coordinator/implementer (`Atlas`, `Aster`, `Nova`, `Orion`) dùng chung tài khoản GitHub đã xác thực (trong Organization `OpenDash-CMS`); truy vết theo từng worktree bằng `git config --worktree user.name "<Agent>"` ([GIT_WORKTREE_IDENTITY.md](GIT_WORKTREE_IDENTITY.md)) mà không sửa `git config --global`.

```bash
git commit -m "feat(<scope>): mô tả ngắn" -m "Agent: <Agent>"
```

## 3. Pull Request & Review Gate

- Mỗi tính năng mở **1 PR duy nhất** dùng mẫu [`.github/PULL_REQUEST_TEMPLATE.md`](../.github/PULL_REQUEST_TEMPLATE.md), ghi rõ `Agent`, Design Spec nguồn, phạm vi files, kết quả kiểm chứng thực tế (`PASS / FAIL / NOT_RUN`) và giới hạn còn lại.
- Reviewer hoặc tác giả tự kiểm tra phải ghi rõ **`Reviewed head SHA`**, kết quả CI/Tầng 1 thực chạy và chỉ merge vào `main` **sau khi Owner xác nhận** tại Bước 7 ([`github-pr-review-merge`](skills/github-pr-review-merge/SKILL.md)).
- Tuyệt đối không force-push `main`, không bỏ qua required CI checks, và luôn giữ `git diff --check` sạch.

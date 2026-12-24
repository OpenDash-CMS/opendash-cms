# Chuẩn thao tác vận hành OpenDash

> **Quy trình Chuẩn 7 Bước EGM Tinh gọn (`Owner Directive 2026-11-27` & `2026-11-30`):**
> Áp dụng thống nhất cho **4 agent điều phối & thực thi trực tiếp (`Atlas`, `Aster`, `Nova`, `Orion`)** theo [`AGENTS.md`](../AGENTS.md) và [ADR-0010](../docs/decisions/ADR-0010-agent-project-and-merge-authority.md). Quy trình CoS dispatch / Harbor / Forge trước `2026-11-27` đã ngừng sử dụng và lưu trong Git history.

## 1. Công cụ & Nguồn Trạng thái Thực tế

| Việc cần làm | Công cụ ưu tiên | Lưu ý |
| --- | --- | --- |
| Đọc/cập nhật PR, comments, reviews, CI trên `opendash-cms` | GitHub CLI (`gh`) / GitHub Connector | Luôn kiểm tra trạng thái live từ GitHub; không suy đoán từ file lưu cũ. |
| Tạo/xóa Feature Worktree song song | [`cms/scripts/worktree.py`](../cms/scripts/worktree.py) | Giữ sạch thư mục repo gốc ở `main`; mọi thay đổi chỉ nằm trong `../worktrees/<agent>-<slug>` (hoặc `../../worktrees/<agent>-<slug>` khi repo đặt trong `repos/`). |
| Tra cứu mã nguồn & tài liệu | `codegraph_explore` / `node cms/scripts/codegraph-query.mjs` | Đọc file thật trong `cms/` để xác minh trước khi kết luận. |

## 2. Trình tự Thực thi 1 Feature (`1 Worktree = 1 Branch = 1 PR`)

1. **Nghiên cứu & Đặc tả EGM (Bước 2–3):** Nạp [`opendash-elephant`](skills/opendash-elephant/SKILL.md) và [`docs/designs/SITEMAP.md`](../docs/designs/SITEMAP.md); soạn spec trong `docs/designs/<feature>.md` (đặt trước số migration cố định nếu có SQL), chạy Goldfish theo cỡ tính năng, rồi tóm tắt tự nhiên cho Owner.
2. **Duyệt hướng (Cổng Owner #1 — Bước 4):** Khi Owner duyệt, ghi `Status: Approved`, `Approved By`, `Approval Evidence`, `Goldfish Review` và đăng ký vào `SITEMAP.md`.
3. **Triển khai trọn gói trên Feature Worktree (Bước 5):**
   - Tạo worktree anh em bằng `python3 cms/scripts/worktree.py create <slug> --agent <Agent>` và cấu hình Git identity theo [Git worktree identity](GIT_WORKTREE_IDENTITY.md).
   - Code tuần tự từng Slice `S01..Sn` và commit checkpoint; giữa các Slice **chỉ chạy Tầng 0** (`python3 cms/scripts/run-tests.py --check` và `npm --prefix cms/admin run typecheck` nếu sửa Admin).
   - Khi xong toàn bộ tính năng: đồng bộ `origin/main` **1 lần**, chạy trọn **Tầng 1** (`python3 cms/scripts/check-tier1-fast.py`, `npm run build` nếu sửa Admin, `python3 cms/scripts/run-tests.py --changed`, E2E của tính năng) và rà drift trước khi mở **1 Feature PR** duy nhất.
4. **Báo cáo & Merge (Cổng Owner #2 — Bước 6–7):** Trình bày rõ kết quả thực chạy, giới hạn (nếu có) và link PR. Khi Owner chốt merge, kéo `origin/main` lần cuối (chỉ re-test phần ảnh hưởng nếu `main` vừa có commit mới), merge vào `main`, cập nhật `SITEMAP.md` + `docs/verification/` + `codegraph sync`, rồi dọn branch/worktree và symlink `cms/target` bằng `worktree.py remove`.
5. **Tầng 2 (`--group all --release`):** Chỉ chạy theo đợt release (sau 3–5 tính năng) hoặc khi Owner yêu cầu; không gắn vào mỗi Feature PR.

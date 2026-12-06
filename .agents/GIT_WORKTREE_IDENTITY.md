# Git Identity theo từng Worktree (`Atlas`, `Aster`, `Nova`, `Orion`)

Giữ nguyên `git config --global user.name` và `user.email` của máy người dùng; mỗi Feature Worktree tự gắn `user.name` riêng bằng `extensions.worktreeConfig`. Xem [GitHub workflow](GITHUB_WORKFLOW.md) và [agents.yaml](agents.yaml).

| Agent | Máy / Môi trường | `user.name` kỳ vọng |
| --- | --- | --- |
| `Atlas` | Codex Windows | `Atlas` |
| `Aster` | Codex macOS | `Aster` |
| `Nova` | Antigravity Windows | `Nova` |
| `Orion` | Antigravity macOS | `Orion` |

## Cách chuẩn (Tự động qua `worktree.py`)

```bash
python3 cms/scripts/worktree.py create <slug> --agent <Agent>
```

Lệnh trên tự tạo worktree từ `origin/main`, bật `git config --local extensions.worktreeConfig true` nếu cần, và gán `git config --worktree user.name "<Agent>"` đúng worktree mới.

## Kiểm tra & Hoàn tác thủ công

```bash
# Kiểm tra config hiệu lực của worktree hiện tại
git config --show-origin --show-scope --get user.name
git config --get user.email

# Hoàn tác riêng trên worktree hiện tại (không tắt extensions.worktreeConfig dùng chung)
git config --worktree --unset user.name
```

- Tuyệt đối không chạy `git config --global user.name "<Agent>"` hoặc `git config --local user.name "<Agent>"` trên repo dùng chung.
- Khi làm việc trên repo chính hoặc bất kỳ repo ngoài `opendash-cms`, giữ nguyên danh tính Git sẵn có của người dùng.

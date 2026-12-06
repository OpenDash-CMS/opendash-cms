# Công cụ hỗ trợ agent (`.agents/scripts/`)

- [`check-agent-artifacts.py`](check-agent-artifacts.py): kiểm tra toàn bộ file trong `.agents/` để bảo đảm chỉ có các skill được phê duyệt trong `ACTIVE_SKILLS` tồn tại, không có hook nền bị loại bỏ hoặc file runtime/secret lọt vào Git.

```shell
python3 .agents/scripts/check-agent-artifacts.py
```

*(Công cụ tạo/xóa Feature Worktree và shared Cargo target cache dùng [`cms/scripts/worktree.py`](../../cms/scripts/worktree.py); các script dispatch Harbor/Forge/CoS cũ đã được dọn về Git history theo `Owner Directive 2026-11-27`.)*

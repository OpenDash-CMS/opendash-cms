## Performance V1.1.1

- **[Low] Intentional deviation** — Phân bổ file kiểm thử và module helper.
  - Design — [S04 và S05](../../designs/performance-v1-1-1.md#L112) dự kiến gom test worker trong warm.rs và mở rộng harness V1.1.
  - Code — [warm/retry.rs](../../../cms/crates/opendash-server/src/routes/public_content/warm/retry.rs#L7) cô lập quyết định retry cùng test barrier. [performance_v111_ab.py](../../../cms/scripts/performance_v111_ab.py#L13) chạy A/B riêng để tách điều kiện mạng và trình duyệt khỏi ma trận chính. Hai bộ E2E V1 cũng được cập nhật để nhận biết guest-status và fallback.
  - Record — 9ca69c61, 44675700, 53afe5c5.
  - Priority — Thay đổi cách tổ chức file để giữ giới hạn LOC và kiểm tra luồng cũ.
  - Proposed action — Accept deviation.

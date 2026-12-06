# Cloud Template Library — Operations & Publishing Runbook

Tài liệu này hướng dẫn phát hành, cập nhật nguyên tử (atomic swap) và bảo trì feed công khai `CloudLibraryV1` (`/cloud-library/v1/*`) trên hệ thống phục vụ của `opendashcms.com` mà **không cần sidecar file server** rời.

---

## 1. Kiến trúc Zero-Proxy trên Single Binary

Từ Pha 2 (`S05`), binary `opendash` tích hợp route read-only `GET /cloud-library/v1/{*rel_path}` ([`public_feed.rs`](../../cms/crates/opendash-server/src/routes/cloud_library/public_feed.rs)):

- **Hành vi mặc định trên site người dùng:** Khi `<site_root>/cloud-library/v1/` không tồn tại, mọi request tới `/cloud-library/v1/*` trả ngay `404 Not Found` (`0` chi phí cấu hình).
- **Hành vi trên host phát hành (`opendashcms.com`):** Khi `<site_root>/cloud-library/v1/` có mặt trên đĩa (dưới dạng thư mục thật, không symlink), `opendash` phục vụ trực tiếp `index.json`, `items/*.json`, `assets/*.webp`, `previews/*.webp` kèm:
  - `Cache-Control: public, max-age=300`
  - Strong SHA-256 `ETag` + phản hồi `304 Not Modified` cho `If-None-Match`
  - `X-Content-Type-Options: nosniff`
  - Chặn tuyệt đối path traversal (`..`), dotfile (`.`), symlink và phần mở rộng ngoài `{json, webp, png, jpg, jpeg}` (giới hạn `<= 8 MiB/file`).
- Hoạt động đồng nhất phía sau cả **Caddy (`reverse_proxy`)** lẫn **Cloudflare Tunnel** ([`live-main-demo.md`](live-main-demo.md)).

```text
cms/cloud-library/ (Git source: 26 items + 15 assets + 52 previews)
        │  python3 cms/scripts/build-cloud-library.py --output-dir <staging>
        ▼
<site_root>/cloud-library/v1/   ──▶  opendash GET /cloud-library/v1/{*rel_path}
                                          ├── https://opendashcms.com/cloud-library/v1/index.json
                                          └── https://opendashcms.com/templates (cloud-library-gallery)
```

---

## 2. Quy trình Biên soạn & Tái tạo Preview `.webp`

Khi thêm hoặc chỉnh sửa mẫu trong `cms/cloud-library/`:

1. *(Nếu cần tạo lại media mẫu `.webp`)* Chạy:
   ```bash
   "/Users/thientran/Local Sites/opendash-workspace/.venv-e2e/bin/python" cms/scripts/generate-cloud-library-assets.py
   ```
2. Kiểm tra schema đóng gói & SHA-256 tài sản:
   ```bash
   python3 cms/scripts/build-cloud-library.py --self-test
   python3 cms/scripts/build-cloud-library.py --check
   ```
3. Build `opendash` (nếu đã sửa server/blocks) và tái tạo toàn bộ ảnh chụp `.webp` Desktop (`800×500`) + Mobile (`390×620`) từ instance CMS thật (đồng thời xác thực `POST /api/admin/cloud-library/import` trên toàn bộ mẫu):
   ```bash
   cargo build --manifest-path cms/Cargo.toml -p opendash-server --bin opendash
   "/Users/thientran/Local Sites/opendash-workspace/.venv-e2e/bin/python" cms/scripts/capture-cloud-library-previews.py
   ```

---

## 3. Phát hành Atomic lên `opendashcms.com` (Live Host / VPS)

> **Lưu ý an toàn:** Không chạy lệnh triển khai vào `<site_root>` của live service đang hoạt động từ feature worktree; Owner tự cập nhật trên checkout `main` hoặc VPS triển khai sau khi merge PR.

```bash
SITE_ROOT=/var/lib/opendash/site
FEED_PARENT="$SITE_ROOT/cloud-library"
STAMP=$(date +%Y%m%d%H%M%S)
STAGE="$FEED_PARENT/.staging-$STAMP"

mkdir -p "$FEED_PARENT"
rm -rf "$STAGE"
python3 cms/scripts/build-cloud-library.py \
  --source-dir cms/cloud-library \
  --output-dir "$STAGE"

# Hoán đổi thư mục nhanh + giữ bản dự phòng để rollback tức thì
rm -rf "$FEED_PARENT/v1.prev"
[ -d "$FEED_PARENT/v1" ] && mv "$FEED_PARENT/v1" "$FEED_PARENT/v1.prev"
mv "$STAGE" "$FEED_PARENT/v1"

# Kiểm chứng smoke sau khi phát hành
curl -fsSI https://opendashcms.com/cloud-library/v1/index.json | grep -iE 'http|etag|cache-control'
```

*(Với site test/demo dùng `cms/scripts/opendashcms-site.py seed`, seed đã tự động build `cms/cloud-library/` vào `<site>/cloud-library/v1` và gắn mục `Templates` lên menu chính + footer.)*

### Fast-Path Caddy (Tuỳ chọn)

Trong `Caddyfile`, có thể giữ nguyên `reverse_proxy 127.0.0.1:3000` (đơn giản nhất vì `opendash` tự trả `ETag`/`304`), hoặc nếu muốn Caddy phục vụ tĩnh trực tiếp từ cùng `<site_root>/cloud-library/v1`:

```caddy
handle_path /cloud-library/v1/* {
    root * /var/lib/opendash/site/cloud-library/v1
    header Cache-Control "public, max-age=300"
    header X-Content-Type-Options "nosniff"
    file_server
}
```

---

## 4. Rollback & Cache Cooldown

- **Rollback tức thì (< 1s):** Không cần restart `opendash`:
  ```bash
  mv "$FEED_PARENT/v1" "$FEED_PARENT/v1.bad" && mv "$FEED_PARENT/v1.prev" "$FEED_PARENT/v1"
  ```
- **Làm mới cache phía CMS khách hàng:** Proxy backend trên mỗi site OpenDash lưu RAM cache theo `ETag` với cooldown bắt buộc làm mới (`?refresh=true`) tối thiểu 15 giây; các mẫu đã import lưu bản sao độc lập trong DB và `media_assets` địa phương nên không bị ảnh hưởng khi catalog đổi phiên bản.

# Official OpenDash Update Feed (`UpdatesV1`) — Operations & Publishing Runbook

Tài liệu này hướng dẫn phát hành, ký số Ed25519 ngoại tuyến và đồng bộ hóa nguyên tử feed cập nhật chính thức `UpdatesV1` (`/updates/v1/*`) trên hệ thống phục vụ `https://opendashcms.com` mà **không cần sidecar file server**.

---

## 1. Kiến trúc Zero-Proxy & Bảo mật Chuỗi Cung ứng

- Binary `opendash` tích hợp route tĩnh streaming chỉ đọc `GET /updates/v1/{*rel_path}` (`Cache-Control: public, max-age=300`, `X-Content-Type-Options: nosniff`, streaming từng khối `64 KiB` cho `.zip`):
  - Khi `<site_root>/updates/v1/` không tồn tại trên site người dùng: mọi request tới `/updates/v1/*` trả ngay `404 Not Found`.
  - Khi `<site_root>/updates/v1/` tồn tại trên host phân phối (`opendashcms.com`): phục vụ trực tiếp `index.json`, `index.json.sig`, `packages/themes/*.zip` (`<= 64 MiB`) và `packages/plugins/*.zip` (`<= 5 MiB`).
- Mọi bản feed phát hành **bắt buộc**:
  1. Ký số **Ed25519** (`ring 0.17.14`) với prefix tách miền `b"opendash-updates-v1\0"` thành tệp `index.json.sig`.
  2. Mang số thứ tự `sequence` tăng đơn điệu qua mỗi lần phát hành (chống hạ cấp / replay bản feed cũ).
  3. Đặt `expires_at` sau `generated_at` và không vượt quá `30` ngày (`720` giờ; khuyến nghị `7` ngày = `168` giờ để tránh stale feed và giới hạn thời gian giữ feed cũ).
  4. Mọi Plugin chính thức trên feed dùng `manifest_schema == 4` để khớp byte `content_digest` theo công thức `compute_canonical_file_map_digest`.

---

## 2. Tạo Cặp Khóa Ký Số Ngoại tuyến (`opendash updates keygen`)

> **Quan trọng:** Không bao giờ lưu khóa bí mật `ed25519.pk8` trên server web hoặc trong Git. Chỉ lưu khóa ngoại tuyến trên máy phát hành / HSM của Owner.

```bash
opendash updates keygen --out-dir ~/.opendash-signing-keys
```

Lệnh tạo:
- `ed25519.pk8`: Khóa bí mật PKCS#8 Ed25519 (quyền truy cập private `0600` / Owner ACL).
- `ed25519.pub.hex`: Khóa công khai 64 ký tự hex kèm đoạn mã `[u8; 32]` để nhúng vào `OFFICIAL_UPDATE_PUBKEYS` trong `cms/crates/opendash-engine/src/updates/crypto.rs`.

---

## 3. Đóng gói Feed & Ký Số (`build-updates-feed.py` + `sign-index`)

1. Soạn cấu hình `feed-config.json`:
   ```json
   {
     "sequence": 1,
     "core": {
       "latest_version": "0.2.0",
       "security_advisory": false,
       "release_url": "https://github.com/thientran2359/opendash-cms/releases/tag/v0.2.0",
       "changelog_highlights": [
         "Official Update Center (notify-only Core + signed Theme/Plugin updates)"
       ]
     },
     "themes": [
       {
         "source": "path/to/official-theme",
         "min_cms_version": "0.2.0",
         "changelog_summary": "Bug fixes and responsive spacing improvements",
         "release_url": "https://opendashcms.com/themes/official-theme",
         "known_version_digests": {
           "1.0.0": "<64-hex content_digest of v1.0.0>"
         }
       }
     ],
     "plugins": [
       {
         "source": "path/to/official-plugin",
         "min_cms_version": "0.2.0",
         "changelog_summary": "Compatibility updates for 0.2.0"
       }
     ]
   }
   ```
2. Đóng gói deterministic ZIP & kiểm tra digest:
   ```bash
   python3 cms/scripts/build-updates-feed.py --self-test
   python3 cms/scripts/build-updates-feed.py --config feed-config.json --output-dir ./dist-updates --sequence 1 --expires-hours 168
   python3 cms/scripts/build-updates-feed.py --check --output-dir ./dist-updates
   ```
3. Ký `index.json` thành `index.json.sig`:
   ```bash
   opendash updates sign-index \
     --index ./dist-updates/updates/v1/index.json \
     --key-file ~/.opendash-signing-keys/ed25519.pk8 \
     --key-id opendash-2026-primary
   ```

---

## 4. Triển khai Nguyên tử lên Host Phát hành & Xoay Khóa

1. Đồng bộ `./dist-updates/updates/v1/` vào `<site_root>/updates/.staging-<stamp>/`, sau đó đổi tên nguyên tử sang `<site_root>/updates/v1/` (không ghi đè trực tiếp từng file đang phục vụ).
2. Kiểm tra lại qua curl: `index.json` + `index.json.sig` trả HTTP `200`, `Cache-Control: public, max-age=300`, `X-Content-Type-Options: nosniff`.
3. **Xoay khóa định kỳ / Thu hồi khóa:**
   - Phát hành trước bản Core có thêm cặp `("opendash-2026-next", Some([...]))` trong `OFFICIAL_UPDATE_PUBKEYS`.
   - Sau khi site đã cập nhật nhận khóa mới, chuyển sang ký bằng `opendash-2026-next`.
   - Nếu khóa cũ bị nghi lộ, đưa `key_id` vào `REVOKED_UPDATE_KEY_IDS` và phát hành bản vá khẩn cấp ngay.

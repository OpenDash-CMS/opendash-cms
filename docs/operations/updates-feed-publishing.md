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
       "release_url": "https://github.com/OpenDash-CMS/opendash-cms/releases/tag/v0.2.0",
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

## 5. Kiểm tra và gia hạn trước khi ký

Thực hiện trên máy staging với Python 3.11+, Node 22+ và snapshot cục bộ. Dùng thư mục tên `updates-v1` hoặc gốc chứa `updates/v1`. Bản nguồn cần có index.json, index.json.sig và các ZIP theo đường dẫn packages. Không lấy khóa tin cậy từ feed. Khi xoay khóa chính thức, đồng bộ pin trong updates_readiness.py với engine/src/updates/crypto.rs. Kiểm tra lại máy chủ đang phục vụ đúng index đã tải trước khi chọn sequence.

### Kiểm tra hằng ngày

Workflow [Official Updates readiness](../../.github/workflows/updates-readiness.yml) đọc feed và bản GitHub stable lúc 01:17 UTC. PR chỉ chạy fixture offline. Bật thông báo lỗi GitHub Actions cho người trực release. Tải metadata GitHub mới mỗi lần kiểm tra và trước khi ký.

```sh
gh api repos/OpenDash-CMS/opendash-cms/releases/latest > release.json
python3 cms/scripts/updates_readiness.py health --source snapshot/updates-v1 --release release.json
```

- Mã 0 khi chữ ký, thời hạn và Core khớp bản công khai có đủ gói.
- Mã 2 khi còn trên 0 đến đúng 72 giờ. Workflow đánh dấu cần xử lý. Chuẩn bị gia hạn ngay cả khi không có release mới.
- Mã 1 khi đã hết hạn, sai Core hoặc dữ liệu không hợp lệ. Nếu đồng thời lệch Core và sát hạn thì ưu tiên mã 1. Lỗi mạng cũng làm job thất bại. Xác minh nguồn trước khi tiếp tục.

Health chỉ đọc metadata. Để đối chiếu kích thước, SHA-256, manifest và digest của từng gói, dùng lệnh offline sau. URL tuyệt đối chỉ được phép dưới base HTTPS chỉ định. Lệnh --check không xác thực chữ ký hay thời hạn.

```sh
python3 cms/scripts/build-updates-feed.py --check --output-dir snapshot/updates-v1 --base-url https://opendashcms.com/updates/v1/
```

### Chuẩn bị ứng viên riêng

Với hạn 7 ngày, lập lịch xem xét mỗi 4 ngày. Đối chiếu sequence với bản phát hành được ghi nhận gần nhất và nguồn đang phục vụ. Truyền số đã đối chiếu qua biến SEQUENCE. Chọn thư mục đích mới trên cùng máy. Không dùng thư mục website.

```sh
python3 cms/scripts/updates_readiness.py prepare --source snapshot/updates-v1 \
  --release release.json --expected-sequence "$SEQUENCE" --output candidate --hours 168
python3 cms/scripts/build-updates-feed.py --check --output-dir candidate/updates-v1 --base-url https://opendashcms.com/updates/v1/
```

Lệnh prepare chấp nhận nguồn đã hết hạn nếu xác minh được chữ ký, thời lượng hợp lệ và sequence đúng. Ứng viên tăng sequence một đơn vị và chưa có chữ ký. Không sao chép chữ ký cũ. Giữ nguyên ZIP cũ trừ khi bổ sung `--catalog delta/updates-v1` với index và ZIP **đã được duyệt riêng** theo mục 3. Delta là đầu vào tin cậy của người phát hành, không nhận thư mục tải tùy ý. Chỉ đưa vào delta gói mới hoặc bản nâng cấp stable có slug giữ nguyên. Kiểm tra min_cms_version và ghi chú từng gói, đặc biệt trước khi thay Starter. Trùng phiên bản, xung đột hoặc quá 32 digest sẽ dừng. Không tự ý xóa digest cũ.

### Kiểm tra hai site cô lập

Chạy từ checkout CMS với binary đã được kiểm chứng. Script dùng bản sao, chỉ đổi URL ZIP thành đường dẫn tương đối trên loopback, tạo khóa thử tạm và hủy cả hai site sau khi chạy. Chạy thêm E2E Chrome để thử cập nhật và rollback bằng package mẫu.

```sh
python3 cms/scripts/smoke_updates_candidate.py --binary "$BINARY" --candidate candidate/updates-v1
OPENDASH_E2E_BINARY="$BINARY" python3 cms/scripts/e2e/admin/official_update_center_e2e.py
```

### Checklist trước khi xin duyệt phát hành

1. So sánh snapshot với ứng viên, kiểm tra Core, ngày, advisory và changelog. Khi đổi Core, công cụ đặt advisory mặc định false và để trống highlights. Người trực phải đối chiếu ghi chú GitHub và hoàn thiện hai trường này trước khi ký.
2. Kiểm tra đủ năm artifact, SHA256SUMS và release-index. Không đưa phiên bản chưa công bố vào feed. Thử trên site mới và site đã có dữ liệu với khóa tạm và loopback. Kiểm tra inventory chỉ hiện gói đã cài, cập nhật, rollback và Summary. Không dùng khóa thử cho site thật.
3. Tải lại metadata, kiểm tra sequence, phiên bản và digest nguồn ngay trước ký. Nếu đã đổi, bỏ ứng viên cũ và dựng lại. Xin Owner duyệt trước khi ký và công bố theo mục 3–4. Giữ snapshot cũ. Khi cần quay lui, dùng nội dung đã xác minh với sequence mới và ký lại.
4. Sau công bố, kiểm tra lại health, --check và Admin trên hai site. Theo dõi thời hạn mới. Workflow không có khóa ký, quyền ghi hoặc bước deploy.

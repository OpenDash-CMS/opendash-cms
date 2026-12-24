# Official Updates — vận hành hai thế hệ feed

## Triển khai từ 0.7.1

Owner duyệt riêng mỗi lần công bố. Giữ cả hai endpoint. Không đưa client mặc định V2 ra trước khi Hub đã chạy và kiểm tra đọc V2 qua CDN thành công. Mỗi site chỉ kiểm tra khi đến lịch hoặc quản trị viên yêu cầu. Feed V2 không cần ký lại theo lịch. Thay đổi Core, gói hoặc thông báo bảo mật cần một lần phê duyệt và ký mới.

| Cấu hình lúc khởi động | Nguồn |
| --- | --- |
| Không có biến | https://opendashcms.com/updates/v2/ |
| Chỉ đặt OPENDASH_UPDATES_URL | V1 tại URL đó, tương thích mirror hiện có |
| OPENDASH_UPDATES_PROTOCOL=v1 hoặc v2 | Chọn rõ phiên bản và URL tương ứng nếu không có URL riêng |
| Protocol sai hoặc mâu thuẫn với URL chính thức | Dừng kiểm tra, sửa cấu hình rồi khởi động lại |

Nếu V2 gián đoạn, quản trị viên có thể tạm chọn v1 sau khi xác nhận hạn V1. Không tự động chuyển kênh. Mirror V2 sao chép index, chữ ký và cây packages nguyên byte. Cài mới hoặc khôi phục backup có thể mất mốc cao nhất. Một index cũ hợp lệ có thể được trả lại mãi. Kiểm tra 304 hay thông báo thành công chỉ chứng minh khả năng xác minh bản nhận được. Đối chiếu độc lập với bản stable và manifest là cần thiết. Khi lỗi kéo dài 48 giờ, kiểm tra mạng, đồng hồ, cấu hình, chữ ký và trạng thái Hub rồi thử lại. Không xóa option để xử lý lỗi.

### Chuẩn bị và ký

1. Sao lưu DB, vault và hai cây feed cùng thời điểm, giữ riêng bản tương thích Hub cũ. Dùng Hub Unix hỗ trợ fsync thư mục. Kiểm tra GET /api/admin/hub/updates/v2/status bằng phiên quản trị. Các lệnh POST dưới đây dùng phiên admin cùng origin và CSRF, không truyền khóa ký tới Hub. Bảo đảm metadata CPT và ZIP đã publish khớp với nội dung duyệt.
2. Chốt [manifest](updates/approved-v2.json) độc lập trong review. Bản bootstrap V2 đầu tiên là stable `0.7.0` (14 gói, gồm Starter `1.2.1` và `3.0.0`), và manifest hiện theo dõi bản phát hành hiện tại (`0.7.1`). Mỗi bản mới cập nhật cả thông báo Core, advisory và lịch sử digest. Lưu index và chữ ký đang phục vụ vào thư mục nguồn. Khi bootstrap dùng V1 còn hạn với `N=0`. Các lần sau dùng V2 với `N` bằng sequence đã ghi nhận độc lập. Mỗi lần dùng thư mục làm việc mới.
3. Tạo request. POST nguyên file request.json tới /api/admin/hub/updates/v2/prepare. Lưu JSON phản hồi vào prepared.json. Đối chiếu diff và skipped_packages với thay đổi đã duyệt. Kiểm tra độc lập trước khi ký.

~~~bash
python3 cms/scripts/updates_v2.py --source "$SOURCE" --expected "$N" --output request.json
python3 cms/scripts/updates_v2.py --prepare-response prepared.json --expected "$N" --output index.json
~~~

4. Nếu unchanged là true, dừng ở đây. Không dùng lại file cũ. Nếu có thay đổi, chuyển byte đã kiểm sang máy ký ngoại tuyến. Đối chiếu SHA-256 trước khi ký. Lệnh dưới đây chỉ dùng với bản đã được Owner duyệt.

~~~bash
opendash updates sign-index --protocol v2 --index index.json --key-id opendash-2026-primary --key-file "$OFFLINE_KEY" --json
jq -n --slurpfile r request.json --rawfile raw index.json --slurpfile s index.json.sig '{request:$r[0],raw_index_json:$raw,signature:$s[0]}' > publish.json
~~~

5. POST publish.json đến /api/admin/hub/updates/v2/publish. Gửi lại đúng request khi mất phản hồi. Lỗi 409 cần đối chiếu mốc, không ký đè. Khi 503, dừng ghi và GC. Kiểm tra journal _hub_updates_v2, quyền, dung lượng, mốc CURRENT và PREV. Khôi phục đúng byte, ZIP và hash đã dành chỗ, khởi động lại để hoàn tất pending. Đối chiếu receipt _hub_updates_v2_audit_N trong cùng DB. Không sửa tay con trỏ, giảm sequence hoặc xóa lịch sử. Nếu phải sửa nội dung đã công bố, phát hành sequence cao hơn với version gói mới.
6. Đọc lại và kiểm chứng index, chữ ký và ZIP qua hostname thật. Chỉ sau khi stable tải được mới thông báo bản đó trên V2, sau đó đồng bộ V1 theo cùng manifest. Nếu V1 lỗi thì giữ V2, đọc lại mốc V1, chuẩn bị lại riêng V1. Không chạy publisher V1 đồng thời với renewal. Trước khi ký, so sánh snapshot đã chuẩn hóa của ứng viên V1 với manifest. Chỉ V1 dùng expires_at và gia hạn. Giữ renewal đến khi Owner duyệt dừng, đánh giá sau 90 ngày từ 0.7.1, báo trước và hướng dẫn nâng cấp thủ công.

### Giám sát

Sau bootstrap bật biến repository OPENDASH_UPDATES_V2_LIVE=1 để workflow kiểm cả hai kênh. Trước đó workflow chỉ theo dõi V1. Dùng release.json từ GitHub releases/latest. Mã thoát 0 khi khớp, 2 khi chỉ còn tối đa 72 giờ cho V1, 1 khi sai lệch, mất kênh hoặc hết hạn. Lưu hai SHA và kết quả kiểm ZIP trong hồ sơ phát hành. Không lưu cookie, CSRF hay khóa.

~~~bash
python3 cms/scripts/updates_v2.py --live --release release.json
python3 cms/scripts/updates_v2.py --roots updates-v1 updates-v2 --release release.json
~~~

## Quy trình riêng cho V1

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

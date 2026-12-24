# Database của website

Thư mục `database/` lưu cơ sở dữ liệu SQLite và các bí mật ngoài DB của một site OpenDash (`SitePaths::database_dir()`), tách biệt khỏi mã nguồn trong [`cms/`](../cms/README.md):

- **CSDL chính:** `database/opendash.sqlite` (cùng các file SQLite WAL/SHM và khóa tiến trình `opendash.sqlite.opendash.lock`). Có thể dùng `OPENDASH_DB_PATH` để trỏ tệp khác và `OPENDASH_SITE_ROOT` để xác định vị trí site root.
- **Nhật ký & CSDL phụ:** `database/activity.db` (tùy cấu hình runtime) và CSDL SQLite cô lập theo từng plugin tại `database/plugins/<plugin_id>.db` (`storage::plugin_db`).
- **Bí mật được mã hóa/bảo vệ ACL ngoài SQLite (`database/secrets/`):** `database/secrets/auth/` (TOTP 2FA), `database/secrets/smtp/` (SMTP / HTTP email providers / Google Sheets), `database/secrets/plugins/<plugin_id>/` và `database/secrets/themes/<theme_id>/`.

Các file SQLite, WAL/SHM, lock và thư mục `plugins/` / `secrets/` trong đây đều được `.gitignore` bỏ qua; `README.md` vẫn được lưu cùng mã nguồn. Backup/restore CMS V1 xử lý SQLite nhất quán cùng `themes/`, `plugins/` và `uploads/`.

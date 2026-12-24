# Website copy and stable snapshot

The private website team owns content changes. Start from bc1ab11 in a separate checkout. The shared checkout has concurrent catalog and bilingual edits. Reconcile these field by field before promotion. Do not replace the live database, catalog, vault, translations or settings wholesale.

| Page | English | Tiếng Việt |
| --- | --- | --- |
| Home | Build and host your own website. Explore the source on GitHub. | Tự tạo và vận hành website. Xem mã nguồn trên GitHub. |
| About | One Rust executable includes the editor and site server. Keep your data on your own server. | Một file Rust chứa trình biên tập và máy chủ web. Dữ liệu nằm trên máy của bạn. |
| Download | Get the latest stable release. Compare the archive with SHA256SUMS.txt. | Tải bản stable mới nhất. Đối chiếu gói tải với SHA256SUMS.txt. |
| Docs and Releases | Read the source for your version and check the terms of each component. | Đọc mã nguồn đúng phiên bản và kiểm tra điều khoản từng thành phần. |
| Terms | Website terms apply to this service. Software, extension and asset rights depend on the applicable release and component. | Điều khoản website áp dụng cho dịch vụ này. Quyền đối với phần mềm, tiện ích và tài nguyên phụ thuộc từng phiên bản và thành phần. |
| Footer | OpenDash CMS · Source on GitHub | OpenDash CMS · Mã nguồn trên GitHub |

Link to the public CMS repository, `CONTRIBUTING.md`, `SECURITY.md`, and the exact license terms for each component (`GPL-2.0-or-later` / `GPL-3.0-only` for Core and combined executable, `MIT OR Apache-2.0` for `opendash-plugin-sdk`; neither SDK dual license nor update feed signatures describe all downloads). Remove hardcoded version labels on dynamic pages and preserve historical release entries.

## Acceptance

Use the website review utility with an external evidence directory. Capture the public GitHub latest release, commit, release index, checksums, corresponding assets and both signed channels. Verify the snapshot offline, then re-read upstream immediately before staging locally. Any change, expired V1, missing signature, decline in sequence, missing source for a new release or inconsistent hash blocks replacement. Never modify existing release assets or promote a preview. Do not fetch upstream during a visitor request.

Review the localized page bodies, SEO copy, defaults, compiled translations, footer overrides and stored site options. Check 390×844 and 1440×900, both languages, links, anonymous access, focus and overflow. Verify fixture hashes before loading. Obtain separate approval for public terms and deployment, back up the website and verify only intended field changes. After promotion refresh affected cache entries. Roll back to the last verified neutral snapshot if any check fails.

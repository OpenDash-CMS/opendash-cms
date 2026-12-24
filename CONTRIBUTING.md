# Contributing to OpenDash CMS

Start with a documentation fix, a reproducible [issue](https://github.com/OpenDash-CMS/opendash-cms/issues/new/choose) or a small code change. Read the [community rules](CODE_OF_CONDUCT.md). For vulnerabilities use [private disclosure](SECURITY.md).

1. Fork the repository, branch from main and [build locally](README.md). Use a disposable site with no customer data.
2. Describe the problem, the expected behavior and the smallest example. Discuss major design or compatibility changes first. You can contribute without an assigned issue or internal design document.
3. Run `python3 cms/scripts/check-plans.py` for docs. For code, run `python3 cms/scripts/check-tier1-fast.py` and `python3 cms/scripts/run-tests.py --changed` with an up-to-date main reference. Build Admin after UI changes and include desktop and mobile results.
4. Open a pull request explaining what changed, what you tested and any limitations. Include the origin and terms of any imported code or assets.

Submit only work you are authorized to contribute under the applicable terms of the affected component: original Core and Admin code follow [GPL version 2 or later](LICENSE) (combined executable distributed under [GPL version 3](LICENSES/GPL-3.0.txt)), `opendash-plugin-sdk` uses `MIT OR Apache-2.0`, and third-party notices in [NOTICE](NOTICE) and [THIRD_PARTY_NOTICES.txt](THIRD_PARTY_NOTICES.txt) remain intact. See [licensing scope and records](docs/operations/licensing/README.md) before modifying license or notice files.

## Đóng góp

Bạn có thể sửa tài liệu, báo lỗi hoặc đề xuất tính năng. Hãy fork repo, tạo nhánh từ main, [build local](README.vi.md) và thử với site riêng. Gửi PR kèm mô tả, kết quả các lệnh ở trên và giới hạn chưa kiểm tra. Không cần tài liệu nội bộ. Chỉ gửi phần bạn có quyền đóng góp, ghi rõ nguồn và giấy phép tài nguyên. Nếu điều khoản chưa rõ, hãy trao đổi trước. Xem [quy tắc ứng xử](CODE_OF_CONDUCT.md) và [kênh bảo mật riêng](SECURITY.md).

# Theme JS Starter (`theme-js-starter`)

Theme Format V1 mẫu minh họa tích hợp `functions.js` chạy trên Boa ES2024 JS Runtime (`filter:render/head`, `filter:render/slot`, `filter:entry/view`, routes `/p/theme/hello`, actions `ping`, hooks `theme/after_activate`).

## Kiểm thử nhanh

- Kiểm tra tĩnh ngoại tuyến: `./cms/target/debug/opendash --check-theme cms/examples/themes/theme-js-starter`
- Chạy Dev Mode trực tiếp: `--dev-theme cms/examples/themes/theme-js-starter`
- Filter `filter:entry/view` nhận `env.payload.title` ở root và trả `{ word_count }`, hiển thị qua `entry.theme_ext.word_count` trong [single.html](single.html).

# OpenDash Admin UI — Hợp đồng Design System Style A (v1.1 — Flat-First)

- **Trạng thái:** `AGREED` · `implemented`
- **Nguồn chuẩn kiến trúc:** [Admin Design System Style A](../designs/admin-design-system-and-ui-polish.md) (`Batch 1–10` / PR `#693`) · [Admin Flat UI](../designs/admin-flat-ui.md) · [Core Foundation](CORE_FOUNDATION.md) · [Admin Navigation & Edit Screen](../product/ADMIN_NAVIGATION_AND_EDIT_SCREEN.md)
- **Kiểm tra tự động:** [`cms/scripts/check_admin_style_a.py`](../../cms/scripts/check_admin_style_a.py) (chạy qua `python3 cms/scripts/check-standards.py`)

---

## 1. Mục đích

Tài liệu này là **Nguồn chân lý duy nhất (Single Source of Truth)** cho giao diện React Admin (`cms/admin/src/`) theo phong cách **Style A (Shadcn Minimal + Linear Precision + Light Sidebar)** trên Tailwind CSS v4. Mọi tính năng mới hoặc màn hình Admin được chỉnh sửa **bắt buộc** tuân thủ hợp đồng này để không lặp lại tình trạng lệch style, vỡ layout trên mobile (`390×844`) hoặc lồng card đôi.

---

## 2. Hệ màu `@theme` & Token Bắt buộc (`cms/admin/src/styles.css`)

- **Bảng màu nền & chữ trung tính:** chỉ dùng hệ `zinc-*` (`zinc-950` tiêu đề, `zinc-700`/`zinc-600` chữ phụ, `zinc-200`/`zinc-300` viền, `zinc-50` nền nhẹ) hoặc token CSS `--color-od-canvas` (`#fafafa`), `--color-od-surface` (`#ffffff`), `--color-od-border`, `--color-od-text`, `--color-od-muted`.
- **Một màu nhấn duy nhất (`od-accent` `#2563eb`):** dùng `bg-od-accent`, `text-od-accent`, `border-od-accent`, `bg-od-accent-soft`, `accent-od-accent`, `outline-od-accent`.
- **Cấm tuyệt đối trong mã mới:**
  - Màu lệch hệ: `indigo-*`, `violet-*`, `purple-*`, `bg-blue-500`/`bg-blue-600`/`bg-blue-700`, `text-blue-600`, `sky-600` trong `features/`/`shell/`/`components/`.
  - Nút hoặc tab nền tối nguyên khối (trừ nền backdrop mờ `backdrop:bg-zinc-950/40`): `bg-zinc-900`, `bg-zinc-950`, `bg-slate-900`, `bg-neutral-900`.
  - Class cũ/lỗi thời: `.od-input` (đã gỡ bỏ), `.od-legacy-scope`, `.btn-primary`, `.btn-secondary`, `.btn-danger`.

---

## 3. Vỏ ngoài `AdminShell` & Quy tắc Chống Lồng Card (`Anti-Double-Card`)

1. **Nhóm route bọc sẵn `.od-admin-card` trong [`AdminShell.tsx`](../../cms/admin/src/shell/AdminShell.tsx):** `contact`, `taxonomy`, `themes` (`themes`/`install`/`editor`), `commerce`, `plugins`, `users`, `profile`, `tools`, `content-structure`, `options-page`, `plugin-page`, `settings` và các workspace domain tương đương.
   - Bên trong những route này, bề mặt ngoài **đã có sẵn** nền trắng `#fff`, viền `1px` và `padding`.
   - **Cấm** bọc thêm hộp xám/trắng lồng bên trong quanh form, field, `<select>`, section hoặc item list (`bg-white shadow-*`, `rounded-xl border border-zinc-200 bg-zinc-50*`). Hãy tách các phân đoạn theo chuẩn **Flat-First**:
     - Khoảng trắng `space-y-6` + đường kẻ ngang mảnh `border-t border-zinc-200 pt-5`,
     - [`AdminSubPanel`](../../cms/admin/src/components/AdminPrimitives.tsx) (`divider = true` mặc định cho `border-0 border-t border-zinc-200 pt-5`; truyền `divider={false}` bên trong grid nhiều cột, modal hoặc đầu tab),
     - Danh sách dọc dùng `divide-y divide-zinc-200 border-t border-zinc-200` (dòng đang chọn dùng `bg-od-accent-soft/20`, không dùng `bg-blue-50`), và dải chỉ số KPI dùng `border-y border-zinc-200 divide-x`.
   - **Ngoại lệ tường minh (`Allowlist` theo file):** chỉ cho phép giữ khung bo viền `rounded-xl border border-zinc-200` cho vỏ cuộn bảng dữ liệu (`overflow-x-auto ... <table>`), `<ModalDialog>`, `<AdminAlert>`, `<AdminEmptyState>`, popover/menu nổi, thẻ Theme có ảnh preview (`InstalledThemesTab`), mô phỏng SERP (`HomeSearchPreview`), khung code IDE/diff (`theme-editor/`, `PluginCodeEditor`, `revisions/`), thanh lưu dính đáy (`FieldGroupEditorPage`), và màn standalone (`OAuthAuthorizePage`).
2. **Nhóm route trực tiếp trên nền canvas `#fafafa`:** `dashboard`, `media`, `patterns`, `posts`/`pages`/`cpt` (`EntryListPage`, `SingleEditWorkspace`, `ProductCommerceCard`, `TermPicker` chế độ `cards`), `cloud-library`, `studio`. Nếu trang con nằm trực tiếp trên canvas mới được phép dùng các card trắng phẳng `rounded-xl border border-zinc-200 bg-white` (tránh lặp bóng `shadow-2xs` thừa trừ nút CTA/floating control). *(Lưu ý: `MediaVariantsRegenerateCard` render trong `ReconcilePanel` thuộc `.od-admin-card` nên phải dùng giao diện phẳng).*

---

## 4. Kho Component Dùng chung Bắt buộc (`cms/admin/src/components/`)

Mọi màn hình trong `cms/admin/src/features/` tái sử dụng đúng các primitive từ [`AdminPrimitives.tsx`](../../cms/admin/src/components/AdminPrimitives.tsx), [`ModalDialog.tsx`](../../cms/admin/src/components/ModalDialog.tsx), [`UploadFileButton.tsx`](../../cms/admin/src/components/UploadFileButton.tsx) và [`FormPrimitives.tsx`](../../cms/admin/src/components/FormPrimitives.tsx):

| Thành phần | Primitive / Class chuẩn | Ghi chú bắt buộc |
| --- | --- | --- |
| Header đầu trang | `<AdminPageHeader eyebrow={...} title={...} description={...} actions={...} />` | Tiêu đề `h2 text-2xl font-bold tracking-tight text-zinc-950`, nhãn nhóm chữ hoa `text-od-accent`. |
| Nút bấm | `<AdminButton variant="primary \| secondary \| ghost \| danger" size="sm \| md" loading={...}>` · `<AdminLinkButton tone="accent \| muted \| strong \| danger \| unstyled">` | Cấm viết `<button>` HTML thô cho nút thao tác chuẩn; dùng `<AdminButton>` cho CTA/toolbar/panel và `<AdminLinkButton>` cho link-button nội dòng, nút chọn hàng danh sách/cây thư mục hoặc tiêu đề sắp xếp cột (chỉ ngoại lệ ARIA widget có `role="tab\|switch\|menuitem\|option\|combobox\|radio"`). |
| Chọn tệp | `<UploadFileButton ... />` (hoặc `ZipUploadField`) | Cấm render `<input type="file">` thô trực tiếp trong feature panels. |
| Huy hiệu & Cảnh báo | `<AdminBadge tone="neutral \| success \| warning \| danger" />`, `<AdminAlert tone="info \| success \| warning \| error" />` | `AdminAlert` tự gắn `role="alert"` cho `error` và `role="status"` cho trạng thái khác. |
| Tabs | `<AdminTabs tabs={...} wrap />` + `<AdminTabPanel>` | Luôn bật `wrap` khi có từ `3` tab trở lên để không cắt chữ trên mobile `390×844`. |
| Hộp thoại | `<ModalDialog ...><ModalDialogHeader title={...} onClose={...} busy={...} />...</ModalDialog>` | Chỉ dùng 1 dòng tiêu đề trên đầu modal + nút đóng `×`; **cấm** lặp tiêu đề `title` giữa `<ModalDialog>` và thẻ `<h1..h4>` không có nút đóng. |
| Trạng thái rỗng | `<AdminEmptyState action={...}>...</AdminEmptyState>` | Khi danh sách `0` dòng, ẩn `<table>`/`<thead>` và hiển thị `AdminEmptyState` (trừ bảng cần giữ header tìm kiếm/sắp xếp đặc thù). |
| Điều khiển Form (đầy dòng) | `ADMIN_CONTROL_CLASS` (`h-9 min-w-0 w-full ...`) | Dùng cho `<input>`, `<select>`, `<textarea>` trong lưới form dọc. |
| Thanh lọc Toolbar | `ADMIN_TOOLBAR_INPUT_CLASS` (`sm:w-64`) + `ADMIN_TOOLBAR_SELECT_CLASS` (**co vừa chữ, không `w-full` trên desktop**) | **Cấm** gắn `w-full` hoặc class form dọc làm `<select>` bộ lọc giãn 100% xếp chồng dọc. |
| Checkbox / Radio | `ADMIN_CHECKBOX_CLASS` (hoặc phải có `accent-od-accent`) | Giữ màu đồng bộ `--color-od-accent` và vòng focus chuẩn. |
| Nhóm `<fieldset>` | `className="m-0 min-w-0 border-0 p-0"` (hoặc `AdminSubPanel as="fieldset"`) | Cấm để `<fieldset>` mặc định tạo khung viền đen thô của trình duyệt. |

---

## 5. Responsive (`390×844`), Ngôn ngữ Tiếng Việt & Chất lượng Copy

1. **Không tràn ngang (`scrollWidth <= innerWidth`) trên cả Desktop `1440×900` và Mobile `390×844`:**
   - Mọi bảng dữ liệu bọc trong `<div className="overflow-x-auto rounded-xl border border-zinc-200 bg-white">` với `<table className="w-full min-w-[640px] border-collapse text-left text-sm">`.
   - Ô thao tác và cột tiền/số dùng `whitespace-nowrap` hoặc `tabular-nums`; tránh thẻ hành động dài không cho phép xuống hàng.
2. **Không lộ đơn vị/mã kỹ thuật thô cho người dùng cuối:**
   - **Cấm** bắt chủ site nhập trực tiếp `bps` (`1000 = 10%`) hay `minor units`; giao diện hiển thị phần trăm (`%`) hoặc đơn vị tiền tệ cửa hàng thân thiện rồi quy đổi tại tầng API/helper.
   - **Cấm** hiển thị nguyên trạng `snake_case` enum (`pending`, `in_progress`, `percentage`, `admin_adjustment`) hoặc chuỗi ISO thô (`2026-12-06T02:27:08.064Z`) khi không phải màn hình log kỹ thuật; phải ánh xạ sang nhãn đã dịch và định dạng ngày giờ thân thiện.
3. **Chính xác bản địa hóa (`check-i18n.mjs --strict`):**
   - Mọi chuỗi hiển thị đi qua `__()`, `_n()` hoặc `_x(text, context)`. Các từ tiếng Anh dễ trùng nghĩa ở nhiều ngữ cảnh (như `"Order"`, `"Active"`, `"Disabled"`, `"Edit"`, `"Draft"`) phải tách bằng `_x(...)` kèm `msgctxt` trong `cms/l10n/{opendash.pot,vi.po}`.

---

## 6. Cổng kiểm tra tự động (`check-standards.py` + `check_admin_style_a.py`)

Chạy độc lập `python3 cms/scripts/check_admin_style_a.py` (kèm `--self-test`) hoặc qua `python3 cms/scripts/check-standards.py`:
1. Chặn `.od-input`, `.od-legacy-scope` toàn bộ `cms/admin/src/` và khóa ratchet `btn-primary`/`btn-secondary`/`btn-danger` ở danh sách legacy đóng băng.
2. Chặn `indigo-*`, `violet-*`, `purple-*`, `bg-blue-500/600/700`, `text-blue-600`, `sky-600` ngoài Studio canvas, và chặn nền tối đặc `bg-zinc-900`/`bg-zinc-950`/`bg-slate-900` ngoài 3 file nền preview/code đóng băng (vẫn cho phép backdrop modal mờ `backdrop:bg-zinc-950/*`).
3. Chặn `<input type="file">` thô ngoài `UploadFileButton.tsx` và trình upload media cốt lõi.
4. Ép kỷ luật `@layer` cho `cms/admin/src/styles.css` và `cms/admin/src/features/**/*.css` (không viết selector ngoài `@layer` / `@theme`).
5. Chặn lặp tiêu đề thô bên trong `<ModalDialog>` (bắt buộc dùng `ModalDialogHeader`).
6. Bật kiểm tra **0-ngoại lệ (strict mode, `BASELINE_FEATURE_DIRS = 0`)** trên toàn bộ `cms/admin/src/features/**` và `cms/admin/src/fields/**`: bắt buộc `accent-od-accent` / `ADMIN_CHECKBOX_CLASS` trên checkbox/radio, dùng `AdminButton` / `AdminLinkButton` / `UploadFileButton` thay `<button>` thô, `<select>` / `<textarea>` gắn Style A `className`, không lồng card `bg-white shadow-*`, và reset viền `<fieldset>`.

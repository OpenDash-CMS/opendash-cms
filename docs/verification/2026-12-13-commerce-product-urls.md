# Commerce product URL resolution — 2026-12-13

[Đặc tả](../designs/commerce-product-urls.md) · [Mã tra URL](../../cms/crates/opendash-engine/src/storage/commerce/storefront_enrich.rs) · [Test quyền hiển thị và lỗi lô](../../cms/crates/opendash-engine/src/storage/commerce/storefront_enrich/url_tests.rs)

## Phép đo

macOS Intel, SQLite, Rust debug, Chromium qua Playwright. Site tạm dùng Storefront, 26 sản phẩm mẫu, locale mặc định vi. So sánh mã trước tối ưu trên #759 (55854313, cùng cây mã với 0ac5f515) và mã sau tối ưu 4c0a2ae5. Đếm sự kiện sqlx::query trên kết nối riêng quanh một lần hydrate_commerce_blocks_in_conn. Không tính khởi tạo, đăng nhập, tải trang, giải quyết URL related hoặc đối chiếu helper đơn.

| Số thẻ | Trước, phẳng | Sau, phẳng | Trước, lồng stack | Sau, lồng stack | Giảm số truy vấn |
|---|---:|---:|---:|---:|---:|
| 4 | 20 | 13 | 20 | 13 | 35% |
| 24 | 60 | 13 | 60 | 13 | 78,3% |

- PASS — 0, 1, 500 và 501 phần tử có ID lặp ở đầu vào helper SEO lần lượt tạo 0, 1, 1 và 2 câu SQL. Cả 12 URL related trả về đều khớp helper đơn trong fixture.
- PASS — `python3 cms/scripts/run-tests.py --changed --base origin/main` trên 4c0a2ae5 với base 0ac5f515. 308 test được chọn gồm Core 281, Engine 10, Server 1 và Commerce 16. Test đa ngôn ngữ ban đầu lỗi vì bảng giả lập thiếu id = 1. Đã sửa fixture theo migration 0047, chạy lại đạt. Test JSON hỏng ở lô thứ hai giữ liên kết hợp lệ từ cả hai lô.
- PASS — `python3 cms/scripts/commerce_theme_baseline.py --binary cms/target/debug/opendash --context --attributes` trên site tạm. Schema REST/MCP, preview, public, điều kiện cùng SKU, quyền, CAS, 54 bố cục responsive, giỏ hàng bật/tắt JS, COD, reset token và CSV đều đạt.
- NOT RUN — Tầng 2 release, E2E trên Windows và Linux. Kết quả đo chỉ áp dụng cho phần nạp dữ liệu Commerce của fixture trên.

## Cách tái hiện

Trong một checkout đã có Admin dist và môi trường Python cài Playwright cùng Chromium, lưu ba đoạn dưới dưới tên tương ứng trong thư mục tạm. Đặt biến PROBE_DIR tới đường dẫn tuyệt đối đó. Chạy các lệnh từ gốc checkout ở mỗi SHA. Dùng profile debug mặc định và thư mục target mặc định. Phần đo liên kết trực tiếp các thư viện đã build của cùng checkout, không bổ sung dependency vào CMS.

```sh
cargo build --locked --manifest-path cms/Cargo.toml -p opendash-server --bin opendash --message-format=json > "$PROBE_DIR/build.jsonl"
python3 "$PROBE_DIR/compile.py"
PYTHONPATH=cms/scripts python3 "$PROBE_DIR/repro.py"
```

Tệp repro.py tạo site tạm, dừng server rồi đọc SQLite ở chế độ chỉ đọc. Bộ đếm độc lập với thời gian phản hồi. Không dùng số liệu này để suy ra tốc độ trang hay ngân sách facet. Khi truy vấn lô lỗi, mã chủ ý quay về tra từng ID để giữ các URL hợp lệ.

### probe.rs

```rust
use opendash_engine::storage::commerce::{
    BuilderCommerceHydration, hydrate_commerce_blocks_in_conn,
};

use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use tracing::{
    Event, Metadata, Subscriber,
    span::{Attributes, Id, Record},
};
static COUNT: AtomicUsize = AtomicUsize::new(0);
struct Counter;
impl Subscriber for Counter {
    fn enabled(&self, m: &Metadata<'_>) -> bool {
        m.target() == "sqlx::query"
    }
    fn new_span(&self, _: &Attributes<'_>) -> Id {
        Id::from_u64(1)
    }
    fn record(&self, _: &Id, _: &Record<'_>) {}
    fn record_follows_from(&self, _: &Id, _: &Id) {}
    fn event(&self, e: &Event<'_>) {
        if self.enabled(e.metadata()) {
            COUNT.fetch_add(1, SeqCst);
            e.record(&mut |f: &tracing::field::Field, v: &dyn std::fmt::Debug| {
                if f.name() == "summary" {
                    println!("sql {v:?}")
                }
            });
        }
    }
    fn enter(&self, _: &Id) {}
    fn exit(&self, _: &Id) {}
}
fn main() {
    tracing::subscriber::set_global_default(Counter).unwrap();
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(measure());
}

async fn measure() {
    use opendash_engine::storage::{commerce, seo, settings};
    let db = std::env::args().nth(1).unwrap();
    let pool = sqlx::SqlitePool::connect(&format!("sqlite://{db}?mode=ro"))
        .await
        .unwrap();
    let default = settings::get_default_locale_code(&pool).await.unwrap();
    let locale = default.as_str();
    let mut conn = pool.acquire().await.unwrap();
    for n in [0usize, 1, 500, 501] {
        let ids = vec![1_i64; n];
        COUNT.store(0, SeqCst);
        seo::resolve_public_entry_paths_by_entry_ids_in_conn(&mut conn, &ids)
            .await
            .unwrap();
        let total = COUNT.load(SeqCst);
        println!("batch size={n} queries={total}");
        assert_eq!(total, n.div_ceil(500));
    }
    for size in [4, 24] {
        for nested in [false, true] {
            let mut leaf =
                serde_json::json!({"id":"price","block_id":"core/product-price","props":{}});
            if nested {
                leaf = serde_json::json!({"id":"stack","block_id":"core/stack","props":{"gap":0},"children":[leaf]});
            }
            let doc:opendash_core::builder::BuilderDocument=serde_json::from_value(serde_json::json!({
                "schema_version":1,
                "blocks":[{"id":"list","block_id":"core/product-list","props":{"limit":size},
                           "children":[{"id":"template","block_id":"core/product-card","props":{},"children":[leaf]}]}]
            })).unwrap();
            let mut out = BuilderCommerceHydration::default();
            COUNT.store(0, SeqCst);
            hydrate_commerce_blocks_in_conn(&mut conn, locale, &[&doc], false, None, &mut out)
                .await
                .unwrap();
            let count = COUNT.load(SeqCst);
            println!(
                "{locale} limit={size} loaded={} nested={nested} queries={count}",
                out.products_by_id.len()
            );
            assert!(out.grids["list"].iter().all(|item| item.url.is_some()));
            assert_eq!(out.products_by_id.len(), size);
        }
    }
    let items = commerce::query_related_products_in_conn(&mut conn, 0, locale, 12, false)
        .await
        .unwrap();
    assert_eq!(items.len(), 12);
    for p in items {
        assert!(p.url.is_some());
        assert_eq!(
            p.url,
            seo::resolve_public_entry_path_in_tx(&mut conn, p.entry_id)
                .await
                .unwrap()
        );
    }
    println!("PASS related parity");
}
```

### compile.py

```python
import json
import subprocess
from pathlib import Path

folder = Path(__file__).resolve().parent
libs = {}
for line in Path(folder / "build.jsonl").read_text().splitlines():
    msg = json.loads(line)
    if msg["reason"] == "compiler-artifact":
        # Ignore the reduced feature sets used only by build dependencies.
        required = {"tokio": "rt-multi-thread", "serde_json": "raw_value"}
        feature = required.get(msg["target"]["name"])
        if feature and feature not in msg["features"]:
            continue
        for f in msg["filenames"]:
            if f.endswith(".rlib"):
                libs[msg["target"]["name"]] = f
args = ["rustc", "--edition=2024", str(folder / "probe.rs"), "-L",
        "dependency=" + str(Path(libs["opendash_engine"]).parent)]
for name in ("sqlx", "tokio", "opendash_core", "opendash_engine", "tracing", "serde_json"):
    args.extend(["--extern", name + "=" + libs[name]])
subprocess.run(args + ["-o", str(folder / "probe")], check=True)
```

### repro.py

```python
import secrets
import subprocess
import tempfile
from pathlib import Path
import commerce_theme_baseline as suite

binary = Path("cms/target/debug/opendash").resolve(strict=True)
with tempfile.TemporaryDirectory() as tmp, suite.sync_playwright() as pw:
    site = Path(tmp)
    proc, base = suite.launch_server(binary, site)
    try:
        browser = pw.chromium.launch()
        admin = browser.new_context()
        password = secrets.token_hex(16) + "Aa3!"
        suite.api_json(admin, "POST", base, "/auth/setup",
                       dict(username="admin", password=password), expected=201)
        csrf = suite.admin_login(admin, base, "admin", password, cms_locale="en")
        suite.api_json(admin, "POST", base, "/api/admin/commerce/toggle",
                       {"enabled": True}, csrf)
        bp = dict(blueprint_version=1, theme={"activate": "folder:opendash-storefront"},
                  terms=[dict(taxonomy="product_cat", slug="sample-group", name="Sample group"),
                         dict(taxonomy="product_cat", slug="empty", name="Empty")],
                  commerce=dict(products=[suite.product(i) for i in range(26)]))
        suite._admin_post(admin, base, csrf, "/api/admin/blueprint/apply", bp)
        browser.close()
    finally:
        suite.stop_server(proc)
    subprocess.run([Path(__file__).with_name("probe").resolve(),
                    site / "database/opendash.sqlite"], check=True)
```

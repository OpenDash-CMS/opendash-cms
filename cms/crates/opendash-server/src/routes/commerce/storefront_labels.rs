use serde_json::{Map, Value};

use crate::storage::commerce::ShippingZoneDto;

use super::storefront_context::StorefrontRoute;

pub(crate) use opendash_core::commerce::{
    format_tax_heading, fulfillment_status_label, is_vi_locale, payment_status_label,
};

pub(crate) fn build_storefront_breadcrumbs(
    route: StorefrontRoute,
    locale: &str,
    home_url: &str,
    canonical_path: &str,
    account_url: &str,
) -> Vec<crate::content_render::BreadcrumbItem> {
    use crate::content_render::{BreadcrumbItem, core_l10n};

    let home = BreadcrumbItem {
        name: core_l10n(locale).home_label.into_owned(),
        url: Some(home_url.to_owned()),
        is_current: false,
    };
    match route {
        StorefrontRoute::AccountOrders => vec![
            home,
            BreadcrumbItem {
                name: route_title(StorefrontRoute::Account, locale).to_owned(),
                url: Some(account_url.to_owned()),
                is_current: false,
            },
            BreadcrumbItem {
                name: route_title(StorefrontRoute::AccountOrders, locale).to_owned(),
                url: Some(canonical_path.to_owned()),
                is_current: true,
            },
        ],
        other => vec![
            home,
            BreadcrumbItem {
                name: route_title(other, locale).to_owned(),
                url: Some(canonical_path.to_owned()),
                is_current: true,
            },
        ],
    }
}

pub(crate) fn route_title(route: StorefrontRoute, locale: &str) -> &'static str {
    let vi = is_vi_locale(locale);
    match route {
        StorefrontRoute::Shop => {
            if vi {
                "Cửa hàng"
            } else {
                "Shop"
            }
        }
        StorefrontRoute::Cart => {
            if vi {
                "Giỏ hàng"
            } else {
                "Cart"
            }
        }
        StorefrontRoute::Checkout => {
            if vi {
                "Thanh toán"
            } else {
                "Checkout"
            }
        }
        StorefrontRoute::OrderReceived => {
            if vi {
                "Xác nhận đơn hàng"
            } else {
                "Order Received"
            }
        }
        StorefrontRoute::OrderLookup => {
            if vi {
                "Tra cứu đơn hàng"
            } else {
                "Track Order"
            }
        }
        StorefrontRoute::Account => {
            if vi {
                "Tài khoản khách hàng"
            } else {
                "Customer Account"
            }
        }
        StorefrontRoute::AccountOrders => {
            if vi {
                "Đơn hàng của tôi"
            } else {
                "My Orders"
            }
        }
        StorefrontRoute::DownloadClaim => {
            if vi {
                "Tải sản phẩm số"
            } else {
                "Download Digital Item"
            }
        }
    }
}

pub(crate) fn enrich_order_json_labels(val: &mut Value, vi: bool) {
    match val {
        Value::Array(items) => {
            for item in items {
                enrich_order_json_labels(item, vi);
            }
        }
        Value::Object(map) => {
            if let Some(ps) = map
                .get("payment_status")
                .and_then(Value::as_str)
                .map(str::to_owned)
            {
                map.insert(
                    "payment_status_label".into(),
                    Value::String(payment_status_label(&ps, vi).to_owned()),
                );
            }
            if let Some(fs) = map
                .get("fulfillment_status")
                .and_then(Value::as_str)
                .map(str::to_owned)
            {
                map.insert(
                    "fulfillment_status_label".into(),
                    Value::String(fulfillment_status_label(&fs, vi).to_owned()),
                );
            }
        }
        _ => {}
    }
}

pub(crate) fn localize_payment_label(id: &str, configured: &str, vi: bool) -> String {
    if !vi {
        return configured.to_owned();
    }
    match (id, configured.trim()) {
        ("cod", "" | "Cash on delivery") => "Thanh toán khi nhận hàng (COD)".to_owned(),
        ("bank_vietqr", "" | "Bank transfer (VietQR)") => {
            "Chuyển khoản ngân hàng (VietQR)".to_owned()
        }
        _ => configured.to_owned(),
    }
}

pub(crate) fn labels_json_for_locale(locale: &str) -> Value {
    let vi = is_vi_locale(locale);
    let pairs: &[(&str, &str, &str)] = &[
        ("total_prefix", "Tổng sản phẩm:", "Total products:"),
        ("cart", "Giỏ hàng", "Cart"),
        ("search", "Tìm kiếm", "Search"),
        (
            "search_placeholder",
            "Tên sản phẩm...",
            "Search products...",
        ),
        ("category", "Danh mục", "Category"),
        ("tag", "Thẻ", "Tag"),
        ("all", "Tất cả", "All"),
        ("sort", "Sắp xếp", "Sort"),
        ("sort_newest", "Mới nhất", "Newest"),
        ("sort_price_asc", "Giá tăng dần", "Price: Low to High"),
        ("sort_price_desc", "Giá giảm dần", "Price: High to Low"),
        ("sort_best", "Bán chạy", "Best selling"),
        ("filter", "Lọc", "Filter"),
        ("min_price", "Giá từ", "Min price"),
        ("max_price", "Giá đến", "Max price"),
        ("in_stock_only", "Chỉ hiện còn hàng", "In stock only"),
        (
            "empty_shop",
            "Chưa có sản phẩm phù hợp.",
            "No matching products.",
        ),
        ("in_stock", "Còn hàng", "In stock"),
        ("out_of_stock", "Hết hàng", "Out of stock"),
        ("page_label", "Trang", "Page"),
        ("prev", "Trước", "Previous"),
        ("next", "Sau", "Next"),
        ("continue_shopping", "Tiếp tục mua sắm", "Continue shopping"),
        (
            "empty_cart",
            "Giỏ hàng của bạn đang trống.",
            "Your cart is empty.",
        ),
        ("remove", "Xóa", "Remove"),
        ("decrease_qty", "Giảm số lượng", "Decrease quantity"),
        ("increase_qty", "Tăng số lượng", "Increase quantity"),
        ("remove_item", "Xóa khỏi giỏ", "Remove from cart"),
        ("summary", "Tóm tắt đơn hàng", "Order summary"),
        ("coupon_placeholder", "Mã giảm giá", "Coupon code"),
        ("coupon_label", "Mã giảm giá", "Coupon code"),
        ("apply", "Áp dụng", "Apply"),
        ("coupon_active", "Đang áp dụng mã:", "Coupon applied:"),
        ("subtotal", "Tạm tính", "Subtotal"),
        ("discount", "Giảm giá", "Discount"),
        ("tax", "Thuế", "Tax"),
        ("shipping", "Phí vận chuyển", "Shipping"),
        (
            "free_digital_shipping",
            "Miễn phí (Sản phẩm số)",
            "Free (Digital)",
        ),
        ("total", "Tổng cộng", "Total"),
        (
            "proceed_checkout",
            "Tiến hành thanh toán",
            "Proceed to checkout",
        ),
        ("back_to_cart", "Quay lại giỏ hàng", "Back to cart"),
        ("customer_info", "Thông tin người nhận", "Customer details"),
        ("full_name", "Họ và tên", "Full name"),
        ("phone", "Số điện thoại", "Phone"),
        ("email", "Email", "Email"),
        ("password", "Mật khẩu", "Password"),
        (
            "password_min10",
            "Mật khẩu (>= 10 ký tự)",
            "Password (>= 10 characters)",
        ),
        ("shipping_address", "Địa chỉ giao hàng", "Shipping address"),
        (
            "digital_delivery_notice",
            "Đơn hàng chỉ gồm sản phẩm số — hệ thống sẽ mở khóa tệp tải ngay sau khi thanh toán, không cần giao hàng vật lý.",
            "Digital products only — instant download upon payment, no physical shipping required.",
        ),
        (
            "billing_address_optional",
            "Địa chỉ liên hệ / xuất hóa đơn (tùy chọn)",
            "Contact / billing address (optional)",
        ),
        ("address_line1", "Địa chỉ chi tiết", "Street address"),
        ("ward_district", "Phường/Xã, Quận/Huyện", "Ward / District"),
        ("city_province", "Tỉnh/Thành phố", "City / Province"),
        ("country", "Quốc gia", "Country"),
        (
            "shipping_method",
            "Phương thức vận chuyển",
            "Shipping method",
        ),
        ("payment_method", "Phương thức thanh toán", "Payment method"),
        ("order_note", "Ghi chú đơn hàng", "Order note"),
        ("place_order", "Đặt hàng", "Place order"),
        ("order_number", "Mã đơn hàng", "Order number"),
        ("payment_status", "Thanh toán", "Payment"),
        ("fulfillment_status", "Xử lý đơn", "Fulfillment"),
        (
            "bank_transfer_heading",
            "Thông tin chuyển khoản VietQR",
            "Bank Transfer (VietQR)",
        ),
        ("bank_name", "Ngân hàng", "Bank"),
        ("account_number", "Số tài khoản", "Account number"),
        ("account_name", "Chủ tài khoản", "Account name"),
        ("transfer_note", "Nội dung chuyển khoản", "Transfer memo"),
        ("copy", "Sao chép", "Copy"),
        ("copied", "Đã chép!", "Copied!"),
        ("order_items", "Sản phẩm đã đặt", "Order items"),
        ("track_order", "Tra cứu đơn hàng", "Track order"),
        (
            "receipt_requires_lookup",
            "Đơn hàng đã được ghi nhận hoặc phiên biên nhận đã hết hạn. Vui lòng sử dụng trang tra cứu đơn hàng để xem chi tiết.",
            "Your order was recorded or the receipt session expired. Use order tracking to view details.",
        ),
        ("lookup_token", "Mã tra cứu", "Lookup token"),
        (
            "order_lookup_guide",
            "Nhập mã đơn hàng cùng số điện thoại đặt hàng hoặc mã tra cứu đơn hàng để xem trạng thái đơn.",
            "Enter your order number along with either the phone number used at checkout or your lookup token.",
        ),
        (
            "order_lookup_group_hint",
            "Xác minh bằng một trong hai thông tin (nhập ít nhất 1 trường)",
            "Verify with either detail (at least one required)",
        ),
        ("account", "Tài khoản", "Account"),
        ("account_orders", "Đơn hàng của tôi", "My orders"),
        ("details", "Chi tiết", "Details"),
        ("sign_in", "Đăng nhập", "Sign in"),
        (
            "sign_in_for_orders",
            "Vui lòng đăng nhập để xem lịch sử đơn hàng của bạn.",
            "Please sign in to view your order history.",
        ),
        ("register", "Đăng ký", "Register"),
        ("sign_out", "Đăng xuất", "Sign out"),
        ("save_profile", "Lưu thông tin", "Save profile"),
        ("addresses", "Sổ địa chỉ", "Addresses"),
        ("save_address", "Lưu địa chỉ", "Save address"),
        ("saved_addresses", "Địa chỉ đã lưu", "Saved addresses"),
        ("default_address", "Mặc định", "Default"),
        ("downloads", "Tệp tải số", "Digital downloads"),
        ("download_file", "Tải tệp xuống", "Download file"),
        (
            "download_started",
            "Đã bắt đầu tải tệp xuống.",
            "Download started.",
        ),
        ("no_orders", "Bạn chưa có đơn hàng nào.", "No orders yet."),
        ("refunded_amount", "Đã hoàn tiền", "Refunded"),
        ("address_label", "Nhãn địa chỉ", "Address label"),
        (
            "download_claim_prompt",
            "Nhấn nút bên dưới để xác nhận và bắt đầu tải tệp sản phẩm số của bạn.",
            "Click the button below to confirm and start downloading your digital file.",
        ),
        (
            "download_claim_invalid",
            "Liên kết tải tệp không hợp lệ hoặc thiếu tham số.",
            "Invalid or incomplete download link.",
        ),
        ("working", "Đang xử lý…", "Working…"),
        (
            "js_required",
            "Cần JavaScript để gửi biểu mẫu. Nếu không thể nhập, hãy bật JavaScript và tải lại trang.",
            "This form needs JavaScript. If inputs remain disabled, enable JavaScript and reload.",
        ),
        ("cart_updated", "Đã cập nhật giỏ hàng.", "Cart updated."),
        (
            "addresses_updated",
            "Đã cập nhật danh sách địa chỉ.",
            "Addresses updated.",
        ),
        (
            "refresh_rates",
            "Thử lại phí vận chuyển",
            "Retry shipping rates",
        ),
        (
            "rates_pending",
            "Đang cập nhật phí. Tổng tiền cũ chỉ để tham khảo.",
            "Updating shipping. The previous total is for reference only.",
        ),
        (
            "rates_failed",
            "Chưa có phí vận chuyển phù hợp. Kiểm tra địa chỉ và thử lại. Tổng tiền cũ chỉ để tham khảo.",
            "Shipping is unavailable. Check your address and retry. The previous total is for reference only.",
        ),
        (
            "download_denied",
            "Không thể tải tệp. Hãy kiểm tra quyền tải, hạn dùng và số lượt còn lại.",
            "Download unavailable. Check access, expiry and remaining downloads.",
        ),
        (
            "download_uncertain",
            "Chưa xác nhận được kết quả. Kiểm tra tệp đã tải trước khi thử lại vì một lượt tải có thể đã được tính.",
            "Delivery unconfirmed. Check your downloads before retrying as a download may have been counted.",
        ),
        (
            "receipt_notice",
            "Đã nhận đơn hàng. Xem trạng thái thanh toán bên dưới.",
            "Order received. Check the payment status below.",
        ),
        ("profile_saved", "Đã lưu thông tin.", "Profile saved."),
        ("quick_add", "Thêm nhanh", "Quick add"),
        ("select_options", "Chọn phân loại", "Select options"),
        ("sold_out", "Hết hàng", "Sold out"),
        ("filters", "Bộ lọc nâng cao", "More filters"),
        ("rating_min", "Số sao tối thiểu", "Min rating"),
        ("clear_filters", "Xóa bộ lọc", "Clear filters"),
        ("show_password", "Hiện", "Show"),
        ("step_cart", "Giỏ hàng", "Cart"),
        ("step_checkout", "Thanh toán", "Checkout"),
        ("step_done", "Hoàn tất", "Complete"),
        (
            "checkout_progress",
            "Tiến trình thanh toán",
            "Checkout progress",
        ),
        (
            "order_lookup_placeholder",
            "VD: OD-2026-000001",
            "e.g. OD-2026-000001",
        ),
        (
            "empty_cart_hint",
            "Khám phá các sản phẩm nổi bật và thêm vào giỏ ngay.",
            "Browse featured products and add items to your cart.",
        ),
        ("wishlist", "Yêu thích", "Wishlist"),
        (
            "wishlist_empty",
            "Chưa có sản phẩm yêu thích nào.",
            "No saved wishlist items yet.",
        ),
    ];
    let mut m = Map::with_capacity(pairs.len());
    for &(k, vi_s, en_s) in pairs {
        m.insert(
            k.to_owned(),
            Value::String(if vi { vi_s } else { en_s }.to_owned()),
        );
    }
    Value::Object(m)
}

#[cfg(test)]
pub(crate) fn scale_major_i64_to_minor(val: i64, decimal_digits: u8) -> i64 {
    val.max(0)
        .saturating_mul(10_i64.pow(u32::from(decimal_digits.min(4))))
}

pub(crate) fn parse_major_money_filter(raw: &str, decimal_digits: u8) -> Option<i64> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.starts_with('-') {
        return None;
    }
    let digits = u32::from(decimal_digits.min(4));
    let (whole_raw, frac_raw) = match trimmed.split_once('.') {
        Some((w, f)) => (w.trim(), f.trim()),
        None => (trimmed, ""),
    };
    if whole_raw.is_empty() && frac_raw.is_empty() {
        return None;
    }
    let whole: i64 = if whole_raw.is_empty() {
        0
    } else {
        whole_raw.parse().ok()?
    };
    if whole < 0 || (!frac_raw.is_empty() && !frac_raw.bytes().all(|b| b.is_ascii_digit())) {
        return None;
    }
    let scale = 10_i64.checked_pow(digits)?;
    let mut minor = whole.checked_mul(scale)?;
    if digits > 0 && !frac_raw.is_empty() {
        let mut frac_scaled = 0_i64;
        for i in 0..digits as usize {
            let d = frac_raw
                .as_bytes()
                .get(i)
                .map(|b| i64::from(b - b'0'))
                .unwrap_or(0);
            frac_scaled = frac_scaled * 10 + d;
        }
        minor = minor.checked_add(frac_scaled)?;
    }
    Some(minor)
}

pub(crate) fn build_storefront_country_options(
    zones: &[ShippingZoneDto],
    extra: Option<&str>,
) -> Vec<String> {
    const COMMON: &[&str] = &[
        "VN", "US", "SG", "JP", "KR", "TH", "MY", "TW", "AU", "GB", "DE", "FR", "CA",
    ];
    let mut out: Vec<String> = Vec::new();
    let mut push_code = |raw: &str| {
        let cc = raw.trim().to_ascii_uppercase();
        if cc.len() == 2 && cc.bytes().all(|b| b.is_ascii_uppercase()) && !out.contains(&cc) {
            out.push(cc);
        }
    };

    let active_zones: Vec<&ShippingZoneDto> = zones.iter().filter(|z| z.active).collect();
    let has_wildcard = active_zones
        .iter()
        .any(|z| z.countries.iter().any(|c| c.trim() == "*"));

    for z in &active_zones {
        for c in &z.countries {
            if c.trim().eq_ignore_ascii_case("VN") {
                push_code("VN");
            }
        }
    }
    for z in &active_zones {
        for c in &z.countries {
            if c.trim() != "*" {
                push_code(c);
            }
        }
    }
    if active_zones.is_empty() || has_wildcard {
        for &cc in COMMON {
            push_code(cc);
        }
    }
    if let Some(ex) = extra {
        push_code(ex);
    }
    if out.is_empty() {
        out.push("VN".to_owned());
        out.push("US".to_owned());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn storefront_breadcrumbs_cover_all_routes_and_account_hierarchy() {
        let vi_shop =
            build_storefront_breadcrumbs(StorefrontRoute::Shop, "vi", "/", "/shop", "/account");
        assert_eq!(vi_shop.len(), 2);
        assert_eq!(vi_shop[0].name, "Trang chủ");
        assert_eq!(vi_shop[0].url.as_deref(), Some("/"));
        assert!(!vi_shop[0].is_current);
        assert_eq!(vi_shop[1].name, "Cửa hàng");
        assert_eq!(vi_shop[1].url.as_deref(), Some("/shop"));
        assert!(vi_shop[1].is_current);

        let en_orders = build_storefront_breadcrumbs(
            StorefrontRoute::AccountOrders,
            "en",
            "/en",
            "/en/account/orders",
            "/en/account",
        );
        assert_eq!(en_orders.len(), 3);
        assert_eq!(en_orders[0].name, "Home");
        assert_eq!(en_orders[0].url.as_deref(), Some("/en"));
        assert_eq!(en_orders[1].name, "Customer Account");
        assert_eq!(en_orders[1].url.as_deref(), Some("/en/account"));
        assert!(!en_orders[1].is_current);
        assert_eq!(en_orders[2].name, "My Orders");
        assert_eq!(en_orders[2].url.as_deref(), Some("/en/account/orders"));
        assert!(en_orders[2].is_current);

        for route in [
            StorefrontRoute::Cart,
            StorefrontRoute::Checkout,
            StorefrontRoute::OrderReceived,
            StorefrontRoute::OrderLookup,
            StorefrontRoute::Account,
            StorefrontRoute::DownloadClaim,
        ] {
            let vi_bc = build_storefront_breadcrumbs(route, "vi", "/", "/r", "/account");
            assert_eq!(vi_bc.len(), 2);
            assert_eq!(vi_bc[0].name, "Trang chủ");
            assert_eq!(vi_bc[1].name, route_title(route, "vi"));
        }
    }

    use crate::storage::commerce::ShippingRateDto;

    #[test]
    fn money_filters_tax_headings_and_dynamic_countries() {
        assert_eq!(parse_major_money_filter("19.99", 2), Some(1999));
        assert_eq!(parse_major_money_filter("19.5", 2), Some(1950));
        assert_eq!(parse_major_money_filter("50000", 0), Some(50000));
        assert_eq!(parse_major_money_filter("-10", 0), None);
        assert_eq!(scale_major_i64_to_minor(20, 2), 2000);
        assert_eq!(format_tax_heading(true, "VAT"), "Thuế (VAT)");
        assert_eq!(format_tax_heading(false, "GST"), "Tax (GST)");
        assert_eq!(format_tax_heading(true, "Thuế"), "Thuế");

        let zones = vec![ShippingZoneDto {
            id: 1,
            name: "Asia".into(),
            countries: vec!["SG".into(), "JP".into(), "VN".into()],
            position: 0,
            active: true,
            rates: Vec::<ShippingRateDto>::new(),
        }];
        assert_eq!(
            build_storefront_country_options(&zones, Some("AU")),
            vec!["VN", "SG", "JP", "AU"]
        );
        let wildcard = vec![ShippingZoneDto {
            id: 2,
            name: "Global".into(),
            countries: vec!["*".into()],
            position: 0,
            active: true,
            rates: Vec::<ShippingRateDto>::new(),
        }];
        let opts = build_storefront_country_options(&wildcard, None);
        assert!(opts.contains(&"KR".to_owned()) && opts.contains(&"VN".to_owned()));
    }
}

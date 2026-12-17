/// Storefront locale detection and bilingual status/tax label helpers shared
/// cleanly between `opendash-core`, `opendash-engine`, and `opendash-server`.
pub fn is_vi_locale(locale: &str) -> bool {
    locale.trim().to_ascii_lowercase().starts_with("vi")
}

pub fn payment_status_label(status: &str, vi: bool) -> &'static str {
    match (status, vi) {
        ("unpaid", true) => "Chưa thanh toán",
        ("pending", true) => "Chờ thanh toán",
        ("paid", true) => "Đã thanh toán",
        ("partially_refunded", true) => "Hoàn tiền một phần",
        ("refunded", true) => "Đã hoàn tiền",
        ("failed", true) => "Thanh toán thất bại",
        ("unpaid", false) => "Unpaid",
        ("pending", false) => "Pending payment",
        ("paid", false) => "Paid",
        ("partially_refunded", false) => "Partially refunded",
        ("refunded", false) => "Refunded",
        ("failed", false) => "Failed",
        _ => "—",
    }
}

pub fn fulfillment_status_label(status: &str, vi: bool) -> &'static str {
    match (status, vi) {
        ("unfulfilled", true) => "Chưa xử lý",
        ("processing", true) => "Đang xử lý",
        ("shipped", true) => "Đang giao hàng",
        ("delivered", true) => "Đã giao hàng",
        ("cancelled", true) => "Đã hủy",
        ("returned", true) => "Đã hoàn trả",
        ("unfulfilled", false) => "Unfulfilled",
        ("processing", false) => "Processing",
        ("shipped", false) => "Shipped",
        ("delivered", false) => "Delivered",
        ("cancelled", false) => "Cancelled",
        ("returned", false) => "Returned",
        _ => "—",
    }
}

pub fn format_tax_heading(vi: bool, tax_label: &str) -> String {
    let base = if vi { "Thuế" } else { "Tax" };
    let clean = tax_label.trim();
    if clean.is_empty() || clean.eq_ignore_ascii_case("tax") || clean.eq_ignore_ascii_case("thuế")
    {
        base.to_owned()
    } else {
        format!("{base} ({clean})")
    }
}

pub fn default_shipping_zone_and_rate_names(locale: &str) -> (&'static str, &'static str) {
    if is_vi_locale(locale) {
        ("Tất cả khu vực", "Giao hàng tiêu chuẩn")
    } else {
        ("All regions", "Standard shipping")
    }
}

pub fn localize_default_shipping_label(configured: &str, vi: bool) -> String {
    let clean = configured.trim();
    if clean.eq_ignore_ascii_case("Standard shipping")
        || clean.eq_ignore_ascii_case("Giao hàng tiêu chuẩn")
    {
        return if vi {
            "Giao hàng tiêu chuẩn"
        } else {
            "Standard shipping"
        }
        .to_owned();
    }
    if clean.eq_ignore_ascii_case("Digital / No shipping")
        || clean.eq_ignore_ascii_case("Sản phẩm số / Không cần giao hàng")
    {
        return if vi {
            "Sản phẩm số / Không cần giao hàng"
        } else {
            "Digital / No shipping"
        }
        .to_owned();
    }
    configured.to_owned()
}

pub fn country_display_name(code: &str, vi: bool) -> String {
    let upper = code.trim().to_ascii_uppercase();
    let pair = match upper.as_str() {
        "VN" => ("Việt Nam", "Vietnam"),
        "US" => ("Hoa Kỳ", "United States"),
        "SG" => ("Singapore", "Singapore"),
        "JP" => ("Nhật Bản", "Japan"),
        "KR" => ("Hàn Quốc", "South Korea"),
        "TH" => ("Thái Lan", "Thailand"),
        "MY" => ("Malaysia", "Malaysia"),
        "TW" => ("Đài Loan", "Taiwan"),
        "AU" => ("Úc", "Australia"),
        "GB" => ("Vương quốc Anh", "United Kingdom"),
        "DE" => ("Đức", "Germany"),
        "FR" => ("Pháp", "France"),
        "CA" => ("Canada", "Canada"),
        "ID" => ("Indonesia", "Indonesia"),
        "PH" => ("Philippines", "Philippines"),
        "HK" => ("Hồng Kông", "Hong Kong"),
        "CN" => ("Trung Quốc", "China"),
        "NZ" => ("New Zealand", "New Zealand"),
        "NL" => ("Hà Lan", "Netherlands"),
        "IT" => ("Ý", "Italy"),
        "ES" => ("Tây Ban Nha", "Spain"),
        "CH" => ("Thụy Sĩ", "Switzerland"),
        "SE" => ("Thụy Điển", "Sweden"),
        "IN" => ("Ấn Độ", "India"),
        _ => return upper,
    };
    if vi { pair.0 } else { pair.1 }.to_owned()
}

/// Returns compact localized storefront runtime UI labels for `#od-commerce-config`.
pub fn commerce_shell_labels_json(locale: &str) -> serde_json::Value {
    let vi = is_vi_locale(locale);
    let pairs: &[(&str, &str, &str)] = &[
        ("drawer_title", "Giỏ hàng", "Your cart"),
        (
            "drawer_empty",
            "Giỏ hàng của bạn đang trống.",
            "Your cart is empty.",
        ),
        ("drawer_view_cart", "Xem giỏ hàng", "View cart"),
        ("drawer_checkout", "Thanh toán", "Checkout"),
        ("floating_cart", "Giỏ hàng", "Cart"),
        ("quick_add", "Thêm nhanh", "Quick add"),
        ("select_options", "Chọn phân loại", "Select options"),
        ("sold_out", "Hết hàng", "Sold out"),
        (
            "unavailable",
            "Phân loại này tạm hết hàng",
            "This combination is unavailable",
        ),
        ("added_to_cart", "Đã thêm vào giỏ", "Added to cart"),
        ("buy_now", "Mua ngay", "Buy now"),
        ("processing", "Đang chuyển...", "Redirecting..."),
        ("remove", "Xóa", "Remove"),
        ("decrease_qty", "Giảm số lượng", "Decrease quantity"),
        ("increase_qty", "Tăng số lượng", "Increase quantity"),
        ("remove_item", "Xóa khỏi giỏ", "Remove from cart"),
        ("subtotal", "Tạm tính", "Subtotal"),
        ("discount", "Giảm giá", "Discount"),
        ("tax", "Thuế", "Tax"),
        ("total", "Tổng cộng", "Total"),
        ("coupon_active", "Đang áp dụng mã:", "Coupon applied:"),
        (
            "empty_cart",
            "Giỏ hàng của bạn đang trống.",
            "Your cart is empty.",
        ),
        ("continue_shopping", "Tiếp tục mua sắm", "Continue shopping"),
        (
            "search_empty",
            "Không tìm thấy sản phẩm phù hợp.",
            "No matching products found.",
        ),
        ("search_view_all", "Xem tất cả kết quả", "View all results"),
        ("copied", "Đã chép!", "Copied!"),
        ("copy", "Sao chép", "Copy"),
        ("close", "Đóng", "Close"),
        ("prev", "Trước", "Previous"),
        ("next", "Sau", "Next"),
        ("reviews_rate_label", "Chọn số sao", "Select star rating"),
        (
            "lookup_order_required",
            "Vui lòng nhập mã đơn hàng.",
            "Please enter your order number.",
        ),
        (
            "lookup_contact_required",
            "Vui lòng nhập số điện thoại hoặc mã tra cứu.",
            "Please enter your phone number or lookup token.",
        ),
        (
            "lookup_not_found",
            "Không tìm thấy đơn hàng khớp với thông tin đã nhập.",
            "No order matched the details you entered.",
        ),
        (
            "lookup_rate_limited",
            "Bạn đã tra cứu quá nhiều lần. Vui lòng thử lại sau ít phút.",
            "Too many lookup attempts. Please try again shortly.",
        ),
        (
            "lookup_generic_error",
            "Không thể tra cứu đơn hàng lúc này. Vui lòng thử lại.",
            "Unable to look up the order right now. Please try again.",
        ),
        ("wishlist", "Yêu thích", "Wishlist"),
        (
            "wishlist_empty",
            "Chưa có sản phẩm yêu thích nào.",
            "No saved wishlist items yet.",
        ),
        ("wishlist_add", "Thêm vào yêu thích", "Add to wishlist"),
        (
            "wishlist_remove",
            "Bỏ khỏi yêu thích",
            "Remove from wishlist",
        ),
        ("wishlist_drawer_title", "Danh sách yêu thích", "Wishlist"),
        (
            "wishlist_view_account",
            "Xem trong tài khoản",
            "Manage in account",
        ),
        (
            "wishlist_limit_reached",
            "Danh sách yêu thích đã đạt tối đa 100 sản phẩm.",
            "Wishlist limit of 100 items reached.",
        ),
        ("compare", "So sánh", "Compare"),
        ("compare_add", "So sánh sản phẩm", "Add to compare"),
        ("compare_remove", "Bỏ so sánh", "Remove from compare"),
        ("compare_open", "So sánh ({count})", "Compare ({count})"),
        ("compare_clear", "Xóa tất cả", "Clear all"),
        ("compare_title", "So sánh sản phẩm", "Compare products"),
        (
            "compare_empty",
            "Chưa chọn sản phẩm để so sánh.",
            "No products selected to compare.",
        ),
        (
            "compare_limit_reached",
            "Chỉ có thể so sánh tối đa 4 sản phẩm cùng lúc.",
            "You can compare up to 4 products at a time.",
        ),
        ("quick_view", "Xem nhanh", "Quick view"),
        (
            "quick_view_full",
            "Xem chi tiết sản phẩm",
            "View full product",
        ),
        (
            "quick_view_error",
            "Không thể tải thông tin nhanh sản phẩm.",
            "Could not load quick view details.",
        ),
        ("flash_sale", "Flash Sale", "Flash Sale"),
        ("flash_sale_ends_in", "Kết thúc sau", "Ends in"),
        ("flash_sale_quota_left", "Còn {count} suất", "{count} left"),
        ("sold_count_fmt", "Đã bán {count}", "Sold {count}"),
        ("in_stock", "Còn hàng", "In stock"),
        ("out_of_stock", "Hết hàng", "Out of stock"),
        ("sku", "SKU", "SKU"),
        ("categories", "Danh mục", "Categories"),
        ("price", "Giá bán", "Price"),
        ("rating", "Đánh giá", "Rating"),
        (
            "price_changed_retry",
            "Giá hoặc ưu đãi vừa được cập nhật. Vui lòng kiểm tra lại và nhấn đặt hàng.",
            "Pricing or offers changed. Please review the updated total and submit again.",
        ),
    ];
    let mut map = serde_json::Map::with_capacity(pairs.len());
    for &(key, vi_text, en_text) in pairs {
        map.insert(
            key.to_owned(),
            serde_json::Value::String(if vi { vi_text } else { en_text }.to_owned()),
        );
    }
    serde_json::Value::Object(map)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locale_and_status_labels_work() {
        assert!(is_vi_locale("vi"));
        assert!(is_vi_locale("vi-VN"));
        assert!(!is_vi_locale("en-US"));
        assert_eq!(payment_status_label("paid", true), "Đã thanh toán");
        assert_eq!(payment_status_label("paid", false), "Paid");
        assert_eq!(fulfillment_status_label("shipped", true), "Đang giao hàng");
        assert_eq!(fulfillment_status_label("shipped", false), "Shipped");
        assert_eq!(format_tax_heading(true, "VAT"), "Thuế (VAT)");
        assert_eq!(format_tax_heading(false, "GST"), "Tax (GST)");
        assert_eq!(format_tax_heading(true, "Thuế"), "Thuế");
        let vi_labels = commerce_shell_labels_json("vi");
        assert_eq!(vi_labels["drawer_checkout"], "Thanh toán");
        assert!(vi_labels["lookup_order_required"].as_str().is_some());
        assert!(vi_labels["lookup_contact_required"].as_str().is_some());
        assert!(vi_labels["lookup_not_found"].as_str().is_some());
        assert!(vi_labels["lookup_rate_limited"].as_str().is_some());
        assert!(vi_labels["lookup_generic_error"].as_str().is_some());
        assert!(vi_labels["decrease_qty"].as_str().is_some());
        assert!(vi_labels["increase_qty"].as_str().is_some());
        assert!(vi_labels["remove_item"].as_str().is_some());
        let en_labels = commerce_shell_labels_json("en");
        assert_eq!(en_labels["drawer_checkout"], "Checkout");

        assert_eq!(
            default_shipping_zone_and_rate_names("vi"),
            ("Tất cả khu vực", "Giao hàng tiêu chuẩn")
        );
        assert_eq!(
            default_shipping_zone_and_rate_names("en"),
            ("All regions", "Standard shipping")
        );
        assert_eq!(
            localize_default_shipping_label("Standard shipping", true),
            "Giao hàng tiêu chuẩn"
        );
        assert_eq!(
            localize_default_shipping_label("Giao hàng tiêu chuẩn", false),
            "Standard shipping"
        );
        assert_eq!(
            localize_default_shipping_label("Digital / No shipping", true),
            "Sản phẩm số / Không cần giao hàng"
        );
        assert_eq!(
            localize_default_shipping_label("Giao nhanh 2h", false),
            "Giao nhanh 2h"
        );
        assert_eq!(country_display_name("vn", true), "Việt Nam");
        assert_eq!(country_display_name("vn", false), "Vietnam");
        assert_eq!(country_display_name("US", true), "Hoa Kỳ");
        assert_eq!(country_display_name("zz", true), "ZZ");
    }
}

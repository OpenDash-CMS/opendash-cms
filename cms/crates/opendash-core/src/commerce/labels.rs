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
    }
}

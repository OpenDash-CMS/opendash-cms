use super::*;
use opendash_core::field_schema::FieldSpec;

fn assert_ordered_markup(html: &str, fragments: &[&str]) {
    let mut at = 0;
    for fragment in fragments {
        let pos = html[at..]
            .find(fragment)
            .unwrap_or_else(|| panic!("missing {fragment}: {html}"));
        at += pos + fragment.len();
    }
}

mod interactive_blocks_unit;
mod suite_01;
mod suite_02;
mod unified_field_view_regressions;

fn authored_document_fixture(before_head: &str, after_head: &str, body: &str) -> String {
    format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">{before_head}{}{after_head}</head><body>{body}{}</body></html>",
        crate::document::FULL_HEAD_MARKER,
        crate::document::FULL_FOOTER_MARKER
    )
}

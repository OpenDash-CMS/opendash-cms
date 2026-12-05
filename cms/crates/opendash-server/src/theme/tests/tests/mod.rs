use super::*;
use std::io::{Read, Write};
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

fn build_zip(entries: &[(&str, &[u8], CompressionMethod)]) -> Vec<u8> {
    let mut buf = Vec::new();
    {
        let mut zw = ZipWriter::new(std::io::Cursor::new(&mut buf));
        for (name, data, method) in entries {
            let opts = SimpleFileOptions::default().compression_method(*method);
            zw.start_file(*name, opts).unwrap();
            zw.write_all(data).unwrap();
        }
        zw.finish().unwrap();
    }
    buf
}

/// D01 test fixture: all ZIP entries, including empty directory entries,
/// pass through the production bounded reader before manifest validation.
fn build_theme_zip(manifest: serde_json::Value, entries: &[(&str, &[u8])]) -> Vec<u8> {
    let manifest_json = serde_json::to_vec(&manifest).unwrap();
    let mut buf = Vec::new();
    {
        let mut zw = ZipWriter::new(std::io::Cursor::new(&mut buf));
        let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
        zw.start_file("theme.json", opts).unwrap();
        zw.write_all(&manifest_json).unwrap();
        for (path, bytes) in entries {
            if path.ends_with('/') {
                zw.add_directory(*path, opts).unwrap();
            } else {
                zw.start_file(*path, opts).unwrap();
                zw.write_all(bytes).unwrap();
            }
        }
        zw.finish().unwrap();
    }
    buf
}

fn minimal_theme_manifest() -> serde_json::Value {
    serde_json::json!({
        "manifest_version": 1,
        "theme_id": "sample-theme",
        "name": "Sample",
        "version": "1.0.0"
    })
}

mod suite_01;
mod suite_02;
mod suite_03_open_dx;

/// Explicit current-contract source construction for package test fixtures.
/// Only the first content call becomes the region; additional consumers remain
/// present so duplicate-slot security tests continue testing that rejection.
fn full_theme_root(body: &str, entry: bool) -> String {
    let document:BuilderDocument=serde_json::from_value(if entry {
        serde_json::json!({"schema_version":1,"blocks":[{"id":"fixture-section","block_id":"core/section","children":[{"id":"fixture-row","block_id":"core/row","children":[{"id":"fixture-column","block_id":"core/column","children":[{"id":"fixture-content","block_id":"core/entry-content"}]}]}]}]})
    } else {serde_json::json!({"schema_version":1,"blocks":[]})}).unwrap();
    let blocks =
        opendash_core::builder_blocks::serialize_builder_document_to_blocks(&document).unwrap();
    let region = format!("<!-- od:layout {{\"key\":\"main\"}} -->{blocks}<!-- /od:layout -->");
    let mut body = if body.contains("{{ od_content() }}") {
        body.replacen("{{ od_content() }}", &region, 1)
    } else if let Some(end) = body.rfind("</main>") {
        format!("{}{region}{}", &body[..end], &body[end..])
    } else {
        format!("{body}{region}")
    };
    if !body.to_ascii_lowercase().contains("<main") {
        body = format!("<main>{body}</main>");
    }
    format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">{{{{ od_head() }}}}</head><body>{body}{{{{ od_footer() }}}}</body></html>"
    )
}

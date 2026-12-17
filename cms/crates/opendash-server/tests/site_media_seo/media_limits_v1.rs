#[path = "../support/seo_authoring_harness.rs"]
mod support;

use std::io::Cursor;

use image::{ImageFormat, Rgba, RgbaImage};
use reqwest::StatusCode;
use serde_json::{Value, json};
use support::*;

fn encode_base64(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = u32::from(chunk[0]);
        let b1 = u32::from(*chunk.get(1).unwrap_or(&0));
        let b2 = u32::from(*chunk.get(2).unwrap_or(&0));
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((triple >> 18) & 0x3f) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3f) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((triple >> 6) & 0x3f) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(triple & 0x3f) as usize] as char
        } else {
            '='
        });
    }
    out
}

fn noisy_png_over_64kib() -> Vec<u8> {
    let mut img = RgbaImage::new(240, 240);
    for (x, y, pixel) in img.enumerate_pixels_mut() {
        let v = x.wrapping_mul(73) ^ y.wrapping_mul(139) ^ (x ^ y).wrapping_mul(31);
        *pixel = Rgba([
            (v & 0xff) as u8,
            ((v >> 3) & 0xff) as u8,
            ((v >> 6) & 0xff) as u8,
            255,
        ]);
    }
    let mut buf = Vec::new();
    img.write_to(&mut Cursor::new(&mut buf), ImageFormat::Png)
        .unwrap();
    assert!(
        buf.len() > 64 * 1024,
        "expected noisy PNG > 64 KiB, got {}",
        buf.len()
    );
    buf
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn api_v1_media_allows_up_to_12mib_while_non_media_keeps_64kib_cap() {
    let site = Site::start().await;
    let tok = site.token("theme_developer").await;

    // 1. Valid base64 PNG > 64 KiB succeeds via POST /api/v1/media (overrides outer MAX_ZIP_BYTES).
    let png = noisy_png_over_64kib();
    let payload = json!({
        "filename": "large-noisy.png",
        "content_type": "image/png",
        "data_base64": encode_base64(&png),
    });
    let payload_bytes = serde_json::to_vec(&payload).unwrap();
    assert!(payload_bytes.len() > 64 * 1024);

    let ok_resp = site
        .http
        .post(format!("{}/api/v1/media", site.base))
        .bearer_auth(&tok)
        .header("content-type", "application/json")
        .body(payload_bytes)
        .send()
        .await
        .unwrap();
    let status = ok_resp.status();
    let body_text = ok_resp.text().await.unwrap();
    assert_eq!(
        status,
        StatusCode::CREATED,
        "POST /api/v1/media failed: {body_text}"
    );
    let created: Value = serde_json::from_str(&body_text).unwrap();
    assert!(
        created["id"].as_str().is_some_and(|s| !s.is_empty()),
        "{created}"
    );

    // 2. Non-media POST without custom limit still enforces 64 KiB MAX_ZIP_BYTES.
    let big_theme = serde_json::to_vec(&json!({
        "slug": "too-big-non-media",
        "name": "X".repeat(80 * 1024),
    }))
    .unwrap();
    let non_media = site
        .http
        .post(format!("{}/api/v1/themes", site.base))
        .bearer_auth(&tok)
        .header("content-type", "application/json")
        .body(big_theme)
        .send()
        .await
        .unwrap();
    assert_eq!(non_media.status(), StatusCode::PAYLOAD_TOO_LARGE);

    // 3. POST /api/v1/media > 12 MiB is rejected with 413 Payload Too Large.
    let oversized_media = format!(
        r#"{{"filename":"huge.png","content_type":"image/png","data_base64":"{}"}}"#,
        "A".repeat(12 * 1024 * 1024 + 4096)
    );
    let too_big = site
        .http
        .post(format!("{}/api/v1/media", site.base))
        .bearer_auth(&tok)
        .header("content-type", "application/json")
        .body(oversized_media)
        .send()
        .await
        .unwrap();
    assert_eq!(too_big.status(), StatusCode::PAYLOAD_TOO_LARGE);
}

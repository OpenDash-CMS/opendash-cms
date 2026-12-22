use axum::{
    extract::{Path, RawQuery},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};

fn serve_js_bundle(
    headers: &HeaderMap,
    bytes: &'static [u8],
    tag_prefix: &str,
    hash: &str,
    cache_control: &str,
) -> Response {
    let etag = format!("\"{tag_prefix}-{hash}\"");
    let none_match = headers
        .get(header::IF_NONE_MATCH)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| {
            v.split(',')
                .any(|item| item.trim() == etag || item.trim() == "*")
        });
    let status = if none_match {
        StatusCode::NOT_MODIFIED
    } else {
        StatusCode::OK
    };
    let body = if none_match {
        axum::body::Body::empty()
    } else {
        axum::body::Body::from(bytes)
    };
    axum::response::Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, "text/javascript; charset=utf-8")
        .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
        .header(header::ETAG, &etag)
        .header(header::CACHE_CONTROL, cache_control)
        .body(body)
        .unwrap_or_else(|_| axum::response::Response::new(axum::body::Body::empty()))
}

pub async fn serve_asset(
    headers: HeaderMap,
    Path(path): Path<String>,
    RawQuery(raw_query): RawQuery,
) -> Response {
    let clean_path = path.trim_start_matches('/');
    if clean_path == "opendash-admin-cache.js" {
        return (
            [
                (header::CONTENT_TYPE, "text/javascript; charset=utf-8"),
                (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
                (header::CACHE_CONTROL, "private, no-cache"),
            ],
            include_str!("../builtin_themes/opendash-admin-cache.js"),
        )
            .into_response();
    }
    if matches!(clean_path, "opendash-blocks.js" | "opendash-media.js") {
        return Response::builder()
            .status(StatusCode::OK)
            .header(header::CONTENT_TYPE, "text/javascript; charset=utf-8")
            .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
            .header(header::CACHE_CONTROL, "public, max-age=3600")
            .body(axum::body::Body::from(
                if clean_path == "opendash-media.js" {
                    opendash_engine::builtin_themes::PUBLIC_MEDIA_JS
                } else {
                    crate::builtin_themes::PUBLIC_BLOCKS_JS
                },
            ))
            .unwrap_or_else(|_| Response::new(axum::body::Body::empty()));
    }
    if clean_path == "opendash-tailwind-runtime.js" {
        let has_version = raw_query.as_deref().is_some_and(|q| {
            q.split('&')
                .any(|pair| pair.starts_with("v=") && pair.len() > 2)
        });
        let cache_control = if has_version {
            "public, max-age=31536000, immutable"
        } else {
            "public, max-age=3600, must-revalidate"
        };
        return serve_js_bundle(
            &headers,
            crate::builtin_themes::PUBLIC_TAILWIND_RUNTIME_JS,
            "od-tw-rt",
            crate::builtin_themes::public_tailwind_runtime_js_version_hash(),
            cache_control,
        );
    }
    if clean_path == "opendash-commerce.js" {
        return serve_js_bundle(
            &headers,
            crate::builtin_themes::PUBLIC_COMMERCE_JS,
            "od-com",
            crate::builtin_themes::public_commerce_js_version_hash(),
            "public, max-age=31536000, immutable",
        );
    }
    if clean_path == "opendash-commerce.css" {
        let hash = crate::builtin_themes::public_commerce_css_version_hash();
        let has_matching_version = raw_query.as_deref().is_some_and(|q| {
            q.split('&')
                .any(|pair| pair.strip_prefix("v=").is_some_and(|v| v == hash))
        });
        let cache_control = if has_matching_version {
            "public, max-age=31536000, immutable"
        } else {
            "public, max-age=3600, must-revalidate"
        };
        return (
            [
                (header::CONTENT_TYPE, "text/css; charset=utf-8"),
                (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
                (header::CACHE_CONTROL, cache_control),
            ],
            crate::builtin_themes::PUBLIC_COMMERCE_CSS,
        )
            .into_response();
    }
    if clean_path == "opendash-tailwind.css" {
        return (
            [
                (header::CONTENT_TYPE, "text/css; charset=utf-8"),
                (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
                (header::CACHE_CONTROL, "public, max-age=3600"),
            ],
            crate::builtin_themes::PUBLIC_TAILWIND_CSS,
        )
            .into_response();
    }
    let asset_path = format!("assets/{clean_path}");
    match opendash_embedded_assets::get_admin_asset(&asset_path) {
        Some(data) => {
            let mime = mime_guess::from_path(&asset_path).first_or_octet_stream();
            (
                [
                    (header::CONTENT_TYPE, mime.as_ref()),
                    (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
                ],
                data,
            )
                .into_response()
        }
        None => (
            StatusCode::NOT_FOUND,
            [(header::CONTENT_TYPE, "text/plain; charset=utf-8")],
            "Asset does not exist.",
        )
            .into_response(),
    }
}

#[cfg(test)]
mod public_tailwind_asset_tests {
    use super::*;

    #[tokio::test]
    async fn embedded_stylesheet_is_served_as_same_origin_css() {
        let response = serve_asset(
            HeaderMap::new(),
            Path("opendash-tailwind.css".into()),
            RawQuery(None),
        )
        .await;
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response.headers()[header::CONTENT_TYPE],
            "text/css; charset=utf-8"
        );
        assert_eq!(
            response.headers()[header::X_CONTENT_TYPE_OPTIONS],
            "nosniff"
        );
        assert_eq!(
            response.headers()[header::CACHE_CONTROL],
            "public, max-age=3600"
        );
        let css = axum::body::to_bytes(response.into_body(), 120 * 1024)
            .await
            .unwrap();
        let css = std::str::from_utf8(&css).unwrap();
        for required in [
            ".bg-od-primary",
            ".text-od-text",
            ".border-od-border",
            ".od-prose",
        ] {
            assert!(css.contains(required), "Missing {required}");
        }
    }

    #[tokio::test]
    async fn tailwind_runtime_asset_serves_with_etag_and_304_not_modified() {
        let path = Path("opendash-tailwind-runtime.js".into());
        let resp = serve_asset(HeaderMap::new(), path, RawQuery(None)).await;
        assert_eq!(resp.status(), StatusCode::OK);
        assert_eq!(
            resp.headers()[header::CONTENT_TYPE],
            "text/javascript; charset=utf-8"
        );
        assert_eq!(
            resp.headers()[header::CACHE_CONTROL],
            "public, max-age=3600, must-revalidate"
        );
        let etag = resp.headers()[header::ETAG].to_str().unwrap().to_owned();
        let mut headers = HeaderMap::new();
        headers.insert(header::IF_NONE_MATCH, etag.parse().unwrap());
        let not_mod = serve_asset(
            headers,
            Path("opendash-tailwind-runtime.js".into()),
            RawQuery(Some("v=abc123".into())),
        )
        .await;
        assert_eq!(not_mod.status(), StatusCode::NOT_MODIFIED);
        assert_eq!(
            not_mod.headers()[header::CACHE_CONTROL],
            "public, max-age=31536000, immutable"
        );
    }
}

//! Pinned Axum extraction with server-owned rejection provenance.
//! Successful values and rejection status/body are delegated without reshaping.
use super::error_policy::{ErrorLocalizationPolicy, HostErrorCode};
use axum::{
    extract::{FromRequest, FromRequestParts, Request, rejection::JsonRejection},
    http::request::Parts,
    response::{IntoResponse, Response},
};
use serde::de::DeserializeOwned;

fn host_rejection(error: impl IntoResponse, code: Option<&'static str>) -> Response {
    let mut response = error.into_response();
    response
        .extensions_mut()
        .insert(ErrorLocalizationPolicy::CoreText);
    if let Some(code) = code {
        response.extensions_mut().insert(HostErrorCode(code));
    }
    response
}

pub struct HostJson<T>(pub T);

pub struct HostBytes(pub axum::body::Bytes);

impl<S: Send + Sync> FromRequest<S> for HostBytes {
    type Rejection = Response;

    async fn from_request(request: Request, state: &S) -> Result<Self, Self::Rejection> {
        axum::body::Bytes::from_request(request, state)
            .await
            .map(Self)
            .map_err(|error| host_rejection(error, None))
    }
}

impl<S, T> FromRequest<S> for HostJson<T>
where
    S: Send + Sync,
    T: DeserializeOwned,
{
    type Rejection = Response;

    async fn from_request(request: Request, state: &S) -> Result<Self, Self::Rejection> {
        axum::Json::<T>::from_request(request, state)
            .await
            .map(|axum::Json(value)| Self(value))
            .map_err(|error| {
                let code = match &error {
                    JsonRejection::JsonDataError(_) | JsonRejection::JsonSyntaxError(_) => {
                        Some("request.invalid_json")
                    }
                    _ => None,
                };
                host_rejection(error, code)
            })
    }
}

pub struct HostQuery<T>(pub T);

impl<S, T> FromRequestParts<S> for HostQuery<T>
where
    S: Send + Sync,
    T: DeserializeOwned,
{
    type Rejection = Response;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        axum::extract::Query::<T>::from_request_parts(parts, state)
            .await
            .map(|axum::extract::Query(value)| Self(value))
            .map_err(|error| host_rejection(error, None))
    }
}

pub struct HostPath<T>(pub T);

impl<S, T> FromRequestParts<S> for HostPath<T>
where
    S: Send + Sync,
    T: DeserializeOwned + Send,
{
    type Rejection = Response;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        axum::extract::Path::<T>::from_request_parts(parts, state)
            .await
            .map(|axum::extract::Path(value)| Self(value))
            .map_err(|error| host_rejection(error, None))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::{Body, to_bytes};

    #[tokio::test]
    async fn byte_payload_is_opaque_but_framework_buffer_failure_is_host_owned() {
        let input = Request::new(Body::from(vec![0_u8, 255, 65]));
        let bytes = HostBytes::from_request(input, &())
            .await
            .unwrap_or_else(|_| panic!("valid bytes rejected"))
            .0;
        assert_eq!(bytes.as_ref(), &[0, 255, 65]);
        struct BrokenBody;
        impl http_body::Body for BrokenBody {
            type Data = axum::body::Bytes;
            type Error = std::io::Error;
            fn poll_frame(
                self: std::pin::Pin<&mut Self>,
                _: &mut std::task::Context<'_>,
            ) -> std::task::Poll<Option<Result<http_body::Frame<Self::Data>, Self::Error>>>
            {
                std::task::Poll::Ready(Some(Err(std::io::Error::other("fixture"))))
            }
        }
        let expected = axum::body::Bytes::from_request(Request::new(Body::new(BrokenBody)), &())
            .await
            .err()
            .unwrap()
            .into_response();
        let actual = HostBytes::from_request(Request::new(Body::new(BrokenBody)), &())
            .await
            .err()
            .unwrap();
        assert_eq!(actual.status(), expected.status());
        assert!(matches!(
            actual.extensions().get::<ErrorLocalizationPolicy>(),
            Some(ErrorLocalizationPolicy::CoreText)
        ));
        assert_eq!(
            to_bytes(actual.into_body(), 4096).await.unwrap(),
            to_bytes(expected.into_body(), 4096).await.unwrap()
        );
    }

    fn request(body: &'static str, content_type: bool) -> Request {
        let mut builder = Request::builder().method("POST");
        if content_type {
            builder = builder.header("content-type", "application/json");
        }
        builder.body(Body::from(body)).unwrap()
    }

    #[tokio::test]
    async fn typed_json_rejections_retain_axum_status_body_and_host_identity() {
        for (body, content_type) in [("{", true), ("\"authored value\"", true), ("1", false)] {
            let expected = axum::Json::<u64>::from_request(request(body, content_type), &())
                .await
                .err()
                .unwrap()
                .into_response();
            let actual = HostJson::<u64>::from_request(request(body, content_type), &())
                .await
                .err()
                .unwrap();
            assert_eq!(actual.status(), expected.status());
            assert!(matches!(
                actual.extensions().get::<ErrorLocalizationPolicy>(),
                Some(ErrorLocalizationPolicy::CoreText)
            ));
            if content_type {
                assert_eq!(
                    actual.extensions().get::<HostErrorCode>().unwrap().0,
                    "request.invalid_json"
                );
            }
            assert_eq!(
                to_bytes(actual.into_body(), 4096).await.unwrap(),
                to_bytes(expected.into_body(), 4096).await.unwrap()
            );
        }
        assert_eq!(
            HostJson::<u64>::from_request(request("42", true), &())
                .await
                .unwrap_or_else(|_| panic!("valid JSON rejected"))
                .0,
            42
        );
    }

    #[tokio::test]
    async fn typed_query_rejection_retains_axum_details_without_new_wire_fields() {
        #[derive(serde::Deserialize)]
        struct Input {
            count: u64,
        }
        let make_parts = || {
            Request::builder()
                .uri("/?count=authored-value")
                .body(Body::empty())
                .unwrap()
                .into_parts()
                .0
        };
        let expected = axum::extract::Query::<Input>::from_request_parts(&mut make_parts(), &())
            .await
            .err()
            .unwrap()
            .into_response();
        let actual = HostQuery::<Input>::from_request_parts(&mut make_parts(), &())
            .await
            .err()
            .unwrap();
        assert_eq!(actual.status(), expected.status());
        assert!(matches!(
            actual.extensions().get::<ErrorLocalizationPolicy>(),
            Some(ErrorLocalizationPolicy::CoreText)
        ));
        assert_eq!(
            to_bytes(actual.into_body(), 4096).await.unwrap(),
            to_bytes(expected.into_body(), 4096).await.unwrap()
        );
        let mut valid = Request::builder()
            .uri("/?count=42")
            .body(Body::empty())
            .unwrap()
            .into_parts()
            .0;
        assert_eq!(
            HostQuery::<Input>::from_request_parts(&mut valid, &())
                .await
                .unwrap_or_else(|_| panic!("valid query rejected"))
                .0
                .count,
            42
        );
    }
}

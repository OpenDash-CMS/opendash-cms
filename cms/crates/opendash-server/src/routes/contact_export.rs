//! HTTP adapter for the bounded storage-owned contact CSV producer.
use crate::l10n::host_extractors::HostQuery;
use crate::{auth::require_admin, error::ApiResult, routes::contact::SubmissionListQuery};
use axum::{
    body::{Body, Bytes, HttpBody},
    extract::{Query, State},
    http::HeaderMap,
    response::{IntoResponse, Response},
};
use sqlx::SqlitePool;
use std::{
    pin::Pin,
    task::{Context, Poll},
};
struct CsvBody {
    receive: tokio::sync::mpsc::Receiver<Result<String, std::io::Error>>,
}
impl HttpBody for CsvBody {
    type Data = Bytes;
    type Error = std::io::Error;
    fn poll_frame(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<http_body::Frame<Self::Data>, Self::Error>>> {
        self.get_mut().receive.poll_recv(cx).map(|item| {
            item.map(|chunk| chunk.map(|text| http_body::Frame::data(Bytes::from(text))))
        })
    }
}
pub async fn export(
    State(db): State<SqlitePool>,
    headers: HeaderMap,
    HostQuery(q): HostQuery<SubmissionListQuery>,
) -> ApiResult<Response> {
    require_admin(&headers, &db).await?;
    let receive = crate::storage::contact_export::export_csv(
        &db,
        q.form_id,
        q.q.as_deref(),
        q.triage_status.as_deref(),
    )
    .await?;
    Ok((
        [
            (axum::http::header::CONTENT_TYPE, "text/csv; charset=utf-8"),
            (
                axum::http::header::CONTENT_DISPOSITION,
                "attachment; filename=\"contact-submissions.csv\"",
            ),
            (axum::http::header::CACHE_CONTROL, "private, no-store"),
        ],
        Body::new(CsvBody { receive }),
    )
        .into_response())
}

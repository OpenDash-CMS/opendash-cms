use crate::error::ApiResult;
use opendash_core::seo::SeoAnalysisDocument;
use sqlx::SqliteConnection;
use std::collections::BTreeMap;
pub async fn hydrate_analysis_media(
    conn: &mut SqliteConnection,
    doc: &mut SeoAnalysisDocument,
) -> ApiResult<()> {
    let ids = doc
        .images
        .iter()
        .filter_map(|i| i.media_id.as_ref())
        .filter(|id| crate::storage::media::valid_media_id(id))
        .cloned()
        .collect::<Vec<_>>();
    let mut metadata = BTreeMap::new();
    for ids in ids.chunks(256) {
        let rows:Vec<(String,String,String,String)>=sqlx::query_as("SELECT id,kind,lifecycle_state,alt_text FROM media_assets WHERE id IN (SELECT value FROM json_each(?))").bind(serde_json::to_string(ids)?).fetch_all(&mut *conn).await?;
        for (id, kind, state, alt) in rows {
            metadata.insert(id, (kind, state, alt));
        }
    }
    doc.images.retain_mut(|image| {
        let Some(id) = image
            .media_id
            .as_ref()
            .filter(|id| crate::storage::media::valid_media_id(id))
        else {
            return true;
        };
        match metadata.get(id) {
            Some((kind, _, _)) if kind != "image" => false,
            Some((_, state, alt)) if state == "active" => {
                if image.alt.as_ref().is_none_or(|a| a.is_empty()) {
                    image.alt = Some(alt.clone());
                }
                true
            }
            _ => {
                doc.coverage.images = false;
                false
            }
        }
    });
    opendash_core::seo::bound_document(doc);
    Ok(())
}

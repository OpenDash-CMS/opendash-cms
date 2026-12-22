use super::*;
use crate::storage::{self, builder, media_inventory, permalinks, public_content};
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Batch {
    paths: Vec<String>,
}
pub async fn batch(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<Batch>,
) -> ApiResult<Response> {
    require_admin_with_csrf(&headers, &state.db).await?;
    Ok(Json(media_inventory::public_info(&state.db, input.paths).await?).into_response())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Resolve {
    path: String,
    occurrence: usize,
    role: String,
    media_path: String,
    revision: String,
}
pub async fn resolve(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<Resolve>,
) -> ApiResult<Response> {
    let actor = require_admin_with_csrf(&headers, &state.db).await?;
    let missing = || ApiError::not_found("No unique public block.");
    if !crate::routes::public_content::warm::valid_path(&input.path)
        || input.role != "image"
        || input.occurrence >= 100
    {
        return Err(missing());
    }
    let id = if input.path == "/" {
        match storage::seo::reading_page_state_for_locale(&state.db, None, true).await? {
            storage::seo::ReadingPageState::Published(id) => id,
            _ => return Err(missing()),
        }
    } else {
        let route = permalinks::resolve_public_path(&state.db, &input.path)
            .await?
            .filter(|r| !r.redirect && r.canonical_path == input.path)
            .ok_or_else(missing)?;
        match route.target {
            permalinks::PublicRouteTarget::Entry { id, .. } => id,
            _ => return Err(missing()),
        }
    };
    let record = public_content::get_published_by_id(&state.db, id)
        .await?
        .ok_or_else(missing)?;
    if record.version.to_string() != input.revision
        || !matches!(record.content_type_key.as_str(), "post" | "page")
    {
        return Err(missing());
    }
    let info = media_inventory::public_info(&state.db, vec![input.media_path.clone()]).await?;
    let file = info.get(&input.media_path).ok_or_else(missing)?;
    let opened =
        builder::read_entry_builder(&state.db, &actor, &record.content_type_key, id).await?;
    if opened.version != record.version
        || opened.publication_status != "published"
        || opened.locale != record.locale
    {
        return Err(missing());
    }
    let doc = opened.document.ok_or_else(missing)?;
    let mut stack: Vec<_> = doc.blocks.iter().rev().collect();
    let mut index = 0;
    let mut selected = None;
    while let Some(node) = stack.pop() {
        if node.block_id == "core/image" {
            if node.props.get("image").and_then(|v| v.as_str()) == Some(file.id.as_str())
                && index == input.occurrence
            {
                selected = Some(&node.id);
            }
            index += 1;
        }
        if !matches!(
            node.block_id.as_str(),
            "core/archive-loop" | "core/loop-item" | "core/pattern" | "core/template-part"
        ) {
            stack.extend(node.children.iter().rev());
        }
    }
    let block = selected.ok_or_else(missing)?;
    Ok(Json(json!({"target":format!("#/studio/entry/{}/{id}",record.content_type_key),"block_id":block,"revision":input.revision})).into_response())
}

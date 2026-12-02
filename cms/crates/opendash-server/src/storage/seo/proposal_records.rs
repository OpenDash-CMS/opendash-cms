use crate::{
    auth::SessionContext,
    error::{ApiError, ApiResult},
};
use opendash_core::{
    api_auth::{ApiScope, scopes_grant},
    seo::{SeoMetadataPatch, SeoProposalInput},
};
use serde::Serialize;
use serde_json::{Value, json};
use sqlx::{Row, SqliteConnection, SqlitePool};

#[derive(Debug, Clone, Serialize)]
pub struct SeoProposal {
    pub schema_version: u8,
    pub id: String,
    pub entry_id: i64,
    pub base_entry_version: i64,
    pub base_settings_version: i64,
    pub base_context_digest: String,
    pub before: Value,
    pub patch: SeoMetadataPatch,
    pub rationale: String,
    pub status: String,
    pub version: i64,
    pub expires_at: String,
    pub created_at: String,
    pub creator_available: bool,
}
pub async fn proposal_creator_available(
    conn: &mut SqliteConnection,
    token: &str,
    user: Option<i64>,
) -> ApiResult<bool> {
    let Some(user) = user else { return Ok(false) };
    let role: Option<String> =
        sqlx::query_scalar("SELECT role FROM users WHERE id=? AND role IN ('admin','editor')")
            .bind(user)
            .fetch_optional(&mut *conn)
            .await?;
    if role.is_none() {
        return Ok(false);
    }
    if token == format!("session:{user}") {
        return Ok(true);
    }
    let scopes:Option<String>=sqlx::query_scalar("SELECT scopes_json FROM admin_api_tokens WHERE id=? AND user_id=? AND revoked_at IS NULL AND (expires_at IS NULL OR julianday(expires_at)>julianday('now'))").bind(token).bind(user).fetch_optional(&mut *conn).await?;
    Ok(scopes
        .and_then(|s| serde_json::from_str::<Vec<ApiScope>>(&s).ok())
        .is_some_and(|scopes| {
            scopes_grant(&scopes, ApiScope::ContentRead)
                && scopes_grant(&scopes, ApiScope::ContentWrite)
        }))
}
pub async fn prune_proposals(conn: &mut SqliteConnection) -> ApiResult<()> {
    sqlx::query("DELETE FROM seo_proposals WHERE (status='pending' AND julianday(expires_at)<=julianday('now')) OR (status!='pending' AND julianday(resolved_at)<julianday('now','-30 days'))").execute(conn).await?;
    Ok(())
}
fn uuid_valid(id: &str) -> bool {
    id.len() == 36
        && id.bytes().enumerate().all(|(i, b)| {
            if [8, 13, 18, 23].contains(&i) {
                b == b'-'
            } else {
                b.is_ascii_hexdigit()
            }
        })
}
pub async fn create_seo_proposal(
    db: &SqlitePool,
    actor: &SessionContext,
    key: &str,
    id: i64,
    input: &SeoProposalInput,
) -> ApiResult<SeoProposal> {
    super::require_seo_editor(actor)?;
    if !uuid_valid(&input.client_request_id) || input.rationale.chars().count() > 1000 {
        return Err(ApiError::unprocessable(
            "Invalid proposal request id or rationale.",
        ));
    }
    let patch_json = serde_json::to_string(&input.patch)?;
    if patch_json.len() > 8192 || patch_json == "{}" {
        return Err(ApiError::unprocessable(
            "Proposal requires a nonempty SEO patch within 8 KiB.",
        ));
    }
    let context = super::saved_seo_context(db, actor, key, id).await?;
    let creator = actor
        .token_id
        .clone()
        .unwrap_or_else(|| format!("session:{}", actor.user.id));
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    // Idempotency precedes stale checks: retries of a committed request remain safe.
    let old:Option<(String,String,String,i64,String)>=sqlx::query_as("SELECT id,patch_json,rationale,base_entry_version,base_context_digest FROM seo_proposals WHERE creator_token_id=? AND client_request_id=?").bind(&creator).bind(&input.client_request_id).fetch_optional(&mut *tx).await?;
    if let Some((proposal, patch, rationale, version, digest)) = old {
        let target: i64 = sqlx::query_scalar("SELECT entry_id FROM seo_proposals WHERE id=?")
            .bind(&proposal)
            .fetch_one(&mut *tx)
            .await?;
        if target != id
            || patch != patch_json
            || rationale != input.rationale
            || version != input.base_entry_version
            || digest != input.base_context_digest
        {
            return Err(ApiError::conflict(
                "Idempotency key was already used for another proposal.",
            ));
        }
        return load_proposal_in_conn(&mut tx, &proposal).await;
    }
    if context.entry_version != input.base_entry_version {
        return Err(ApiError::precondition_failed("Entry changed."));
    }
    let digest = super::context_digest_in_conn(&mut tx, id, &context.schema_token).await?;
    if digest != input.base_context_digest || context.context_digest != digest {
        return Err(ApiError::conflict("SEO context changed."));
    }
    if !proposal_creator_available(&mut tx, &creator, Some(actor.user.id)).await? {
        return Err(ApiError::forbidden(
            "Proposal creator is no longer authorized.",
        ));
    }
    let metadata = super::metadata_in_conn(&mut tx, id).await?;
    let authoring = super::authoring_in_conn(&mut tx, id).await?;
    super::merge_metadata(metadata.clone(), authoring.clone(), &input.patch)?;
    let before = serde_json::to_string(&super::seo_state_json(&metadata, &authoring))?;
    if before.len() > 8192 {
        return Err(ApiError::unprocessable("Proposal baseline exceeds 8 KiB."));
    }
    prune_proposals(&mut tx).await?;
    let counts:(i64,i64)=sqlx::query_as("SELECT COALESCE(SUM(CASE WHEN entry_id=? THEN 1 ELSE 0 END),0),COUNT(*) FROM seo_proposals WHERE status='pending'").bind(id).fetch_one(&mut *tx).await?;
    if counts.0 >= 20 || counts.1 >= 2000 {
        return Err(ApiError::too_many_requests("SEO proposal quota exceeded."));
    }
    let proposal_id = crate::auth::generate_random_token();
    sqlx::query("INSERT INTO seo_proposals(id,entry_id,base_entry_version,base_settings_version,base_context_digest,before_json,patch_json,rationale,creator_user_id,creator_token_id,client_request_id,expires_at) VALUES(?,?,?,?,?,?,?,?,?,?,?,strftime('%Y-%m-%dT%H:%M:%fZ','now','+7 days'))")
        .bind(&proposal_id).bind(id).bind(input.base_entry_version).bind(context.settings_version).bind(&digest).bind(before).bind(patch_json).bind(&input.rationale).bind(actor.user.id).bind(creator).bind(&input.client_request_id).execute(&mut *tx).await?;
    let proposal = load_proposal_in_conn(&mut tx, &proposal_id).await?;
    tx.commit().await?;
    Ok(proposal)
}
pub async fn load_proposal_in_conn(
    conn: &mut SqliteConnection,
    id: &str,
) -> ApiResult<SeoProposal> {
    let row = sqlx::query(
        "SELECT *,julianday(expires_at)<=julianday('now') AS expired FROM seo_proposals WHERE id=?",
    )
    .bind(id)
    .fetch_optional(&mut *conn)
    .await?
    .ok_or_else(|| ApiError::not_found("Proposal not found."))?;
    let token: String = row.try_get("creator_token_id")?;
    let user: Option<i64> = row.try_get("creator_user_id")?;
    let available = proposal_creator_available(conn, &token, user).await?;
    let status: String = row.try_get("status")?;
    let expired: bool = row.try_get("expired")?;
    Ok(SeoProposal {
        schema_version: 1,
        id: row.try_get("id")?,
        entry_id: row.try_get("entry_id")?,
        base_entry_version: row.try_get("base_entry_version")?,
        base_settings_version: row.try_get("base_settings_version")?,
        base_context_digest: row.try_get("base_context_digest")?,
        before: serde_json::from_str(&row.try_get::<String, _>("before_json")?)?,
        patch: serde_json::from_str(&row.try_get::<String, _>("patch_json")?)?,
        rationale: row.try_get("rationale")?,
        status: if status == "pending" && expired {
            "expired".into()
        } else {
            status
        },
        version: row.try_get("version")?,
        expires_at: row.try_get("expires_at")?,
        created_at: row.try_get("created_at")?,
        creator_available: available,
    })
}
pub async fn list_seo_proposals(
    db: &SqlitePool,
    actor: &SessionContext,
    key: &str,
    id: i64,
    limit: i64,
    offset: i64,
) -> ApiResult<Value> {
    let context = super::saved_seo_context(db, actor, key, id).await?;
    let mut tx = db.begin().await?;
    let ids:Vec<String>=sqlx::query_scalar("SELECT id FROM seo_proposals WHERE entry_id=? ORDER BY created_at DESC,id DESC LIMIT ? OFFSET ?").bind(id).bind(limit.clamp(1,50)+1).bind(offset.max(0)).fetch_all(&mut *tx).await?;
    let has_more = ids.len() as i64 > limit.clamp(1, 50);
    let mut proposals = Vec::new();
    for id in ids.into_iter().take(limit.clamp(1, 50) as usize) {
        let mut p = load_proposal_in_conn(&mut tx, &id).await?;
        if p.status == "pending"
            && (p.base_entry_version != context.entry_version
                || p.base_context_digest != context.context_digest)
        {
            p.status = "stale".into();
        }
        proposals.push(p);
    }
    Ok(
        json!({"schema_version":1,"items":proposals,"has_more":has_more,"context_digest":context.context_digest}),
    )
}
pub async fn dismiss_seo_proposal(
    db: &SqlitePool,
    actor: &SessionContext,
    id: &str,
    expected: i64,
) -> ApiResult<Value> {
    super::require_seo_editor(actor)?;
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    let proposal = load_proposal_in_conn(&mut tx, id).await?;
    let exists: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM content_entries WHERE id=? AND trashed_at IS NULL)",
    )
    .bind(proposal.entry_id)
    .fetch_one(&mut *tx)
    .await?;
    if !exists {
        return Err(ApiError::not_found("Entry not found."));
    }
    if proposal.version != expected {
        return Err(ApiError::precondition_failed("Proposal changed."));
    }
    if proposal.status != "pending" {
        return Err(ApiError::conflict("Proposal is no longer pending."));
    }
    sqlx::query("UPDATE seo_proposals SET status='dismissed',version=version+1,resolved_at=strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE id=? AND version=?").bind(id).bind(expected).execute(&mut *tx).await?;
    prune_proposals(&mut tx).await?;
    tx.commit().await?;
    Ok(json!({"schema_version":1,"id":id,"status":"dismissed","version":expected+1}))
}

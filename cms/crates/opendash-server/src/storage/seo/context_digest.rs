use crate::error::ApiResult;
use sha2::{Digest, Sha256};
use sqlx::SqliteConnection;
/// Dependency fingerprint is recomputed under the writer for proposal mutations.
/// No field/body snapshot is persisted in proposals.
pub async fn context_digest_in_conn(
    conn: &mut SqliteConnection,
    id: i64,
    schema_token: &str,
) -> ApiResult<String> {
    let raw:String=sqlx::query_scalar("SELECT json_object('entry',(SELECT json_object('version',version,'locale',locale,'status',publication_status,'trash',trashed_at,'type',content_type_key) FROM content_entries WHERE id=?1),'general',(SELECT json_object('title',site_title,'tagline',tagline,'version',version) FROM site_general_settings WHERE id=1),'localized_general',(SELECT json_group_array(json_object('locale',locale,'title',site_title,'tagline',tagline,'version',version)) FROM (SELECT * FROM site_general_settings_locales ORDER BY locale)),'settings',(SELECT version FROM seo_site_state WHERE id=1),'public',(SELECT json_object('version',version,'origin',public_origin,'indexing',indexing_enabled) FROM site_public_settings WHERE id=1),'locales',(SELECT json_group_array(json_object('code',code,'enabled',enabled,'deleted',deleted_at,'default',is_default,'tag',bcp47_tag)) FROM (SELECT * FROM site_locales ORDER BY code)),'locale_state',(SELECT multilingual_enabled FROM site_locales_state WHERE id=1),'home_seo',(SELECT json_group_array(json_object('locale',locale,'version',version,'title',title,'description',description,'canonical',canonical_url,'noindex',noindex,'robots',robots_json)) FROM (SELECT * FROM site_home_seo ORDER BY locale)),'reading',(SELECT json_group_array(json_object('locale',locale,'home',homepage_page_id,'posts',posts_page_id,'version',version)) FROM (SELECT * FROM site_reading_settings ORDER BY locale)),'route',(SELECT json_group_array(json_object('path',path,'locale',locale)) FROM (SELECT * FROM permalink_route_claims WHERE target_kind='entry' AND target_id=CAST(?1 AS TEXT) ORDER BY locale,path)),'theme',(SELECT revision_id FROM runtime_theme_selection WHERE id=1),'plugins',(SELECT json_group_array(json_object('id',id,'version',version,'enabled',enabled,'updated',updated_at)) FROM (SELECT * FROM plugins ORDER BY id)),'projections',(SELECT json_group_array(json_object('owner',owner_kind,'id',plugin_id,'seo',seo_json,'updated',updated_at)) FROM (SELECT * FROM plugin_entry_projections WHERE entry_id=?1 ORDER BY owner_kind,plugin_id)))")
        .bind(id).fetch_one(conn).await?;
    let mut hash = Sha256::new();
    hash.update(b"opendash-seo-context-v1\0");
    hash.update(schema_token.as_bytes());
    hash.update(b"\0");
    hash.update(raw.as_bytes());
    Ok(format!("{:x}", hash.finalize()))
}

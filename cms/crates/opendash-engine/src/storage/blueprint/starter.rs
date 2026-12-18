//! A separate, preview-bound operation. Never forward a starter request to upsert.
use super::references::invalid;
use super::starter_tokens as tokens;
use super::*;
use crate::auth::SessionContext;
use crate::storage::{settings, theme};
use opendash_core::api_auth::ApiScope;
use sqlx::SqliteConnection;
use std::collections::BTreeSet;

type Result<T> = std::result::Result<T, BlueprintApplyError>;
fn conflict() -> BlueprintApplyError {
    BlueprintApplyError::Conflict("starter_conflict".into())
}
fn stale() -> BlueprintApplyError {
    BlueprintApplyError::Conflict("starter_preview_stale".into())
}

fn only(v: &Value, keys: &str, path: &str) -> Result<()> {
    if !v.as_object().is_some_and(|m| {
        m.keys()
            .all(|k| keys.split_ascii_whitespace().any(|key| key == k))
    }) {
        return Err(invalid(path, "Unsupported starter property"));
    }
    Ok(())
}
fn menu_items(items: &Value, depth: usize) -> Result<()> {
    if depth > 8 {
        return Err(invalid("menus", "Menu too deep"));
    }
    for i in items.as_array().into_iter().flatten() {
        only(
            i,
            "label url entry_slug content_type taxonomy term_slug locale children",
            "menus.items",
        )?;
        if i.get("children").is_some() {
            menu_items(&i["children"], depth + 1)?;
        }
    }
    Ok(())
}
fn strict(bp: &Value) -> Result<SiteBlueprintV1> {
    only(
        bp,
        "blueprint_version entries terms contact_forms menus media reading commerce",
        "blueprint",
    )?;
    for (name, allowed) in [
        (
            "entries",
            "content_type slug title status locale fields builder_blocks excerpt page_layout_key terms",
        ),
        ("terms", "taxonomy slug name locale"),
        ("menus", "key title slot items"),
        ("contact_forms", "slug title status schema"),
        ("media", "key media_id data_base64 content_type alt title"),
    ] {
        for v in bp[name].as_array().into_iter().flatten() {
            only(v, allowed, name)?;
            if name == "entries" {
                for t in v["terms"].as_array().into_iter().flatten() {
                    only(t, "taxonomy slug", "entries.terms")?;
                }
            }
            if name == "menus" {
                menu_items(&v["items"], 1)?;
            }
            if name == "media"
                && v["media_id"].is_string()
                && v.as_object()
                    .unwrap()
                    .keys()
                    .any(|k| !matches!(k.as_str(), "key" | "media_id"))
            {
                return Err(invalid(
                    "media",
                    "Existing media must be referenced without changes",
                ));
            }
        }
    }
    if let Some(v) = bp.get("reading") {
        only(
            v,
            "home_page_slug posts_page_slug posts_per_page archive_per_page",
            "reading",
        )?;
    }
    if let Some(c) = bp.get("commerce") {
        only(c, "products", "commerce")?;
        for p in c["products"].as_array().into_iter().flatten() {
            only(
                p,
                "slug title status locale excerpt fields builder_blocks categories tags commerce",
                "commerce.products",
            )?;
            if p["commerce"]["expected_commerce_version"].is_number()
                || p["commerce"]["variants"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .any(|v| !v["id"].is_null())
            {
                return Err(invalid(
                    "commerce.products",
                    "Existing Commerce records cannot be replaced",
                ));
            }
        }
    }
    let input: SiteBlueprintV1 = serde_json::from_value(bp.clone())
        .map_err(|_| invalid("blueprint", "Invalid starter input"))?;
    input.validate().map_err(BlueprintApplyError::Validation)?;
    if input
        .entries
        .iter()
        .any(|e| matches!(e.content_type.as_str(), "product" | "pattern" | "section"))
    {
        return Err(invalid(
            "entries",
            "Use commerce.products for products and ordinary types for entries",
        ));
    }
    Ok(input)
}
fn creations(bp: &SiteBlueprintV1) -> Vec<String> {
    let mut out = vec![];
    for (name, n) in [
        ("entries", bp.entries.len()),
        ("terms", bp.terms.len()),
        ("menus", bp.menus.len()),
        ("contact_forms", bp.contact_forms.len()),
        (
            "commerce.products",
            bp.commerce.as_ref().map_or(0, |c| c.products.len()),
        ),
    ] {
        out.extend((0..n).map(|i| format!("{name}[{i}]")));
    }
    for (i, m) in bp.media.iter().enumerate() {
        if m.data_base64.is_some() {
            out.push(format!("media[{i}]"));
        }
    }
    if let Some(r) = &bp.reading {
        if r.home_page_slug.is_some() {
            out.push("reading.home_page_slug".into());
        }
        if r.posts_page_slug.is_some() {
            out.push("reading.posts_page_slug".into());
        }
        if r.posts_per_page.is_some() {
            out.push("reading.posts_per_page".into());
        }
    }
    out
}

// Media ingestion can outlive the credential used at admission. Check the current
// grant on the write connection so a concurrent revocation cannot slip through.
async fn reauthorize(conn: &mut SqliteConnection, actor: &SessionContext) -> Result<()> {
    use crate::storage::{api_tokens, auth_security, oauth};
    let denied = || BlueprintApplyError::Forbidden("Starter authorization changed".into());
    let enabled = if actor.auth_method == crate::auth::AuthMethod::BearerToken {
        let loaded = if actor
            .token_prefix
            .as_deref()
            .is_some_and(|p| p.starts_with("od_oat_"))
        {
            oauth::load_active_oauth_access_token(&mut *conn, &actor.token_hash).await?
        } else {
            api_tokens::load_active_bearer_token(&mut *conn, &actor.token_hash).await?
        }
        .ok_or_else(denied)?;
        if loaded.user.id != actor.user.id
            || Some(&loaded.token_id) != actor.token_id.as_ref()
            || Some(&loaded.scopes) != actor.bearer_scopes.as_ref()
        {
            return Err(denied());
        }
        loaded.user.totp_enabled
    } else {
        sqlx::query_scalar::<_, bool>(
            "SELECT u.totp_enabled FROM sessions s JOIN users u ON u.id=s.user_id
             WHERE s.token_hash=? AND s.user_id=? AND s.session_id=? AND s.csrf_token=?
             AND s.expires_at>? AND s.mfa_setup_only=0 AND u.role='admin'",
        )
        .bind(&actor.token_hash)
        .bind(actor.user.id)
        .bind(&actor.session_id)
        .bind(&actor.csrf_token)
        .bind(crate::auth::current_time_secs())
        .fetch_optional(&mut *conn)
        .await?
        .ok_or_else(denied)?
    };
    let policy = auth_security::load_two_factor_policy_in_conn(conn).await?;
    if !enabled && auth_security::policy_requires_2fa(actor.user.role, policy.policy) {
        return Err(denied());
    }
    Ok(())
}

pub(super) struct Guard<'a> {
    actor: &'a SessionContext,
    root: &'a Path,
    slug: &'a str,
    selection: Option<&'a Value>,
    inline: BTreeSet<String>,
    fingerprint: [u8; 32],
    request: [u8; 32],
}
impl Guard<'_> {
    async fn check(
        &self,
        conn: &mut SqliteConnection,
        bp: &SiteBlueprintV1,
        locale: &str,
        owned: &[String],
    ) -> Result<[u8; 32]> {
        let Some((rid,digest,version))=sqlx::query_as::<_,(String,String,i64)>("SELECT r.revision_id,r.revision_digest,a.version FROM runtime_theme_selection a JOIN runtime_theme_revisions r ON r.revision_id=a.revision_id WHERE r.theme_id=? AND a.id=1").bind(self.slug).fetch_optional(&mut *conn).await? else{return Err(if self.selection.is_some(){stale()}else{conflict()})};
        if let Some(expected) = self.selection
            && (expected["revision_id"] != rid
                || expected["digest"] != digest
                || expected["version"] != version)
        {
            return Err(stale());
        }
        if theme::source_media::verified_source(conn, self.root, self.slug, &rid, &digest)
            .await
            .map_err(|_| stale())?
            .is_none()
        {
            return Err(stale());
        }
        let commerce = settings::is_commerce_enabled_in_conn(conn)
            .await
            .map_err(|_| stale())?;
        if !commerce && bp.commerce.is_some() {
            return Err(conflict());
        }
        let mut skus = BTreeSet::new();
        for p in bp.commerce.iter().flat_map(|c| &c.products) {
            let normalized =
                opendash_core::commerce::normalize_product_commerce_input(p.commerce.clone())
                    .map_err(|_| invalid("commerce.products", "Invalid product"))?;
            for sku in normalized.variants.iter().filter_map(|v| v.sku.as_ref()) {
                if !skus.insert(sku.clone())
                    || sqlx::query_scalar::<_, bool>(
                        "SELECT EXISTS(SELECT 1 FROM commerce_variants WHERE sku=?)",
                    )
                    .bind(sku)
                    .fetch_one(&mut *conn)
                    .await?
                {
                    return Err(conflict());
                }
            }
        }
        for t in &bp.terms {
            if sqlx::query_scalar::<_, bool>(
                "SELECT EXISTS(SELECT 1 FROM taxonomy_terms WHERE kind=? AND locale=? AND slug=?)",
            )
            .bind(&t.taxonomy)
            .bind(t.locale.as_deref().unwrap_or(locale))
            .bind(&t.slug)
            .fetch_one(&mut *conn)
            .await?
            {
                return Err(conflict());
            }
        }
        let mut slots = BTreeSet::new();
        for slot in bp.menus.iter().filter_map(|m| m.slot.as_ref()) {
            if !slots.insert(slot) || sqlx::query_scalar::<_,bool>("SELECT EXISTS(SELECT 1 FROM site_menu_slot_assignments WHERE theme_id=? AND locale=? AND slot_key=?)").bind(self.slug).bind(locale).bind(slot).fetch_one(&mut *conn).await?{return Err(conflict())}
        }
        reading::check_starter(conn, bp.reading.as_ref(), locale).await?;
        for hash in &self.inline {
            let matches=sqlx::query_as::<_,(String,String,i64,i64)>("SELECT id,coalesce(content_sha256,id),metadata_version,version FROM media_assets WHERE id=? OR content_sha256=?").bind(hash).bind(hash).fetch_all(&mut *conn).await?;
            if !matches.is_empty()
                && (matches.len() != 1
                    || !owned.contains(&matches[0].0)
                    || &matches[0].1 != hash
                    || matches[0].2 != 1
                    || matches[0].3 != 1)
            {
                return Err(conflict());
            }
        }
        let mut stamp = json!([
            self.request,
            self.slug,
            rid,
            digest,
            version,
            locale,
            commerce
        ]);
        // Conservative version sets also cover numeric references and inactive providers.
        for q in [
            "SELECT json_group_array(json_array(id,version,slug,content_type_key,locale,publication_status,trashed_at) ORDER BY id) FROM content_entries",
            "SELECT json_group_array(json_array(id,kind,locale,slug,version) ORDER BY id) FROM taxonomy_terms",
            "SELECT json_group_array(json_array(id,menu_key,version) ORDER BY id) FROM site_menus",
            "SELECT json_group_array(json_array(id,slug,status,version) ORDER BY id) FROM contact_forms",
            "SELECT json_group_array(json_array(key,provider_status,declaration_state,version) ORDER BY key) FROM content_types",
            "SELECT json_group_array(json_array(key,provider_status,declaration_state) ORDER BY key) FROM taxonomy_definitions",
            "SELECT json_group_array(json_array(group_id,version,status) ORDER BY group_id) FROM content_field_groups",
            "SELECT json_group_array(json_array(block_id,provider_status,declaration_state,revision_digest) ORDER BY block_id) FROM builder_block_definitions",
            "SELECT json_group_array(json_array(code,enabled,is_default,deleted_at) ORDER BY code) FROM site_locales",
            "SELECT json_group_array(json_array(entry_id,version) ORDER BY entry_id) FROM commerce_product_meta",
        ] {
            let rows = sqlx::query_scalar::<_, String>(q)
                .fetch_one(&mut *conn)
                .await?;
            stamp
                .as_array_mut()
                .unwrap()
                .push(json!(tokens::digest(&Value::String(rows))));
        }
        let assets=sqlx::query_scalar::<_,String>("SELECT json_group_array(json_array(id,content_sha256,lifecycle_state,metadata_version,version) ORDER BY id) FROM media_assets WHERE id NOT IN (SELECT value FROM json_each(?))").bind(json!(owned).to_string()).fetch_one(&mut *conn).await?;
        stamp.as_array_mut().unwrap().push(Value::String(assets));
        Ok(tokens::digest(&stamp))
    }
    pub async fn recheck(
        &self,
        conn: &mut SqliteConnection,
        bp: &SiteBlueprintV1,
        media: &media::IngestedBlueprintMedia,
    ) -> Result<()> {
        reauthorize(conn, self.actor).await?;
        let plan = preflight::prepare_blueprint_preflight_in_conn(
            conn,
            bp,
            BlueprintApplyMode::CreateOnly,
            None,
        )
        .await?;
        if media.created_ids.len() != self.inline.len()
            || self
                .inline
                .iter()
                .any(|hash| !media.created_ids.contains(hash))
        {
            return Err(conflict());
        }
        if self
            .check(conn, bp, &plan.effective_default_locale, &media.created_ids)
            .await?
            != self.fingerprint
        {
            return Err(stale());
        }
        Ok(())
    }
}

pub async fn run_starter(
    db: &SqlitePool,
    root: &Path,
    uploads: PathBuf,
    slug: &str,
    actor: &SessionContext,
    input: &Value,
) -> Result<Value> {
    only(
        input,
        "blueprint apply preview_token expected_selection",
        "request",
    )?;
    let selection = input.get("expected_selection");
    if let Some(s) = selection {
        only(s, "revision_id digest version", "expected_selection")?;
        if !s["revision_id"].is_string() || !s["digest"].is_string() || !s["version"].is_i64() {
            return Err(invalid("expected_selection", "Invalid theme selection"));
        }
    }
    let apply = match input.get("apply") {
        None => false,
        Some(Value::Bool(v)) => *v,
        _ => return Err(invalid("apply", "Expected boolean")),
    };
    if apply != input.get("preview_token").is_some() {
        return Err(invalid("preview_token", "Token required only for apply"));
    }
    let bp = &strict(&input["blueprint"])?;
    let creates = creations(bp);
    if creates.is_empty() {
        return Err(invalid("blueprint", "Empty starter plan"));
    }
    if actor.auth_method == crate::auth::AuthMethod::BearerToken {
        let scopes = actor.bearer_scopes.as_deref().unwrap_or_default();
        for scope in required_blueprint_scopes(bp)
            .into_iter()
            .chain([ApiScope::ContentRead])
        {
            if !opendash_core::api_auth::scopes_grant(scopes, scope) {
                return Err(BlueprintApplyError::Forbidden(
                    "Missing starter permission".into(),
                ));
            }
        }
    }
    let identity = tokens::actor(actor);
    let expected = if apply {
        Some(
            tokens::consume(
                root,
                identity,
                input["preview_token"].as_str().ok_or_else(stale)?,
            )
            .ok_or_else(stale)?,
        )
    } else {
        None
    };
    let opts = BlueprintApplyOptions {
        uploads_root: Some(uploads.clone()),
        forbid_commerce_admin: true,
        ..Default::default()
    };
    let planned = media::preflight_and_ingest_media(db, root, bp, &opts, true).await?;
    let mut guard = Guard {
        actor,
        slug,
        root,
        inline: planned.planned_images.iter().cloned().collect(),
        selection,
        request: if let Some(s) = selection {
            tokens::digest(&json!([s, input["blueprint"]]))
        } else {
            tokens::digest(&input["blueprint"])
        },
        fingerprint: [0; 32],
    };
    if guard.inline.len() != planned.planned_images.len() {
        return Err(conflict());
    }
    let _gate = crate::package_fs::gate().read().await;
    let mut tx = db.begin().await?;
    let mode = BlueprintApplyMode::CreateOnly;
    let locale = preflight::prepare_blueprint_preflight_in_conn(&mut tx, bp, mode, None).await?;
    let mut forms = forms::load_existing_form_ids_in_conn(&mut tx).await?;
    for (i, f) in bp.contact_forms.iter().enumerate() {
        forms.insert(f.slug.clone(), i as i64 + 1);
    }
    let snapshot = activation_guard::Snapshot::read(&mut tx).await?;
    let default = &locale.effective_default_locale;
    let fingerprint = guard.check(&mut tx, bp, default, &[]).await?;
    if expected.is_some_and(|p| p != fingerprint) {
        return Err(stale());
    }
    let bindings =
        ordered_writes::preview(&mut tx, bp, &locale, &planned, &forms, None, false).await?;
    tx.rollback().await?;
    if !apply {
        return Ok(
            json!({"creates":creates,"conflicts":[],"preview_token":tokens::issue(root,identity,fingerprint),"expires_in_seconds":600,"applied":false}),
        );
    }
    guard.fingerprint = fingerprint;
    let ingested = media::preflight_and_ingest_media(db, root, bp, &opts, false).await?;
    let result = apply_blueprint_tx(
        db,
        bp,
        mode,
        &ingested,
        default,
        &snapshot,
        &bindings,
        false,
        Some(&guard),
    )
    .await;
    if let Err(e) = result {
        if !ingested.created_ids.is_empty() {
            media::cleanup_unreferenced_media(db, uploads, &ingested.created_ids).await
        }
        return Err(e);
    }
    crate::cache::SiteCacheEpoch::global().bump();
    Ok(json!({"creates":creates,"conflicts":[],"applied":true}))
}

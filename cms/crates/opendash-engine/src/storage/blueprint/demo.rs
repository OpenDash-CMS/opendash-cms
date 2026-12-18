//! Explicit offline CLI only. The caller owns the site coordinator for this entire operation.
use super::demo_media::Images;
use super::*;
use crate::{
    paths::SitePaths,
    storage::{settings, theme},
};
use opendash_core::blueprint::demo::{
    Manifest, parse_blueprint, parse_blueprint_bytes,
    terms::{MAX_TERM_SIDECAR_BYTES, TermSelection, parse_json_no_duplicate_keys},
};
use sha2::{Digest, Sha256};
use sqlx::Acquire;
use std::io::{Read, Write};

pub(super) type Tx<'a> = sqlx::Transaction<'a, sqlx::Sqlite>;
pub(super) type Result<T> = std::result::Result<T, BlueprintApplyError>;
pub struct ExportRequest {
    pub targets: Vec<String>,
    pub term_descriptions: Vec<String>,
    pub term_groups: Vec<String>,
}
pub enum Action {
    Export(ExportRequest),
    Preview,
    Apply(String),
}
pub(super) fn bad(path: &str) -> BlueprintApplyError {
    references::invalid(path, "Invalid demo input")
}
pub(super) fn hash(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn stale() -> BlueprintApplyError {
    BlueprintApplyError::Conflict("demo_preview_stale".into())
}
pub(super) fn read_file(file: &Path, limit: usize, path: &str) -> Result<Vec<u8>> {
    crate::secrets::ensure_no_reparse_or_symlink(file).map_err(|_| bad(path))?;
    if !file.is_file() {
        return Err(bad(path));
    }
    let mut bytes = Vec::new();
    std::fs::File::open(file)
        .and_then(|f| f.take(limit as u64 + 1).read_to_end(&mut bytes))
        .map_err(|_| bad(path))?;
    if bytes.len() > limit {
        return Err(bad(path));
    }
    Ok(bytes)
}
struct Input {
    root: PathBuf,
    remaining: usize,
    inventory: BTreeMap<String, String>,
}
impl Input {
    fn read_raw(&mut self, name: &str, cap: usize) -> Result<Vec<u8>> {
        let bytes = read_file(&self.root.join(name), self.remaining.min(cap), name)?;
        self.remaining -= bytes.len();
        self.inventory.insert(name.into(), hash(&bytes));
        Ok(bytes)
    }
    fn read(&mut self, name: &str) -> Result<Value> {
        let bytes = self.read_raw(name, self.remaining)?;
        serde_json::from_slice(&bytes).map_err(|_| bad(name))
    }
    fn read_strict(&mut self, name: &str, cap: usize) -> Result<(Vec<u8>, Value)> {
        let bytes = self.read_raw(name, cap)?;
        let value =
            parse_json_no_duplicate_keys(&bytes, name).map_err(BlueprintApplyError::Validation)?;
        Ok((bytes, value))
    }
    fn create(&mut self, name: &str, value: &Value) -> Result<()> {
        let bytes = serde_json::to_vec_pretty(value).map_err(|_| bad(name))?;
        if bytes.len() > self.remaining {
            return Err(bad(name));
        }
        self.remaining -= bytes.len();
        let path = self.root.join(name);
        let mut file = std::fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&path)
            .map_err(|_| bad(name))?;
        if file
            .write_all(&bytes)
            .and_then(|_| file.sync_all())
            .is_err()
        {
            let _ = std::fs::remove_file(path);
            return Err(bad(name));
        }
        Ok(())
    }
}
fn digest(plan: &Value, inventory: &BTreeMap<String, String>, state: &Value) -> String {
    let mut sha = Sha256::new();
    for bytes in [
        b"opendash-theme-demo-v1".to_vec(),
        plan.to_string().into_bytes(),
        json!(inventory).to_string().into_bytes(),
        state.to_string().into_bytes(),
    ] {
        sha.update((bytes.len() as u64).to_be_bytes());
        sha.update(bytes);
    }
    format!("{:x}", sha.finalize())
}
async fn run(
    db: &SqlitePool,
    paths: &SitePaths,
    dir: &Path,
    action: &Action,
    images: &mut Images,
) -> Result<Value> {
    crate::paths::reject_reparse_or_symlink_ancestors(dir).map_err(|_| bad("directory"))?;
    let root = dir.canonicalize().map_err(|_| bad("directory"))?;
    let mut input = Input {
        root,
        remaining: 8 * 1024 * 1024,
        inventory: BTreeMap::new(),
    };
    let export_req = match action {
        Action::Export(req) => Some(req),
        _ => None,
    };
    let export = export_req.is_some();
    let has_layouts = input.root.join("layouts.json").symlink_metadata().is_ok();
    let has_terms = input.root.join("terms.json").symlink_metadata().is_ok();
    if export
        && (has_layouts || has_terms || input.root.join("demo.json").symlink_metadata().is_ok())
    {
        return Err(bad("directory"));
    }
    let export_selection = if let Some(req) = export_req {
        Some(
            TermSelection::parse(&req.term_descriptions, &req.term_groups)
                .map_err(BlueprintApplyError::Validation)?,
        )
    } else {
        None
    };
    let actual_manifest = if !export {
        let (_, val) = input.read_strict("demo.json", input.remaining)?;
        let m: Manifest = serde_json::from_value(val).map_err(|_| bad("demo.json"))?;
        if !matches!(m.demo_version, 1 | 2) {
            return Err(bad("demo.json"));
        }
        if m.demo_version == 1 && has_terms {
            return Err(bad("terms.json"));
        }
        if m.demo_version == 2 && !has_terms {
            return Err(bad("terms.json"));
        }
        Some(m)
    } else {
        None
    };
    let is_v2 = export_selection.as_ref().is_some_and(|s| !s.is_empty())
        || actual_manifest
            .as_ref()
            .is_some_and(|m| m.demo_version == 2);
    let raw_terms = if !export && is_v2 {
        Some(input.read_raw("terms.json", MAX_TERM_SIDECAR_BYTES)?)
    } else {
        None
    };
    let layouts = if has_layouts {
        Some(input.read("layouts.json")?)
    } else {
        None
    };
    let bp_bytes = input.read_raw("blueprint.json", input.remaining)?;
    let bp = if is_v2 {
        parse_blueprint_bytes(&bp_bytes).map_err(BlueprintApplyError::Validation)?
    } else {
        let val: Value = serde_json::from_slice(&bp_bytes).map_err(|_| bad("blueprint.json"))?;
        parse_blueprint(val).map_err(BlueprintApplyError::Validation)?
    };
    let site = crate::storage::auth::compute_site_instance_id(db)
        .await
        .ok_or_else(|| bad("site"))?;
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    let guard = activation_guard::Snapshot::read(&mut tx).await?;
    let mode = if export {
        BlueprintApplyMode::Upsert
    } else {
        BlueprintApplyMode::CreateOnly
    };
    let locale = preflight::prepare_blueprint_preflight_in_conn(&mut tx, &bp, mode, None).await?;
    let default = &locale.effective_default_locale;
    let (tid,rid,rev)=sqlx::query_as::<_,(String,String,String)>("SELECT r.theme_id,r.revision_id,r.revision_digest FROM runtime_theme_selection a JOIN runtime_theme_revisions r ON a.revision_id=r.revision_id WHERE a.id=1").fetch_optional(&mut *tx).await?.ok_or_else(||bad("theme_id"))?;
    let themes = paths.themes_dir();
    let verified = theme::source_media::verified_source(&mut tx, &themes, &tid, &rid, &rev)
        .await
        .map_err(|_| bad("theme_digest"))?
        .ok_or_else(|| bad("theme_digest"))?;
    // The installed content digest and Studio's live folder fingerprint serve
    // different purposes. Fence Studio with its own runtime snapshot.
    let active = theme::load_active_theme_in_conn(&mut tx, &themes)
        .await
        .map_err(|_| bad("theme_id"))?
        .filter(|a| {
            a.is_render_source()
                && a.revision_id == verified.revision_id
                && a.manifest.theme_id == tid
                && a.templates == verified.templates
                && a.parts == verified.parts
                && a.page_layouts == verified.page_layouts
        })
        .ok_or_else(|| bad("theme_id"))?;
    let commerce = settings::is_commerce_enabled_in_conn(&mut tx)
        .await
        .map_err(|_| bad("commerce"))?;
    let manifest = Manifest {
        demo_version: if is_v2 { 2 } else { 1 },
        theme_id: tid.clone(),
        theme_version: active.manifest.version.clone(),
        theme_digest: rev.clone(),
        default_locale: default.clone(),
        requires_commerce: bp.commerce.is_some(),
    };
    if manifest.requires_commerce && !commerce {
        return Err(bad("requires_commerce"));
    }
    if let Some(actual) = &actual_manifest
        && actual != &manifest
    {
        return Err(bad("demo.json"));
    }
    entry_terms::check(&mut tx, &bp, &locale, true).await?;
    let keys = demo_fields::Keys::new(&bp, default)?;
    keys.check(&mut tx, &bp).await?;
    demo_content::check(&mut tx, &bp, &tid, default, export).await?;
    images
        .load(&mut tx, &bp, &input.root, &mut input.inventory)
        .await?;
    images.check_gallery(&bp)?;
    let terms_plan = match (export_selection.as_ref(), raw_terms.as_deref()) {
        (Some(sel), _) if !sel.is_empty() => Some(
            demo_terms::Plan::prepare_export(&mut tx, &bp, default, images, sel.clone()).await?,
        ),
        (None, Some(bytes)) => {
            let plan =
                demo_terms::Plan::prepare_import(&mut tx, &bp, default, images, bytes).await?;
            demo_term_write::check_destination(&mut tx, &plan).await?;
            Some(plan)
        }
        _ => None,
    };
    let mut forms = forms::load_existing_form_ids_in_conn(&mut tx).await?;
    for (i, f) in bp.contact_forms.iter().enumerate() {
        forms.entry(f.slug.clone()).or_insert(i as i64 + 1);
    }
    let bindings =
        ordered_writes::preview(&mut tx, &bp, &locale, &images.mapped, &forms, None, false).await?;
    let counts = json!({"media_inputs":bp.media.len(),"distinct_assets":images.identity.len(),"entries":bp.entries.len(),"terms":bp.terms.len(),"menus":bp.menus.len(),"forms":bp.contact_forms.len(),"products":bp.commerce.as_ref().map_or(0,|c|c.products.len()),"options":bp.theme.as_ref().and_then(|t|t.options.as_ref()).map_or(0,|m|m.len())});
    let mut report = json!({"ok":true,"counts":counts,"keys":keys.media,"batch_count":images.counts.len(),"warnings":[],"targets":[]});
    let selected = export_req.map(|req| req.targets.as_slice());
    let layouts = demo_layouts::Plan::prepare(
        &mut tx,
        &themes,
        &active,
        &keys,
        &images.mapped,
        selected,
        layouts,
    )
    .await?;
    report["targets"] = layouts.summary();
    report["counts"]["layouts"] = json!(layouts.len());
    if let Some(tp) = &terms_plan {
        tp.apply_report(&mut report);
    }
    if export {
        tx.rollback().await?;
        let mut created_files: Vec<&str> = Vec::new();
        if !layouts.empty() {
            input.create("layouts.json", &json!(layouts.data))?;
            created_files.push("layouts.json");
        }
        if let Some(tp) = &terms_plan
            && let Err(e) = input.create("terms.json", &json!(tp.sidecar))
        {
            for name in created_files {
                let _ = std::fs::remove_file(input.root.join(name));
            }
            return Err(e);
        }
        if terms_plan.is_some() {
            created_files.push("terms.json");
        }
        if let Err(e) = input.create("demo.json", &json!(manifest)) {
            for name in created_files {
                let _ = std::fs::remove_file(input.root.join(name));
            }
            return Err(e);
        }
        return Ok(report);
    }
    let registry = sqlx::query_as::<_, (String, i64, String, String)>(
        "SELECT key,version,provider_status,declaration_state FROM content_types ORDER BY key",
    )
    .fetch_all(&mut *tx)
    .await?;
    let blocks=sqlx::query_as::<_,(String,String,String,String)>("SELECT block_id,provider_status,declaration_state,coalesce(revision_digest,'') FROM builder_block_definitions ORDER BY block_id").fetch_all(&mut *tx).await?;
    let fields = sqlx::query_as::<_, (String, i64, String)>(
        "SELECT group_id,version,status FROM content_field_groups ORDER BY group_id",
    )
    .fetch_all(&mut *tx)
    .await?;
    let mut state_items = vec![
        json!(layouts.fences),
        json!(fields),
        json!(site),
        json!(guard),
        json!(commerce),
        json!(registry),
        json!(blocks),
        json!(images.identity),
        json!(default),
    ];
    if let Some(tp) = &terms_plan {
        state_items.push(demo_term_write::destination_state_snapshot(&mut tx, tp).await?);
    }
    let state = Value::Array(state_items);
    let receipt = digest(
        &json!([manifest, bp, layouts.data]),
        &input.inventory,
        &state,
    );
    if let Action::Apply(expected) = action
        && *expected != receipt
    {
        return Err(stale());
    }
    report["digest"] = json!(receipt);
    // Rehearse the real writers and final native IDs under a savepoint before any file promotion.
    let mut trial = tx.begin().await?;
    if let Some(tp) = &terms_plan {
        demo_term_write::create_groups(&mut trial, tp).await?;
    }
    images
        .materialize(&mut trial, &bp, &paths.uploads_dir(), true)
        .await?;
    demo_content::write(
        &mut trial,
        &bp,
        &tid,
        default,
        &images.mapped,
        &bindings,
        terms_plan.as_ref(),
    )
    .await?;
    layouts
        .save(&mut trial, &themes, &active, &keys, &images.mapped)
        .await?;
    trial.rollback().await?;
    if matches!(action, Action::Preview) {
        tx.rollback().await?;
        return Ok(report);
    }
    guard.verify(&mut tx).await?;
    if theme::source_media::verified_source(&mut tx, &themes, &tid, &rid, &rev)
        .await
        .map_err(|_| stale())?
        .is_none()
    {
        return Err(stale());
    }
    demo_content::check(&mut tx, &bp, &tid, default, false).await?;
    if let Some(tp) = &terms_plan {
        demo_term_write::check_destination(&mut tx, tp).await?;
        demo_term_write::create_groups(&mut tx, tp).await?;
    }
    images
        .materialize(&mut tx, &bp, &paths.uploads_dir(), false)
        .await?;
    demo_content::write(
        &mut tx,
        &bp,
        &tid,
        default,
        &images.mapped,
        &bindings,
        terms_plan.as_ref(),
    )
    .await?;
    layouts
        .save(&mut tx, &themes, &active, &keys, &images.mapped)
        .await?;
    tx.commit().await?;
    crate::cache::SiteCacheEpoch::global().bump();
    Ok(report)
}
fn failure(err: BlueprintApplyError) -> Value {
    let mut errors = vec![];
    let mut truncated = false;
    let code = match err {
        BlueprintApplyError::Conflict(s) if s == "demo_preview_stale" => "demo_preview_stale",
        BlueprintApplyError::Conflict(_) => "demo_conflict",
        BlueprintApplyError::Builder(list, t) => {
            truncated = t || list.len() > 100;
            for e in list.into_iter().take(100) {
                errors.push(json!({"path":e.path,"code":"invalid_block","message":"Invalid Builder document"}));
            }
            "invalid_document"
        }
        BlueprintApplyError::Validation(list) => {
            truncated = list.len() > 100;
            for e in list.into_iter().take(100) {
                let (code, msg) = if e.message == "Term is absent" {
                    ("missing_term", "Term is absent")
                } else {
                    ("invalid_input", "Invalid or unsupported input")
                };
                errors.push(json!({"path":e.path,"code":code,"message":msg}));
            }
            "demo_validation"
        }
        _ => "demo_failed",
    };
    json!({"ok":false,"code":code,"errors":errors,"truncated":truncated})
}
pub async fn run_demo(db: &SqlitePool, paths: &SitePaths, dir: &Path, action: Action) -> Value {
    let mut images = Images::default();
    let mut output = match run(db, paths, dir, &action, &mut images).await {
        Ok(result) => result,
        Err(err) => {
            let mut report = failure(err);
            if images.compensate(db).await {
                report["cleanup_error"] = json!("media_cleanup_incomplete");
            }
            report
        }
    };
    output["batches"] = json!(images.counts);
    output
}

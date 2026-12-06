use super::*;
use crate::{
    package_fs,
    storage::{package_installations as packages, storage_layout as db},
};
use std::collections::{BTreeSet, HashMap};

pub async fn plan(
    paths: &SitePaths,
    selections: &BTreeMap<String, String>,
) -> ApiResult<MigrationPlan> {
    let conn = db::open_read_only(paths.db_path()).await?;
    crate::storage::restore::validate_restored_db_read_only(paths.db_path()).await?;
    let inventory = db::inventory(&conn).await?;
    if inventory.format != 1 {
        return Err(ApiError::conflict(
            "Site already uses calendar/direct storage",
        ));
    }
    let mut out = MigrationPlan {
        version: 1,
        embedded_paths: crate::storage::storage_layout_audit::legacy_url_inventory(&conn).await?,
        run_id: crate::auth::generate_random_token(),
        source_root: paths.site_root().into(),
        source_db: paths.db_path().into(),
        source_schema: inventory.schema,
        source_db_digest: db::snapshot_digest(&conn).await?,
        source_files: scan_site(paths)?,
        retired_files: vec![],
        packages: vec![],
        media: vec![],
        selected_theme: None,
        aliases: BTreeMap::new(),
        warnings: vec![],
        conflicts: vec![],
        created_at: jiff::Timestamp::now().to_string(),
    };
    out.retired_files =
        crate::storage::storage_layout_audit::legacy_owned_paths(&conn, &out.source_files).await?;
    if inventory.pending_jobs > 0 {
        out.conflicts.push(
            "recovery_required: create raw safety backup and run storage prepare, then re-plan"
                .into(),
        );
        return Ok(out);
    }
    let mut themes: BTreeMap<String, Vec<_>> = BTreeMap::new();
    for t in &inventory.themes {
        themes.entry(t.theme_id.clone()).or_default().push(t);
    }
    for (id, revision) in selections {
        let rows = themes
            .get(id)
            .ok_or_else(|| ApiError::bad_request("Unknown theme selection"))?;
        if !rows.iter().any(|r| &r.revision_id == revision) {
            return Err(ApiError::bad_request(
                "Unknown revision in explicit theme selection",
            ));
        }
        if rows.iter().any(|r| {
            Some(&r.revision_id) == inventory.selected_revision.as_ref()
                && &r.revision_id != revision
        }) {
            return Err(ApiError::conflict(
                "Migration must preserve the active theme revision",
            ));
        }
    }
    let mut targets = BTreeSet::new();
    for (id, mut versions) in themes {
        versions.sort_by(|a, b| {
            compare_semver(&a.version, &b.version)
                .then_with(|| a.created_at.cmp(&b.created_at))
                .then_with(|| a.revision_id.cmp(&b.revision_id))
        });
        let selected = versions
            .iter()
            .find(|t| Some(&t.revision_id) == inventory.selected_revision.as_ref())
            .copied();
        let chosen = selections
            .get(&id)
            .and_then(|s| versions.iter().find(|t| &t.revision_id == s).copied())
            .or(selected)
            .or_else(|| versions.last().copied())
            .ok_or_else(|| ApiError::conflict("No selectable theme"))?;
        let folder = crate::storage::theme::parse_folder_provenance(&chosen.provenance_json);
        let origin = if folder.is_some() { "folder" } else { "zip" };
        let slug = folder
            .clone()
            .unwrap_or_else(|| opendash_core::package_storage::package_slug(&id));
        let source = folder
            .as_ref()
            .map(|f| format!("themes/{f}"))
            .unwrap_or_else(|| format!("themes/revisions/{}", chosen.revision_digest));
        let files = if folder.is_some() {
            crate::theme::load_theme_files_from_dir(&paths.site_root().join(&source))
                .map_err(ApiError::conflict)?
        } else {
            package_fs::read_files(&paths.site_root().join(&source))?
        };
        let pkg = crate::theme::validate_theme_files(files.clone())
            .map_err(|_| ApiError::conflict(format!("Invalid theme source: {id}")))?;
        if pkg.manifest.theme_id != id
            || (folder.is_none() && pkg.manifest_json != chosen.manifest_json)
        {
            return Err(ApiError::conflict("Theme manifest/source mismatch"));
        }
        if folder.is_none() {
            let expected: BTreeMap<String, String> =
                serde_json::from_str(&chosen.file_digests_json)?;
            let (_, actual) = crate::storage::theme::compute_canonical_file_map_digest(&files);
            if expected != actual {
                return Err(ApiError::conflict(format!(
                    "Theme integrity mismatch: {id}"
                )));
            }
        }
        let draft = packages::theme_draft(&pkg, &slug, origin)?;
        if selected.is_some() {
            out.selected_theme = Some(id.clone());
        }
        out.aliases
            .insert(chosen.revision_digest.clone(), id.clone());
        if chosen.revision_digest.starts_with("folder-") {
            out.aliases.insert(
                format!("folder-{slug}-{}", &draft.content_digest[..12]),
                id.clone(),
            );
        }
        for (name, bytes) in &files {
            if let Ok(text) = std::str::from_utf8(bytes) {
                crate::storage::storage_layout_audit::audit_text(
                    &format!("{source}/{name}"),
                    text,
                    &mut out.embedded_paths,
                )?;
            }
        }
        add_package(
            paths,
            &mut out,
            &mut targets,
            PackageMove {
                draft,
                source: source.clone(),
                old_revision_ids: versions.iter().map(|t| t.revision_id.clone()).collect(),
                enabled: false,
                old_generation: 0,
                copies: copies_for(&out_files(&files), &source, &format!("themes/{slug}"))?,
            },
        )?;
    }
    for plugin in &inventory.plugins {
        let folder = crate::storage::plugin::parse_folder_provenance(&plugin.provenance_json);
        let origin = if folder.is_some() { "folder" } else { "zip" };
        let slug = folder
            .clone()
            .unwrap_or_else(|| opendash_core::package_storage::package_slug(&plugin.id));
        let source = folder
            .map(|f| format!("plugins/{f}"))
            .or_else(|| {
                plugin
                    .revision_digest
                    .as_ref()
                    .map(|d| format!("plugins/revisions/{d}"))
            })
            .ok_or_else(|| ApiError::conflict(format!("Missing plugin source: {}", plugin.id)))?;
        let dir = paths.site_root().join(&source);
        if let Some(digest) = plugin
            .revision_digest
            .as_deref()
            .filter(|d| opendash_core::backup::is_valid_sha256_hex(d))
        {
            crate::storage::plugin::verify_plugin_revision_durability(&paths.plugins_dir(), digest)
                .map_err(ApiError::conflict)?;
        }
        let files = package_fs::read_files(&dir)?;
        let pkg = crate::plugin::PluginPackage::from_stored_files(
            files.clone(),
            &wasmi::Engine::default(),
        )
        .map_err(ApiError::conflict)?;
        if pkg.manifest.id != plugin.id {
            return Err(ApiError::conflict("Plugin identity mismatch"));
        }
        let draft = packages::plugin_draft(&pkg, &slug, origin, &files)?;
        add_package(
            paths,
            &mut out,
            &mut targets,
            PackageMove {
                draft,
                source: source.clone(),
                old_revision_ids: vec![],
                enabled: plugin.enabled == 1,
                old_generation: plugin.revision_generation,
                copies: copies_for(&out_files(&files), &source, &format!("plugins/{slug}"))?,
            },
        )?;
    }
    for discovered in crate::storage::theme::scan_folder_themes(&paths.themes_dir()) {
        if let Some(manifest) = discovered.manifest {
            if let Some(pkg) = out
                .packages
                .iter()
                .find(|p| p.draft.kind == "theme" && p.draft.package_id == manifest.theme_id)
            {
                if pkg.source != format!("themes/{}", discovered.slug) {
                    out.conflicts.push(format!(
                        "Duplicate theme identity {} in folder {}; resolve it before migration",
                        manifest.theme_id, discovered.slug
                    ));
                }
            }
        } else {
            out.conflicts.push(format!(
                "Invalid discovered theme folder {}",
                discovered.slug
            ));
        }
    }
    for discovered in crate::storage::plugin::scan_folder_plugins(&paths.plugins_dir()) {
        if let Some(manifest) = discovered.manifest {
            if let Some(pkg) = out
                .packages
                .iter()
                .find(|p| p.draft.kind == "plugin" && p.draft.package_id == manifest.id)
            {
                if pkg.source != format!("plugins/{}", discovered.slug) {
                    out.conflicts.push(format!(
                        "Duplicate plugin identity {} in folder {}; resolve it before migration",
                        manifest.id, discovered.slug
                    ));
                }
            }
        } else {
            out.conflicts.push(format!(
                "Invalid discovered plugin folder {}",
                discovered.slug
            ));
        }
    }
    let timezone = db::site_timezone(&conn).await?;
    let fallback = jiff::Timestamp::now()
        .in_tz(&timezone)
        .map_err(|e| ApiError::bad_request(e.to_string()))?;
    let mut reserved: BTreeSet<String> = out
        .source_files
        .iter()
        .map(|f| f.key.to_ascii_lowercase())
        .collect();
    let variants: HashMap<_, Vec<_>> =
        inventory.variants.iter().fold(HashMap::new(), |mut m, v| {
            m.entry(v.media_id.clone()).or_insert_with(Vec::new).push(v);
            m
        });
    for media in &inventory.media {
        if media.lifecycle_state != "active" {
            continue;
        }
        let date = media.created_at.replace(' ', "T");
        let date = if date.ends_with('Z') || date.contains('+') {
            date
        } else {
            format!("{date}Z")
        };
        let date = date
            .parse::<jiff::Timestamp>()
            .ok()
            .and_then(|t| t.in_tz(&timezone).ok())
            .unwrap_or_else(|| {
                out.warnings.push(format!(
                    "Invalid date for {}; use migration month",
                    media.id
                ));
                fallback.clone()
            });
        let month = format!("{:04}/{:02}", date.year(), date.month());
        let stem = opendash_core::package_storage::readable_stem(
            &media.filename,
            if media.kind == "video" {
                "video"
            } else {
                "image"
            },
        );
        let base = loop {
            let token = crate::auth::generate_random_token();
            let b = format!("{month}/{stem}-{}", &token[..8]);
            if !reserved.iter().any(|p| {
                p.starts_with(&format!("uploads/{b}.")) || p.starts_with(&format!("uploads/{b}-"))
            }) {
                break b;
            }
        };
        let loc = opendash_core::package_storage::MediaLocation::new(
            format!("{base}.{}", media.extension),
            if media.kind == "image" {
                Some(format!("{base}-thumbnail.png"))
            } else {
                None
            },
        )
        .map_err(ApiError::internal)?;
        let mut copies = vec![copy_entry(
            paths,
            &format!(
                "uploads/media/{}/{}.{}",
                &media.id[..2],
                media.id,
                media.extension
            ),
            &format!("uploads/{}", loc.original_relative_path),
        )?];
        if let Some(thumb) = &loc.thumbnail_relative_path {
            copies.push(copy_entry(
                paths,
                &format!("uploads/media/{}/{}.thumb.png", &media.id[..2], media.id),
                &format!("uploads/{thumb}"),
            )?);
        }
        if let Some(rows) = variants.get(&media.id) {
            for v in rows {
                if v.version == media.version {
                    let target = format!(
                        "uploads/{}",
                        loc.variant(
                            &v.spec,
                            opendash_core::media::MediaVariantFormat::parse_db(&v.format)
                                .ok_or_else(|| ApiError::conflict("Invalid variant format"))?
                                .extension()
                        )
                        .map_err(ApiError::conflict)?
                    );
                    let item = copy_entry(paths, &format!("uploads/{}", v.relative_path), &target)?;
                    if item.sha256 != v.sha256 {
                        return Err(ApiError::conflict("Variant hash mismatch"));
                    }
                    if let Some(existing) = copies.iter().find(|c| c.target == target) {
                        if existing.sha256 != item.sha256 {
                            return Err(ApiError::conflict("Thumbnail alias has different bytes"));
                        }
                    } else {
                        copies.push(item);
                    }
                }
            }
        }
        for c in &copies {
            reserved.insert(c.target.to_ascii_lowercase());
        }
        out.media.push(MediaMove {
            id: media.id.clone(),
            location: loc,
            copies,
        });
    }
    for embedded in &out.embedded_paths {
        let path = embedded
            .url
            .split(['?', '#'])
            .next()
            .unwrap_or(&embedded.url);
        if let Some(theme) = path.strip_prefix("/theme/") {
            let digest = theme.split('/').next().unwrap_or("");
            if digest == "package" || out.aliases.contains_key(digest) {
                continue;
            }
        }
        out.conflicts.push(format!(
            "Embedded legacy path requires explicit content mapping before migration: {} at {}",
            embedded.url, embedded.location
        ));
    }
    Ok(out)
}
fn out_files(files: &BTreeMap<String, Vec<u8>>) -> Vec<FileEntry> {
    use sha2::{Digest, Sha256};
    files
        .iter()
        .map(|(name, bytes)| FileEntry {
            key: name.clone(),
            sha256: format!("{:x}", Sha256::digest(bytes)),
            size: bytes.len() as u64,
        })
        .collect()
}
fn copies_for(files: &[FileEntry], source: &str, target: &str) -> ApiResult<Vec<CopyEntry>> {
    files
        .iter()
        .map(|f| {
            validate_key(&f.key)?;
            Ok(CopyEntry {
                source: format!("{source}/{}", f.key),
                target: format!("{target}/{}", f.key),
                sha256: f.sha256.clone(),
                size: f.size,
            })
        })
        .collect()
}
fn copy_entry(paths: &SitePaths, source: &str, target: &str) -> ApiResult<CopyEntry> {
    validate_key(source)?;
    validate_key(target)?;
    let path = paths.site_root().join(source);
    Ok(CopyEntry {
        source: source.into(),
        target: target.into(),
        sha256: package_fs::hash_file(&path)?,
        size: std::fs::metadata(path).map_err(package_fs::io_error)?.len(),
    })
}
fn add_package(
    paths: &SitePaths,
    out: &mut MigrationPlan,
    targets: &mut BTreeSet<String>,
    package: PackageMove,
) -> ApiResult<()> {
    let target = format!("{}s/{}", package.draft.kind, package.draft.folder_slug);
    if !targets.insert(target.to_ascii_lowercase()) {
        out.conflicts
            .push(format!("Package destination collision: {target}"));
    }
    if paths.site_root().join(&target).exists() && target != package.source {
        out.conflicts.push(format!(
            "Destination already exists; choose a source explicitly: {target}"
        ));
    }
    out.packages.push(package);
    Ok(())
}
fn compare_semver(a: &str, b: &str) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    fn parts(s: &str) -> (Vec<&str>, Option<Vec<&str>>) {
        let s = s
            .split('@')
            .next()
            .unwrap_or(s)
            .split('+')
            .next()
            .unwrap_or(s);
        let (n, p) = s
            .split_once('-')
            .map_or((s, None), |(n, p)| (n, Some(p.split('.').collect())));
        (n.split('.').collect(), p)
    }
    fn numeric(a: &str, b: &str) -> Ordering {
        a.len().cmp(&b.len()).then_with(|| a.cmp(b))
    }
    let (an, ap) = parts(a);
    let (bn, bp) = parts(b);
    for (x, y) in an.iter().zip(&bn) {
        let c = numeric(x, y);
        if c != Ordering::Equal {
            return c;
        }
    }
    match (ap, bp) {
        (None, None) => Ordering::Equal,
        (None, Some(_)) => Ordering::Greater,
        (Some(_), None) => Ordering::Less,
        (Some(a), Some(b)) => {
            for (x, y) in a.iter().zip(&b) {
                let c = match (
                    x.bytes().all(|c| c.is_ascii_digit()),
                    y.bytes().all(|c| c.is_ascii_digit()),
                ) {
                    (true, true) => numeric(x, y),
                    (true, false) => Ordering::Less,
                    (false, true) => Ordering::Greater,
                    _ => x.cmp(y),
                };
                if c != Ordering::Equal {
                    return c;
                }
            }
            a.len().cmp(&b.len())
        }
    }
}

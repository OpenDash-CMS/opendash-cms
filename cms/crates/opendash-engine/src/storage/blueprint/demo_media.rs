use super::{
    demo::{Result, Tx, bad, hash, read_file},
    *,
};
use crate::media::{DecodedMedia, MediaStore};
use opendash_core::{blueprint::demo::batches, hooks::sanitize_plain_text};
use std::collections::BTreeSet;

#[derive(Default, serde::Serialize)]
pub(super) struct Batch {
    inputs: usize,
    bytes: usize,
    reused: usize,
    created: usize,
    removed: usize,
    remaining: usize,
}
#[derive(Default)]
pub(super) struct Images {
    pub mapped: media::IngestedBlueprintMedia,
    pub counts: Vec<Batch>,
    pub identity: BTreeMap<String, Option<(String, i64, i64, i64)>>,
    // Hold only verified original bytes. Decode one image at a time.
    files: Vec<(Vec<u8>, &'static str, String)>,
    pending: Vec<(usize, usize)>,
    owned: Vec<(usize, String, Vec<PathBuf>)>,
}
async fn decode(bytes: Vec<u8>, mime: &'static str, path: &str) -> Result<DecodedMedia> {
    let _slot = crate::media::acquire_decode_slot()
        .await
        .map_err(|_| bad(path))?;
    tokio::task::spawn_blocking(move || crate::media::decode_image(bytes, mime))
        .await
        .map_err(|_| bad(path))?
        .map_err(|_| bad(path))
}
impl Images {
    pub fn reverse_smallest_keys(&self) -> BTreeMap<String, String> {
        let mut reverse = BTreeMap::new();
        for (key, id) in &self.mapped.media_map {
            if !self.mapped.planned_images.contains(id) {
                reverse.entry(id.clone()).or_insert_with(|| key.clone());
            }
        }
        reverse
    }
    pub async fn load(
        &mut self,
        tx: &mut Tx<'_>,
        bp: &SiteBlueprintV1,
        root: &Path,
        inventory: &mut BTreeMap<String, String>,
    ) -> Result<()> {
        let mut sizes = vec![];
        let mut left = 192 * 1024 * 1024;
        let dir = root.join("assets");
        if !bp.media.is_empty() {
            crate::secrets::ensure_no_reparse_or_symlink(&dir).map_err(|_| bad("assets"))?;
        }
        let mut seen = BTreeMap::new();
        for (i, m) in bp.media.iter().enumerate() {
            let path = format!("media[{i}].file");
            let file = m.file.as_deref().ok_or_else(|| bad(&path))?;
            let safe = media::resolve_safe_asset_file(
                &std::fs::canonicalize(&dir).map_err(|_| bad("assets"))?,
                i,
                file,
            )?;
            let bytes = read_file(&safe, left.min(crate::media::MAX_MEDIA_BYTES), &path)?;
            left -= bytes.len();
            sizes.push(bytes.len());
            let mime = media::mime_for_image_ext(&safe).ok_or_else(|| bad(&path))?;
            let digest = hash(&bytes);
            if inventory
                .insert(format!("assets/{file}"), digest.clone())
                .is_some_and(|old| old != digest)
            {
                return Err(bad(&path));
            }
            self.files.push((bytes, mime, path));
        }
        for (group, range) in batches(&sizes)
            .map_err(BlueprintApplyError::Validation)?
            .into_iter()
            .enumerate()
        {
            let mut batch = Batch {
                inputs: range.len(),
                bytes: sizes[range.clone()].iter().sum(),
                ..Default::default()
            };
            for i in range {
                let item = &bp.media[i];
                let (bytes, mime, path) = &self.files[i];
                let decoded = decode(bytes.clone(), mime, path).await?;
                let sha = decoded.id;
                let id = if let Some(&first) = seen.get(&sha) {
                    let other: &opendash_core::blueprint::BlueprintMediaSpec = &bp.media[first];
                    if item.title != other.title || item.alt != other.alt {
                        return Err(bad(path));
                    }
                    self.mapped.media_map[&other.key].clone()
                } else {
                    seen.insert(sha.clone(), i);
                    let mut matches=sqlx::query_as::<_,(String,i64,i64,i64)>("SELECT id,generation,version,metadata_version FROM media_assets WHERE lifecycle_state='active' AND kind='image' AND coalesce(content_sha256,id)=? ORDER BY id LIMIT 2").bind(&sha).fetch_all(&mut **tx).await?;
                    if matches.len() > 1 {
                        return Err(bad(path));
                    }
                    let matched = matches.pop();
                    let id = if let Some((id, ..)) = &matched {
                        batch.reused += 1;
                        id.clone()
                    } else {
                        self.pending.push((group, i));
                        // A replacement may occupy the historic digest ID. Use an unused stand-in for rehearsal.
                        let mut id = sha.clone();
                        while sqlx::query_scalar::<_, bool>(
                            "SELECT EXISTS(SELECT 1 FROM media_assets WHERE id=?)",
                        )
                        .bind(&id)
                        .fetch_one(&mut **tx)
                        .await?
                        {
                            id = hash(id.as_bytes());
                        }
                        self.mapped.planned_images.push(id.clone());
                        id
                    };
                    self.identity.insert(sha, matched);
                    id
                };
                self.mapped.media_map.insert(item.key.clone(), id);
            }
            self.counts.push(batch);
        }
        Ok(())
    }
    pub fn check_gallery(&self, bp: &SiteBlueprintV1) -> Result<()> {
        for (i, p) in bp.commerce.iter().flat_map(|c| &c.products).enumerate() {
            let mut unique = BTreeSet::new();
            let image = |v: &str| {
                v.strip_prefix("$media:")
                    .and_then(|k| self.mapped.media_map.get(k))
            };
            for (j, g) in p.commerce.gallery_media_ids.iter().enumerate() {
                if !image(g).is_some_and(|id| unique.insert(id)) {
                    return Err(bad(&format!(
                        "commerce.products[{i}].commerce.gallery_media_ids[{j}]"
                    )));
                }
            }
            for (j, v) in p.commerce.variants.iter().enumerate() {
                if v.image_media_id
                    .as_ref()
                    .is_some_and(|id| image(id).is_none())
                {
                    return Err(bad(&format!(
                        "commerce.products[{i}].commerce.variants[{j}].image_media_id"
                    )));
                }
            }
        }
        Ok(())
    }
    pub async fn materialize(
        &mut self,
        tx: &mut Tx<'_>,
        bp: &SiteBlueprintV1,
        uploads: &Path,
        preview: bool,
    ) -> Result<()> {
        let store = MediaStore::new(uploads.to_path_buf());
        for &(group, i) in &self.pending {
            let item = &bp.media[i];
            let (bytes, mime, path) = &self.files[i];
            let projected = self.mapped.media_map[&item.key].clone();
            if preview {
                sqlx::query("INSERT INTO media_assets (id,content_sha256,kind,filename,mime_type,extension,byte_size,width,height,thumb_width,thumb_height) VALUES(?,?,'image','preview',?,'png',?,1,1,1,1)").bind(&projected).bind(&projected).bind(*mime).bind(bytes.len() as i64).execute(&mut **tx).await?;
                continue;
            }
            let decoded = decode(bytes.clone(), mime, path).await?;
            let fname = super::media::preferred_blueprint_media_filename(
                item.file.as_deref(),
                item.title.as_deref(),
                &item.key,
                decoded.extension,
            );
            let mut template = decoded.metadata(fname);
            if let Some(t) = &item.title {
                template.title = sanitize_plain_text(t, 200);
            }
            if let Some(a) = &item.alt {
                template.alt_text = sanitize_plain_text(a, 500);
            }
            let stage = store
                .create_upload_staging_dir()
                .await
                .map_err(|_| bad(path))?;
            let result = async {
                store.stage_image_bundle(&stage, &decoded).await?;
                crate::storage::media::allocate_or_save_with_variants_in_tx(
                    tx,
                    &store,
                    &template,
                    &stage,
                    Some(&decoded),
                    &decoded.variants,
                )
                .await
            }
            .await;
            if result.is_err() && stage.exists() && tokio::fs::remove_dir_all(&stage).await.is_err()
            {
                self.counts[group].remaining += 1;
            }
            let (asset, paths) = result.map_err(|_| bad(path))?;
            if paths.is_empty() {
                return Err(bad(path));
            }
            self.owned.push((group, asset.id.clone(), paths));
            self.counts[group].created += 1;
            if projected != asset.id {
                for v in self
                    .mapped
                    .media_map
                    .values_mut()
                    .filter(|v| **v == projected)
                {
                    *v = asset.id.clone();
                }
            }
        }
        self.mapped.planned_images.clear();
        Ok(())
    }
    pub async fn compensate(&mut self, db: &SqlitePool) -> bool {
        for (group, id, paths) in &self.owned {
            let mut clean = matches!(
                sqlx::query_scalar::<_, bool>(
                    "SELECT EXISTS(SELECT 1 FROM media_assets WHERE id=?)"
                )
                .bind(id)
                .fetch_one(db)
                .await,
                Ok(false)
            );
            if clean {
                for p in paths {
                    if let Err(e) = tokio::fs::remove_file(p).await
                        && e.kind() != std::io::ErrorKind::NotFound
                    {
                        clean = false
                    }
                }
            }
            if clean {
                self.counts[*group].removed += 1;
            } else {
                self.counts[*group].remaining += 1;
            }
        }
        self.counts.iter().any(|b| b.remaining > 0)
    }
}

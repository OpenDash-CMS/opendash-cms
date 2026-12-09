use super::*;

#[derive(Debug, Clone)]
pub struct ParsedPackageBlock {
    pub schema: BlockSchema,
    pub template: String,
    pub field_set_origins: BTreeMap<String, String>,
}

pub fn resolve_theme_field_sets_for_manifest(
    manifest: &ThemeManifest,
) -> Result<opendash_core::block_schema::ResolvedFieldSetMap, ThemeValidationError> {
    opendash_core::block_schema::resolve_theme_field_sets(
        &manifest.theme_id,
        &manifest.block_field_sets,
    )
    .map_err(|msg| bad_request_err("theme.json", "invalid_block_field_sets", msg))
}

pub fn parse_theme_manifest_field_sets_from_sim(
    sim_files: &BTreeMap<String, Vec<u8>>,
    expected_theme_id: Option<&str>,
) -> Result<opendash_core::block_schema::ResolvedFieldSetMap, ThemeValidationError> {
    let Some(bytes) = sim_files.get("theme.json") else {
        return Ok(BTreeMap::new());
    };
    let manifest: ThemeManifest = serde_json::from_slice(bytes).map_err(|err| {
        ThemeValidationError::from_diag(
            "theme.json does not conform to the theme v1 schema.",
            diag_from_json_error("theme.json", bytes, &err),
            V2ZipError::BadRequest("theme.json does not conform to the theme v1 schema."),
        )
    })?;
    if let Some(expected) = expected_theme_id
        && manifest.theme_id != expected
    {
        return resolve_theme_field_sets_for_manifest(&ThemeManifest {
            theme_id: expected.to_owned(),
            ..manifest
        });
    }
    resolve_theme_field_sets_for_manifest(&manifest)
}

pub fn parse_block_schema_with_sim_field_sets(
    sim_files: &BTreeMap<String, Vec<u8>>,
    schema_path: &str,
    schema_bytes: &[u8],
    owner_id: &str,
) -> Result<opendash_core::block_schema::ExpandedBlockSchema, ThemeValidationError> {
    let extra_sets = parse_theme_manifest_field_sets_from_sim(sim_files, Some(owner_id))?;
    let raw_schema = std::str::from_utf8(schema_bytes).map_err(|_| {
        bad_request_err(
            schema_path,
            "invalid_utf8",
            "block.json phải là UTF-8 hợp lệ.",
        )
    })?;
    opendash_core::block_schema::parse_block_schema_with_field_sets(
        raw_schema,
        owner_id,
        Some(&extra_sets),
    )
    .map_err(|err| match err {
        opendash_core::block_schema::FieldSetParseError::JsonSyntax(jerr) => {
            ThemeValidationError::from_diag(
                "block.json không đúng schema v1.",
                diag_from_json_error(schema_path, schema_bytes, &jerr),
                V2ZipError::BadRequest("block.json không đúng schema v1."),
            )
        }
        opendash_core::block_schema::FieldSetParseError::Expansion(msg) => {
            bad_request_err(schema_path, "invalid_block_schema", msg)
        }
    })
}

/// Decode strict, paired declarative blocks from a validated package file map.
/// This is shared by theme and plugin ingestion, and by theme activation after
/// checking the immutable revision's on-disk file digests.
#[allow(dead_code)]
pub(crate) fn collect_package_blocks(
    files: &BTreeMap<String, Vec<u8>>,
    owner_id: &str,
    theme_policy: Option<&crate::template_sec::ThemeUrlPolicy>,
) -> Result<Vec<(BlockSchema, String)>, &'static str> {
    collect_package_blocks_with_sets(files, owner_id, theme_policy, None)
}

pub(crate) fn collect_package_blocks_with_sets(
    files: &BTreeMap<String, Vec<u8>>,
    owner_id: &str,
    theme_policy: Option<&crate::template_sec::ThemeUrlPolicy>,
    extra_sets: Option<&opendash_core::block_schema::ResolvedFieldSetMap>,
) -> Result<Vec<(BlockSchema, String)>, &'static str> {
    collect_package_blocks_with_origins(
        files,
        owner_id,
        theme_policy,
        extra_sets,
        PackageBlockOptions::for_theme(),
    )
    .map(|items| {
        items
            .into_iter()
            .map(|item| (item.schema, item.template))
            .collect()
    })
}

pub(crate) fn collect_package_blocks_with_origins(
    files: &BTreeMap<String, Vec<u8>>,
    owner_id: &str,
    theme_policy: Option<&crate::template_sec::ThemeUrlPolicy>,
    extra_sets: Option<&opendash_core::block_schema::ResolvedFieldSetMap>,
    opts: PackageBlockOptions,
) -> Result<Vec<ParsedPackageBlock>, &'static str> {
    collect_package_blocks_detailed_with_origins(files, owner_id, theme_policy, extra_sets, opts)
        .map_err(|err| match err.into_v2_zip_error() {
            V2ZipError::BadRequest(msg) | V2ZipError::PayloadTooLarge(msg) => msg,
            V2ZipError::SourceDiagnostic(_) => "Template block không hợp lệ.",
        })
}

pub(crate) fn collect_package_blocks_with_options(
    files: &BTreeMap<String, Vec<u8>>,
    owner_id: &str,
    theme_policy: Option<&crate::template_sec::ThemeUrlPolicy>,
    opts: PackageBlockOptions,
) -> Result<Vec<(BlockSchema, String)>, &'static str> {
    collect_package_blocks_detailed_with_options(files, owner_id, theme_policy, opts).map_err(
        |err| match err.into_v2_zip_error() {
            V2ZipError::BadRequest(msg) | V2ZipError::PayloadTooLarge(msg) => msg,
            V2ZipError::SourceDiagnostic(_) => "Template block không hợp lệ.",
        },
    )
}

pub fn collect_package_blocks_detailed(
    files: &BTreeMap<String, Vec<u8>>,
    owner_id: &str,
    theme_policy: Option<&crate::template_sec::ThemeUrlPolicy>,
) -> Result<Vec<(BlockSchema, String)>, ThemeValidationError> {
    collect_package_blocks_detailed_with_sets(files, owner_id, theme_policy, None)
}

pub fn collect_package_blocks_detailed_for_manifest(
    files: &BTreeMap<String, Vec<u8>>,
    manifest: &ThemeManifest,
    theme_policy: Option<&crate::template_sec::ThemeUrlPolicy>,
) -> Result<Vec<(BlockSchema, String)>, ThemeValidationError> {
    let sets = resolve_theme_field_sets_for_manifest(manifest)?;
    collect_package_blocks_detailed_with_sets(files, &manifest.theme_id, theme_policy, Some(&sets))
}

pub fn collect_package_blocks_detailed_with_sets(
    files: &BTreeMap<String, Vec<u8>>,
    owner_id: &str,
    theme_policy: Option<&crate::template_sec::ThemeUrlPolicy>,
    extra_sets: Option<&opendash_core::block_schema::ResolvedFieldSetMap>,
) -> Result<Vec<(BlockSchema, String)>, ThemeValidationError> {
    collect_package_blocks_detailed_with_origins(
        files,
        owner_id,
        theme_policy,
        extra_sets,
        PackageBlockOptions::for_theme(),
    )
    .map(|items| {
        items
            .into_iter()
            .map(|item| (item.schema, item.template))
            .collect()
    })
}

pub(crate) fn collect_package_blocks_detailed_with_options(
    files: &BTreeMap<String, Vec<u8>>,
    owner_id: &str,
    theme_policy: Option<&crate::template_sec::ThemeUrlPolicy>,
    opts: PackageBlockOptions,
) -> Result<Vec<(BlockSchema, String)>, ThemeValidationError> {
    collect_package_blocks_detailed_with_origins(files, owner_id, theme_policy, None, opts).map(
        |items| {
            items
                .into_iter()
                .map(|item| (item.schema, item.template))
                .collect()
        },
    )
}

pub(crate) fn collect_package_blocks_detailed_with_origins(
    files: &BTreeMap<String, Vec<u8>>,
    owner_id: &str,
    theme_policy: Option<&crate::template_sec::ThemeUrlPolicy>,
    extra_sets: Option<&opendash_core::block_schema::ResolvedFieldSetMap>,
    opts: PackageBlockOptions,
) -> Result<Vec<ParsedPackageBlock>, ThemeValidationError> {
    let mut slugs = BTreeSet::new();
    for path in files.keys().filter(|path| path.starts_with("blocks/")) {
        let Some((slug, leaf)) = parse_block_leaf_path(path, opts.max_owner_len) else {
            return Err(bad_request_err(
                path,
                "disallowed_block_path",
                "Gói chứa đường dẫn block ngoài hợp đồng.",
            ));
        };
        if matches!(leaf, BlockLeafKind::HelperHtml(_)) && !opts.trusted_theme {
            return Err(bad_request_err(
                path,
                "disallowed_block_path",
                "Plugin block không hỗ trợ template helper phụ.",
            ));
        }
        slugs.insert(slug.to_owned());
    }
    if slugs.len() > opts.max_blocks {
        let msg = if opts.trusted_theme {
            "Theme vượt quá giới hạn tối đa 256 blocks."
        } else {
            "Plugin vượt quá giới hạn tối đa 32 blocks."
        };
        return Err(bad_request_err("blocks", "too_many_blocks", msg));
    }
    if !slugs.is_empty() && !valid_kebab_segment_with_limit(owner_id, opts.max_owner_len) {
        return Err(bad_request_err(
            "theme.json",
            "invalid_block_owner",
            "Package ID khai báo block phải là kebab-case hợp lệ.",
        ));
    }

    let mut blocks = Vec::with_capacity(slugs.len());
    for slug in slugs {
        let schema_path = format!("blocks/{slug}/block.json");
        let template_path = format!("blocks/{slug}/render.html");
        let schema_bytes = files.get(&schema_path).ok_or_else(|| {
            bad_request_err(&schema_path, "missing_block_json", "Block thiếu block.json.")
        })?;
        let raw_schema = std::str::from_utf8(schema_bytes).map_err(|_| {
            bad_request_err(
                &schema_path,
                "invalid_utf8",
                "block.json phải là UTF-8 hợp lệ.",
            )
        })?;
        let template_bytes = files.get(&template_path).ok_or_else(|| {
            bad_request_err(
                &template_path,
                "missing_block_template",
                "Block thiếu render.html.",
            )
        })?;
        let template = std::str::from_utf8(template_bytes).map_err(|_| {
            bad_request_err(
                &template_path,
                "invalid_utf8",
                "render.html phải là UTF-8 hợp lệ.",
            )
        })?;
        let expanded = opendash_core::block_schema::parse_block_schema_with_field_sets(
            raw_schema,
            owner_id,
            extra_sets,
        )
        .map_err(|err| match err {
            opendash_core::block_schema::FieldSetParseError::JsonSyntax(jerr) => {
                ThemeValidationError::from_diag(
                    "block.json không đúng schema v1.",
                    diag_from_json_error(&schema_path, schema_bytes, &jerr),
                    V2ZipError::BadRequest("block.json không đúng schema v1."),
                )
            }
            opendash_core::block_schema::FieldSetParseError::Expansion(msg) => {
                bad_request_err(&schema_path, "invalid_block_schema", msg)
            }
        })?;
        let schema = expanded.schema;
        schema
            .validate(owner_id)
            .map_err(|msg| bad_request_err(&schema_path, "invalid_block_schema", msg))?;
        if schema.id != format!("{owner_id}/{slug}") {
            return Err(bad_request_err(
                &schema_path,
                "block_id_mismatch",
                "ID block không khớp thư mục blocks/<slug>.",
            ));
        }
        let validation = if opts.trusted_theme {
            crate::template_sec::validate_block_template_trusted_with_policy(
                &schema.id,
                template,
                &schema,
                schema.supports_children,
                theme_policy,
            )
        } else {
            crate::template_sec::validate_block_template_csec_with_policy(
                &schema.id,
                template,
                &schema,
                schema.supports_children,
                theme_policy,
            )
        };
        if let Err(msg) = validation {
            return Err(ThemeValidationError::from_diag(
                format!("{template_path}: {msg}"),
                diag_from_template_message(&template_path, template, msg),
                V2ZipError::BadRequest(msg),
            ));
        }
        blocks.push(ParsedPackageBlock {
            schema,
            template: template.to_owned(),
            field_set_origins: expanded.field_set_origins,
        });
    }
    Ok(blocks)
}

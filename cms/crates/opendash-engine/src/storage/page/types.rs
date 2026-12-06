use super::*;

pub(super) use std::{
    collections::{BTreeMap, BTreeSet},
    sync::OnceLock,
};

pub(super) use opendash_core::{
    block_schema::{BlockSchema, RegisteredBlockSchema, validate_block_catalog_templates},
    builder::BuilderDocument,
    builder_blocks::{
        ExtractedBlockRefs, extract_block_refs_lenient_with_schemas,
        serialize_builder_document_to_blocks,
    },
    content::{ContentSupport, EffectiveContentSchema, FieldRole, PublicExposure},
    registry::{DeclarationState, OwnedDescriptor, ProviderStatus, RegistryCatalog, ResourceOwner},
};

pub(super) use sha2::{Digest, Sha256};

pub(super) use sqlx::{SqliteConnection, SqlitePool};

pub(super) use crate::error::{ApiError, ApiResult};

#[derive(Debug, Clone)]
pub struct RegisteredBlockDef {
    pub block_id: String,
    pub owner: ResourceOwner,
    pub status: ProviderStatus,
    pub declaration_state: DeclarationState,
    pub schema: RegisteredBlockSchema,
    pub template: String,
    pub revision_digest: String,
}

/// 66 Core Blocks: 55 `NativeRust` (`None` template) + 11 `CompiledCsec` (`Some(render.html)`).
pub(in crate::storage) use opendash_embedded_assets::EMBEDDED_CORE_BLOCK_SOURCES;
